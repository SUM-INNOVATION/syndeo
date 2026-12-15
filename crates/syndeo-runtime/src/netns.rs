//! A network namespace for each session, whose only way out is the
//! session's egress proxy (Linux).
//!
//! [`SessionNet::create`] runs a helper, `syndeo-runtime session-net`, as a
//! new process, because `unshare(CLONE_NEWUSER)` is refused to a process
//! with more than one thread. The helper:
//! 1. makes a new user namespace and a new network namespace;
//! 2. brings their loopback device up;
//! 3. opens a listening socket on 127.0.0.1 inside them;
//! 4. passes that socket, and handles to both namespaces, back over a Unix
//!    socket (`SCM_RIGHTS`), and exits.
//!
//! The session's egress proxy accepts on that socket, which can be reached
//! only from inside the namespace. It opens its own connections to the
//! network from the runtime's namespace.
//!
//! A process started through [`SessionNet::enter`] runs inside, with the
//! runtime's user and group IDs. It has a loopback device and no other, so
//! its own session's proxy is all it can reach. Another session's proxy,
//! services on the host's loopback, and the network are out of reach.
//!
//! Unprivileged user namespaces must be allowed. On Ubuntu 23.10 and later,
//! AppArmor allows them only to programs whose profile grants `userns`
//! (`docs/runtime/deployment.md`).

use std::io;
use std::net::{SocketAddr, TcpListener};
use std::os::fd::OwnedFd;
use std::path::Path;

/// The argument that makes `syndeo-runtime` run as the helper.
pub const HELPER_ARG: &str = "session-net";

/// A session's network namespace and the proxy socket inside it.
pub struct SessionNet {
    listener: Option<TcpListener>,
    addr: SocketAddr,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    user: OwnedFd,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    net: OwnedFd,
}

impl std::fmt::Debug for SessionNet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SessionNet")
            .field("addr", &self.addr)
            .finish()
    }
}

impl SessionNet {
    /// Make a namespace, with `helper` (the `syndeo-runtime` binary) run as
    /// `helper session-net`.
    pub fn create(helper: &Path) -> io::Result<SessionNet> {
        imp::create(helper)
    }

    /// The proxy's address, as seen from inside the namespace.
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// The listening socket inside the namespace, for the egress proxy. It
    /// can be taken once.
    pub fn take_listener(&mut self) -> Option<TcpListener> {
        self.listener.take()
    }

    /// Make `cmd` start inside this namespace.
    pub fn enter(&self, cmd: &mut std::process::Command) {
        imp::enter(self, cmd)
    }
}

/// The helper's body. It must run before the process starts any thread.
pub fn helper_main() -> io::Result<()> {
    imp::helper()
}

#[cfg(target_os = "linux")]
mod imp {
    use super::*;
    use std::os::fd::{AsRawFd, FromRawFd, RawFd};
    use std::os::unix::net::UnixStream;
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};
    use std::time::Duration;

    /// The descriptor the helper inherits its end of the Unix socket on.
    const HELPER_FD: RawFd = 3;

    pub fn create(helper: &Path) -> io::Result<SessionNet> {
        let (ours, theirs) = UnixStream::pair()?;
        ours.set_read_timeout(Some(Duration::from_secs(10)))?;
        let theirs_fd = theirs.as_raw_fd();
        let mut cmd = Command::new(helper);
        cmd.arg(HELPER_ARG)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        // SAFETY: only async-signal-safe calls (dup2, fcntl) between fork
        // and exec.
        unsafe {
            cmd.pre_exec(move || {
                if theirs_fd == HELPER_FD {
                    let flags = libc::fcntl(HELPER_FD, libc::F_GETFD);
                    if flags < 0
                        || libc::fcntl(HELPER_FD, libc::F_SETFD, flags & !libc::FD_CLOEXEC) < 0
                    {
                        return Err(io::Error::last_os_error());
                    }
                } else if libc::dup2(theirs_fd, HELPER_FD) < 0 {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let child = cmd.spawn()?;
        drop(theirs);
        let received = receive_fds(&ours);
        let out = child.wait_with_output()?;
        let failed = |why: String| {
            let said = String::from_utf8_lossy(&out.stderr);
            io::Error::other(format!(
                "the network namespace helper failed ({why}): {}",
                said.trim()
            ))
        };
        if !out.status.success() {
            return Err(failed(out.status.to_string()));
        }
        let mut fds = received.map_err(|e| failed(e.to_string()))?;
        if fds.len() != 3 {
            return Err(failed(format!("{} descriptors instead of 3", fds.len())));
        }
        let net = fds.pop().unwrap();
        let user = fds.pop().unwrap();
        let listener = TcpListener::from(fds.pop().unwrap());
        let addr = listener.local_addr()?;
        if !addr.ip().is_loopback() {
            return Err(failed(format!("the socket is on {addr}, not loopback")));
        }
        Ok(SessionNet {
            listener: Some(listener),
            addr,
            user,
            net,
        })
    }

    pub fn enter(sn: &SessionNet, cmd: &mut Command) {
        let (user, net) = (sn.user.as_raw_fd(), sn.net.as_raw_fd());
        // SAFETY: only setns between fork and exec. The forked child has
        // one thread, as joining a user namespace requires; its user ID
        // owns the namespace, which gives it the capabilities to join both.
        unsafe {
            cmd.pre_exec(move || {
                if libc::setns(user, libc::CLONE_NEWUSER) != 0 {
                    return Err(io::Error::last_os_error());
                }
                if libc::setns(net, libc::CLONE_NEWNET) != 0 {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
    }

    pub fn helper() -> io::Result<()> {
        let step = |what: &'static str| {
            move |e: io::Error| io::Error::new(e.kind(), format!("{what}: {e}"))
        };
        // SAFETY: plain system calls.
        let (uid, gid) = unsafe { (libc::geteuid(), libc::getegid()) };
        if unsafe { libc::unshare(libc::CLONE_NEWUSER | libc::CLONE_NEWNET) } != 0 {
            return Err(step("unshare")(io::Error::last_os_error()));
        }
        // The same user and group IDs inside as outside, so that what runs
        // inside is not root there, and loses its capabilities when it
        // executes a program.
        std::fs::write("/proc/self/setgroups", "deny").map_err(step("setgroups"))?;
        std::fs::write("/proc/self/uid_map", format!("{uid} {uid} 1")).map_err(step("uid_map"))?;
        std::fs::write("/proc/self/gid_map", format!("{gid} {gid} 1")).map_err(step("gid_map"))?;
        loopback_up().map_err(step("loopback"))?;
        let listener = TcpListener::bind("127.0.0.1:0").map_err(step("listen"))?;
        let user = std::fs::File::open("/proc/self/ns/user").map_err(step("user namespace"))?;
        let net = std::fs::File::open("/proc/self/ns/net").map_err(step("network namespace"))?;
        send_fds(
            HELPER_FD,
            &[listener.as_raw_fd(), user.as_raw_fd(), net.as_raw_fd()],
        )
        .map_err(step("send"))
    }

    fn loopback_up() -> io::Result<()> {
        // SAFETY: a socket for interface ioctls, owned at once.
        let s = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, 0) };
        if s < 0 {
            return Err(io::Error::last_os_error());
        }
        let s = unsafe { OwnedFd::from_raw_fd(s) };
        // SAFETY: ifreq is plain data; all zeroes is a valid value.
        let mut req: libc::ifreq = unsafe { std::mem::zeroed() };
        for (i, b) in b"lo".iter().enumerate() {
            req.ifr_name[i] = *b as libc::c_char;
        }
        // SAFETY: SIOCGIFFLAGS and SIOCSIFFLAGS read and write `req`.
        unsafe {
            if libc::ioctl(s.as_raw_fd(), libc::SIOCGIFFLAGS as _, &mut req) < 0 {
                return Err(io::Error::last_os_error());
            }
            req.ifr_ifru.ifru_flags |= libc::IFF_UP as libc::c_short;
            if libc::ioctl(s.as_raw_fd(), libc::SIOCSIFFLAGS as _, &mut req) < 0 {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(())
    }

    /// Room for three descriptors' control message, aligned for `cmsghdr`.
    const CONTROL_WORDS: usize = 8;

    fn send_fds(sock: RawFd, fds: &[RawFd]) -> io::Result<()> {
        let bytes = std::mem::size_of_val(fds);
        let mut control = [0u64; CONTROL_WORDS];
        let mut byte = [b'n'];
        // SAFETY: the message and its control data point into the buffers
        // above, which outlive the call; CMSG_SPACE(bytes) fits in them.
        unsafe {
            let space = libc::CMSG_SPACE(bytes as u32) as usize;
            assert!(space <= std::mem::size_of_val(&control));
            let mut iov = libc::iovec {
                iov_base: byte.as_mut_ptr().cast(),
                iov_len: 1,
            };
            let mut msg: libc::msghdr = std::mem::zeroed();
            msg.msg_iov = &mut iov;
            msg.msg_iovlen = 1;
            msg.msg_control = control.as_mut_ptr().cast();
            msg.msg_controllen = space as _;
            let c = libc::CMSG_FIRSTHDR(&msg);
            (*c).cmsg_level = libc::SOL_SOCKET;
            (*c).cmsg_type = libc::SCM_RIGHTS;
            (*c).cmsg_len = libc::CMSG_LEN(bytes as u32) as _;
            let data = libc::CMSG_DATA(c).cast::<RawFd>();
            for (i, fd) in fds.iter().enumerate() {
                data.add(i).write_unaligned(*fd);
            }
            if libc::sendmsg(sock, &msg, 0) < 0 {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(())
    }

    fn receive_fds(sock: &UnixStream) -> io::Result<Vec<OwnedFd>> {
        let mut control = [0u64; CONTROL_WORDS];
        let mut byte = [0u8];
        let mut fds = Vec::new();
        // SAFETY: as in send_fds. Each descriptor received is owned at once,
        // so none leaks, even when the message was cut short.
        unsafe {
            let mut iov = libc::iovec {
                iov_base: byte.as_mut_ptr().cast(),
                iov_len: 1,
            };
            let mut msg: libc::msghdr = std::mem::zeroed();
            msg.msg_iov = &mut iov;
            msg.msg_iovlen = 1;
            msg.msg_control = control.as_mut_ptr().cast();
            msg.msg_controllen = std::mem::size_of_val(&control) as _;
            let n = libc::recvmsg(sock.as_raw_fd(), &mut msg, libc::MSG_CMSG_CLOEXEC);
            if n < 0 {
                return Err(io::Error::last_os_error());
            }
            let mut c = libc::CMSG_FIRSTHDR(&msg);
            while !c.is_null() {
                if (*c).cmsg_level == libc::SOL_SOCKET && (*c).cmsg_type == libc::SCM_RIGHTS {
                    let len = (*c).cmsg_len as usize - libc::CMSG_LEN(0) as usize;
                    let data = libc::CMSG_DATA(c).cast::<RawFd>();
                    for i in 0..len / std::mem::size_of::<RawFd>() {
                        fds.push(OwnedFd::from_raw_fd(data.add(i).read_unaligned()));
                    }
                }
                c = libc::CMSG_NXTHDR(&msg, c);
            }
            if msg.msg_flags & libc::MSG_CTRUNC != 0 {
                return Err(io::Error::other("descriptors were cut short"));
            }
        }
        Ok(fds)
    }
}

#[cfg(not(target_os = "linux"))]
mod imp {
    use super::*;

    fn unsupported() -> io::Error {
        io::Error::new(
            io::ErrorKind::Unsupported,
            "a network namespace per session needs Linux",
        )
    }

    pub fn create(_helper: &Path) -> io::Result<SessionNet> {
        Err(unsupported())
    }

    pub fn enter(_sn: &SessionNet, _cmd: &mut std::process::Command) {
        unreachable!("no SessionNet exists off Linux: create always fails")
    }

    pub fn helper() -> io::Result<()> {
        Err(unsupported())
    }
}

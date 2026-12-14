//! A session's browser processes, seen from outside: signalling, membership,
//! sandbox state and resource use, from `/proc`. Engine-neutral: every
//! backend runs each session in its own process group (ADR 0004), and these
//! work on that group whatever the engine is.

use std::time::Duration;

/// Signal a session's whole process group.
pub fn kill_group(pgid: i32, signal: i32) -> bool {
    if pgid <= 1 {
        return false;
    }
    // SAFETY: killpg with a positive process group id we created.
    unsafe { libc::killpg(pgid, signal) == 0 }
}

/// Process ids in the session's process group.
#[cfg(target_os = "linux")]
pub fn group_members(pgid: i32) -> Vec<i32> {
    let mut out = Vec::new();
    let Ok(dir) = std::fs::read_dir("/proc") else {
        return out;
    };
    for entry in dir.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|s| s.parse::<i32>().ok())
        else {
            continue;
        };
        let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else {
            continue;
        };
        // Fields after the parenthesised command: state ppid pgrp ...
        let Some(rest) = stat.rsplit_once(") ").map(|(_, r)| r) else {
            continue;
        };
        let fields: Vec<&str> = rest.split(' ').collect();
        if fields.get(2).and_then(|g| g.parse::<i32>().ok()) == Some(pgid) {
            out.push(pid);
        }
    }
    out
}

#[cfg(not(target_os = "linux"))]
pub fn group_members(_pgid: i32) -> Vec<i32> {
    Vec::new()
}

/// What `/proc` says about the sandbox of the session's web-content
/// processes. Which processes hold web content is the engine's knowledge, so
/// the engine names them; the check itself is the same for every engine.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct SandboxReport {
    pub content_processes: u32,
    /// Content processes under a seccomp-BPF filter (`Seccomp: 2`).
    pub content_seccomp: u32,
    /// Content processes in a PID namespace other than the group leader's.
    pub content_own_pid_ns: u32,
    pub leader_pid_ns: String,
}

impl SandboxReport {
    /// Fails closed: no content process, or any content process outside the
    /// sandbox, is not verified.
    pub fn verified(&self) -> bool {
        self.content_processes > 0
            && self.content_seccomp == self.content_processes
            && self.content_own_pid_ns == self.content_processes
    }
}

/// Tells a web-content process from the others by its command line
/// (`/proc/<pid>/cmdline`, split at NUL).
pub type IsContent = dyn Fn(&[&[u8]]) -> bool + Send + Sync;

#[cfg(target_os = "linux")]
pub fn sandbox_report(pgid: i32, is_content: &IsContent) -> SandboxReport {
    let ns = |pid: i32| {
        std::fs::read_link(format!("/proc/{pid}/ns/pid"))
            .map(|p| p.display().to_string())
            .unwrap_or_default()
    };
    let mut report = SandboxReport {
        leader_pid_ns: ns(pgid),
        ..Default::default()
    };
    for pid in group_members(pgid) {
        let Ok(cmdline) = std::fs::read(format!("/proc/{pid}/cmdline")) else {
            continue;
        };
        let args: Vec<&[u8]> = cmdline.split(|b| *b == 0).collect();
        if !is_content(&args) {
            continue;
        }
        report.content_processes += 1;
        let status = std::fs::read_to_string(format!("/proc/{pid}/status")).unwrap_or_default();
        if status.lines().any(|l| {
            l.split_once(':')
                .map(|(k, v)| k == "Seccomp" && v.trim() == "2")
                .unwrap_or(false)
        }) {
            report.content_seccomp += 1;
        }
        let own = ns(pid);
        if !own.is_empty() && own != report.leader_pid_ns {
            report.content_own_pid_ns += 1;
        }
    }
    report
}

#[cfg(not(target_os = "linux"))]
pub fn sandbox_report(_pgid: i32, _is_content: &IsContent) -> SandboxReport {
    SandboxReport::default()
}

/// Memory and CPU of the session's process group, from `/proc`.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct GroupUsage {
    pub processes: u32,
    pub rss_kib: u64,
    pub pss_kib: Option<u64>,
    pub cpu_ms: u64,
}

#[cfg(target_os = "linux")]
pub fn group_usage(pgid: i32) -> GroupUsage {
    // SAFETY: sysconf has no preconditions.
    let ticks = unsafe { libc::sysconf(libc::_SC_CLK_TCK) }.max(1) as u64;
    let mut usage = GroupUsage {
        pss_kib: Some(0),
        ..Default::default()
    };
    for pid in group_members(pgid) {
        usage.processes += 1;
        if let Ok(rollup) = std::fs::read_to_string(format!("/proc/{pid}/smaps_rollup")) {
            for line in rollup.lines() {
                let mut parts = line.split_whitespace();
                match (
                    parts.next(),
                    parts.next().and_then(|v| v.parse::<u64>().ok()),
                ) {
                    (Some("Rss:"), Some(v)) => usage.rss_kib += v,
                    (Some("Pss:"), Some(v)) => {
                        usage.pss_kib = usage.pss_kib.map(|p| p + v);
                    }
                    _ => {}
                }
            }
        } else {
            usage.pss_kib = None;
        }
        if let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) {
            if let Some((_, rest)) = stat.rsplit_once(") ") {
                let f: Vec<&str> = rest.split(' ').collect();
                // utime and stime are fields 14 and 15 of stat, 12 and 13 here.
                let ut = f.get(11).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
                let st = f.get(12).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
                usage.cpu_ms += (ut + st) * 1000 / ticks;
            }
        }
    }
    usage
}

#[cfg(not(target_os = "linux"))]
pub fn group_usage(_pgid: i32) -> GroupUsage {
    GroupUsage::default()
}

/// Wait until at least one content process exists, then check the sandbox.
/// Fails closed: no content process within `within`, or any content process
/// outside the sandbox, is an error. Off Linux there is no verification, so
/// it always fails.
pub async fn verify_sandbox(
    pgid: i32,
    is_content: &IsContent,
    within: Duration,
) -> Result<SandboxReport, String> {
    if !cfg!(target_os = "linux") {
        return Err("sandbox verification is implemented for Linux only".into());
    }
    let deadline = tokio::time::Instant::now() + within;
    loop {
        let report = sandbox_report(pgid, is_content);
        if report.content_processes > 0 {
            return if report.verified() {
                Ok(report)
            } else {
                Err(format!("unsandboxed web content: {report:?}"))
            };
        }
        if tokio::time::Instant::now() > deadline {
            return Err("no web-content process appeared".into());
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_is_verified_only_when_every_content_process_is_confined() {
        assert!(!SandboxReport::default().verified(), "no content process");
        let all = SandboxReport {
            content_processes: 2,
            content_seccomp: 2,
            content_own_pid_ns: 2,
            leader_pid_ns: "pid:[1]".into(),
        };
        assert!(all.verified());
        assert!(!SandboxReport {
            content_seccomp: 1,
            ..all.clone()
        }
        .verified());
        assert!(!SandboxReport {
            content_own_pid_ns: 1,
            ..all.clone()
        }
        .verified());
    }

    #[test]
    fn process_groups_one_and_below_are_never_signalled() {
        for g in [-1, 0, 1] {
            assert!(!kill_group(g, 0));
        }
    }

    #[tokio::test]
    async fn verification_fails_closed_without_content_processes() {
        // Our own process group has no process the predicate accepts.
        let me = unsafe { libc::getpgrp() };
        let none: &IsContent = &|_| false;
        assert!(verify_sandbox(me, none, Duration::from_millis(200))
            .await
            .is_err());
    }
}

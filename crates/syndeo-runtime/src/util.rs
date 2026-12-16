//! Small helpers.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// Replace `path` with `bytes` so that a crash or power loss leaves either
/// the old or the new content, never a mixture, and the new content once
/// this returns: write a 0600 temporary file, flush it, rename it over
/// `path`, then flush the directory so the rename itself is durable.
///
/// An error means the new content may not survive a crash. After a failed
/// directory flush the rename has happened, so the new content is visible
/// and may or may not be durable; callers must treat both outcomes as
/// possible.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let tmp = path.with_extension("tmp");
    fault(path, Stage::Write)?;
    let mut f = create_private(&tmp)?;
    f.write_all(bytes)?;
    fault(path, Stage::Flush)?;
    f.sync_all()?;
    drop(f);
    fault(path, Stage::Rename)?;
    std::fs::rename(&tmp, path)?;
    sync_dir(path)
}

/// The stages of a durable write, named for fault injection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Write,
    Flush,
    Rename,
    SyncDir,
}

impl Stage {
    pub fn as_str(self) -> &'static str {
        match self {
            Stage::Write => "write",
            Stage::Flush => "flush",
            Stage::Rename => "rename",
            Stage::SyncDir => "sync-dir",
        }
    }
}

/// With the `fault-injection` feature (test builds only), fail a stage of a
/// write when the file named by `SYNDEO_RUNTIME_FAULTS` says so. Each line is
/// `<stage> <file name or *> [skip=<n>]`: the first `n` matching writes
/// succeed, every later one fails, until the line is removed. Without the
/// feature this is nothing.
#[cfg(feature = "fault-injection")]
fn fault(path: &Path, stage: Stage) -> std::io::Result<()> {
    use std::collections::HashMap;
    use std::sync::Mutex;
    static HITS: Mutex<Option<HashMap<String, u32>>> = Mutex::new(None);
    let Some(spec) = std::env::var_os("SYNDEO_RUNTIME_FAULTS") else {
        return Ok(());
    };
    let Ok(text) = std::fs::read_to_string(spec) else {
        return Ok(());
    };
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let (Some(st), Some(file)) = (parts.next(), parts.next()) else {
            continue;
        };
        if st != stage.as_str() || (file != "*" && file != name) {
            continue;
        }
        let skip = parts
            .find_map(|p| p.strip_prefix("skip="))
            .and_then(|n| n.parse::<u32>().ok())
            .unwrap_or(0);
        let mut hits = HITS.lock().unwrap();
        let n = hits
            .get_or_insert_with(HashMap::new)
            .entry(line.to_owned())
            .or_insert(0);
        *n += 1;
        if *n > skip {
            return Err(std::io::Error::other(format!(
                "injected fault: {} of {name}",
                stage.as_str()
            )));
        }
    }
    Ok(())
}

#[cfg(not(feature = "fault-injection"))]
#[inline(always)]
fn fault(_path: &Path, _stage: Stage) -> std::io::Result<()> {
    Ok(())
}

/// Create `path` afresh, readable and writable by the owner only. A stale
/// file left by a crash is removed first, so its permissions are never
/// inherited.
pub fn create_private(path: &Path) -> std::io::Result<std::fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    match std::fs::remove_file(path) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
}

/// Flush the directory holding `path`, making a rename into it durable.
pub fn sync_dir(path: &Path) -> std::io::Result<()> {
    fault(path, Stage::SyncDir)?;
    let dir = match path.parent() {
        Some(d) if !d.as_os_str().is_empty() => d,
        _ => Path::new("."),
    };
    std::fs::File::open(dir)?.sync_all()
}

pub fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// UTC time as RFC 3339 with milliseconds.
pub fn now_rfc3339() -> String {
    rfc3339(unix_ms())
}

pub fn rfc3339(ms: u64) -> String {
    let secs = (ms / 1000) as i64;
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{:03}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60,
        ms % 1000
    )
}

/// A random identifier body: 16 characters of lowercase base32.
/// The process's open-file limit: its soft `RLIMIT_NOFILE`.
pub fn open_file_limit() -> usize {
    let mut limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: getrlimit writes only the struct it is given.
    if unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit) } == 0 {
        usize::try_from(limit.rlim_cur).unwrap_or(usize::MAX)
    } else {
        256
    }
}

/// The soft open-file limit the process started with, before
/// [`raise_open_file_limit`]. A browser the runtime starts should be given
/// this back, as Go does for the programs it runs: code built around
/// `select(2)` cannot use descriptors above 1024.
pub static ORIGINAL_OPEN_FILE_LIMIT: std::sync::OnceLock<u64> = std::sync::OnceLock::new();

/// Raise the soft open-file limit to the hard one, as Go programs have done
/// at startup since Go 1.19. Each API connection, egress connection, state
/// file and browser holds descriptors, and the soft limit many systems start
/// a service with (1024 on Linux, 256 on macOS) is the scarcest of them. On
/// macOS the soft limit may not exceed `kern.maxfilesperproc`, which is what
/// Go raises it to there. Returns the limit before and after.
pub fn raise_open_file_limit() -> std::io::Result<(u64, u64)> {
    let mut limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: getrlimit writes only the struct it is given.
    if unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    let before = limit.rlim_cur;
    let _ = ORIGINAL_OPEN_FILE_LIMIT.set(before);
    #[allow(unused_mut)]
    let mut target = limit.rlim_max;
    #[cfg(target_os = "macos")]
    {
        let mut per_process: libc::c_int = 0;
        let mut size = std::mem::size_of::<libc::c_int>();
        // SAFETY: the name is NUL-terminated and the output buffer is the
        // size given.
        let ok = unsafe {
            libc::sysctlbyname(
                c"kern.maxfilesperproc".as_ptr(),
                (&mut per_process as *mut libc::c_int).cast(),
                &mut size,
                std::ptr::null_mut(),
                0,
            )
        } == 0;
        if ok && per_process > 0 {
            target = target.min(per_process as libc::rlim_t);
        }
    }
    if target > limit.rlim_cur {
        limit.rlim_cur = target;
        // SAFETY: setrlimit reads only the struct it is given.
        if unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &limit) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
    }
    Ok((before, limit.rlim_cur))
}

pub fn random_id_body() -> String {
    const ALPHABET: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("the operating system's random source");
    bytes
        .iter()
        .map(|b| ALPHABET[(b & 31) as usize] as char)
        .collect()
}

#[cfg(test)]
mod tests {
    /// Raised to the hard limit (or, on macOS, kern.maxfilesperproc), never
    /// lowered, and the limit it started with is kept for browsers.
    #[test]
    fn the_open_file_limit_is_raised_and_the_original_kept() {
        let (before, after) = super::raise_open_file_limit().unwrap();
        assert!(after >= before, "{before} -> {after}");
        assert_eq!(super::open_file_limit() as u64, after);
        assert_eq!(super::ORIGINAL_OPEN_FILE_LIMIT.get().copied(), Some(before));
        let mut limit = libc::rlimit {
            rlim_cur: 0,
            rlim_max: 0,
        };
        // SAFETY: getrlimit writes only the struct it is given.
        assert_eq!(
            unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit) },
            0
        );
        assert!(limit.rlim_cur <= limit.rlim_max);
        // Raising again changes nothing.
        assert_eq!(super::raise_open_file_limit().unwrap().1, after);
    }

    #[test]
    fn rfc3339_known_instants() {
        assert_eq!(super::rfc3339(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(super::rfc3339(951_782_400_123), "2000-02-29T00:00:00.123Z");
        assert_eq!(
            super::rfc3339(1_797_120_000_000),
            "2026-12-13T00:00:00.000Z"
        );
    }
}

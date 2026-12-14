//! The audit log: who did what to which session, and how it ended.
//!
//! Records never contain page content, typed text, field values, full
//! addresses or tokens. Callers can only add fields through [`Target`], whose
//! constructors keep what is safe: an element reference, an origin, a length.

use serde::Serialize;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use syndeo_runtime_core::control::Caller;
use syndeo_runtime_core::ids::{ApplicationId, Epoch, SessionId, TenantId};

/// The redacted subject of an action.
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct Target {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub element: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_length: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transition: Option<String>,
}

impl Target {
    pub fn url(url: &url::Url) -> Target {
        Target {
            origin: Some(url.origin().ascii_serialization()),
            ..Default::default()
        }
    }
}

#[derive(Serialize)]
struct Record<'a> {
    ts: String,
    tenant: &'a TenantId,
    application: &'a ApplicationId,
    caller: &'a Caller,
    #[serde(skip_serializing_if = "Option::is_none")]
    session: Option<&'a SessionId>,
    operation: &'a str,
    outcome: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    epoch: Option<Epoch>,
    #[serde(skip_serializing_if = "is_empty")]
    target: &'a Target,
}

fn is_empty(t: &&Target) -> bool {
    **t == Target::default()
}

pub struct Audit {
    path: Option<PathBuf>,
    file: Mutex<Option<std::fs::File>>,
}

pub struct Entry<'a> {
    pub tenant: &'a TenantId,
    pub application: &'a ApplicationId,
    pub caller: &'a Caller,
    pub session: Option<&'a SessionId>,
    pub operation: &'a str,
    pub outcome: &'a str,
    pub epoch: Option<Epoch>,
    pub target: Target,
}

impl Audit {
    pub fn open(path: Option<PathBuf>) -> std::io::Result<Audit> {
        use std::os::unix::fs::OpenOptionsExt;
        let file = match &path {
            Some(p) => Some(
                std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .mode(0o600)
                    .open(p)?,
            ),
            None => None,
        };
        Ok(Audit {
            path,
            file: Mutex::new(file),
        })
    }

    pub fn path(&self) -> Option<&PathBuf> {
        self.path.as_ref()
    }

    /// Drop records older than `retained_days`, and return how many were
    /// dropped. The file is rewritten beside itself and renamed into place,
    /// with appends held off meanwhile. Timestamps are fixed-width UTC
    /// RFC 3339, so their order is their text order. A line whose time
    /// cannot be read is kept: retention never destroys what it cannot date.
    pub fn prune(&self, retained_days: u32) -> std::io::Result<usize> {
        use std::io::BufRead;
        use std::os::unix::fs::OpenOptionsExt;
        let Some(path) = &self.path else {
            return Ok(0);
        };
        let cutoff = crate::util::rfc3339(
            crate::util::unix_ms().saturating_sub(u64::from(retained_days) * 86_400_000),
        );
        let mut file = self.file.lock().unwrap();
        let reader = match std::fs::File::open(path) {
            Ok(f) => std::io::BufReader::new(f),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
            Err(e) => return Err(e),
        };
        let tmp = path.with_extension("jsonl.prune");
        let mut out = crate::util::create_private(&tmp)?;
        let mut dropped = 0;
        for line in reader.split(b'\n') {
            let line = line?;
            if line.is_empty() {
                continue;
            }
            let ts = serde_json::from_slice::<serde_json::Value>(&line)
                .ok()
                .and_then(|v| v.get("ts").and_then(|t| t.as_str()).map(str::to_owned));
            match ts {
                Some(ts) if ts.len() == cutoff.len() && ts < cutoff => dropped += 1,
                _ => {
                    out.write_all(&line)?;
                    out.write_all(b"\n")?;
                }
            }
        }
        out.sync_all()?;
        drop(out);
        std::fs::rename(&tmp, path)?;
        crate::util::sync_dir(path)?;
        *file = Some(
            std::fs::OpenOptions::new()
                .append(true)
                .mode(0o600)
                .open(path)?,
        );
        Ok(dropped)
    }

    pub fn record(&self, e: Entry<'_>) {
        let rec = Record {
            ts: crate::util::now_rfc3339(),
            tenant: e.tenant,
            application: e.application,
            caller: e.caller,
            session: e.session,
            operation: e.operation,
            outcome: e.outcome,
            epoch: e.epoch,
            target: &e.target,
        };
        let Ok(mut line) = serde_json::to_vec(&rec) else {
            return;
        };
        line.push(b'\n');
        if let Some(f) = self.file.lock().unwrap().as_mut() {
            if let Err(err) = f.write_all(&line) {
                tracing::error!(error = %err, "audit write failed");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn retention_drops_only_dated_records_past_the_cutoff() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("audit.jsonl");
        let now = crate::util::unix_ms();
        let old = crate::util::rfc3339(now - 31 * 86_400_000);
        let recent = crate::util::rfc3339(now - 29 * 86_400_000);
        std::fs::write(
            &path,
            format!(
                "{{\"ts\":\"{old}\",\"operation\":\"a\"}}\n{{\"ts\":\"{recent}\",\"operation\":\"b\"}}\nnot json\n{{\"operation\":\"undated\"}}\n"
            ),
        )
        .unwrap();
        let audit = Audit::open(Some(path.clone())).unwrap();
        assert_eq!(audit.prune(30).unwrap(), 1);
        let kept = std::fs::read_to_string(&path).unwrap();
        assert!(!kept.contains("\"a\""));
        assert!(kept.contains("\"b\""));
        assert!(kept.contains("not json"), "undatable lines are kept");
        assert!(kept.contains("undated"));
        assert_eq!(
            std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        // Appends after pruning go to the new file.
        let t = TenantId::parse("ten_x").unwrap();
        let a = ApplicationId::parse("app_x").unwrap();
        audit.record(Entry {
            tenant: &t,
            application: &a,
            caller: &Caller::Application,
            session: None,
            operation: "after",
            outcome: "ok",
            epoch: None,
            target: Target::default(),
        });
        assert!(std::fs::read_to_string(&path)
            .unwrap()
            .contains("\"after\""));
        assert_eq!(audit.prune(30).unwrap(), 0);
    }
}

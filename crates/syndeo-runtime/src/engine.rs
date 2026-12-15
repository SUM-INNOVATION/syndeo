//! What the runtime needs from a browser engine.
//!
//! One implementation today: [`crate::mock::MockEngine`], a deterministic
//! stand-in for SDK and contract tests. Nothing the mock does counts as
//! evidence about a browser. No real browser backend is permitted yet
//! (ADR 0005); one must implement these traits, run each session in its own
//! process group, and pass the real-browser requirements in
//! `tests/browser.rs`.

use async_trait::async_trait;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use syndeo_runtime_core::error::ApiError;
use syndeo_runtime_core::ids::{ElementRef, SessionId, TabId};
use syndeo_runtime_core::model::*;
use syndeo_runtime_core::ops::Capability;
use tokio::sync::watch;

/// Checked immediately before every dispatch to the page. Fails when control
/// changed, the operation was cancelled, or the caller's token was revoked.
pub type Fence<'a> = &'a (dyn Fn() -> Result<(), ApiError> + Send + Sync);

pub struct StartSpec {
    pub session: SessionId,
    pub profile_dir: PathBuf,
    pub viewport: Viewport,
    pub locale: Option<String>,
    pub proxy: SocketAddr,
    /// The session's network namespace, when the runtime makes one. The
    /// engine starts its processes inside it (`SessionNet::enter`); its
    /// proxy is then the only address they can reach.
    pub network: Option<Arc<crate::netns::SessionNet>>,
}

/// The page state without the control part, which the session adds.
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub tab: TabId,
    pub origin: Option<String>,
    pub url: Option<String>,
    pub title: String,
    pub revision: syndeo_runtime_core::ids::DocRevision,
    pub load_state: LoadState,
    pub focused: Option<ElementRef>,
}

/// One screencast frame.
#[derive(Clone, Debug)]
pub struct Frame {
    pub seq: u64,
    pub viewport_revision: u64,
    pub width: u32,
    pub height: u32,
    pub format: ImageFormat,
    /// Base64, as the engine produced it.
    pub data: Arc<String>,
}

#[async_trait]
pub trait Engine: Send + Sync + 'static {
    fn info(&self) -> EngineInfo;
    fn capabilities(&self) -> Vec<Capability>;
    async fn start(&self, spec: StartSpec) -> Result<Arc<dyn Page>, ApiError>;
}

#[async_trait]
pub trait Page: Send + Sync + 'static {
    /// The browser's process group, for freezing, killing and accounting.
    fn process_group(&self) -> Option<i32>;
    fn sandboxed(&self) -> bool;
    /// Resolves when the browser exits or its connection closes, for any
    /// reason, including [`Page::close`].
    async fn exited(&self);
    async fn close(&self);

    async fn navigate(
        &self,
        url: &url::Url,
        wait: LoadState,
        timeout: Duration,
    ) -> Result<Option<u16>, ApiError>;
    async fn history(&self, delta: i32, wait: LoadState, timeout: Duration)
        -> Result<(), ApiError>;
    async fn reload(&self, wait: LoadState, timeout: Duration) -> Result<(), ApiError>;
    async fn snapshot(&self) -> Result<Snapshot, ApiError>;

    async fn tabs(&self) -> Result<Vec<TabInfo>, ApiError>;
    async fn create_tab(&self) -> Result<TabId, ApiError>;
    async fn switch_tab(&self, tab: &TabId) -> Result<(), ApiError>;
    async fn close_tab(&self, tab: &TabId) -> Result<(), ApiError>;

    async fn inspect(&self, locator: &Locator, limit: u32) -> Result<ElementList, ApiError>;
    /// Every interactive element (links, buttons, form controls), in
    /// document order.
    async fn interactive(&self, limit: u32) -> Result<ElementList, ApiError>;
    async fn fields(&self) -> Result<FieldList, ApiError>;
    async fn read_field(&self, element: &ElementRef) -> Result<FieldInfo, ApiError>;
    /// The raw value, for comparison inside the runtime only; never returned
    /// to a caller for a sensitive field.
    async fn raw_field(&self, element: &ElementRef) -> Result<(FieldValue, bool), ApiError>;
    async fn text(&self) -> Result<VisibleText, ApiError>;
    async fn capture(&self, format: ImageFormat, quality: Option<u8>) -> Result<Capture, ApiError>;
    async fn accessibility(&self) -> Result<AccessibilityTree, ApiError>;
    async fn document(&self) -> Result<DocumentStructure, ApiError>;

    async fn click(&self, element: &ElementRef, fence: Fence<'_>) -> Result<(), ApiError>;
    async fn focus(&self, element: &ElementRef, fence: Fence<'_>) -> Result<(), ApiError>;
    async fn type_text(
        &self,
        element: &ElementRef,
        text: &str,
        replace: bool,
        fence: Fence<'_>,
    ) -> Result<(), ApiError>;
    async fn select(
        &self,
        element: &ElementRef,
        choice: &OptionChoice,
        fence: Fence<'_>,
    ) -> Result<(), ApiError>;
    async fn set_checked(
        &self,
        element: &ElementRef,
        checked: bool,
        fence: Fence<'_>,
    ) -> Result<(), ApiError>;
    async fn scroll(
        &self,
        element: Option<&ElementRef>,
        dx: f64,
        dy: f64,
        fence: Fence<'_>,
    ) -> Result<(), ApiError>;
    async fn upload(
        &self,
        element: &ElementRef,
        name: &str,
        data: &[u8],
        fence: Fence<'_>,
    ) -> Result<(), ApiError>;

    async fn pointer(&self, events: &[PointerEvent], fence: Fence<'_>) -> Result<u32, ApiError>;
    async fn keyboard(&self, events: &[KeyEvent], fence: Fence<'_>) -> Result<u32, ApiError>;
    async fn touch(
        &self,
        kind: TouchKind,
        points: &[TouchPoint],
        fence: Fence<'_>,
    ) -> Result<u32, ApiError>;
    fn viewport_revision(&self) -> u64;

    /// Start sending frames to `frames` (latest wins). Idempotent.
    async fn start_screencast(
        &self,
        frames: watch::Sender<Option<Frame>>,
        max_fps: u8,
        quality: u8,
    ) -> Result<(), ApiError>;
    async fn stop_screencast(&self) -> Result<(), ApiError>;
}

/// What a caller may see of a field's value: a sensitive value only as its
/// length.
pub fn redact(value: FieldValue, sensitive: bool) -> FieldValue {
    if !sensitive {
        return value;
    }
    let length = match &value {
        FieldValue::Text(t) => t.chars().count() as u32,
        _ => 0,
    };
    FieldValue::Redacted { length }
}

/// Run `fence` and report how far a multi-step action got if it fails.
pub fn partial(err: ApiError, done: u32, total: u32) -> ApiError {
    if done == 0 {
        return err;
    }
    let mut detail = match err.detail.clone() {
        serde_json::Value::Object(m) => m,
        _ => serde_json::Map::new(),
    };
    detail.insert("steps_done".into(), done.into());
    detail.insert("steps_total".into(), total.into());
    err.with_detail(serde_json::Value::Object(detail))
}

//! A deterministic stand-in engine, for SDK and API contract tests on hosts
//! without a browser. It models one synthetic site in memory; it runs no
//! script and makes no network connection. Its frames are synthetic test
//! cards labelled as such (`synthetic.rs`), not renderings of its site.
//! Results obtained with it say nothing about a real browser, and it
//! reports itself as `mock`, unsandboxed, everywhere.
//!
//! The site: `/form` has a name, an email, a plan select, a consent checkbox,
//! a passphrase (password) field and a Submit button that goes to `/done`.
//! Any other path is a page that says its path.

use crate::engine::{partial, Engine, Fence, Frame, Page, Snapshot, StartSpec};
use crate::synthetic;
use async_trait::async_trait;
use base64::Engine as _;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use syndeo_runtime_core::error::{ApiError, ErrorCode};
use syndeo_runtime_core::ids::{DocRevision, ElementRef, SessionId, StaleRef, TabId};
use syndeo_runtime_core::model::*;
use syndeo_runtime_core::ops::Capability;
use tokio::sync::{watch, Notify};

#[derive(Default)]
pub struct MockEngine {
    pages: Mutex<HashMap<SessionId, Arc<MockPage>>>,
}

impl MockEngine {
    /// Make a session's browser "crash", for tests of crash handling.
    pub fn crash(&self, session: &SessionId) -> bool {
        match self.pages.lock().unwrap().get(session) {
            Some(p) => {
                p.gone.store(true, Ordering::SeqCst);
                p.exit.notify_waiters();
                true
            }
            None => false,
        }
    }
}

#[async_trait]
impl Engine for MockEngine {
    fn info(&self) -> EngineInfo {
        EngineInfo {
            name: "mock".into(),
            version: "mock-1".into(),
            sandboxed: false,
        }
    }

    fn capabilities(&self) -> Vec<Capability> {
        vec![
            Capability::PersistentProfiles,
            Capability::Restore,
            Capability::Tabs,
            Capability::DocumentStructure,
            Capability::CaptureView,
            Capability::Streaming,
            Capability::PointerInput,
            Capability::KeyboardInput,
            Capability::FieldReadback,
            Capability::PrivateMode,
        ]
    }

    async fn start(&self, spec: StartSpec) -> Result<Arc<dyn Page>, ApiError> {
        std::fs::create_dir_all(&spec.profile_dir)
            .map_err(|e| ApiError::new(ErrorCode::Internal, e.to_string()))?;
        let page = Arc::new(MockPage {
            doc: Mutex::new(Doc::blank(TabId::from_body("mock0"), 1)),
            gone: AtomicBool::new(false),
            exit: Notify::new(),
            seq: AtomicU64::new(0),
            cast: Mutex::new(None),
            card: Arc::new(Mutex::new(synthetic::Card::default())),
        });
        self.pages
            .lock()
            .unwrap()
            .insert(spec.session, page.clone());
        Ok(page)
    }
}

#[derive(Clone, Debug)]
struct Field {
    node: u64,
    label: &'static str,
    name: &'static str,
    kind: &'static str,
    value: FieldValue,
}

struct Doc {
    tab: TabId,
    revision: u64,
    url: Option<url::Url>,
    title: String,
    text: String,
    fields: Vec<Field>,
    /// Node of the submit button, if any.
    submit: Option<u64>,
    focused: Option<u64>,
}

impl Doc {
    fn blank(tab: TabId, revision: u64) -> Doc {
        Doc {
            tab,
            revision,
            url: None,
            title: String::new(),
            text: String::new(),
            fields: Vec::new(),
            submit: None,
            focused: None,
        }
    }

    fn load(tab: TabId, revision: u64, url: url::Url, submitted: Option<&[Field]>) -> Doc {
        let mut d = Doc::blank(tab, revision);
        match url.path() {
            "/form" => {
                d.title = "Synthetic intake form".into();
                d.text =
                    "Synthetic intake form\nFull name\nEmail\nPlan\nI agree\nPassphrase\nSubmit"
                        .into();
                d.fields = vec![
                    Field {
                        node: 11,
                        label: "Full name",
                        name: "name",
                        kind: "text",
                        value: FieldValue::Text(String::new()),
                    },
                    Field {
                        node: 12,
                        label: "Email",
                        name: "email",
                        kind: "email",
                        value: FieldValue::Text(String::new()),
                    },
                    Field {
                        node: 13,
                        label: "Plan",
                        name: "plan",
                        kind: "select",
                        value: FieldValue::Selected(vec!["basic".into()]),
                    },
                    Field {
                        node: 14,
                        label: "I agree",
                        name: "consent",
                        kind: "checkbox",
                        value: FieldValue::Checked(false),
                    },
                    Field {
                        node: 15,
                        label: "Passphrase",
                        name: "passphrase",
                        kind: "password",
                        value: FieldValue::Text(String::new()),
                    },
                ];
                d.submit = Some(20);
            }
            "/done" => {
                d.title = "Received".into();
                let get = |n: &str| {
                    submitted
                        .and_then(|f| f.iter().find(|x| x.name == n))
                        .map(|f| match &f.value {
                            FieldValue::Text(t) => t.clone(),
                            FieldValue::Selected(s) => s.join(","),
                            FieldValue::Checked(c) => c.to_string(),
                            _ => String::new(),
                        })
                        .unwrap_or_default()
                };
                let pass_len = get("passphrase").chars().count();
                d.text = format!(
                    "Received\nname={}\nemail={}\nplan={}\nconsent={}\npassphrase length={pass_len}",
                    get("name"),
                    get("email"),
                    get("plan"),
                    get("consent")
                );
            }
            other => {
                d.title = format!("Synthetic {other}");
                d.text = format!("Synthetic page {other}");
            }
        }
        d.url = Some(url);
        d
    }
}

pub struct MockPage {
    doc: Mutex<Doc>,
    gone: AtomicBool,
    exit: Notify,
    seq: AtomicU64,
    cast: Mutex<Option<tokio::task::JoinHandle<()>>>,
    /// What the next synthetic frame shows.
    card: Arc<Mutex<synthetic::Card>>,
}

impl MockPage {
    fn alive(&self) -> Result<(), ApiError> {
        if self.gone.load(Ordering::SeqCst) {
            Err(ApiError::new(
                ErrorCode::SessionUnavailable,
                "the browser exited",
            ))
        } else {
            Ok(())
        }
    }

    fn check(&self, el: &ElementRef) -> Result<(), ApiError> {
        self.alive()?;
        let d = self.doc.lock().unwrap();
        el.check(&d.tab, DocRevision(d.revision)).map_err(|s| {
            ApiError::new(
                ErrorCode::StaleElementReference,
                match s {
                    StaleRef::OtherTab => "the element belongs to another tab",
                    StaleRef::OtherDocument { .. } => {
                        "the page changed since the element was observed; observe again"
                    }
                },
            )
        })?;
        if d.fields.iter().any(|f| f.node == el.node) || d.submit == Some(el.node) {
            Ok(())
        } else {
            Err(ApiError::new(ErrorCode::ElementNotFound, "no such element"))
        }
    }

    fn eref(d: &Doc, node: u64) -> ElementRef {
        ElementRef {
            tab: d.tab.clone(),
            revision: DocRevision(d.revision),
            node,
        }
    }

    fn goto(&self, url: url::Url) {
        let mut d = self.doc.lock().unwrap();
        let submitted = if url.path() == "/done" {
            Some(d.fields.clone())
        } else {
            None
        };
        *d = Doc::load(d.tab.clone(), d.revision + 1, url, submitted.as_deref());
    }
}

fn info(d: &Doc, node: u64, tag: &str, role: &str, name: &str) -> ElementInfo {
    ElementInfo {
        element: MockPage::eref(d, node),
        tag: tag.into(),
        role: Some(role.into()),
        name: Some(name.into()),
        visible: true,
        enabled: true,
        rect: Some(Rect {
            x: 10.0,
            y: (node * 30) as f64,
            width: 200.0,
            height: 24.0,
        }),
    }
}

fn field_info(d: &Doc, f: &Field) -> FieldInfo {
    FieldInfo {
        element: MockPage::eref(d, f.node),
        label: Some(f.label.into()),
        name: Some(f.name.into()),
        kind: f.kind.into(),
        value: crate::engine::redact(f.value.clone(), f.kind == "password"),
        required: false,
        enabled: true,
    }
}

/// With the `fault-injection` feature (test builds only), every call that
/// acts on a page is appended, by name only, to the file named by
/// `SYNDEO_MOCK_ACTION_LOG`, so a test in another process can see exactly
/// what reached the engine. Without the feature this is nothing.
fn received(action: &str) {
    #[cfg(feature = "fault-injection")]
    if let Some(path) = std::env::var_os("SYNDEO_MOCK_ACTION_LOG") {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
        {
            let _ = writeln!(f, "{action}");
        }
    }
    #[cfg(not(feature = "fault-injection"))]
    let _ = action;
}

fn unsupported(what: &str) -> ApiError {
    ApiError::unsupported(what)
}

#[async_trait]
impl Page for MockPage {
    fn process_group(&self) -> Option<i32> {
        None
    }
    fn sandboxed(&self) -> bool {
        false
    }
    async fn exited(&self) {
        loop {
            let n = self.exit.notified();
            if self.gone.load(Ordering::SeqCst) {
                return;
            }
            n.await;
        }
    }
    async fn close(&self) {
        if let Some(t) = self.cast.lock().unwrap().take() {
            t.abort();
        }
        self.gone.store(true, Ordering::SeqCst);
        self.exit.notify_waiters();
    }

    async fn navigate(
        &self,
        url: &url::Url,
        _wait: LoadState,
        _t: Duration,
    ) -> Result<Option<u16>, ApiError> {
        received("navigate");
        self.alive()?;
        self.goto(url.clone());
        Ok(Some(200))
    }
    async fn history(&self, _d: i32, _w: LoadState, _t: Duration) -> Result<(), ApiError> {
        received("history");
        Err(unsupported("history in the mock engine"))
    }
    async fn reload(&self, _w: LoadState, _t: Duration) -> Result<(), ApiError> {
        received("reload");
        self.alive()?;
        let url = self.doc.lock().unwrap().url.clone();
        if let Some(u) = url {
            self.goto(u);
        }
        Ok(())
    }
    async fn snapshot(&self) -> Result<Snapshot, ApiError> {
        self.alive()?;
        let d = self.doc.lock().unwrap();
        Ok(Snapshot {
            tab: d.tab.clone(),
            origin: d.url.as_ref().map(|u| u.origin().ascii_serialization()),
            url: d.url.as_ref().map(|u| u.to_string()),
            title: d.title.clone(),
            revision: DocRevision(d.revision),
            load_state: LoadState::Loaded,
            focused: d.focused.map(|n| MockPage::eref(&d, n)),
        })
    }
    async fn tabs(&self) -> Result<Vec<TabInfo>, ApiError> {
        self.alive()?;
        let d = self.doc.lock().unwrap();
        Ok(vec![TabInfo {
            id: d.tab.clone(),
            origin: d.url.as_ref().map(|u| u.origin().ascii_serialization()),
            title: d.title.clone(),
            active: true,
            revision: DocRevision(d.revision),
        }])
    }
    async fn create_tab(&self) -> Result<TabId, ApiError> {
        received("create_tab");
        Err(unsupported("more than one tab in the mock engine"))
    }
    async fn switch_tab(&self, tab: &TabId) -> Result<(), ApiError> {
        received("switch_tab");
        if &self.doc.lock().unwrap().tab == tab {
            Ok(())
        } else {
            Err(ApiError::new(ErrorCode::NotFound, "no such tab"))
        }
    }
    async fn close_tab(&self, _t: &TabId) -> Result<(), ApiError> {
        received("close_tab");
        Err(ApiError::new(
            ErrorCode::ActionFailed,
            "the last tab cannot be closed; close the session",
        ))
    }
    async fn inspect(&self, locator: &Locator, limit: u32) -> Result<ElementList, ApiError> {
        self.alive()?;
        let d = self.doc.lock().unwrap();
        let mut all: Vec<ElementInfo> = d
            .fields
            .iter()
            .map(|f| {
                let role = match f.kind {
                    "checkbox" => "checkbox",
                    "select" => "combobox",
                    _ => "textbox",
                };
                let tag = if f.kind == "select" {
                    "select"
                } else {
                    "input"
                };
                info(&d, f.node, tag, role, f.label)
            })
            .collect();
        if let Some(s) = d.submit {
            all.push(info(&d, s, "button", "button", "Submit"));
        }
        let keep = |e: &ElementInfo| match locator {
            Locator::Role(r, n) => {
                e.role.as_deref() == Some(r.as_str())
                    && n.as_ref().is_none_or(|n| {
                        e.name
                            .as_deref()
                            .unwrap_or("")
                            .to_lowercase()
                            .contains(&n.to_lowercase())
                    })
            }
            Locator::Label(l) => {
                e.tag != "button"
                    && e.name
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(&l.to_lowercase())
            }
            Locator::Text(t) => e
                .name
                .as_deref()
                .unwrap_or("")
                .to_lowercase()
                .contains(&t.to_lowercase()),
            Locator::Css(_) => false,
        };
        if let Locator::Css(_) = locator {
            return Err(unsupported("CSS selectors in the mock engine"));
        }
        Ok(ElementList {
            revision: DocRevision(d.revision),
            elements: all.into_iter().filter(keep).take(limit as usize).collect(),
        })
    }
    async fn interactive(&self, limit: u32) -> Result<ElementList, ApiError> {
        self.inspect(&Locator::Text(String::new()), limit).await
    }
    async fn fields(&self) -> Result<FieldList, ApiError> {
        self.alive()?;
        let d = self.doc.lock().unwrap();
        Ok(FieldList {
            revision: DocRevision(d.revision),
            fields: d.fields.iter().map(|f| field_info(&d, f)).collect(),
        })
    }
    async fn read_field(&self, el: &ElementRef) -> Result<FieldInfo, ApiError> {
        self.check(el)?;
        let d = self.doc.lock().unwrap();
        let f = d
            .fields
            .iter()
            .find(|f| f.node == el.node)
            .ok_or_else(|| ApiError::new(ErrorCode::ActionFailed, "not a field"))?;
        Ok(field_info(&d, f))
    }
    async fn raw_field(&self, el: &ElementRef) -> Result<(FieldValue, bool), ApiError> {
        self.check(el)?;
        let d = self.doc.lock().unwrap();
        let f = d
            .fields
            .iter()
            .find(|f| f.node == el.node)
            .ok_or_else(|| ApiError::new(ErrorCode::ActionFailed, "not a field"))?;
        Ok((f.value.clone(), f.kind == "password"))
    }
    async fn text(&self) -> Result<VisibleText, ApiError> {
        self.alive()?;
        let d = self.doc.lock().unwrap();
        // Field values are part of what a person would see, except the
        // password's.
        let mut text = d.text.clone();
        for f in &d.fields {
            if let (FieldValue::Text(t), false) = (&f.value, f.kind == "password") {
                if !t.is_empty() {
                    text.push_str(&format!("\n{}: {t}", f.label));
                }
            }
        }
        Ok(VisibleText {
            revision: DocRevision(d.revision),
            text,
            truncated: false,
        })
    }
    async fn capture(&self, format: ImageFormat, _q: Option<u8>) -> Result<Capture, ApiError> {
        self.alive()?;
        let d = self.doc.lock().unwrap();
        Ok(Capture {
            revision: DocRevision(d.revision),
            format,
            width: 1,
            height: 1,
            data: base64::engine::general_purpose::STANDARD
                .encode(format!("mock-capture-{}", d.revision)),
        })
    }
    async fn accessibility(&self) -> Result<AccessibilityTree, ApiError> {
        Err(unsupported("accessibility_tree"))
    }
    async fn document(&self) -> Result<DocumentStructure, ApiError> {
        self.alive()?;
        let d = self.doc.lock().unwrap();
        Ok(DocumentStructure {
            revision: DocRevision(d.revision),
            headings: vec![],
            landmarks: vec![],
            forms: vec![],
            links: vec![],
        })
    }
    async fn click(&self, el: &ElementRef, fence: Fence<'_>) -> Result<(), ApiError> {
        received("click");
        self.check(el)?;
        fence()?;
        let (submit, url) = {
            let mut d = self.doc.lock().unwrap();
            if d.submit == Some(el.node) {
                (true, d.url.clone())
            } else {
                if let Some(f) = d.fields.iter_mut().find(|f| f.node == el.node) {
                    if let FieldValue::Checked(c) = &mut f.value {
                        *c = !*c;
                    }
                }
                d.focused = Some(el.node);
                (false, None)
            }
        };
        if submit {
            if let Some(mut u) = url {
                u.set_path("/done");
                self.goto(u);
            }
        }
        Ok(())
    }
    async fn focus(&self, el: &ElementRef, fence: Fence<'_>) -> Result<(), ApiError> {
        received("focus");
        self.check(el)?;
        fence()?;
        self.doc.lock().unwrap().focused = Some(el.node);
        Ok(())
    }
    async fn type_text(
        &self,
        el: &ElementRef,
        text: &str,
        replace: bool,
        fence: Fence<'_>,
    ) -> Result<(), ApiError> {
        received("type_text");
        self.check(el)?;
        let total = text.chars().count() as u32;
        if replace {
            fence()?;
            let mut d = self.doc.lock().unwrap();
            if let Some(f) = d.fields.iter_mut().find(|f| f.node == el.node) {
                f.value = FieldValue::Text(String::new());
            }
        }
        for (i, c) in text.chars().enumerate() {
            fence().map_err(|e| partial(e, i as u32, total))?;
            {
                let mut d = self.doc.lock().unwrap();
                d.focused = Some(el.node);
                match d
                    .fields
                    .iter_mut()
                    .find(|f| f.node == el.node)
                    .map(|f| &mut f.value)
                {
                    Some(FieldValue::Text(t)) => t.push(c),
                    _ => return Err(ApiError::new(ErrorCode::ActionFailed, "not a text field")),
                }
            }
            // Yield so that a control change can land between characters, as
            // it can with a real browser.
            tokio::task::yield_now().await;
        }
        Ok(())
    }
    async fn select(
        &self,
        el: &ElementRef,
        choice: &OptionChoice,
        fence: Fence<'_>,
    ) -> Result<(), ApiError> {
        received("select");
        self.check(el)?;
        fence()?;
        let want = match choice {
            OptionChoice::Value(v) => v.clone(),
            OptionChoice::Label(l) => l.to_lowercase(),
        };
        if want != "basic" && want != "pro" {
            return Err(ApiError::new(ErrorCode::ActionFailed, "no such option"));
        }
        let mut d = self.doc.lock().unwrap();
        match d.fields.iter_mut().find(|f| f.node == el.node) {
            Some(f) if f.kind == "select" => {
                f.value = FieldValue::Selected(vec![want]);
                Ok(())
            }
            _ => Err(ApiError::new(
                ErrorCode::ActionFailed,
                "not a select element",
            )),
        }
    }
    async fn set_checked(
        &self,
        el: &ElementRef,
        checked: bool,
        fence: Fence<'_>,
    ) -> Result<(), ApiError> {
        received("set_checked");
        self.check(el)?;
        fence()?;
        let mut d = self.doc.lock().unwrap();
        match d.fields.iter_mut().find(|f| f.node == el.node) {
            Some(f) if f.kind == "checkbox" => {
                f.value = FieldValue::Checked(checked);
                Ok(())
            }
            _ => Err(ApiError::new(
                ErrorCode::ActionFailed,
                "not a checkbox or radio button",
            )),
        }
    }
    async fn scroll(
        &self,
        _el: Option<&ElementRef>,
        _dx: f64,
        _dy: f64,
        fence: Fence<'_>,
    ) -> Result<(), ApiError> {
        received("scroll");
        self.alive()?;
        fence()
    }
    async fn upload(
        &self,
        _el: &ElementRef,
        _n: &str,
        _d: &[u8],
        _f: Fence<'_>,
    ) -> Result<(), ApiError> {
        received("upload");
        Err(unsupported("file_upload"))
    }
    async fn pointer(&self, events: &[PointerEvent], fence: Fence<'_>) -> Result<u32, ApiError> {
        received("pointer");
        self.alive()?;
        for (i, ev) in events.iter().enumerate() {
            fence().map_err(|e| partial(e, i as u32, events.len() as u32))?;
            self.card.lock().unwrap().pointer = Some((ev.x, ev.y));
        }
        Ok(events.len() as u32)
    }
    async fn keyboard(&self, events: &[KeyEvent], fence: Fence<'_>) -> Result<u32, ApiError> {
        received("keyboard");
        self.alive()?;
        for (i, ev) in events.iter().enumerate() {
            fence().map_err(|e| partial(e, i as u32, events.len() as u32))?;
            if let KeyEvent::Text { text } = ev {
                let mut d = self.doc.lock().unwrap();
                let focused = d.focused;
                if let Some(FieldValue::Text(t)) = d
                    .fields
                    .iter_mut()
                    .find(|f| Some(f.node) == focused)
                    .map(|f| &mut f.value)
                {
                    t.push_str(text);
                }
            }
        }
        Ok(events.len() as u32)
    }
    async fn touch(
        &self,
        _k: TouchKind,
        _p: &[TouchPoint],
        _f: Fence<'_>,
    ) -> Result<u32, ApiError> {
        received("touch");
        Err(unsupported("touch_input"))
    }
    fn viewport_revision(&self) -> u64 {
        1
    }
    async fn start_screencast(
        &self,
        frames: watch::Sender<Option<Frame>>,
        max_fps: u8,
        _q: u8,
    ) -> Result<(), ApiError> {
        self.alive()?;
        let mut cast = self.cast.lock().unwrap();
        if cast.is_some() {
            return Ok(());
        }
        let interval = Duration::from_millis(1000 / u64::from(max_fps.clamp(1, 30)));
        let start = self.seq.load(Ordering::SeqCst);
        let card = self.card.clone();
        *cast = Some(tokio::spawn(async move {
            let mut seq = start;
            // Encoded again only when what it shows changes.
            let mut last: Option<(synthetic::Card, Arc<String>)> = None;
            loop {
                seq += 1;
                let now = *card.lock().unwrap();
                let data = match &last {
                    Some((shown, data)) if *shown == now => data.clone(),
                    _ => {
                        let data = Arc::new(
                            base64::engine::general_purpose::STANDARD
                                .encode(synthetic::render(&now)),
                        );
                        last = Some((now, data.clone()));
                        data
                    }
                };
                frames.send_replace(Some(Frame {
                    seq,
                    viewport_revision: 1,
                    width: synthetic::WIDTH,
                    height: synthetic::HEIGHT,
                    format: ImageFormat::Png,
                    data,
                }));
                tokio::time::sleep(interval).await;
            }
        }));
        Ok(())
    }
    async fn stop_screencast(&self) -> Result<(), ApiError> {
        if let Some(t) = self.cast.lock().unwrap().take() {
            t.abort();
        }
        Ok(())
    }
}

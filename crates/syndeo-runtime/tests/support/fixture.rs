//! The synthetic website: an intake form, a confirmation page, storage pages
//! for isolation and persistence checks, and a covered button. All data is
//! synthetic. It listens on loopback only.

use bytes::Bytes;
use http::{Request, Response, StatusCode};
use http_body_util::{BodyExt, Full};
use hyper::body::Incoming;
use hyper::service::service_fn;
use hyper_util::rt::TokioIo;
use std::convert::Infallible;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use tokio::net::TcpListener;

/// Decoded form submissions, in arrival order.
pub type Submissions = Arc<Mutex<Vec<Vec<(String, String)>>>>;

pub struct Fixture {
    pub addr: SocketAddr,
    /// Bodies the site received at /submit, as decoded pairs.
    pub submissions: Submissions,
    /// Every request the site received.
    pub hits: Arc<std::sync::atomic::AtomicU64>,
}

impl Fixture {
    pub fn origin(&self) -> String {
        format!("http://{}", self.addr)
    }
    pub fn url(&self, path: &str) -> String {
        format!("http://{}{}", self.addr, path)
    }
}

fn page(title: &str, body: &str) -> String {
    format!("<!doctype html><html lang=en><head><meta charset=utf-8><title>{title}</title></head><body>{body}</body></html>")
}

fn form_page(blocked: &str) -> String {
    page(
        "Synthetic intake form",
        &format!(
            r#"<main><h1>Synthetic intake form</h1>
<form method=post action=/submit>
  <p><label for=name>Full name</label> <input id=name name=name type=text></p>
  <p><label for=email>Email</label> <input id=email name=email type=email></p>
  <p><label for=plan>Plan</label> <select id=plan name=plan><option value=basic>Basic</option><option value=pro>Pro</option></select></p>
  <p><label><input id=consent name=consent type=checkbox value=yes> I agree</label></p>
  <p><label for=passphrase>Passphrase</label> <input id=passphrase name=passphrase type=password autocomplete=current-password></p>
  <p><button id=submit type=submit>Submit</button></p>
</form>
<p><a id=leave href="{blocked}/elsewhere">Leave for another site</a></p>
<script>localStorage.setItem('visited', 'form');</script>
</main>"#
        ),
    )
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

pub async fn start(blocked_origin: &str) -> Fixture {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let submissions = Arc::new(Mutex::new(Vec::new()));
    let hits = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let counter = hits.clone();
    let subs = submissions.clone();
    let blocked = blocked_origin.to_owned();
    tokio::spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                continue;
            };
            let subs = subs.clone();
            let blocked = blocked.clone();
            let counter = counter.clone();
            tokio::spawn(async move {
                let svc = service_fn(move |req: Request<Incoming>| {
                    counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    let subs = subs.clone();
                    let blocked = blocked.clone();
                    async move { Ok::<_, Infallible>(route(req, &subs, &blocked).await) }
                });
                let _ = hyper::server::conn::http1::Builder::new()
                    .serve_connection(TokioIo::new(stream), svc)
                    .await;
            });
        }
    });
    Fixture {
        addr,
        submissions,
        hits,
    }
}

async fn route(
    req: Request<Incoming>,
    subs: &Mutex<Vec<Vec<(String, String)>>>,
    blocked: &str,
) -> Response<Full<Bytes>> {
    let path = req.uri().path().to_owned();
    let query = req.uri().query().unwrap_or("").to_owned();
    let mut extra_headers: Vec<(&str, String)> = Vec::new();
    let html = match (req.method().as_str(), path.as_str()) {
        ("GET", "/form") => form_page(blocked),
        ("POST", "/submit") => {
            let body = req.into_body().collect().await.map(|b| b.to_bytes()).unwrap_or_default();
            let pairs: Vec<(String, String)> = url::form_urlencoded::parse(&body).into_owned().collect();
            subs.lock().unwrap().push(pairs.clone());
            let get = |k: &str| pairs.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone()).unwrap_or_default();
            page(
                "Received",
                &format!(
                    "<h1>Received</h1><p id=name>name={}</p><p id=email>email={}</p><p id=plan>plan={}</p><p id=consent>consent={}</p><p id=pass>passphrase length={}</p>",
                    escape(&get("name")),
                    escape(&get("email")),
                    escape(&get("plan")),
                    escape(&get("consent")),
                    get("passphrase").chars().count()
                ),
            )
        }
        ("GET", "/storage/set") => {
            let v: String = url::form_urlencoded::parse(query.as_bytes())
                .find(|(k, _)| k == "v")
                .map(|(_, v)| v.into_owned())
                .unwrap_or_default();
            let v: String = v.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
            extra_headers.push(("set-cookie", format!("sid={v}; Path=/; Max-Age=86400; SameSite=Lax")));
            page("Stored", &format!("<p>stored</p><script>localStorage.setItem('secret', '{v}');</script>"))
        }
        ("GET", "/storage/get") => page(
            "Storage",
            "<p id=out>reading</p><script>document.getElementById('out').textContent = 'cookie=[' + document.cookie + '] local=[' + (localStorage.getItem('secret') || '') + ']';</script>",
        ),
        ("GET", "/overlay") => page(
            "Covered",
            "<button id=under>Under</button><div style='position:fixed;inset:0;background:rgba(0,0,0,0.01)'></div>",
        ),
        _ => {
            let mut r = Response::new(Full::new(Bytes::from(page("Not found", "<p>not found</p>"))));
            *r.status_mut() = StatusCode::NOT_FOUND;
            return r;
        }
    };
    let mut r = Response::new(Full::new(Bytes::from(html)));
    r.headers_mut()
        .insert("content-type", "text/html; charset=utf-8".parse().unwrap());
    for (k, v) in extra_headers {
        r.headers_mut().insert(k, v.parse().unwrap());
    }
    r
}

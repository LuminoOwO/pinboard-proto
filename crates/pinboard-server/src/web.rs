//! The HTTP side: the sync API for the apps, the commands for the web page, live change events,
//! and the web page itself (the same frontend as the desktop app).
//!
//! Every /api route except /api/ping and /api/login needs a device token: `Authorization: Bearer
//! <token>` (apps) or the `pb_session` cookie set by /api/login (browsers).

use crate::auth::Tokens;
use pinboard_core::ops::{self, Caller};
use pinboard_core::{Board, Store};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;
use tiny_http::{Header, Method, Request, Response, StatusCode};

/// Largest request body (pictures come base64-encoded): 64 MB.
const MAX_BODY: u64 = 64 << 20;

pub struct Server {
    pub store: Store,
    pub tokens: Tokens,
    pub web: Option<PathBuf>,
    hub: Hub,
    /// Boards deleted on some device: id -> when (ms), so other devices drop them too.
    deleted: Mutex<BTreeMap<String, u64>>,
    deleted_file: PathBuf,
}

type Reply = Response<Box<dyn Read + Send>>;

fn reply(code: u16, body: Vec<u8>, ctype: &str) -> Reply {
    let len = body.len();
    Response::new(StatusCode(code), vec![header("Content-Type", ctype)], Box::new(std::io::Cursor::new(body)) as Box<dyn Read + Send>, Some(len), None)
}

fn json_reply(code: u16, v: &Value) -> Reply {
    reply(code, serde_json::to_vec(v).unwrap_or_default(), "application/json; charset=utf-8")
}

fn error(code: u16, msg: &str) -> Reply {
    json_reply(code, &json!({"error": msg}))
}

fn header(k: &str, v: &str) -> Header {
    Header::from_bytes(k.as_bytes(), v.as_bytes()).expect("valid header")
}

/// Live changes for open pages and apps: numbered events kept for a while, and a long poll
/// (GET /api/changes?since=N answers as soon as there is something newer, or after 25 s).
/// Long polling instead of a stream: plain requests pass every proxy and tunnel unchanged.
#[derive(Default)]
struct Hub {
    log: Mutex<(u64, VecDeque<(u64, Value)>)>,
    wake: Condvar,
}

const KEEP_EVENTS: usize = 500;

impl Hub {
    fn send(&self, kind: &str, data: Value) {
        let mut g = self.log.lock().unwrap();
        g.0 += 1;
        let seq = g.0;
        let mut ev = data;
        ev["type"] = json!(kind);
        ev["seq"] = json!(seq);
        g.1.push_back((seq, ev));
        while g.1.len() > KEEP_EVENTS {
            g.1.pop_front();
        }
        self.wake.notify_all();
    }

    /// Events after `since`; waits up to `wait` for one. `reset`: the client missed some (or the
    /// server restarted), so it should reload everything.
    fn since(&self, since: u64, wait: Duration) -> Value {
        let mut g = self.log.lock().unwrap();
        let deadline = std::time::Instant::now() + wait;
        while g.0 == since {
            let now = std::time::Instant::now();
            if now >= deadline {
                break;
            }
            g = self.wake.wait_timeout(g, deadline - now).unwrap().0;
        }
        let (seq, log) = (&g.0, &g.1);
        let oldest = log.front().map(|(s, _)| *s).unwrap_or(seq + 1);
        let reset = since != u64::MAX && (since > *seq || since + 1 < oldest);
        let events: Vec<&Value> = if since == u64::MAX { vec![] } else { log.iter().filter(|(s, _)| *s > since).map(|(_, v)| v).collect() };
        json!({"seq": seq, "events": if reset { vec![] } else { events }, "reset": reset})
    }
}

fn picture_type(name: &str) -> Option<&'static str> {
    Some(match name.rsplit('.').next()?.to_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "bmp" => "image/bmp",
        "avif" => "image/avif",
        _ => return None,
    })
}

fn static_type(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "ico" => "image/x-icon",
        "json" => "application/json",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    }
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or(""), 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

impl Server {
    pub fn new(store: Store, web: Option<PathBuf>) -> Server {
        let tokens = Tokens::open(store.root());
        let deleted_file = store.root().join(".server").join("deleted-boards.json");
        let deleted = fs::read(&deleted_file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Server { store, tokens, web, hub: Hub::default(), deleted: Mutex::new(deleted), deleted_file }
    }

    fn header<'a>(req: &'a Request, name: &str) -> Option<&'a str> {
        req.headers().iter().find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(name)).map(|h| h.value.as_str())
    }

    /// The device name behind the request's token (header or cookie), if any.
    fn device(&self, req: &Request) -> Option<String> {
        let bearer = Self::header(req, "Authorization").and_then(|v| v.strip_prefix("Bearer ")).map(str::trim);
        let cookie = Self::header(req, "Cookie")
            .and_then(|c| c.split(';').map(str::trim).find_map(|kv| kv.strip_prefix("pb_session=")))
            .map(percent_decode);
        let token = bearer.map(String::from).or(cookie)?;
        self.tokens.check(&token).or_else(|| {
            // A token made with the CLI while the server runs.
            self.tokens.reload();
            self.tokens.check(&token)
        })
    }

    fn secure(req: &Request) -> bool {
        Self::header(req, "X-Forwarded-Proto").is_some_and(|p| p.eq_ignore_ascii_case("https"))
    }

    fn body(req: &mut Request) -> Result<Vec<u8>, Reply> {
        let mut buf = Vec::new();
        req.as_reader().take(MAX_BODY + 1).read_to_end(&mut buf).map_err(|e| error(400, &e.to_string()))?;
        if buf.len() as u64 > MAX_BODY {
            return Err(error(413, "too large"));
        }
        Ok(buf)
    }

    fn body_json(req: &mut Request) -> Result<Value, Reply> {
        let b = Self::body(req)?;
        if b.is_empty() {
            return Ok(json!({}));
        }
        serde_json::from_slice(&b).map_err(|e| error(400, &format!("bad JSON: {e}")))
    }

    fn mark_deleted(&self, id: &str) {
        let mut d = self.deleted.lock().unwrap();
        d.insert(id.to_string(), pinboard_core::now_ms());
        if let Ok(bytes) = serde_json::to_vec_pretty(&*d) {
            let _ = pinboard_core::write_atomic(&self.deleted_file, &bytes);
        }
    }

    fn unmark_deleted(&self, id: &str) {
        let mut d = self.deleted.lock().unwrap();
        if d.remove(id).is_some() {
            if let Ok(bytes) = serde_json::to_vec_pretty(&*d) {
                let _ = pinboard_core::write_atomic(&self.deleted_file, &bytes);
            }
        }
    }

    pub fn changed(&self, board: &str) {
        let rev = self.store.load(board).map(|b| b.rev).unwrap_or(0);
        self.hub.send("board", json!({"id": board, "rev": rev}));
    }

    pub fn boards_changed(&self) {
        self.hub.send("boards", json!({}));
    }

    /// Answers one request.
    pub fn handle(&self, mut req: Request) {
        let url = req.url().to_string();
        let path = url.split('?').next().unwrap_or("").to_string();
        let method = req.method().clone();
        let parts: Vec<String> = path.trim_matches('/').split('/').map(percent_decode).collect();
        let parts: Vec<&str> = parts.iter().map(String::as_str).collect();

        // Behind an HTTPS proxy (Cloudflare Tunnel, Caddy, …) that also lets plain http through:
        // send browsers to https, and refuse anything else, so tokens never travel unencrypted.
        if Self::header(&req, "X-Forwarded-Proto").is_some_and(|p| p.trim().eq_ignore_ascii_case("http")) {
            let host = Self::header(&req, "Host").unwrap_or("").trim().to_string();
            let r = if matches!(method, Method::Get | Method::Head) && !host.is_empty() && !host.contains(['/', '\\', ' ']) {
                reply(301, Vec::new(), "text/plain").with_header(header("Location", &format!("https://{host}{url}")))
            } else {
                error(403, "use https")
            };
            let _ = req.respond(r);
            return;
        }

        if parts.first() != Some(&"api") {
            let r = self.static_file(&path);
            let _ = req.respond(r);
            return;
        }
        // Open routes.
        match (&method, &parts[1..]) {
            (Method::Get, ["ping"]) => {
                let device = self.device(&req);
                let _ = req.respond(json_reply(200, &json!({"app": "pinboard-server", "version": env!("CARGO_PKG_VERSION"), "login": device.is_some(), "device": device})));
                return;
            }
            (Method::Post, ["login"]) => {
                let r = match Self::body_json(&mut req) {
                    Ok(v) => {
                        let token = v.get("token").and_then(Value::as_str).unwrap_or("").trim().to_string();
                        match self.tokens.check(&token).or_else(|| {
                            self.tokens.reload();
                            self.tokens.check(&token)
                        }) {
                            Some(name) => {
                                let secure = if Self::secure(&req) { "; Secure" } else { "" };
                                let cookie = format!("pb_session={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age=31536000{secure}");
                                json_reply(200, &json!({"device": name})).with_header(header("Set-Cookie", &cookie))
                            }
                            None => {
                                // Slow down guessing.
                                std::thread::sleep(Duration::from_millis(600));
                                error(401, "That token isn't valid. Make one on the server: pinboard-server token add <name>")
                            }
                        }
                    }
                    Err(r) => r,
                };
                let _ = req.respond(r);
                return;
            }
            (Method::Post, ["logout"]) => {
                let _ = req.respond(json_reply(200, &json!({})).with_header(header("Set-Cookie", "pb_session=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0")));
                return;
            }
            _ => {}
        }
        let Some(device) = self.device(&req) else {
            let _ = req.respond(error(401, "Log in first (a device token: pinboard-server token add <name>)"));
            return;
        };
        if let (Method::Get, ["changes"]) = (&method, &parts[1..]) {
            let since: Option<u64> = url.split_once('?').and_then(|(_, q)| q.split('&').find_map(|kv| kv.strip_prefix("since="))).and_then(|v| v.parse().ok());
            // No `since`: a client starting up just learns the current number.
            let v = match since {
                Some(n) => self.hub.since(n, Duration::from_secs(25)),
                None => self.hub.since(u64::MAX, Duration::ZERO),
            };
            let _ = req.respond(json_reply(200, &v).with_header(header("Cache-Control", "no-store")));
            return;
        }
        let r = self.api(&mut req, &method, &parts[1..], &device).unwrap_or_else(|r| r);
        let _ = req.respond(r);
    }

    fn api(&self, req: &mut Request, method: &Method, parts: &[&str], device: &str) -> Result<Reply, Reply> {
        let core = |e: pinboard_core::Error| {
            let msg = e.to_string();
            error(if msg.starts_with("no board") { 404 } else { 400 }, &msg)
        };
        match (method, parts) {
            (Method::Get, ["boards"]) => {
                let boards = self.store.list().map_err(core)?;
                Ok(json_reply(200, &json!({"boards": boards, "deleted": *self.deleted.lock().unwrap()})))
            }
            (Method::Get, ["boards", id]) => {
                if let Some(t) = self.deleted.lock().unwrap().get(*id).copied() {
                    if self.store.load(id).is_err() {
                        return Err(json_reply(410, &json!({"error": "deleted", "deleted": t})));
                    }
                }
                Ok(json_reply(200, &serde_json::to_value(self.store.load(id).map_err(core)?).unwrap_or_default()))
            }
            // A device sends its copy, gets back the merged board.
            (Method::Post, ["boards", id, "sync"]) => {
                let mut board: Board = serde_json::from_slice(&Self::body(req)?).map_err(|e| error(400, &format!("bad board: {e}")))?;
                board.id = id.to_string();
                let tomb = self.deleted.lock().unwrap().get(*id).copied();
                if let Some(t) = tomb {
                    if t >= board.updated {
                        return Err(json_reply(410, &json!({"error": "deleted", "deleted": t})));
                    }
                    // Changed after it was deleted elsewhere: it comes back.
                    self.unmark_deleted(id);
                }
                let was_new = self.store.load(id).is_err();
                let (merged, changed) = self.store.sync_in_changed(&board).map_err(core)?;
                if changed {
                    self.changed(id);
                }
                if was_new {
                    self.boards_changed();
                }
                Ok(json_reply(200, &serde_json::to_value(merged).unwrap_or_default()))
            }
            (Method::Delete, ["boards", id]) => {
                self.store.delete(id).map_err(core)?;
                self.mark_deleted(id);
                self.boards_changed();
                Ok(json_reply(200, &json!({})))
            }
            (Method::Get, ["boards", id, "assets"]) => {
                Store::check_id(id).map_err(core)?;
                let mut files: Vec<String> = fs::read_dir(self.store.assets_dir(id))
                    .map(|d| d.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| !n.starts_with('.') && picture_type(n).is_some()).collect())
                    .unwrap_or_default();
                files.sort();
                Ok(json_reply(200, &json!({"files": files})))
            }
            (Method::Get, ["boards", id, "assets", file]) => {
                let ctype = picture_type(file).ok_or_else(|| error(404, "not a picture"))?;
                if file.contains(['/', '\\']) || file.starts_with('.') {
                    return Err(error(400, "bad name"));
                }
                Store::check_id(id).map_err(core)?;
                let bytes = fs::read(self.store.assets_dir(id).join(file)).map_err(|_| error(404, "no such picture"))?;
                Ok(reply(200, bytes, ctype).with_header(header("Cache-Control", "private, max-age=31536000, immutable")))
            }
            (Method::Put, ["boards", id, "assets", file]) => {
                picture_type(file).ok_or_else(|| error(400, "not a picture name"))?;
                if file.contains(['/', '\\']) || file.starts_with('.') {
                    return Err(error(400, "bad name"));
                }
                Store::check_id(id).map_err(core)?;
                let bytes = Self::body(req)?;
                let dir = self.store.assets_dir(id);
                fs::create_dir_all(&dir).map_err(|e| error(500, &e.to_string()))?;
                let target = dir.join(file);
                // Names carry a content fingerprint: an existing file is the same picture.
                if !target.exists() {
                    pinboard_core::write_atomic(&target, &bytes).map_err(core)?;
                }
                Ok(json_reply(201, &json!({"name": file})))
            }
            // The web page's commands (the same ones the desktop app runs).
            (Method::Post, ["cmd", cmd]) => {
                let args = Self::body_json(req)?;
                let caller = Caller { by: "web", local_files: false };
                let out = ops::dispatch(&self.store, caller, cmd, &args).map_err(core)?;
                match *cmd {
                    "create_board" | "rename_board" | "set_default_board" => self.boards_changed(),
                    "delete_board" => {
                        if let Some(b) = args.get("board").and_then(Value::as_str) {
                            self.mark_deleted(b);
                        }
                        self.boards_changed();
                    }
                    "list_boards" | "open_board" => {}
                    _ => {
                        if let Some(b) = args.get("board").and_then(Value::as_str) {
                            self.changed(b);
                        }
                    }
                }
                let _ = device;
                Ok(json_reply(200, &out))
            }
            _ => Err(error(404, "no such API route")),
        }
    }

    /// The web page: files from the built frontend; unknown paths get index.html.
    fn static_file(&self, path: &str) -> Reply {
        let Some(root) = &self.web else {
            return reply(200, b"pinboard-server is running. (No web page here: start it with --web <folder with the built frontend>.)".to_vec(), "text/plain; charset=utf-8");
        };
        let rel = percent_decode(path.trim_start_matches('/'));
        if rel.split(['/', '\\']).any(|p| p == "..") {
            return error(400, "bad path");
        }
        let mut file = root.join(&rel);
        if rel.is_empty() || !file.is_file() {
            file = root.join("index.html");
        }
        match fs::read(&file) {
            Ok(bytes) => {
                let cache = if rel.starts_with("assets/") { "public, max-age=31536000, immutable" } else { "no-cache" };
                reply(200, bytes, static_type(&file)).with_header(header("Cache-Control", cache))
            }
            Err(_) => error(404, "not found"),
        }
    }
}

/// Runs the server until the process ends.
pub fn serve(server: Arc<Server>, listen: &str) -> Result<(), String> {
    let http = tiny_http::Server::http(listen).map_err(|e| format!("can't listen on {listen}: {e}"))?;
    eprintln!("pinboard-server {} on http://{listen} (boards in {})", env!("CARGO_PKG_VERSION"), server.store.root().display());
    for req in http.incoming_requests() {
        let s = server.clone();
        std::thread::spawn(move || s.handle(req));
    }
    Ok(())
}

/// For tests: serves on a free port of 127.0.0.1 in the background and returns its address.
#[doc(hidden)]
pub fn spawn(server: Arc<Server>) -> String {
    let http = tiny_http::Server::http("127.0.0.1:0").expect("listen");
    let addr = http.server_addr().to_ip().expect("ip").to_string();
    std::thread::spawn(move || {
        for req in http.incoming_requests() {
            let s = server.clone();
            std::thread::spawn(move || s.handle(req));
        }
    });
    addr
}

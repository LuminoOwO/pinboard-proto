//! The Pinboard app: the board window on top of `pinboard-core`.
//!
//! On desktop it uses the same data folder as the `pin` command and the MCP
//! server, and watches it, so whatever they change shows up right away.

#[cfg(all(target_os = "linux", feature = "chromium"))]
mod glibpoll;
#[cfg(all(target_os = "linux", feature = "chromium", pb_gtk4_no_wayland))]
mod gdk4_stubs;
#[cfg(all(target_os = "linux", pb_gdk_no_wayland))]
mod gdk_stubs;
mod video;
#[cfg(desktop)]
mod watch;

use base64::Engine;
use pinboard_core::{AiRule, Board, BoardSummary, Edge, Kind, NewPin, Pin, PinPatch, Store};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tauri::{Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;

struct App {
    store: Store,
    video: video::Video,
}

type Res<T> = Result<T, String>;

fn e(err: pinboard_core::Error) -> String {
    err.to_string()
}

/// What every change returns: the whole board after it, and the pin it made or changed.
#[derive(Serialize)]
struct Change {
    board: Board,
    pin: Option<Pin>,
}

#[derive(Deserialize)]
struct Move {
    id: String,
    x: f64,
    y: f64,
}

#[tauri::command]
fn list_boards(app: State<App>) -> Res<Vec<BoardSummary>> {
    app.store.list().map_err(e)
}

/// Opens a board by id or name; none: the default (made on first start).
#[tauri::command]
fn open_board(app: State<App>, board: Option<String>) -> Res<Board> {
    let id = match app.store.resolve(board.as_deref()) {
        Ok(id) => id,
        Err(_) => app.store.resolve(None).map_err(e)?,
    };
    app.store.load(&id).map_err(e)
}

#[tauri::command]
fn create_board(app: State<App>, name: String) -> Res<Board> {
    app.store.create(&name).map_err(e)
}

#[tauri::command]
fn rename_board(app: State<App>, board: String, name: String) -> Res<Board> {
    app.store.rename(&board, &name).map_err(e)
}

#[tauri::command]
fn delete_board(app: State<App>, board: String) -> Res<()> {
    app.store.delete(&board).map_err(e)
}

#[tauri::command]
fn set_default_board(app: State<App>, board: String) -> Res<()> {
    app.store.set_default(&board).map_err(e)
}

fn change(app: &App, board: &str, f: impl FnOnce(&mut Board) -> pinboard_core::Result<Option<String>>) -> Res<Change> {
    let (board, id) = app.store.update(board, f).map_err(e)?;
    let pin = id.and_then(|i| board.pin(&i).cloned());
    Ok(Change { board, pin })
}

#[tauri::command]
fn add_pin(app: State<App>, board: String, pin: NewPin) -> Res<Change> {
    let mut pin = pin;
    pin.by = Some("app".into());
    pin.inbox = false;
    change(&app, &board, |b| Ok(Some(b.add_pin(pin)?.id)))
}

#[tauri::command]
fn update_pin(app: State<App>, board: String, id: String, patch: PinPatch) -> Res<Change> {
    change(&app, &board, |b| Ok(Some(b.update_pin(&id, patch)?.id)))
}

/// Moves several pins at once (a drag). Folders take their pins along.
#[tauri::command]
fn move_pins(app: State<App>, board: String, moves: Vec<Move>) -> Res<Change> {
    change(&app, &board, |b| {
        for m in &moves {
            b.move_pin(&m.id, m.x, m.y)?;
        }
        Ok(None)
    })
}

#[tauri::command]
fn set_parent(app: State<App>, board: String, id: String, folder: Option<String>) -> Res<Change> {
    change(&app, &board, |b| Ok(Some(b.set_parent(&id, folder.as_deref())?.id)))
}

/// What a delete took away, for undo.
#[derive(Serialize, Deserialize)]
struct Removed {
    pins: Vec<Pin>,
    edges: Vec<Edge>,
}

#[derive(Serialize)]
struct RemoveResult {
    board: Board,
    removed: Removed,
}

#[tauri::command]
fn remove_pins(app: State<App>, board: String, ids: Vec<String>) -> Res<RemoveResult> {
    let (board, removed) = app
        .store
        .update(&board, |b| {
            let mut gone = Removed { pins: vec![], edges: vec![] };
            for id in &ids {
                if b.pin(id).is_none() {
                    continue;
                }
                gone.edges.extend(b.edges.iter().filter(|x| &x.from == id || &x.to == id).cloned());
                let kids: Vec<String> = b.pins.iter().filter(|p| p.parent.as_deref() == Some(id)).map(|p| p.id.clone()).collect();
                let p = b.remove_pin(id)?;
                // Remember the folder's pins as they were, so undo puts them back inside.
                for k in kids {
                    if let Some(kp) = b.pin(&k) {
                        let mut kp = kp.clone();
                        kp.parent = Some(p.id.clone());
                        gone.pins.push(kp);
                    }
                }
                gone.pins.push(p);
            }
            gone.edges.sort_by(|a, b| a.id.cmp(&b.id));
            gone.edges.dedup_by(|a, b| a.id == b.id);
            Ok(gone)
        })
        .map_err(e)?;
    Ok(RemoveResult { board, removed })
}

/// Undo for remove_pins: puts the pins and lines back as they were.
#[tauri::command]
fn put_back(app: State<App>, board: String, pins: Vec<Pin>, drop_pins: Vec<String>, edges: Vec<Edge>, drop_edges: Vec<String>) -> Res<Change> {
    change(&app, &board, |b| {
        b.put_back(pins, &drop_pins, edges, &drop_edges);
        Ok(None)
    })
}

#[tauri::command]
fn restore(app: State<App>, board: String, removed: Removed) -> Res<Change> {
    change(&app, &board, |b| {
        for p in removed.pins {
            b.pins.retain(|x| x.id != p.id);
            b.pins.push(p);
        }
        for ed in removed.edges {
            if !b.edges.iter().any(|x| x.id == ed.id) {
                b.edges.push(ed);
            }
        }
        b.repair();
        Ok(None)
    })
}

#[tauri::command]
fn connect(app: State<App>, board: String, from: String, to: String, label: Option<String>) -> Res<Change> {
    change(&app, &board, |b| {
        b.connect(&from, &to, label)?;
        Ok(None)
    })
}

#[tauri::command]
fn disconnect(app: State<App>, board: String, edge: String) -> Res<Change> {
    change(&app, &board, |b| {
        b.disconnect(&edge, None)?;
        Ok(None)
    })
}

#[tauri::command]
fn fold(app: State<App>, board: String, id: String, folded: bool) -> Res<Change> {
    change(&app, &board, |b| Ok(Some(b.set_folded(&id, folded)?.id)))
}

#[tauri::command]
fn make_folder(app: State<App>, board: String, name: String, ids: Vec<String>, x: Option<f64>, y: Option<f64>) -> Res<Change> {
    change(&app, &board, |b| {
        if ids.is_empty() {
            let f = b.add_pin(NewPin { kind: Some(Kind::Folder), title: name, x, y, by: Some("app".into()), ..Default::default() })?;
            return Ok(Some(f.id));
        }
        Ok(Some(b.make_folder(&name, &ids, Some("app".into()))?.id))
    })
}

/// A pasted or picked picture (base64) becomes an image pin.
#[tauri::command]
fn import_image(app: State<App>, board: String, name: String, data: String, x: Option<f64>, y: Option<f64>, parent: Option<String>) -> Res<Change> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data.split_once(',').map(|(_, d)| d).unwrap_or(&data))
        .map_err(|err| format!("picture data: {err}"))?;
    let asset = app.store.import_asset(&board, &name, &bytes).map_err(e)?;
    change(&app, &board, |b| {
        Ok(Some(b.add_pin(NewPin { kind: Some(Kind::Image), asset: Some(asset), x, y, parent, by: Some("app".into()), ..Default::default() })?.id))
    })
}

fn is_picture(path: &Path) -> bool {
    matches!(
        path.extension().map(|x| x.to_string_lossy().to_lowercase()).as_deref(),
        Some("png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp")
    )
}

/// Files and folders dropped on the window (or typed in): pictures are copied in, the rest pinned by path.
#[tauri::command]
fn add_paths(app: State<App>, board: String, paths: Vec<String>, x: f64, y: f64, parent: Option<String>) -> Res<Change> {
    let mut news = Vec::new();
    for (i, p) in paths.iter().enumerate() {
        let path = PathBuf::from(p.trim());
        if !path.exists() {
            return Err(format!("{} doesn't exist", path.display()));
        }
        let (dx, dy) = (x + (i % 4) as f64 * 280.0, y + (i / 4) as f64 * 240.0);
        let base = NewPin { x: Some(dx), y: Some(dy), parent: parent.clone(), by: Some("app".into()), ..Default::default() };
        if path.is_dir() {
            news.push(NewPin { kind: Some(Kind::Dir), path: Some(path.to_string_lossy().into()), ..base });
        } else if is_picture(&path) {
            let asset = app.store.import_asset_file(&board, &path).map_err(e)?;
            news.push(NewPin { kind: Some(Kind::Image), asset: Some(asset), ..base });
        } else {
            news.push(NewPin { kind: Some(Kind::File), path: Some(path.to_string_lossy().into()), ..base });
        }
    }
    change(&app, &board, |b| {
        let mut last = None;
        for n in news {
            last = Some(b.add_pin(n)?.id);
        }
        Ok(last)
    })
}

/// Opens a link in the browser, a file in its app, a folder in the file manager, a picture in the viewer.
#[tauri::command]
fn open_pin(handle: tauri::AppHandle, app: State<App>, board: String, id: String) -> Res<()> {
    let b = app.store.load(&board).map_err(e)?;
    let p = b.pin(&id).ok_or("no such pin")?;
    let opener = handle.opener();
    match p.kind {
        Kind::Link => opener.open_url(p.url.as_deref().unwrap_or(""), None::<&str>).map_err(|x| x.to_string()),
        Kind::Image if p.asset.is_none() => opener.open_url(p.url.as_deref().unwrap_or(""), None::<&str>).map_err(|x| x.to_string()),
        Kind::Image => {
            let f = app.store.assets_dir(&board).join(p.asset.as_deref().unwrap_or(""));
            opener.open_path(f.to_string_lossy(), None::<&str>).map_err(|x| x.to_string())
        }
        Kind::File | Kind::Dir => {
            let path = p.path.clone().unwrap_or_default();
            if !Path::new(&path).exists() {
                return Err(format!("{path} isn't there any more"));
            }
            opener.open_path(path, None::<&str>).map_err(|x| x.to_string())
        }
        _ => Ok(()),
    }
}

/// Shows a file in its folder.
#[tauri::command]
fn reveal_pin(handle: tauri::AppHandle, app: State<App>, board: String, id: String) -> Res<()> {
    let b = app.store.load(&board).map_err(e)?;
    let p = b.pin(&id).ok_or("no such pin")?;
    let path = match (&p.path, &p.asset) {
        (Some(path), _) => PathBuf::from(path),
        (None, Some(a)) => app.store.assets_dir(&board).join(a),
        _ => return Err("this pin has no file on this computer".into()),
    };
    if !path.exists() {
        return Err(format!("{} doesn't exist (anymore)", path.display()));
    }
    // Highlight the item in its folder where the file manager supports that (Windows, macOS, and
    // Linux file managers with the FileManager1 D-Bus interface); otherwise just open the folder.
    match handle.opener().reveal_item_in_dir(&path) {
        Ok(()) => Ok(()),
        Err(first) => {
            let parent = path.parent().ok_or_else(|| first.to_string())?;
            handle.opener().open_path(parent.to_string_lossy(), None::<&str>).map_err(|x| format!("{first}; {x}"))
        }
    }
}

#[derive(Serialize)]
struct Info {
    data_dir: String,
    version: &'static str,
    engine: &'static str,
}

#[tauri::command]
fn app_info(app: State<App>) -> Info {
    Info { data_dir: app.store.root().display().to_string(), version: env!("CARGO_PKG_VERSION"), engine: engine() }
}

fn engine() -> &'static str {
    if cfg!(feature = "chromium") {
        "chromium"
    } else if cfg!(target_os = "linux") {
        "webkitgtk"
    } else if cfg!(target_os = "windows") {
        "webview2"
    } else if cfg!(target_os = "android") {
        "android-webview"
    } else {
        "wkwebview"
    }
}

/// Shares a board with AI assistants (the MCP server) or stops sharing it. Only the app and `pin` do this.
#[tauri::command]
fn set_board_ai(app: State<App>, board: String, share: bool) -> Res<Change> {
    change(&app, &board, |b| {
        b.set_ai_share(share);
        Ok(None)
    })
}

/// What AI may do with these pins: "open", "read_only" or "hidden" (folders pass it on).
#[tauri::command]
fn set_ai(app: State<App>, board: String, ids: Vec<String>, rule: String) -> Res<Change> {
    let rule = AiRule::parse(&rule).map_err(e)?;
    change(&app, &board, |b| {
        for id in &ids {
            b.set_ai(id, rule)?;
        }
        Ok(None)
    })
}

#[derive(Serialize)]
struct Location {
    /// The folder in use now.
    current: String,
    /// The folder chosen in the app, if any.
    chosen: Option<String>,
    /// The system default.
    system: String,
    /// `$PINBOARD_DIR` is set and wins over the choice.
    env: bool,
}

#[tauri::command]
fn get_location(app: State<App>) -> Location {
    Location {
        current: app.store.root().display().to_string(),
        chosen: Store::chosen_location().map(|p| p.display().to_string()),
        system: Store::system_root().map(|p| p.display().to_string()).unwrap_or_default(),
        env: std::env::var_os("PINBOARD_DIR").is_some_and(|d| !d.is_empty()),
    }
}

/// Copies `from` into `to`, leaving files that already exist there alone.
fn copy_missing(from: &Path, to: &Path) -> std::io::Result<()> {
    if from.is_dir() {
        std::fs::create_dir_all(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            let name = entry.file_name();
            if name.to_string_lossy().starts_with(".lock") {
                continue;
            }
            copy_missing(&entry.path(), &to.join(name))?;
        }
    } else if from.is_file() && !to.exists() {
        std::fs::copy(from, to)?;
    }
    Ok(())
}

/// Chooses the board folder for the app, `pin` and the MCP server (None: the system default),
/// optionally copying the current boards there, then restarts the app.
#[tauri::command]
fn set_location(handle: tauri::AppHandle, app: State<App>, dir: Option<String>, copy: bool) -> Res<()> {
    let target = match dir.as_deref().map(str::trim).filter(|d| !d.is_empty()) {
        Some(d) => {
            let p = PathBuf::from(d);
            if !p.is_absolute() {
                return Err("Please give a full path (starting with / or a drive letter).".into());
            }
            Some(p)
        }
        None => None,
    };
    let new_root = match &target {
        Some(p) => p.clone(),
        None => Store::system_root().map_err(e)?,
    };
    if copy && new_root != app.store.root() {
        let old = app.store.root().to_path_buf();
        for part in ["boards", "trash", "config.json"] {
            copy_missing(&old.join(part), &new_root.join(part)).map_err(|x| format!("copying {part}: {x}"))?;
        }
    }
    Store::set_location(target.as_deref()).map_err(e)?;
    handle.restart()
}

#[tauri::command]
fn get_settings(app: State<App>) -> video::Settings {
    app.video.settings()
}

#[tauri::command]
fn set_settings(app: State<App>, settings: video::Settings) -> Res<()> {
    app.video.save(settings)
}

#[tauri::command]
async fn video_info(app: State<'_, App>) -> Res<video::CacheInfo> {
    Ok(app.video.info())
}

/// The file behind a video pin.
fn pinned_video(app: &App, board: &str, id: &str) -> Res<PathBuf> {
    let b = app.store.load(board).map_err(e)?;
    let p = b.pin(id).ok_or("no such pin")?;
    let path = p.path.clone().filter(|_| p.kind == Kind::File).ok_or("not a file pin")?;
    media_type(&path).ok_or("not a video")?;
    Ok(PathBuf::from(path))
}

#[tauri::command]
fn video_cached(app: State<App>, board: String, id: String) -> Res<bool> {
    Ok(app.video.cached(&pinned_video(&app, &board, &id)?).is_some())
}

#[derive(Clone, Serialize)]
struct Progress {
    board: String,
    id: String,
    done: f64,
}

/// Converts a video pin's file to WebM (ffmpeg), sending `video-progress` events; returns when done.
#[tauri::command]
async fn video_convert(handle: tauri::AppHandle, board: String, id: String) -> Res<()> {
    let src = pinned_video(&handle.state::<App>(), &board, &id)?;
    let h = handle.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let app = h.state::<App>();
        let last = std::cell::Cell::new(-1.0f64);
        app.video
            .convert(&src, |done| {
                // Every whole percent is plenty.
                if (done * 100.0).floor() > (last.get() * 100.0).floor() {
                    last.set(done);
                    let _ = h.emit("video-progress", Progress { board: board.clone(), id: id.clone(), done });
                }
            })
            .map(|_| ())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn video_cache_clear(app: State<App>) -> usize {
    app.video.clear()
}

#[tauri::command]
fn video_cache_open(handle: tauri::AppHandle, app: State<App>) -> Res<()> {
    let dir = app.video.cache_dir();
    std::fs::create_dir_all(&dir).map_err(|x| x.to_string())?;
    handle.opener().open_path(dir.to_string_lossy(), None::<&str>).map_err(|x| x.to_string())
}

/// Media type of a video/audio file by its extension; `None` for everything else.
fn media_type(path: &str) -> Option<&'static str> {
    Some(match path.rsplit('.').next()?.to_lowercase().as_str() {
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "mov" => "video/quicktime",
        "ogv" => "video/ogg",
        "avi" => "video/x-msvideo",
        "mp3" => "audio/mpeg",
        "m4a" => "audio/mp4",
        "ogg" | "oga" | "opus" => "audio/ogg",
        "wav" => "audio/wav",
        "flac" => "audio/flac",
        _ => return None,
    })
}

/// pinfile://localhost/<board>/<pin id>: the video/audio file a file pin points to, with HTTP
/// Range support so players can seek. Only files that are pinned, and only media types, are served.
fn pinned_file_response(store: &Store, video: &video::Video, req: &tauri::http::Request<Vec<u8>>) -> tauri::http::Response<Vec<u8>> {
    use std::io::{Read, Seek, SeekFrom};
    const CHUNK: u64 = 4 << 20;
    let bad = |code: u16| tauri::http::Response::builder().status(code).body(Vec::new()).expect("response");
    let uri = req.uri().to_string();
    let rest = uri.split("://").nth(1).unwrap_or("");
    let rest = rest.split_once('/').map(|(_, p)| p).unwrap_or("");
    let decoded = percent_decode(rest.split(['?', '#']).next().unwrap_or(""));
    let Some((board, id)) = decoded.split_once('/') else { return bad(400) };
    if board.is_empty() || id.is_empty() || id.contains(['/', '\\']) || board.contains("..") {
        return bad(400);
    }
    let Ok(b) = store.load(board) else { return bad(404) };
    let Some(path) = b.pin(id).filter(|p| p.kind == Kind::File).and_then(|p| p.path.clone()) else { return bad(404) };
    let Some(mut mime) = media_type(&path) else { return bad(403) };
    // `?transcoded`: the WebM copy ffmpeg made of it (video.rs).
    let mut path = path;
    if req.uri().query().is_some_and(|q| q.split('&').any(|kv| kv == "transcoded")) {
        let Some(copy) = video.cached(Path::new(&path)) else { return bad(404) };
        if !req.headers().get("range").and_then(|v| v.to_str().ok()).is_some_and(|r| !r.starts_with("bytes=0-")) {
            video::Video::touch(&copy);
        }
        path = copy.to_string_lossy().into_owned();
        mime = "video/webm";
    }
    let Ok(mut f) = std::fs::File::open(&path) else { return bad(404) };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    if len == 0 {
        return bad(404);
    }
    // "bytes=a-b", "bytes=a-" or "bytes=-n"; without a Range header, start at 0.
    let range = req.headers().get("range").and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("bytes=")).map(|v| v.to_string());
    let (start, end) = match range.as_deref().and_then(|r| r.split(',').next()).and_then(|r| r.split_once('-')) {
        Some(("", n)) => {
            let n: u64 = n.trim().parse().unwrap_or(0).min(len);
            (len - n, len - 1)
        }
        Some((a, b)) => {
            let a: u64 = a.trim().parse().unwrap_or(0);
            let b: u64 = b.trim().parse().unwrap_or(len - 1);
            (a, b.min(len - 1))
        }
        None => (0, len - 1),
    };
    if start >= len || start > end {
        return tauri::http::Response::builder().status(416).header("Content-Range", format!("bytes */{len}")).body(Vec::new()).expect("response");
    }
    let end = end.min(start + CHUNK - 1);
    let mut buf = vec![0; (end - start + 1) as usize];
    if f.seek(SeekFrom::Start(start)).is_err() || f.read_exact(&mut buf).is_err() {
        return bad(500);
    }
    let whole = start == 0 && end == len - 1;
    tauri::http::Response::builder()
        .status(if whole { 200 } else { 206 })
        .header("Content-Type", mime)
        .header("Accept-Ranges", "bytes")
        .header("Content-Length", buf.len().to_string())
        .header("Content-Range", format!("bytes {start}-{end}/{len}"))
        .body(buf)
        .expect("response")
}

/// pinasset://localhost/<board>/<file>: the board's pictures.
fn asset_response(store: &Store, uri: &str) -> tauri::http::Response<Vec<u8>> {
    let path = uri.split("://").nth(1).unwrap_or("");
    let path = path.split_once('/').map(|(_, p)| p).unwrap_or("");
    let path = path.split(['?', '#']).next().unwrap_or("");
    let decoded = percent_decode(path);
    let mut parts = decoded.splitn(2, '/');
    let (board, file) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    let bad = |code: u16| tauri::http::Response::builder().status(code).body(Vec::new()).expect("response");
    if board.is_empty() || file.is_empty() || file.contains(['/', '\\']) || file.starts_with('.') || board.contains("..") {
        return bad(400);
    }
    match std::fs::read(store.assets_dir(board).join(file)) {
        Ok(bytes) => {
            let mime = match file.rsplit('.').next().map(str::to_lowercase).as_deref() {
                Some("png") => "image/png",
                Some("jpg" | "jpeg") => "image/jpeg",
                Some("gif") => "image/gif",
                Some("webp") => "image/webp",
                Some("svg") => "image/svg+xml",
                Some("bmp") => "image/bmp",
                _ => "application/octet-stream",
            };
            tauri::http::Response::builder()
                .header("Content-Type", mime)
                .header("Cache-Control", "max-age=31536000, immutable")
                .body(bytes)
                .expect("response")
        }
        Err(_) => bad(404),
    }
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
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

/// The Chromium (CEF) runtime for the Linux build.
#[cfg(feature = "chromium")]
fn chromium_runtime() -> tauri_runtime_cef::Cef {
    let mut cef = tauri_runtime_cef::Cef::default();
    for switch in ["--disable-background-timer-throttling", "--disable-renderer-backgrounding"] {
        cef = cef.command_line_arg(switch.to_string(), None::<String>);
    }
    if chromium_sandbox_unusable() {
        eprintln!("Pinboard: starting Chromium without its own sandbox (Flatpak, or no setuid chrome-sandbox helper and this system restricts unprivileged user namespaces)");
        cef = cef.sandbox(tauri_runtime_cef::SandboxPolicy::Disabled);
    }
    cef
}

/// The per-user (tarball) install can't ship a root-owned setuid
/// `chrome-sandbox`, and Ubuntu 23.10+ restricts unprivileged user namespaces
/// (Chromium's other sandbox). Inside Flatpak neither works.
#[cfg(feature = "chromium")]
fn chromium_sandbox_unusable() -> bool {
    use std::os::unix::fs::MetadataExt;
    if Path::new("/.flatpak-info").exists() {
        return true;
    }
    let helper = std::env::var_os("CHROME_DEVEL_SANDBOX")
        .map(PathBuf::from)
        .or_else(|| std::env::current_exe().ok().and_then(|x| x.parent().map(|d| d.join("chrome-sandbox"))));
    let helper_ok = helper
        .and_then(|p| std::fs::metadata(p).ok())
        .is_some_and(|m| m.uid() == 0 && m.mode() & 0o4000 != 0 && m.mode() & 0o001 != 0);
    if helper_ok {
        return false;
    }
    let read = |p: &str| std::fs::read_to_string(p).ok().and_then(|s| s.trim().parse::<u64>().ok());
    read("/proc/sys/kernel/apparmor_restrict_unprivileged_userns") == Some(1)
        || read("/proc/sys/kernel/unprivileged_userns_clone") == Some(0)
        || read("/proc/sys/user/max_user_namespaces") == Some(0)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    #[cfg(feature = "chromium")]
    let builder = builder.runtime(chromium_runtime());
    builder
        .plugin(tauri_plugin_opener::init())
        .register_uri_scheme_protocol("pinasset", |ctx, req| {
            let app = ctx.app_handle().state::<App>();
            asset_response(&app.store, &req.uri().to_string())
        })
        .register_uri_scheme_protocol("pinfile", |ctx, req| {
            let app = ctx.app_handle().state::<App>();
            pinned_file_response(&app.store, &app.video, &req)
        })
        .setup(|app| {
            // Desktop: the shared data folder (the same one `pin` and the MCP server use).
            // Phones: the app's own folder.
            #[cfg(desktop)]
            let store = Store::open_default()?;
            #[cfg(mobile)]
            let store = Store::open(app.path().app_data_dir()?.join("pinboard"))?;
            #[cfg(desktop)]
            watch::start(app.handle().clone(), store.root().to_path_buf());
            // Settings and the video cache are per computer (not in the shared, maybe synced, data folder).
            let video = video::Video::new(app.path().app_config_dir()?, app.path().app_cache_dir()?.join("video"));
            video.cleanup();
            app.manage(App { store, video });
            #[cfg(all(target_os = "linux", feature = "chromium"))]
            glibpoll::install();
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_boards,
            open_board,
            create_board,
            rename_board,
            delete_board,
            set_default_board,
            add_pin,
            update_pin,
            move_pins,
            set_parent,
            remove_pins,
            restore,
            put_back,
            get_settings,
            set_board_ai,
            set_ai,
            get_location,
            set_location,
            set_settings,
            video_info,
            video_cached,
            video_convert,
            video_cache_clear,
            video_cache_open,
            connect,
            disconnect,
            fold,
            make_folder,
            import_image,
            add_paths,
            open_pin,
            reveal_pin,
            app_info,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Pinboard");
}

#[cfg(test)]
mod tests {
    #[test]
    fn decodes_asset_names() {
        assert_eq!(super::percent_decode("my%20board/sky%2D1.png"), "my board/sky-1.png");
        assert_eq!(super::percent_decode("50%"), "50%");
    }
}

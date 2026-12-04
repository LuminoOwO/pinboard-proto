use pinboard_core::{Board, Kind, NewPin, Pin, PinPatch, Store};
use serde_json::{json, Map, Value};
use std::path::Path;

pub const INSTRUCTIONS: &str = "The user's pinboard: boards of pins (notes, links, images, files, dirs) that can sit in \
folders and be connected with lines. Read with list_boards / get_board / search_pins before changing things. \
Pins you add wait in the board's \"From Claude\" tray for the user to place, unless you pass x/y or a folder \
(or place_on_board: true). Refer to pins by id (p12) or by their title. Leave the user's layout alone unless asked.";

fn s(desc: &str) -> Value {
    json!({"type": "string", "description": desc})
}
fn n(desc: &str) -> Value {
    json!({"type": "number", "description": desc})
}
fn b(desc: &str) -> Value {
    json!({"type": "boolean", "description": desc})
}

fn tool(name: &str, title: &str, desc: &str, props: Value, required: &[&str], read_only: bool) -> Value {
    let mut props = props;
    if let Some(m) = props.as_object_mut() {
        if !m.contains_key("board") && name != "list_boards" && name != "create_board" {
            m.insert("board".into(), s("Board name or id. Default: the user's default board."));
        }
    }
    json!({
        "name": name,
        "title": title,
        "description": desc,
        "inputSchema": {"type": "object", "properties": props, "required": required},
        "annotations": {"readOnlyHint": read_only, "destructiveHint": name == "unpin", "openWorldHint": false},
    })
}

pub fn list() -> Vec<Value> {
    vec![
        tool("list_boards", "List boards", "All boards with pin counts and how many of Claude's pins wait in each tray.", json!({}), &[], true),
        tool(
            "get_board",
            "Read a board",
            "Everything on a board: pins (id, kind, title, text, url, path, folder, folded, position) and lines.",
            json!({}),
            &[],
            true,
        ),
        tool(
            "search_pins",
            "Search pins",
            "Find pins whose title, text, url or path contain all the words. All boards unless board is given.",
            json!({"query": s("Words to look for")}),
            &["query"],
            true,
        ),
        tool(
            "pin",
            "Pin something",
            "Add a pin. kind: note (text; '- [ ] x' lines become a checklist), link (url), image (image_path on this computer, or url), \
file (path), dir (path), folder (title). Lands in the 'From Claude' tray unless x/y, folder or place_on_board is given.",
            json!({
                "kind": {"type": "string", "enum": ["note", "link", "image", "file", "dir", "folder"]},
                "title": s("Title shown on the pin"),
                "text": s("Note text"),
                "url": s("Web address (link, or a picture on the web)"),
                "path": s("Absolute path of a file or folder on this computer"),
                "image_path": s("Absolute path of a picture to copy into the board"),
                "folder": s("Folder (id or title) to put it in"),
                "color": s("Pushpin colour: red, blue, green, yellow, purple, grey"),
                "x": n("Board x (with y: place it there)"),
                "y": n("Board y"),
                "place_on_board": b("Put it on the board at a free spot instead of the tray"),
            }),
            &["kind"],
            false,
        ),
        tool("unpin", "Unpin", "Remove a pin and its lines. A folder's pins stay on the board.", json!({"pin": s("Pin id or title")}), &["pin"], false),
        tool(
            "update_pin",
            "Change a pin",
            "Change title, text, url, path or colour. An empty string clears it.",
            json!({"pin": s("Pin id or title"), "title": s(""), "text": s(""), "url": s(""), "path": s(""), "color": s("")}),
            &["pin"],
            false,
        ),
        tool(
            "move_pin",
            "Move a pin",
            "Move to x/y, into a folder, or out of its folder (out_of_folder). Moving a folder moves its pins too.",
            json!({"pin": s("Pin id or title"), "x": n(""), "y": n(""), "folder": s("Folder to put it in"), "out_of_folder": b("Take it out of its folder")}),
            &["pin"],
            false,
        ),
        tool(
            "connect",
            "Connect pins",
            "Draw a line between two pins (label optional). Connecting again just updates the label.",
            json!({"from": s("Pin id or title"), "to": s("Pin id or title"), "label": s("Short label on the line")}),
            &["from", "to"],
            false,
        ),
        tool("disconnect", "Disconnect pins", "Remove the line between two pins.", json!({"from": s(""), "to": s("")}), &["from", "to"], false),
        tool(
            "make_folder",
            "Make a folder",
            "Make a folder, around existing pins if given (it is drawn around them).",
            json!({"name": s("Folder name"), "pins": {"type": "array", "items": {"type": "string"}, "description": "Pin ids or titles to put in it"}}),
            &["name"],
            false,
        ),
        tool(
            "fold",
            "Fold or unfold",
            "Fold a folder into one card (folded: true) or spread its pins out again (folded: false).",
            json!({"folder": s("Folder id or title"), "folded": b("true to fold, false to unfold")}),
            &["folder", "folded"],
            false,
        ),
        tool("create_board", "New board", "Make a new board.", json!({"name": s("Board name")}), &["name"], false),
    ]
}

fn arg<'a>(a: &'a Value, k: &str) -> Option<&'a str> {
    a.get(k).and_then(Value::as_str)
}

fn num(a: &Value, k: &str) -> Option<f64> {
    a.get(k).and_then(Value::as_f64)
}

fn req<'a>(a: &'a Value, k: &str) -> Result<&'a str, String> {
    arg(a, k).filter(|v| !v.trim().is_empty()).ok_or_else(|| format!("'{k}' is required"))
}

/// A pin as Claude sees it (no timestamps or sizes).
fn pin_json(b: &Board, p: &Pin) -> Value {
    let mut m = Map::new();
    m.insert("id".into(), json!(p.id));
    m.insert("kind".into(), json!(p.kind.name()));
    m.insert("label".into(), json!(p.label()));
    if !p.title.is_empty() {
        m.insert("title".into(), json!(p.title));
    }
    if !p.text.is_empty() {
        m.insert("text".into(), json!(p.text));
    }
    for (k, v) in [("url", &p.url), ("path", &p.path), ("image", &p.asset), ("color", &p.color), ("by", &p.by)] {
        if let Some(v) = v {
            m.insert(k.into(), json!(v));
        }
    }
    if let Some(f) = p.parent.as_deref().and_then(|f| b.pin(f)) {
        m.insert("folder".into(), json!(format!("{} ({})", f.label(), f.id)));
    }
    if p.kind == Kind::Folder {
        m.insert("folded".into(), json!(p.folded));
        m.insert("pins_inside".into(), json!(b.descendants(&p.id).len()));
    }
    if p.inbox {
        m.insert("in_tray".into(), json!(true));
    } else {
        m.insert("x".into(), json!(p.x));
        m.insert("y".into(), json!(p.y));
    }
    Value::Object(m)
}

fn board_json(b: &Board) -> Value {
    let label = |id: &str| b.pin(id).map(|p| format!("{} ({id})", p.label())).unwrap_or_else(|| id.to_string());
    json!({
        "board": b.name,
        "id": b.id,
        "pins": b.pins.iter().map(|p| pin_json(b, p)).collect::<Vec<_>>(),
        "lines": b.edges.iter().map(|e| {
            let mut v = json!({"id": e.id, "from": label(&e.from), "to": label(&e.to)});
            if let Some(l) = &e.label { v["label"] = json!(l); }
            v
        }).collect::<Vec<_>>(),
    })
}

pub fn call(store: &Store, name: &str, a: &Value) -> Result<Value, String> {
    let e = |x: pinboard_core::Error| x.to_string();
    let board = || store.resolve(arg(a, "board")).map_err(e);
    match name {
        "list_boards" => Ok(json!({"boards": store.list().map_err(e)?})),
        "get_board" => Ok(board_json(&store.load(&board()?).map_err(e)?)),
        "search_pins" => {
            let found = store.search(req(a, "query")?, arg(a, "board")).map_err(e)?;
            Ok(json!({"found": found.iter().map(|f| {
                let mut v = json!({"board": f.board_name, "board_id": f.board, "id": f.pin.id, "kind": f.pin.kind.name(), "label": f.pin.label()});
                if !f.pin.text.is_empty() { v["text"] = json!(f.pin.text); }
                if let Some(u) = f.pin.url.as_ref().or(f.pin.path.as_ref()) { v["target"] = json!(u); }
                v
            }).collect::<Vec<_>>()}))
        }
        "pin" => {
            let id = board()?;
            let kind = Kind::parse(req(a, "kind")?).map_err(e)?;
            let mut new = NewPin {
                kind: Some(kind),
                title: arg(a, "title").unwrap_or("").into(),
                text: arg(a, "text").unwrap_or("").into(),
                url: arg(a, "url").map(String::from),
                path: arg(a, "path").map(String::from),
                color: arg(a, "color").map(String::from),
                parent: arg(a, "folder").map(String::from),
                x: num(a, "x"),
                y: num(a, "y"),
                by: Some("claude".into()),
                ..Default::default()
            };
            if kind == Kind::Link {
                if let Some(u) = &new.url {
                    if !u.contains("://") {
                        new.url = Some(format!("https://{u}"));
                    }
                }
            }
            if let Some(p) = &new.path {
                if !Path::new(p).is_absolute() {
                    return Err(format!("path must be absolute: {p}"));
                }
            }
            if let Some(img) = arg(a, "image_path") {
                new.asset = Some(store.import_asset_file(&id, Path::new(img)).map_err(e)?);
            }
            let place = a.get("place_on_board").and_then(Value::as_bool).unwrap_or(false);
            new.inbox = !place && new.parent.is_none() && new.x.is_none();
            let (b, p) = store.update(&id, |b| b.add_pin(new)).map_err(e)?;
            let mut v = pin_json(&b, &p);
            v["note"] = json!(if p.inbox {
                "Waiting in the board's 'From Claude' tray for the user to place."
            } else {
                "Placed on the board."
            });
            Ok(v)
        }
        "unpin" => {
            let pin = req(a, "pin")?.to_string();
            let (_, p) = store.update(&board()?, |b| {
                let id = b.find_id(&pin)?;
                b.remove_pin(&id)
            }).map_err(e)?;
            Ok(json!({"removed": p.id, "label": p.label()}))
        }
        "update_pin" => {
            let pin = req(a, "pin")?.to_string();
            let patch = PinPatch {
                title: arg(a, "title").map(String::from),
                text: arg(a, "text").map(String::from),
                url: arg(a, "url").map(String::from),
                path: arg(a, "path").map(String::from),
                color: arg(a, "color").map(String::from),
                ..Default::default()
            };
            let (b, p) = store.update(&board()?, |b| {
                let id = b.find_id(&pin)?;
                b.update_pin(&id, patch)
            }).map_err(e)?;
            Ok(pin_json(&b, &p))
        }
        "move_pin" => {
            let pin = req(a, "pin")?.to_string();
            let folder = arg(a, "folder").map(String::from);
            let out = a.get("out_of_folder").and_then(Value::as_bool).unwrap_or(false);
            let (x, y) = (num(a, "x"), num(a, "y"));
            let (b, p) = store.update(&board()?, |b| {
                let id = b.find_id(&pin)?;
                if out {
                    b.set_parent(&id, None)?;
                }
                if let Some(f) = &folder {
                    b.set_parent(&id, Some(f))?;
                }
                if x.is_some() || y.is_some() {
                    let cur = b.pin(&id).cloned().expect("pin");
                    b.move_pin(&id, x.unwrap_or(cur.x), y.unwrap_or(cur.y))?;
                }
                Ok(b.pin(&id).cloned().expect("pin"))
            }).map_err(e)?;
            Ok(pin_json(&b, &p))
        }
        "connect" => {
            let (from, to) = (req(a, "from")?.to_string(), req(a, "to")?.to_string());
            let label = arg(a, "label").map(String::from);
            let (b, edge) = store.update(&board()?, |b| b.connect(&from, &to, label)).map_err(e)?;
            let l = |id: &str| b.pin(id).map(|p| p.label()).unwrap_or_default();
            Ok(json!({"line": edge.id, "from": l(&edge.from), "to": l(&edge.to), "label": edge.label}))
        }
        "disconnect" => {
            let (from, to) = (req(a, "from")?.to_string(), req(a, "to")?.to_string());
            let (_, edge) = store.update(&board()?, |b| b.disconnect(&from, Some(&to))).map_err(e)?;
            Ok(json!({"removed_line": edge.id}))
        }
        "make_folder" => {
            let name = req(a, "name")?.to_string();
            let pins: Vec<String> = a
                .get("pins")
                .and_then(Value::as_array)
                .map(|v| v.iter().filter_map(Value::as_str).map(String::from).collect())
                .unwrap_or_default();
            let (b, f) = store.update(&board()?, |b| b.make_folder(&name, &pins, Some("claude".into()))).map_err(e)?;
            Ok(pin_json(&b, &f))
        }
        "fold" => {
            let folder = req(a, "folder")?.to_string();
            let folded = a.get("folded").and_then(Value::as_bool).ok_or("'folded' is required")?;
            let (b, f) = store.update(&board()?, |b| b.set_folded(&folder, folded)).map_err(e)?;
            Ok(pin_json(&b, &f))
        }
        "create_board" => {
            let b = store.create(req(a, "name")?).map_err(e)?;
            Ok(json!({"id": b.id, "name": b.name}))
        }
        _ => Err(format!("unknown tool '{name}'")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claude_flow() {
        let d = tempfile::tempdir().unwrap();
        let st = Store::open(d.path()).unwrap();
        let r = call(&st, "pin", &json!({"kind": "note", "text": "- [ ] buy rack screws"})).unwrap();
        assert_eq!(r["in_tray"], json!(true));
        let r2 = call(&st, "pin", &json!({"kind": "link", "url": "wiki.archlinux.org/title/Wake-on-LAN", "title": "WoL", "place_on_board": true})).unwrap();
        assert_eq!(r2["url"], json!("https://wiki.archlinux.org/title/Wake-on-LAN"));
        assert!(r2.get("x").is_some());
        call(&st, "make_folder", &json!({"name": "Homelab", "pins": ["WoL"]})).unwrap();
        call(&st, "connect", &json!({"from": "WoL", "to": "rack screws", "label": "needs"})).unwrap();
        call(&st, "fold", &json!({"folder": "Homelab", "folded": true})).unwrap();
        let b = call(&st, "get_board", &json!({})).unwrap();
        assert_eq!(b["pins"].as_array().unwrap().len(), 3);
        assert_eq!(b["lines"].as_array().unwrap().len(), 1);
        assert!(call(&st, "unpin", &json!({"pin": "nothing like this"})).is_err());
        call(&st, "unpin", &json!({"pin": "WoL"})).unwrap();
        let list = call(&st, "list_boards", &json!({})).unwrap();
        assert_eq!(list["boards"][0]["inbox"], json!(1));
        assert!(call(&st, "pin", &json!({"kind": "file", "path": "relative.txt"})).is_err());
    }

    #[test]
    fn protocol() {
        let d = tempfile::tempdir().unwrap();
        let st = Store::open(d.path()).unwrap();
        let init = crate::handle(&st, &json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18"}})).unwrap();
        assert_eq!(init["result"]["protocolVersion"], json!("2025-06-18"));
        assert!(crate::handle(&st, &json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).is_none());
        let tools = crate::handle(&st, &json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"})).unwrap();
        assert!(tools["result"]["tools"].as_array().unwrap().len() >= 10);
        let bad = crate::handle(&st, &json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "unpin", "arguments": {}}})).unwrap();
        assert_eq!(bad["result"]["isError"], json!(true));
    }
}

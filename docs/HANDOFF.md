# Handoff: pinboard-proto

State as of 2026-12-04 (version 0.1.0, commit after `ded9a65`). Written for the
next Claude session, which runs on a PC that LuminoOwO provides for Claude, with
admin rights. Read this, then `CLAUDE.md`, then the code.

## 1. What this is and who it's for

LuminoOwO (GitHub `LuminoOwO`) wanted "a virtual pinboard to pick projects back up":
ideas, pictures, web links, files and folders laid out on one big board, folders
that collapse pins into a group to free up space, lines between anything, and a
way for Claude (and a CLI) to pin and unpin. Nothing on the market did all of it
(checked Obsidian Canvas + MCP servers, AFFiNE, Milanote), so we built it.

The repo name is a placeholder ("pinboard-proto"); a real name is still open.

Their machines (from their profile): main PC Linux Mint 22.3 Cinnamon, X11,
i7-11700F, RTX 3080 Ti + GTX 1060, 32 GB; ThinkPad T580 on Mint too. They also
want it on Android. They write casually, are fine with English, and like being
told plainly what was and wasn't tested.

## 2. Decisions so far (and why)

- **Look: Windows 7 (7.css) + a cork pinwall, light and dark.** We explored a
  physical corkboard, Frutiger Aero (9 sub-styles, each light + dark: sky, aqua,
  eco, aurora, gloss/Dark Aero, technozen, vectorgarden, four colors, aqua gel),
  a plain "AI app" look and an old-web "archive site" layout. Then they said:
  "lol, let's do 7.css then. Stick to Windows 7 straight up, no archive style with
  so many windows, mostly one big plane for the board, only some buttons that
  reveal more stuff to switch boards, incorporate a pinwall theme, bright and dark."
  The explorations live in a Claude design canvas:
  https://claude.ai/artifact/VEiPv8ckeDBHXqbZsMnpJk (pages: archive style, Frutiger
  Aero variations, v1 three themes + a brainstorm sheet).
- **Stack: Rust + Tauri 2**, so the same app runs on Linux, Windows and Android.
- **Linux runs on Chromium (Tauri's unreleased CEF runtime), not WebKitGTK.**
  Learned in their earlier project `LuminoOwO/vrc-friend-map`: WebKitGTK reports
  "Policy: never" for hardware acceleration on NVIDIA + X11 (their PC), so it draws
  on the CPU and big windows crawl. The Chromium setup (scripts, patch, pinned
  commit, lockfile, CEF download workaround) was copied from vrc-friend-map; keep
  the two in step when the pin moves.
- **No WebGL / canvas.** The board is plain DOM + one SVG layer for strings, moved
  with a CSS transform. (Only the cork texture is painted once into a canvas and used as a background image.) Fast enough and easy to style with 7.css.
- **Frontend without a framework** (TypeScript + Vite + 7.css). Keep it that way
  unless it really gets in the way.
- **Plain files as storage**, shared by the app, the `pin` CLI and the MCP server,
  with a file lock. Easy to sync, back up, or put in git.
- **Claude's pins land in a "From Claude" tray** (pin `inbox: true`) unless Claude
  gives x/y or a folder, so Claude never messes up the user's layout.

## 3. Layout of the repo

```
Cargo.toml              workspace: core, CLI, MCP (excludes src-tauri and .tools)
crates/pinboard-core    model.rs (Board, Pin, Edge, rules), store.rs (data folder, locks, assets, search) + tests
crates/pin-cli          `pin` binary (clap)
crates/pinboard-mcp     `pinboard-mcp` binary: hand-written stdio JSON-RPC MCP server, tools.rs + tests
src-tauri/              the app: lib.rs (commands, pinasset:// protocol, CEF runtime), watch.rs (notify watcher)
  chromium/             Cargo.lock for the Chromium build + patches/ for Tauri's CEF runtime
  tauri.linux.conf.json deb/rpm also ship /usr/bin/pin and /usr/bin/pinboard-mcp
src/                    main.ts (board, interactions, panels), api.ts (invoke or mock), mock.ts (browser sample data),
                        ui.ts (7.css dialogs/menus/balloon), icons.ts, style.css (themes), types.ts
scripts/                build-linux.sh, run-chromium.sh, chromium.py, fetch-cef.py
packaging/linux/        .desktop file, per-user install.sh for the tarball
.github/workflows/      ci.yml (tests), release.yml (Linux x86+ARM Chromium, Windows NSIS, Android APK, publish on tag)
docs/HANDOFF.md         this file
```

## 4. Data model (board.json)

`<data>/boards/<id>/board.json` + `<data>/boards/<id>/assets/<pictures>`, `<data>/config.json`
(default board), deleted boards in `<data>/trash/`. `<data>` = `$PINBOARD_DIR`, else
`dirs::data_dir()/pinboard` (Linux `~/.local/share/pinboard`, Windows `%APPDATA%\pinboard`);
on Android the app's own data folder.

- Board: `format, id, name, rev (+1 per save), created, updated, pins[], edges[], next`.
- Pin: `id (p1…), kind (note|link|image|file|dir|folder), x, y, w, h (folders only), title, text,
  url, path, asset, color (red|blue|green|yellow|purple|grey = pushpin colour / note paper),
  parent (folder id), folded, inbox, by (app|cli|claude), created, updated`.
- Pins inside folders keep **board coordinates**; moving a folder moves its descendants.
  A folded folder shows as a 200×120 card; strings to hidden pins attach to it.
- Edge: `id (e…), from, to, label`. No duplicates either direction.
- Every write goes through `Store::update` (exclusive lock on `<board>/.lock`, load, change,
  rev+1, atomic write via temp file + rename).

## 5. The app (src-tauri + src)

- Tauri commands (all return the whole board after the change): list/open/create/rename/delete/
  set_default board, add_pin, update_pin, move_pins, set_parent, remove_pins (returns what was
  removed, for undo) / restore, connect, disconnect, fold, make_folder, import_image (base64),
  add_paths (dropped/typed paths → dir/image/file pins), open_pin / reveal_pin (opener plugin),
  app_info.
- Pictures are served through the `pinasset://` scheme (`convertFileSrc(board/file, "pinasset")`).
- Desktop watches `<data>/boards` (notify) and emits `board-changed` / `boards-changed`; the
  window reloads when `rev` differs. That's how CLI/Claude changes show up live.
- UI: pan (drag cork), wheel zoom, pinch, drag pins (multi-select with Shift), drop into folders
  (unfolded window or folded card), strings by dragging pushpin → pushpin or String mode,
  right-click / long-press menus, paste (image, URL, path, text), OS file drop, Boards panel,
  From Claude tray, light/dark toggle (localStorage `pb.theme`), per-board view in localStorage.
- Z-order: unfolded folder windows < string SVG (z 999) < all other pins (1000+). So strings
  pass under cards but over folder windows.
- Outside Tauri (`npm run dev` or a plain browser) `api.ts` uses `mock.ts` with a sample board.
  That's how the UI was screenshot-tested.

## 6. CLI and MCP

- `pin` (see README for examples): boards, board new/rename/rm/default, ls [--tree], add
  note|link|image|file|dir|folder, rm, mv (--at/--in/--out), edit, connect, disconnect,
  fold, unfold, search, path. `--json`, `-b <board>`. Pins by id or (part of) title.
- `pinboard-mcp` (only boards shared with AI, see §9 item 21): protocol versions 2024-11-05 … 2025-11-25; tools list_boards, get_board,
  search_pins, pin, unpin, update_pin, move_pin, connect, disconnect, make_folder, fold,
  create_board. Registered with `claude mcp add pinboard -- pinboard-mcp`.

## 7. Building and releasing

- Local Linux build: `scripts/build-linux.sh deb` (or `all`, `tarball`, `none`; `--webkit` for
  the WebKitGTK build). It runs `chromium.py apply` (rewrites src-tauri/Cargo.toml + lock to the
  pinned `feat/cef` Tauri at `9d1a5b17…`, with `src-tauri/chromium/patches`), builds Tauri's CLI
  from that commit into `.tools/` once, fetches CEF via `fetch-cef.py` (the CDN index is >10 MB,
  which the crate's downloader refuses), builds, then reverts the Cargo files. Never commit the
  applied state (`Cargo.toml.webkit` / `Cargo.lock.webkit` are ignored).
- `npm run chromium` = build (`none`) + start with `LD_LIBRARY_PATH` pointing at libcef.
- `npm run tauri dev` = WebKitGTK dev build (devUrl localhost:1430, Vite).
- Refresh the Chromium lockfile after changing app dependencies:
  `python3 scripts/chromium.py apply && (cd src-tauri && cargo metadata --features chromium >/dev/null) && cp src-tauri/Cargo.lock src-tauri/chromium/Cargo.lock && python3 scripts/chromium.py revert`
- Quick Linux builds for the user: `scripts/build-linux.sh deb` on the Claude laptop container (~5 min; its
  binaries need glibc ≤ 2.39, fine for Mint 22), uploaded as the GitHub pre-release `dev` (replaced each time):
  https://github.com/LuminoOwO/pinboard-proto/releases/tag/dev . Install with `sudo dpkg -i …` while the
  version is still 0.1.0.
- GitHub Actions `Release builds` runs on tags `v*`, branches `build-check/**`, and manual
  "Run workflow". Artifacts: `linux-ubuntu-24.04` (deb ~138 MB, rpm, tarball, cli tarball),
  `linux-ubuntu-24.04-arm`, `windows` (NSIS setup, portable exe, cli zip), `android` (APK).
  A `v*` tag must match `package.json` version and publishes a GitHub release.
- Versions live in `package.json`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`,
  workspace `Cargo.toml` (`workspace.package.version`). Bump all together. Still 0.1.0.
- Android signing: no secrets set yet → each APK gets a one-off key (must uninstall to update).
  Secrets `ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`,
  `ANDROID_KEY_PASSWORD` fix that.

## 8. What was tested, and what wasn't

Tested:
- `cargo test --workspace` (core 8 tests, MCP 2) and app tests: all pass. Clippy clean.
- CLI and MCP by hand (add, folder, connect, fold, ls --tree, search, tray).
- The UI in headless Chrome with the mock (light, dark, menus, Boards panel, tray, drag into
  folder, new note + checklist, phone width 390 px).
- The real app (WebKitGTK debug build) under Xvfb: loads a CLI-made board, pictures via
  pinasset://, a `pin add` while running appears live, dragging a note into a folder saved
  `parent` correctly.
- CI: all release jobs green (Linux x86 + ARM Chromium, Windows, Android) on `build-check/first`.
- The user installed the x86 `.deb` on Mint and it runs (dark theme, empty default board).
- Undo/redo, the shortcuts and mouse additions: a Playwright script against the mock (28 checks: drag,
  nudges, delete with its strings, colour of two pins, duplicate, new note + text, double-click cork,
  Space/middle-drag pan, Esc during a drag, drop into a folder, Tab, Ctrl+C, menus, `?` window in light,
  dark and at 390 px), plus the real Chromium app on the Rust backend (drag → Ctrl+Z → Ctrl+Y, Delete →
  Ctrl+Z brings the pin and its string back), all checked against board.json via `pin --json ls`.
- 2026-12-04, on the shared Claude laptop container (Intel Iris Xe, Xvfb, no GPU in the
  container, so Chromium draws in software): `scripts/build-linux.sh none` builds the Chromium
  app (9 min with a reused `.tools`). The app loads a CLI-made board (folder with a checklist
  note, labelled string), a `pin add` while it runs appears within ~2 s, and a 300-pin board
  with 60 labelled strings renders and fits correctly (switched to it through the Boards panel).
  String labels stay above cards (headless Chrome with the mock: light/dark, 1280 px and 390 px).

Not tested yet (good first jobs on the new PC):
- The Chromium build on a real GPU (their 3080 Ti, X11): smoothness, `chrome-sandbox` /
  user-namespace handling (`chromium_sandbox_unusable` in lib.rs), focus behaviour.
- OS file drag-and-drop through the CEF runtime (`onDragDropEvent`), and opening links/files
  with the opener plugin under CEF.
- Android on a device (touch, long-press menus, pictures via the picker, the layout).
- Windows at all.
- Large boards (hundreds of pins) for speed.

## 9. Known issues / ideas, roughly by value

1. User-reported fix not yet in their installed build: the 7.css focus pulse made the Boards
   button flicker forever. Fixed in `ded9a65` (only a dialog's default button pulses now);
   they need a new build.
2. ~~String labels hidden under cards~~: fixed, labels are in their own `#tags` SVG above the pins.
3. Link pins don't fetch a page title / favicon / preview image yet (could be done in Rust
   with reqwest when a link is added; keep it optional).
4. ~~Only removals can be undone~~: everything done in the app can be undone/redone now. The app diffs the
   board it last saved against each result and keeps the before/after of the changed pins and lines;
   undo/redo send those back with the `put_back` command (`Board::put_back` in pinboard-core), which only
   touches those ids, so CLI/Claude changes to other pins in between survive. A drag + drop into a folder,
   a colour change of several pins, and a burst of arrow-key nudges are one step each (`grouped()` /
   `merge` keys in main.ts); a new note and its first text too. History is per board, in memory, 100 steps.
   Changes from the CLI/Claude are not on the app's undo list.
5. Notes/cards can't be resized (width is fixed per kind; only folder windows have a grip).
6. ~~Dragging a pin out of the From Claude tray~~: never worked (nothing read the HTML5 drag data, and HTML5
   drag doesn't work with touch or on Windows with Tauri's file drop). Redone with pointer events: a ghost
   follows the finger/mouse, the pin lands where it's dropped (inside a folder if dropped on one), one undo step.
7. Android has no `pin`/MCP. Ideas: an Android share target ("share to Pinboard"), or syncing
   the data folder.
8. Claude on claude.ai can't reach a local stdio server; a remote MCP (HTTP) mode would be
   needed for that.
9. No AppImage/Flatpak (vrc-friend-map has scripts for both if wanted).
10. A real app name, then bump to 0.2.0 and tag a release.
11. ~~Boards panel list cramped; boards you weren't on showed bright blue (7.css styles any `aria-selected`,
    even "false"); unreadable in dark once that was fixed~~: fixed (listbox shape, own colours, both themes).
12. Smoothness with many pins is still untested on a GPU (the 300-pin check above ran in software).
14. ~~The selected string's Label / Cut buttons did nothing~~ (the board's pointerdown treated the click as
    empty cork and removed the bar): buttons on the board are now left to handle their own clicks.
15. ~~A string label couldn't be removed~~: `connect` with an empty label now clears it (`None` still keeps it).
16. ~~Endless read loop / flickering close buttons~~: notify 8 reports file *opens* too, so listing boards
    made the watcher report "boards changed", which listed them again, forever. The Boards panel kept being
    rebuilt (its X restarted its hover fade over and over) and the app used 7–26 % CPU instead of 2–3 %.
    watch.rs now ignores `EventKind::Access`.
17. The cork is a painted tile now (src/cork.ts: seeded granules on a 512 px seamless tile, light + dark,
    ~160 ms once per theme), replacing the CSS dot gradients that looked like a grid.
18. Issues #1–#6 (2026-12-05): strings on top / behind / hidden (`L`, HUD switch; click areas in their own
    `#hits` layer behind the cards), picture viewer and video player (src/viewer.ts), video file pins with
    preview and inline play (served by the `pinfile://` scheme in lib.rs: only pinned media files, HTTP
    Range for seeking; CSP `media-src` added), "Open containing folder" for file/folder/picture pins with a
    fallback to opening the parent folder when the file manager can't highlight the item.
    Note: the Chromium (CEF) build most likely has no H.264/AAC (proprietary codecs aren't in default CEF
    builds), so many .mp4 files will show "Can't play this format here" on Linux; WebM/VP9/AV1 play.
19. Links dragged from a browser (#10): the page handles browser drops itself now (links with their title,
    pictures, text, into folders). In the Chromium app on Linux, drops from other programs go to Tauri's
    winit-gtk4 handler, which kept only local file paths; `src-tauri/chromium/patches/winit-gtk4/0001-keep-
    web-uris-in-drops.patch` keeps http(s) addresses too, and `scripts/chromium.py` now checks out and patches
    winit-gtk4 in `.tools/winit-gtk4-src` (all its crates via `[patch."https://github.com/tauri-apps/winit-gtk4"]`).
    Firefox link drags offer text/x-moz-url, _NETSCAPE_URL, text/html and text/plain but NO text/uri-list,
    so the file-list-only drop target never fired (the "sometimes": only drags that happen to include
    text/uri-list worked). The patch also accepts plain text and keeps it when it is only http(s) addresses.
    Verified: real Firefox → app drags on Xvfb **with a window manager** (openbox; without one, X11 drag and
    drop between programs doesn't happen at all): 10/10. The pin gets the address only (no title) on this
    path. Tab drags untested (couldn't drag a tab out of Playwright's Firefox). To see what a drag offers,
    a tiny GTK4 probe window helps (pinboard-work/dndprobe.py on the Claude container).
20. Video conversion (#8): src-tauri/src/video.rs + src/settings.ts. Per-computer settings in the app's
    config folder (`settings.json`, not the shared data folder): off by default; when = button / play /
    background; keep N days after last played; cache size limit (MB, least recently played first); cache
    folder (default: app cache dir / video); ffmpeg program. ffmpeg → WebM (VP9 realtime + Opus), progress
    via `video-progress` events, served as `pinfile://…?transcoded`. Cache key = FNV-1a of path+size+mtime.
    Tested end to end in the real Chromium app with the user's H.264/AAC clip (curt.mp4).
21. AI access (2026-12-05, owner's request): `Board.ai_share` (off by default, also for old boards) and
    `Pin.ai` = open / read_only / hidden (`AiRule`; folders pass it on, strictest wins: `Board::ai_rule`,
    `Board::ai_view`). Enforced in crates/pinboard-mcp/src/tools.rs (lookups go through the AI view, every
    change through `find_writable`; error messages never name unshared boards). Boards made by Claude start
    shared. UI: AI button by the board name, AI checkbox in the Boards panel, "AI access" in the pin menu,
    lock / crossed-eye badges. CLI: `pin board share`, `pin edit --ai`, shown in `pin ls` / `pin boards`.
    Tested with the real pinboard-mcp binary over stdio.
22. Board folder setting: `~/.config/pinboard/location` (one line), read by `Store::default_root` after
    `$PINBOARD_DIR`; Settings → Board folder writes it (optionally copying boards, existing ones kept) and
    restarts the app. Tested in the real app with temporary XDG folders: restart, copy, `pin path` follows.
23. Sync foundation (#12 step 1): `Board::merge` (per pin / line, newer `updated` wins, ties by content
    so every device picks the same; removals are tombstones in `Board.deleted` (id → ms), pruned with
    `prune_deleted`; name + ai_share by `meta_updated` via `set_name` / `set_ai_share`; duplicate lines
    collapse). Every change stamps `updated` on what it touches (incl. a folder's pins moving along,
    `grow_folder`, kids leaving a removed folder); undo/redo (`put_back`) stamps "now". New ids get a
    random tail (`p15k3x`) so offline devices don't collide; pictures are named `<stem>-<fingerprint>.<ext>`.
    Merge is order-independent and idempotent (tests). Device clocks decide "newer".
24. pinboard-server (#12 step 2): crates/pinboard-server (tiny_http, a thread per request). Board operations
    moved to `pinboard_core::ops` (shared with the Tauri commands; `dispatch` runs them by name; `Caller`
    blocks local file paths on the server). API: /api/ping, /api/login (cookie) + Bearer tokens
    (`pinboard-server token add|list|rm`, SHA-256 hashes in `<data>/.server/tokens.json`), /api/boards,
    /api/boards/:id[/sync] (`Store::sync_in`), DELETE (board tombstones in `.server/deleted-boards.json`,
    410 for old copies), /api/boards/:id/assets/:file, /api/cmd/:name (the web page), /api/changes?since=N
    (long poll; SSE didn't flush through tiny_http). The frontend detects the server via /api/ping
    (`onServer` in api.ts) and shows a login. Container: packaging/server/Containerfile, CI
    .github/workflows/server.yml builds, smoke-tests (packaging/server/smoke-test.sh) and publishes
    ghcr.io/luminoowo/pinboard-server on main. The Claude container can't run containers (no /proc mount),
    so images are only built in CI. Guide: docs/server.md.
13. ~~All dialogs were invisible~~ (7.css hides `.window[role=dialog]` unless it's the URL `:target`, and
    its selector beat `.pb-dialog`): fixed. Link, File, Folder, Edit, Rename, Delete… dialogs show again.
    If the user's installed 0.1.0 build has no dialogs, that's why.

## 10. Setting up the new PC (admin rights)

Assuming Linux Mint / Ubuntu 24.04-like:

```sh
sudo apt install -y build-essential pkg-config git python3 curl file rpm patchelf \
  libgtk-4-dev libgtk-3-dev libwebkit2gtk-4.1-dev librsvg2-dev libxdo-dev libssl-dev
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
curl -fsSL https://deb.nodesource.com/setup_22.x | sudo -E bash - && sudo apt install -y nodejs
sudo apt install -y gh && gh auth login           # for Actions logs, artifacts, releases
git clone https://github.com/LuminoOwO/pinboard-proto && cd pinboard-proto
npm install
cargo test --workspace
npm run chromium                                   # first run: ~1 GB CEF download + Tauri CLI build
```

For Android work: Android Studio (SDK + NDK), JDK 17, `rustup target add aarch64-linux-android
armv7-linux-androideabi x86_64-linux-android`, `export NDK_HOME=...`, then
`npx tauri android init` and `npx tauri android dev` with a phone attached.

Use a throwaway data folder while testing so the user's real boards stay untouched:
`PINBOARD_DIR=/tmp/pb-test npm run chromium`. For screenshots of the browser preview,
`npm run dev` + headless Chrome works; `xdotool` + `import` (ImageMagick) work for the real window.

## 11. Working agreements that held so far

- Ask before pushing to anything other than `main` work branches; `build-check/*` branches are
  fine for CI builds (delete old ones afterwards). Commits end with the Co-Authored-By line.
- Tell the user plainly what was tested and what wasn't.
- Keep the Windows 7 + cork look; new UI should be 7.css components (`.window`, `.title-bar`,
  buttons, `ul[role=menu]`), light and dark both.

# pinboard-proto

A pinboard for picking projects back up: one big cork board in a Windows 7
skin (light and dark), with notes, links, pictures, files and folders pinned
to it, string between them, and folders that fold pins away to free up space.
The `pin` command and Claude (through MCP) can pin and unpin too.

*(Working name. Rust + Tauri 2; Linux runs on Chromium, Windows on WebView2, Android on its WebView.)*

## What's on the board

| Pin | What it does |
|---|---|
| **Note** | Text on paper. Lines starting with `- [ ]` become checkboxes. |
| **Link** | A web address; double-click opens it in your browser. |
| **Picture** | Copied into the board (paste, drop, or the Picture button). |
| **File** | A file on disk (the board keeps its path); opens in its app. |
| **Dir** | A folder on disk; opens in your file manager (Nemo on Mint). |
| **Folder** | A board folder: drag pins into it, then fold it into one card. Lines to pins inside it hang on the folded card. |

Pins added by Claude wait in a **From Claude** tray until you place them, so
they never mess up your layout.

### Using it

- **Move around:** drag empty cork to pan (Space+drag or the middle mouse button pan over pins too), mouse wheel to zoom (Shift+wheel scrolls sideways), pinch on touch screens.
- **Pins:** drag to move (Esc while dragging puts it back), double-click to open or edit, double-click empty cork for a new note, right-click (long-press on phones) for everything else: colour, string, duplicate, take out of folder, remove.
- **String:** drag from one pushpin to another, or use the String button and click two pins. Click a string to label or cut it.
- **Folders:** drop pins onto an open folder window (or a folded folder) to put them in. The ‒ button folds it. Select several pins first (Shift+drag a box, Shift+click) and press Folder to make a folder around them.
- **Paste:** a picture, a web address, a path or plain text (becomes a note). Files and folders dropped from your file manager get pinned where you drop them.
- **Undo:** `Ctrl+Z` / `Ctrl+Y` (or `Ctrl+Shift+Z`) undo and redo everything you do on a board: moves, edits, colours, folders, strings, adding and removing.
- **Keys:** `N` new note, `Enter` open, `F2` edit, `Delete` remove, `Ctrl+D` duplicate, `Ctrl+C`/`Ctrl+X` copy/cut as text,
  `Ctrl+G` folder around the selection, `Ctrl+A` select all, `Tab` next pin, arrow keys move the selection (Shift: further),
  `Home`/`Ctrl+0` show everything, `F` zoom to the selection, `Esc` close/cancel. `?` (or right-click the cork) lists them all.
- **Boards:** the Boards button switches, makes, renames and deletes boards.

## The `pin` command

```sh
pin add note "rewrite dotfiles as stow packages" --color green
pin add note "- [ ] thresholds 75/80\n- [ ] undervolt test" --title "TLP" --in "ThinkPad"
pin add link wiki.archlinux.org/title/TLP --title "TLP wiki"
pin add image ~/Pictures/desk.jpg
pin add file ~/thinkpad/battery-log.csv
pin add dir ~/Projects/pinboard-proto
pin add folder "Homelab rack" p3 p4      # a folder around pins p3 and p4
pin connect "TLP" battery-log --label logs
pin fold "Homelab rack"
pin mv p7 --in "Homelab rack"            # or --out, or --at 400,300
pin ls --tree
pin search undervolt
pin rm p7
pin boards / pin board new "Homelab" / pin -b homelab ls
```

Pins can be named by id (`p12`) or by (part of) their title. `--json` prints
JSON. The app redraws by itself when `pin` changes something.

## Claude

**Step-by-step guide: [docs/connect-ai.md](docs/connect-ai.md)** (Claude Code, Claude Desktop,
other AI apps, what the AI can see, things to try, troubleshooting).

`pinboard-mcp` is an MCP server (stdio). It lets Claude (or any other MCP client)
list and read boards, search pins, pin, unpin, move, connect, make folders and fold them.

**Nothing is shared by default.** An AI assistant only sees boards you share with it:
tick **AI** next to the board in the Boards panel
(`pin board share <board> on|off` in a terminal). On a shared board, a pin's or folder's
right-click menu sets what AI may do with it (a folder's choice covers everything inside):

- *AI can read and change it* (the default)
- *AI can only read it*: it can't be edited, moved, removed or tied with strings
- *Hidden from AI*: as if it weren't there (not listed, not searchable, its strings left out)

The MCP server can't change these settings. Boards Claude creates itself start out shared.

**Claude Code**

```sh
claude mcp add --scope user pinboard -- pinboard-mcp
```

**claude.ai and the Claude apps** (with your boards on `pinboard-server`): add a custom
connector at <https://claude.ai/customize/connectors> with the URL `https://<your server>/mcp` and approve it with a device token
([details](docs/connect-ai.md#claudeai-and-the-claude-apps-connector)).

**Claude Desktop** (`claude_desktop_config.json`):

```json
{ "mcpServers": { "pinboard": { "command": "pinboard-mcp" } } }
```

Use the full path (e.g. `/usr/bin/pinboard-mcp`, `~/.local/bin/pinboard-mcp`,
or `C:\\...\\pinboard-mcp.exe`) if it isn't on your `PATH`.

## On your own server

`pinboard-server` keeps the boards on an always-on machine (a home server or a small VPS, in a
Podman or Docker container) and keeps your devices in sync: in the app, **Settings → Sync with
your server**, enter its address and the device's token. Boards, pictures and deletions sync both
ways, also after being offline (changes made on two devices are merged pin by pin). The server
also serves the board as a web page, so any browser can open it. Setup:
[docs/server.md](docs/server.md).

```sh
podman run -d --name pinboard -p 8787:8787 -v pinboard-data:/data ghcr.io/luminoowo/pinboard-server:latest
podman exec pinboard pinboard-server token add "my phone"
```

## Where boards live

One folder per board, plain JSON plus a folder of pictures, shared by the app,
`pin` and the MCP server:

- Linux: `~/.local/share/pinboard/boards/<board>/board.json`
- Windows: `%APPDATA%\pinboard\boards\<board>\board.json`
- Android: inside the app (no `pin` / Claude there; sync it with your server instead)

To use another folder (a synced one, a git repo), pick it in **Settings → Board folder**
(it can copy your boards there; the choice is saved in `~/.config/pinboard/location`, so
`pin` and the MCP server follow it too). `PINBOARD_DIR` still wins over that. Deleted
boards go to `<data>/trash/`. `pin path` prints the folder in use.

## Install

Running your own `pinboard-server`? It offers the latest builds at `/downloads/` too (fast at home).

Builds are on the [Releases page](https://github.com/LuminoOwO/pinboard-proto/releases) (the `dev`
pre-release is the latest Linux build of `main`); GitHub Actions makes them all:

- **Linux** (`.deb`, `.rpm`, `.tar.gz`; x86_64 and ARM): runs on Chromium, which
  brings its own GPU-accelerated engine (WebKitGTK draws without the GPU on
  NVIDIA + X11). Needs GTK 4.14+: Mint 22 / Ubuntu 24.04+, Debian 13+, Fedora 40+.
  The packages include `pin` and `pinboard-mcp`.
  `sudo apt install ./pinboard_<version>_amd64.deb`, or unpack the tarball and run `./install.sh` (no root).
- **Windows**: `Pinboard_<version>_x64-setup.exe`, plus `pinboard-cli-…-windows-x64.zip` with `pin.exe` and `pinboard-mcp.exe`.
- **Android**: `Pinboard_<version>_android.apk`. Without signing secrets in the
  repo, each build is signed with a one-off key, so updating means uninstalling
  first. To keep one key: add `ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`,
  `ANDROID_KEY_ALIAS` (and `ANDROID_KEY_PASSWORD`) as repository secrets.

To start a build: push a branch named `build-check/<anything>`, or a tag `v0.1.0` for a release.

## Building

```sh
npm install
cargo test --workspace                 # core, pin, MCP server
cargo build --release -p pin-cli -p pinboard-mcp

npm run dev                            # the board in a browser, with sample data (nothing saved)
npm run tauri dev                      # the app on WebKitGTK (fine for quick work)
npm run chromium                       # the app on Chromium, like the packages (Linux)
scripts/build-linux.sh all             # deb, rpm, tarball in release/
```

Linux development files: Debian/Ubuntu/Mint
`sudo apt install build-essential pkg-config libgtk-4-dev libgtk-3-dev libwebkit2gtk-4.1-dev librsvg2-dev libxdo-dev libssl-dev`.

The Chromium build uses Tauri's unreleased CEF runtime, pinned in
`scripts/chromium.py`; `scripts/build-linux.sh` switches the build to it and back.
`--webkit` builds the WebKitGTK version. More in [docs/development.md](docs/development.md)
(how it's built, the data format, checks).

### Layout

```
crates/pinboard-core   boards, pins, folders, lines, the data folder (with file locks)
crates/pin-cli         the `pin` command
crates/pinboard-mcp    the MCP server for Claude
crates/pinboard-server the sync server + web page
crates/pinboard-sync   syncing a board folder with the server (used by the app)
src-tauri/             the app (Tauri 2): commands, picture protocol, folder watcher
src/                   the board (TypeScript + 7.css, no framework)
```

## License

MIT

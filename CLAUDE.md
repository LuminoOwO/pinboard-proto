# pinboard-proto: notes for Claude

Read `docs/HANDOFF.md` first: history, decisions, what's tested and the open list.

- Tauri 2 app (src-tauri) + TypeScript/Vite/7.css board (src) + Rust workspace
  (crates/pinboard-core, crates/pin-cli → `pin`, crates/pinboard-mcp → `pinboard-mcp`).
- The look is fixed: Windows 7 (7.css) around a cork pinwall, light and dark. Every UI
  change needs both themes and should work at phone width (Android).
- Linux builds use Chromium (Tauri's CEF runtime, pinned in scripts/chromium.py), because
  WebKitGTK has no GPU on the user's NVIDIA + X11 PC. Build with `scripts/build-linux.sh`
  or `npm run chromium`; never commit the "applied" Cargo files.
- After changing src-tauri dependencies, refresh `src-tauri/chromium/Cargo.lock`
  (command in docs/HANDOFF.md §7).
- All board changes go through `Store::update` in pinboard-core (lock + atomic write).
  The app, `pin` and the MCP server share one data folder (`$PINBOARD_DIR` overrides it;
  use a temporary one when testing, never the user's real boards).
- Checks before pushing: `cargo test --workspace`, `cargo test --manifest-path src-tauri/Cargo.toml`,
  `npm run build`. CI builds: push a `build-check/<name>` branch or run "Release builds".
- Versions must match in package.json, src-tauri/tauri.conf.json, src-tauri/Cargo.toml and
  the workspace Cargo.toml.

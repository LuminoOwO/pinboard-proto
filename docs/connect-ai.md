# Connecting Claude (or another AI) to your pinboard

## The short version

Pinboard comes with a small helper program called **`pinboard-mcp`**. AI apps like
Claude Code and Claude Desktop can start it in the background and ask it things
like "what's on my board?" or "pin this link". It speaks **MCP** (the Model Context
Protocol), a common language AI apps use to talk to tools on your computer.

It all happens on your computer: the AI app starts `pinboard-mcp`, and that reads
and writes the same board files the Pinboard app uses. Nothing gets uploaded
anywhere by Pinboard itself. (What you show the AI does go to the AI service,
like everything else you tell it.)

**You decide what the AI can see.** No board is shared until you switch it on, and
you can protect single pins or whole folders.

So there are three steps:

1. Install Pinboard (that installs `pinboard-mcp` too).
2. Tell your AI app about `pinboard-mcp` (one command or one config file).
3. In Pinboard, share the boards the AI may use.

---

> **Using claude.ai or the Claude phone app?** Those can't start programs on your computer.
> If your boards are on your own server (`pinboard-server`, see [server.md](server.md)), add it
> as a connector instead: [claude.ai connector](#claudeai-and-the-claude-apps-connector) below.

## 1. Install Pinboard

- **Linux (.deb):** `sudo dpkg -i pinboard_<version>_amd64.deb`. That puts
  `pinboard-mcp` in `/usr/bin`.
- **Linux (tarball):** unpack it and run `./install.sh`. That puts it in
  `~/.local/bin/pinboard-mcp`.
- **Windows:** besides the installer there is a `pinboard-cli-<version>-windows-x64.zip`
  with `pin.exe` and `pinboard-mcp.exe`. Unpack it somewhere permanent, e.g.
  `C:\Users\<you>\pinboard-cli\`.

Check that it's there: in a terminal, `pinboard-mcp --help` should print a short
help text (on Windows use the full path to `pinboard-mcp.exe`).

## 2. Tell your AI app about it

### Claude Code (terminal)

```sh
claude mcp add --scope user pinboard -- pinboard-mcp
```

`--scope user` makes it available in every folder you use Claude Code in (without
it, it only works in the current project). Check it with:

```sh
claude mcp list
```

It should show `pinboard: pinboard-mcp - ✔ Connected`. Inside a Claude Code session,
`/mcp` shows it as well.

If `pinboard-mcp` isn't on your `PATH`, give the full path instead, e.g.
`claude mcp add --scope user pinboard -- /usr/bin/pinboard-mcp`.

### Claude Desktop (Windows, macOS)

Open Claude Desktop → **Settings → Developer → Edit Config**. That opens
`claude_desktop_config.json`. Add Pinboard to it:

```json
{
  "mcpServers": {
    "pinboard": { "command": "C:\\Users\\<you>\\pinboard-cli\\pinboard-mcp.exe" }
  }
}
```

(On macOS use the path where `pinboard-mcp` lives instead.) If the file already has
other servers, add the `"pinboard": { … }` entry next to them inside `"mcpServers"`.
Then quit Claude Desktop completely and start it again. Pinboard's tools show up
under the tools / connectors button in the chat box.

### Other AI apps

Any app that supports **local (stdio) MCP servers** works the same way: the command
to start is `pinboard-mcp`, with no arguments. If your boards live in a special place,
you can pass `PINBOARD_DIR=/path/to/boards` as an environment variable, but normally
it isn't needed: `pinboard-mcp` uses the folder chosen in Pinboard's
**Settings → Board folder**.

> Pinboard currently works with AI apps running **on your computer**. claude.ai in the
> web browser can't start programs on your computer, so it can't use `pinboard-mcp` yet.

### claude.ai and the Claude apps (connector)

With your boards on `pinboard-server`, Claude on the web, on your phone and in Claude Desktop
can reach them like the GitHub connector, without anything running on your computer:

1. Open **<https://claude.ai/customize/connectors>** (in Claude Desktop and the apps it's
   **Customize → Connectors**; it's not under Settings) → **+ Add** → **Add custom connector**.
2. URL: your server's address plus `/mcp`, for example `https://pinboard.example.com/mcp`
   (the web page's ⚙ Settings shows yours) → **Continue**. Check the name (`Pinboard`).
3. Sign-in method: **OAuth** → **Automatic registration (DCR)** (not "Claude's OAuth client
   (CIMD)", which Pinboard doesn't offer; no client ID or secret needed) → **Add**.
   *Or* **API key** with a device token made for Claude (`pinboard-server token add "claude"`),
   sent as **Authorization: Bearer**: simpler, but that token could also use the sync API
   (all boards, including unshared ones), while the OAuth token only works for `/mcp`.
4. **Connect.** A Pinboard page opens: paste one of your device tokens (or nothing, if that
   browser is logged in to the Pinboard web page) and click **Allow**.
   A token just for this is tidy: `pinboard-server token add "claude"`.
5. In a chat: **+** (lower left) → **Connectors** → switch Pinboard on, and ask away.

The server must be reachable from the internet over HTTPS on the normal port 443 (claude.ai
connects from Anthropic's servers, and doesn't accept addresses with another port).

**"Couldn't register with Pinboard's sign-in service"?** Then claude.ai's requests most likely
never reached Pinboard. Check with `pinboard-server` logs (`podman logs pinboard | grep connector`
shows every OAuth and `/mcp` request): no `POST /oauth/register` line means something in front
of it blocked them. Usual suspects behind Cloudflare: a **geoblock** (Anthropic's servers are in
the US): add `and http.host ne "pinboard.example.com"` to that rule; **Browser Integrity Check**
or bot rules; AI crawler blocking. Exempting just the Pinboard hostname is safe, every request
needs a token anyway.

The same sharing rules apply as below: only shared boards, read-only and hidden pins stay
that way, new pins wait in the From Claude tray. Pictures can only be pinned by their web
address there (the server never reads files from its own disk for the AI).

On the server, `pinboard-server ai list` shows connected AI apps and
`pinboard-server ai rm <id>` (or `all`) disconnects them.

Other MCP clients that support remote servers with OAuth work the same way. Clients that only
take a fixed header can use a device token: `Authorization: Bearer pb_…` with the same URL, e.g.
`claude mcp add --transport http pinboard https://pinboard.example.com/mcp --header "Authorization: Bearer pb_…"`.

## 3. Choose what the AI may see

Out of the box the AI sees **nothing**. In Pinboard:

- **Share a board:** open the **Boards** panel and tick **AI** next to the board. Untick it
  to stop sharing.
- **Protect a pin or folder** on a shared board: right-click it → **AI access**:
  - **AI can read and change it**: the normal setting.
  - **AI can only read it**: the AI can look, but not edit, move, remove or tie strings
    to it. Shows a small lock.
  - **Hidden from AI**: the AI can't see or find it at all, and strings to it aren't
    shown either. Shows a crossed-out eye.

  A folder's setting covers everything inside it.

The same from a terminal: `pin board share "My board" on` and
`pin edit "Tax papers" --ai hidden` (or `read-only`, `open`). `pin boards` and `pin ls`
show what is shared and protected.

The AI can't change any of these settings itself. One exception for convenience: a
board the AI **creates** is shared from the start (you can switch it off).

## Things to try

Once it's connected and a board is shared, just ask in plain words:

- "What's on my *Project ideas* board?"
- "Pin this link to my Homelab board: https://wiki.archlinux.org/title/Wake-on-LAN"
- "Make a folder *Car* around the pins about the car and connect it to *Budget*."
- "Search my boards for anything about batteries."
- "Make a new board *Trip planning* with a checklist note for packing."

New pins from the AI wait in the board's **From Claude** tray (the orange button at the
top) until you place them, so it never messes up your layout. Changes appear in the
app right away; every change you make in the app can be undone with Ctrl+Z.

## If it doesn't work

| What you see | What to do |
|---|---|
| `claude mcp list` says *Failed to connect* | Run `pinboard-mcp --help` in a terminal. If that fails, use the full path to it in the `claude mcp add` command. |
| The AI says no boards are shared | Click **AI** next to the board name in Pinboard. |
| The AI says *read-only* or can't find a pin | It's protected or hidden: right-click it in Pinboard → **AI access**. |
| The AI sees other boards than the app | The app and the AI use different board folders: compare **Settings → Board folder** with `pin path`, and check whether `PINBOARD_DIR` is set somewhere. |
| Claude Desktop shows no Pinboard tools | Check the JSON (commas, `\\` in Windows paths), then quit Claude Desktop completely and restart it. |

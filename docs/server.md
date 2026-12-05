# Pinboard on your own server

`pinboard-server` keeps your boards on a computer that's always on (a home server, a small
VPS) and syncs them with your devices. It also serves the board as a web page, so any browser
can open it, with no app installed.

It runs in a container. These steps use **Podman** on Debian; Docker works the same way
(replace `podman` with `docker`).

> Status: the server, the web page, syncing the desktop and Android apps, and the claude.ai
> connector work (issue #12).

It listens on port 8787 inside the container. If that port is taken on your server, publish
another one, e.g. `-p 8790:8787` (`PublishPort=8790:8787` in the Quadlet file).

## 1. Get the image

**Pull it** (built and tested by GitHub Actions on every change to `main`, x86_64):

```sh
podman pull ghcr.io/luminoowo/pinboard-server:latest
```

**Or build it on the server:**

```sh
git clone https://github.com/LuminoOwO/pinboard-proto && cd pinboard-proto
podman build -t pinboard-server -f packaging/server/Containerfile .
```

## 2. Run it

```sh
podman run -d --name pinboard --restart=always \
  -p 127.0.0.1:8787:8787 \
  -v pinboard-data:/data \
  ghcr.io/luminoowo/pinboard-server:latest
```

- Boards live in the volume `pinboard-data` (`/data` inside: the same folder layout as on a
  desktop, one `board.json` per board).
- `127.0.0.1:8787` keeps it reachable only from the server itself; a tunnel or reverse proxy
  makes it public over HTTPS (step 5 in #12). Use `-p 8787:8787` to reach it from your home
  network directly.

### As a systemd service (Quadlet)

Rootless Podman can run it as a user service. Save this as
`~/.config/containers/systemd/pinboard.container`:

```ini
[Unit]
Description=Pinboard server

[Container]
Image=ghcr.io/luminoowo/pinboard-server:latest
ContainerName=pinboard
Volume=pinboard-data:/data
PublishPort=127.0.0.1:8787:8787
AutoUpdate=registry

[Service]
Restart=always

[Install]
WantedBy=default.target
```

Then:

```sh
systemctl --user daemon-reload
systemctl --user start pinboard
loginctl enable-linger "$USER"     # keep it running when you're logged out
```

`podman auto-update` (or the `podman-auto-update.timer`) pulls new images when they're published.

## 3. Make device tokens

Every device and browser logs in with its own token. Make them on the server:

```sh
podman exec pinboard pinboard-server token add "main PC"
podman exec pinboard pinboard-server token add "laptop"
podman exec pinboard pinboard-server token add "phone"
podman exec pinboard pinboard-server token list
podman exec pinboard pinboard-server token rm "phone"     # e.g. a lost phone
podman exec pinboard pinboard-server ai list              # AI apps connected over OAuth
podman exec pinboard pinboard-server ai rm all            # disconnect them
```

A token is shown only once; only its hash is stored. Open `http://<server>:8787/`, paste a token,
and you're in. The browser remembers the login (a cookie) until you log out (⚙ Settings).

## 4. Connect your devices

In the Pinboard app on each computer and phone: **⚙ Settings → Sync with your server**, enter the
server's address (e.g. `pinboard.example.com`; `https://` is added) and that device's token, then
**Connect**. From then on:

- Every change is sent within a few seconds, and changes from other devices arrive within about a
  second while the app is open (it listens to the server).
- **Offline is fine:** keep working; everything is sent when the server is reachable again. If two
  devices changed the same pin meanwhile, the newer change wins; different pins are simply merged.
- Boards that exist on both sides when you connect are merged, not replaced.
- Pictures sync too. File and folder pins point to paths on the computer that pinned them, so they
  only open there.
- Deleting a board deletes it everywhere (each device moves it to its own trash folder, so it can
  be recovered by hand).
- A dot on the ⚙ button shows the state: green synced, blue syncing, grey offline, amber a problem
  (hover it, or open Settings, for details). **Stop syncing** keeps the boards on the device and on
  the server.

### Connect claude.ai

claude.ai can use the boards you share with AI, as a connector: <https://claude.ai/customize/connectors> → + Add → Add custom connector → `https://<your server>/mcp` (OAuth, automatic registration), then approve with a device token. Details:
[connect-ai.md](connect-ai.md#claudeai-and-the-claude-apps-connector). It needs the server
reachable over HTTPS from the internet (next section). If the address the server sees differs
from the public one (an unusual proxy), set `PINBOARD_PUBLIC_URL=https://pinboard.example.com`.

### Get the apps from your server

The server mirrors the app builds (the `dev` pre-release of this repository) and offers them at
**`/downloads/`**, e.g. `https://pinboard.example.com/downloads/` or, at home and fastest,
`http://<server's LAN address>:8790/downloads/`. No login needed (they're public builds). It
checks GitHub every 30 minutes; a new build appears once it's fully downloaded. Settings:
`PINBOARD_DOWNLOADS=off` switches it off, `PINBOARD_RELEASES_REPO` / `PINBOARD_RELEASES_TAG`
pick another repository or release. The files are kept in `<data>/.server/downloads`.

## 5. Reach it from anywhere (HTTPS)

Keep the port private and put HTTPS in front. Two easy ways:

- **Cloudflare Tunnel** (needs a domain on Cloudflare): in Zero Trust → Networks → Tunnels, pick or
  create a tunnel running on the server, add a *Public hostname* such as `pinboard.example.com`
  with the service `HTTP` → `127.0.0.1:8787` (or the port you published). Use `127.0.0.1`, not
  `localhost`: cloudflared may try IPv6 (`::1`) first, which rootless Podman doesn't forward (502).
  No slash at the end; Cloudflare refuses it.
- **Tailscale** (no domain): `tailscale serve --bg 8787` makes it reachable at
  `https://<server>.<tailnet>.ts.net` for your own devices; `tailscale funnel` makes it public.

Every request still needs a device token, wherever it comes from.

## 6. Good to know

- **Live:** changes from other devices and tabs show up on their own (within about a second).
- **On the web page** there are no file pins from your computer and no video conversion: those
  need the desktop app. Links open in a new tab.
- **The `pin` command** is in the image too: `podman exec pinboard pin boards`,
  `podman exec pinboard pin -b "Ideas" ls`.
- **Backups:** copy the volume (`podman volume export pinboard-data > pinboard-backup.tar`), or
  back up `/data` from inside the container.
- **Checking a server:** `packaging/server/smoke-test.sh <url> <token>` runs the same checks CI does.

// The Settings window (per computer). For now: converting videos the app can't play with ffmpeg,
// and the cache of those conversions.

import { api, onServer, serverDevice, serverLogout, type CacheInfo, type Settings } from "./api";
import { esc, h, toast } from "./ui";

const size = (b: number) => (b >= 1024 ** 3 ? `${(b / 1024 ** 3).toFixed(1)} GB` : `${Math.round(b / 1024 ** 2)} MB`);

/** As the web page of pinboard-server: who is logged in, and logging out. */
function serverSettings() {
  const shade = h("div", { class: "shade" });
  const win = h("div", { id: "settings", class: "window active pb-dialog", role: "dialog", "aria-label": "Settings" });
  win.innerHTML = `
    <div class="title-bar"><div class="title-bar-text">Settings</div>
      <div class="title-bar-controls"><button aria-label="Close" data-x></button></div></div>
    <div class="window-body has-space">
      <fieldset>
        <legend>Pinboard on your server</legend>
        <p>This browser is logged in${serverDevice ? ` with the token <b>${esc(serverDevice)}</b>` : ""}. Your boards are kept on the
          server and sync with your devices.</p>
        <p class="set-hint">The board folder and video conversion are set in the desktop app.</p>
        <div class="set-cache"><span></span><button id="s-logout">Log out</button></div>
      </fieldset>
      <section class="dlg-buttons"><button class="default" data-x>Close</button></section>
    </div>`;
  const close = () => {
    shade.remove();
    win.remove();
  };
  win.querySelectorAll("[data-x]").forEach((b) => b.addEventListener("click", close));
  win.querySelector("#s-logout")!.addEventListener("click", async () => {
    await serverLogout();
    location.reload();
  });
  win.addEventListener("keydown", (e) => {
    e.stopPropagation();
    if (e.key === "Escape") close();
  });
  shade.addEventListener("pointerdown", close);
  document.body.append(shade, win);
}

export async function openSettings(onSaved: (s: Settings) => void) {
  document.getElementById("settings")?.remove();
  if (onServer) return serverSettings();
  let s: Settings, info: CacheInfo, loc: Awaited<ReturnType<typeof api.getLocation>>;
  try {
    [s, info, loc] = await Promise.all([api.getSettings(), api.videoInfo(), api.getLocation()]);
  } catch (e) {
    return toast(String(e), "error");
  }
  const v = s.video;
  const gb = v.max_mb >= 1024 && v.max_mb % 1024 === 0;

  const shade = h("div", { class: "shade" });
  const win = h("div", { id: "settings", class: "window active pb-dialog wide", role: "dialog", "aria-label": "Settings" });
  win.innerHTML = `
    <div class="title-bar"><div class="title-bar-text">Settings</div>
      <div class="title-bar-controls"><button aria-label="Close" data-x></button></div></div>
    <div class="window-body has-space">
      <fieldset>
        <legend>Board folder</legend>
        <p class="set-hint">Where your boards are saved: one <code>board.json</code> per board plus its pictures. The app,
          the <code>pin</code> command and the MCP server for AI assistants all use this folder.</p>
        <p class="set-cur">Now: <code>${esc(loc.current)}</code>${loc.chosen ? "" : " (the default)"}</p>
        ${loc.env
          ? `<p class="set-ff missing">The PINBOARD_DIR environment variable is set, so it decides the folder and this setting is ignored.</p>`
          : `<div class="field-row-stacked"><label for="s-loc">Use this folder instead</label>
              <input id="s-loc" value="${esc(loc.chosen ?? "")}" placeholder="${esc(loc.system)}"/></div>
            <div class="field-row"><input type="checkbox" id="s-loc-copy" checked/><label for="s-loc-copy">Copy my boards there (boards already there are kept)</label></div>
            <div class="set-cache"><span>Pinboard restarts to switch folders.</span><button id="s-loc-set">Switch folder</button>${loc.chosen ? `<button id="s-loc-reset">Back to the default</button>` : ""}</div>`}
      </fieldset>
      <fieldset>
        <legend>Videos that can't play here</legend>
        <p class="set-hint">Many .mp4 files use codecs (H.264, AAC) the Linux app can't play. Pinboard can convert
          them to WebM with <b>ffmpeg</b> and keep the copies in a cache.</p>
        <div class="field-row"><input type="checkbox" id="s-tc" ${v.transcode ? "checked" : ""}/><label for="s-tc">Convert them with ffmpeg</label></div>
        <p class="set-ff ${info.ffmpeg ? "ok" : "missing"}">${info.ffmpeg
          ? `✓ ${esc(info.ffmpeg)}`
          : `✗ ffmpeg wasn't found. Install it (Mint / Ubuntu: <code>sudo apt install ffmpeg</code>) or enter where it is below.`}</p>
        <div class="set-sub">
          <div class="field-row-stacked"><label for="s-when">When to convert</label>
            <select id="s-when">
              <option value="button" ${v.when === "button" ? "selected" : ""}>Only when I press "Convert"</option>
              <option value="play" ${v.when === "play" ? "selected" : ""}>When I play the video</option>
              <option value="background" ${v.when === "background" ? "selected" : ""}>Right away, in the background</option>
            </select></div>
          <div class="field-row"><label for="s-days">Keep a conversion</label>
            <input type="number" id="s-days" min="0" max="3650" value="${v.keep_days}"/><span>days after it was last played (0: forever)</span></div>
          <div class="field-row"><label for="s-size">Cache size up to</label>
            <input type="number" id="s-size" min="0" step="${gb ? "0.5" : "100"}" value="${gb ? v.max_mb / 1024 : v.max_mb}"/>
            <select id="s-unit" aria-label="Unit"><option ${gb ? "" : "selected"}>MB</option><option ${gb ? "selected" : ""}>GB</option></select>
            <span>(0: no limit; the least recently played go first)</span></div>
          <div class="field-row-stacked"><label for="s-dir">Cache folder</label>
            <input id="s-dir" value="${esc(v.cache_dir)}" placeholder="${esc(info.default_cache_dir)}"/></div>
          <div class="field-row-stacked"><label for="s-ff">ffmpeg program</label>
            <input id="s-ff" value="${esc(v.ffmpeg)}" placeholder="ffmpeg (found through PATH)"/></div>
          <div class="set-cache"><span id="s-usage"></span><button id="s-open">Open folder</button><button id="s-clear">Clear cache</button></div>
        </div>
      </fieldset>
      <section class="dlg-buttons"><button class="default" data-ok>Save</button><button data-x>Cancel</button></section>
    </div>`;
  const $ = <T extends HTMLElement>(id: string) => win.querySelector<T>(`#${id}`)!;
  const usage = (i: CacheInfo) =>
    ($("s-usage").textContent = `${i.files} converted video${i.files === 1 ? "" : "s"}, ${size(i.bytes)} in ${i.cache_dir}`);
  usage(info);
  const sync = () => win.querySelector<HTMLElement>(".set-sub")!.classList.toggle("off", !$<HTMLInputElement>("s-tc").checked);
  sync();
  $("s-tc").addEventListener("change", sync);
  $("s-unit").addEventListener("change", () => {
    const n = $<HTMLInputElement>("s-size");
    const gbNow = $<HTMLSelectElement>("s-unit").value === "GB";
    n.value = String(gbNow ? Math.round((Number(n.value) / 1024) * 2) / 2 : Math.round(Number(n.value) * 1024));
    n.step = gbNow ? "0.5" : "100";
  });
  $("s-open").addEventListener("click", () => api.videoCacheOpen().catch((e) => toast(String(e), "error")));
  $("s-clear").addEventListener("click", async () => {
    try {
      const n = await api.videoCacheClear();
      toast(n ? `Removed ${n} converted video${n === 1 ? "" : "s"}` : "The cache was already empty");
      usage(await api.videoInfo());
    } catch (e) {
      toast(String(e), "error");
    }
  });

  const close = () => {
    shade.remove();
    win.remove();
  };
  const switchTo = async (dir: string | null) => {
    if (dir !== null && !dir.trim()) return toast("Type the folder to use first", "error");
    const copy = win.querySelector<HTMLInputElement>("#s-loc-copy")?.checked ?? false;
    try {
      toast("Switching folders, Pinboard restarts…");
      await api.setLocation(dir === null ? null : dir.trim(), copy);
    } catch (e) {
      toast(String(e), "error");
    }
  };
  win.querySelector("#s-loc-set")?.addEventListener("click", () => switchTo(win.querySelector<HTMLInputElement>("#s-loc")!.value));
  win.querySelector("#s-loc-reset")?.addEventListener("click", () => switchTo(null));
  const save = async () => {
    const amount = Math.max(0, Number($<HTMLInputElement>("s-size").value) || 0);
    const next: Settings = {
      ...s,
      video: {
        transcode: $<HTMLInputElement>("s-tc").checked,
        when: $<HTMLSelectElement>("s-when").value as Settings["video"]["when"],
        keep_days: Math.max(0, Math.round(Number($<HTMLInputElement>("s-days").value) || 0)),
        max_mb: Math.round($<HTMLSelectElement>("s-unit").value === "GB" ? amount * 1024 : amount),
        cache_dir: $<HTMLInputElement>("s-dir").value.trim(),
        ffmpeg: $<HTMLInputElement>("s-ff").value.trim(),
      },
    };
    try {
      await api.setSettings(next);
      close();
      onSaved(next);
      toast("Settings saved");
    } catch (e) {
      toast(String(e), "error");
    }
  };
  win.querySelectorAll("[data-x]").forEach((b) => b.addEventListener("click", close));
  win.querySelector("[data-ok]")!.addEventListener("click", save);
  win.addEventListener("keydown", (e) => {
    e.stopPropagation();
    if (e.key === "Escape") close();
    if (e.key === "Enter" && !(e.target instanceof HTMLSelectElement) && !(e.target instanceof HTMLButtonElement)) {
      e.preventDefault();
      save();
    }
  });
  shade.addEventListener("pointerdown", close);
  document.body.append(shade, win);
  $("s-tc").focus();
}

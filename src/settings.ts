// The Settings window (per computer). For now: converting videos the app can't play with ffmpeg,
// and the cache of those conversions.

import { api, type CacheInfo, type Settings } from "./api";
import { esc, h, toast } from "./ui";

const size = (b: number) => (b >= 1024 ** 3 ? `${(b / 1024 ** 3).toFixed(1)} GB` : `${Math.round(b / 1024 ** 2)} MB`);

export async function openSettings(onSaved: (s: Settings) => void) {
  document.getElementById("settings")?.remove();
  let s: Settings, info: CacheInfo;
  try {
    [s, info] = await Promise.all([api.getSettings(), api.videoInfo()]);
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

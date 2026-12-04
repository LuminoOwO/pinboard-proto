// Windows 7 style dialogs, menus and balloons (on top of 7.css).

export function esc(s: string | undefined | null): string {
  return (s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]!);
}

export function h<K extends keyof HTMLElementTagNameMap>(tag: K, attrs: Record<string, string> = {}, html = ""): HTMLElementTagNameMap[K] {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, v);
  if (html) el.innerHTML = html;
  return el;
}

export interface Field {
  name: string;
  label: string;
  value?: string;
  type?: "text" | "textarea" | "url";
  placeholder?: string;
}

let openDialog: HTMLElement | null = null;

/** A small modal window; resolves with the field values, or null when cancelled. */
/** `opts.cancel: false` leaves out the Cancel button (info windows); `opts.wide` for tables. */
export function dialog(title: string, fields: Field[], ok = "OK", extra?: string, opts: { cancel?: boolean; wide?: boolean } = {}): Promise<Record<string, string> | null> {
  closeDialog();
  return new Promise((resolve) => {
    const shade = h("div", { class: "shade" });
    const win = h("div", { class: `window active pb-dialog${opts.wide ? " wide" : ""}`, role: "dialog", "aria-label": title });
    const id = (n: string) => `dlg-${n}`;
    win.innerHTML = `
      <div class="title-bar"><div class="title-bar-text">${esc(title)}</div>
        <div class="title-bar-controls"><button aria-label="Close" data-x></button></div></div>
      <div class="window-body has-space">
        ${extra ? `<div class="dlg-extra">${extra}</div>` : ""}
        ${fields
          .map((f) =>
            f.type === "textarea"
              ? `<div class="field"><label for="${id(f.name)}">${esc(f.label)}</label><textarea id="${id(f.name)}" rows="6" placeholder="${esc(f.placeholder)}">${esc(f.value)}</textarea></div>`
              : `<div class="field"><label for="${id(f.name)}">${esc(f.label)}</label><input id="${id(f.name)}" type="${f.type ?? "text"}" value="${esc(f.value)}" placeholder="${esc(f.placeholder)}" /></div>`,
          )
          .join("")}
        <section class="dlg-buttons"><button class="default" data-ok>${esc(ok)}</button>${opts.cancel === false ? "" : "<button data-x>Cancel</button>"}</section>
      </div>`;
    const done = (v: Record<string, string> | null) => {
      shade.remove();
      win.remove();
      openDialog = null;
      resolve(v);
    };
    const submit = () => {
      const out: Record<string, string> = {};
      for (const f of fields) out[f.name] = (win.querySelector(`#${id(f.name)}`) as HTMLInputElement).value;
      done(out);
    };
    win.querySelectorAll("[data-x]").forEach((b) => b.addEventListener("click", () => done(null)));
    win.querySelector("[data-ok]")!.addEventListener("click", submit);
    win.addEventListener("keydown", (e) => {
      e.stopPropagation();
      if (e.key === "Escape") done(null);
      if (e.key === "Enter" && (!(e.target instanceof HTMLTextAreaElement) || e.ctrlKey || e.metaKey)) {
        e.preventDefault();
        submit();
      }
    });
    shade.addEventListener("pointerdown", () => done(null));
    document.body.append(shade, win);
    openDialog = win;
    const first = win.querySelector("input, textarea") as HTMLInputElement | null;
    (first ?? (win.querySelector("[data-ok]") as HTMLElement)).focus();
    first?.select?.();
  });
}

export function closeDialog() {
  openDialog?.querySelector<HTMLElement>("[data-x]")?.click();
}

export function confirmBox(title: string, text: string, ok = "OK"): Promise<boolean> {
  return dialog(title, [], ok, esc(text)).then((v) => v !== null);
}

export interface MenuItem {
  label?: string;
  /** Keyboard shortcut shown on the right, e.g. "Ctrl+Z". */
  hint?: string;
  icon?: string;
  run?: () => void;
  disabled?: boolean;
  divider?: boolean;
  html?: string; // custom row (colour swatches)
}

let menuEl: HTMLElement | null = null;

export function closeMenu() {
  menuEl?.remove();
  menuEl = null;
}

/** A Windows 7 context menu at screen position x, y. */
export function menu(x: number, y: number, items: MenuItem[]) {
  closeMenu();
  const ul = h("ul", { role: "menu", class: "pb-menu can-hover" });
  for (const it of items) {
    if (it.divider) {
      ul.append(h("li", { role: "separator", class: "divider" }));
      continue;
    }
    const li = h("li", { role: "menuitem" });
    if (it.html) li.innerHTML = `<div class="mi-custom">${it.html}</div>`;
    else {
      li.innerHTML = `<button ${it.disabled ? "disabled" : ""}><span class="mi-icon">${it.icon ?? ""}</span><span class="mi-label">${esc(it.label)}</span>${it.hint ? `<span class="mi-hint">${esc(it.hint)}</span>` : ""}</button>`;
    }
    if (!it.html && it.run && !it.disabled) {
      li.querySelector("button")!.addEventListener("click", () => {
        closeMenu();
        it.run!();
      });
    }
    ul.append(li);
  }
  document.body.append(ul);
  const r = ul.getBoundingClientRect();
  ul.style.left = `${Math.min(x, innerWidth - r.width - 4)}px`;
  ul.style.top = `${Math.min(y, innerHeight - r.height - 4)}px`;
  menuEl = ul;
  return ul;
}

let toastTimer = 0;
/** A balloon tip at the bottom of the window. */
export function toast(text: string, kind: "info" | "error" = "info", action?: { label: string; run: () => void }) {
  let el = document.getElementById("toast");
  if (!el) {
    el = h("div", { id: "toast", role: "status" });
    document.body.append(el);
  }
  el.className = `balloon ${kind}`;
  el.innerHTML = `<span>${esc(text)}</span>`;
  if (action) {
    const b = h("button", {}, esc(action.label));
    b.addEventListener("click", () => {
      action.run();
      el!.classList.remove("show");
    });
    el.append(b);
  }
  el.classList.add("show");
  clearTimeout(toastTimer);
  toastTimer = window.setTimeout(() => el!.classList.remove("show"), action ? 7000 : 3500);
}

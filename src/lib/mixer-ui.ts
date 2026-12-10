// Painel de volume do popup: o volume geral e, aberto, o de cada app.
import { t } from "./i18n";
import { getMixer, getVolume, setAppVolume, setVolume, toggleAppMute, toggleMute, volumeExpand, type AppVolume, type Volume } from "./ipc";

const $ = (id: string) => document.getElementById(id)!;
/** De quanto em quanto tempo o painel relê os volumes enquanto está na tela. */
const REFRESH_MS = 300;

export function initMixer() {
  const card = $("volcard");
  const level = $("vl-level") as HTMLInputElement;
  const list = $("vl-apps");
  const expand = $("vl-expand");
  let open = false;
  let timer: number | undefined;
  /** Controle sendo arrastado: não é sobrescrito pela releitura. */
  let held: HTMLInputElement | null = null;

  const run = (fn: () => Promise<unknown>) => void fn().catch((e) => console.warn(e));
  const paintSlider = (input: HTMLInputElement, value: number) => {
    if (input !== held) input.value = String(value);
    input.style.setProperty("--v", `${input.value}%`);
  };

  function paintMaster(v: Volume) {
    const n = Math.round(v.level * 100);
    paintSlider(level, n);
    $("vl-pct").textContent = level.value;
    card.toggleAttribute("data-muted", v.muted || n === 0);
    $("vl-mute").setAttribute("aria-label", t(v.muted ? "Ativar o som" : "Silenciar"));
  }

  function row(app: AppVolume): HTMLLIElement {
    const li = document.createElement("li");
    li.dataset.id = app.id;
    const name = app.name || t("Sons do sistema");
    const mute = document.createElement("button");
    mute.type = "button";
    mute.className = "vl-app";
    mute.textContent = app.name ? app.name.slice(0, 1).toUpperCase() : "♪";
    mute.setAttribute("aria-label", `${t("Silenciar")}: ${name}`);
    mute.addEventListener("click", () => run(async () => {
      await toggleAppMute(app.id);
      await refresh();
    }));
    const label = document.createElement("span");
    label.className = "vl-name";
    label.textContent = name;
    label.title = name;
    const input = document.createElement("input");
    input.type = "range";
    input.min = "0";
    input.max = "100";
    input.setAttribute("aria-label", `${t("Volume")}: ${name}`);
    const pct = document.createElement("output");
    input.addEventListener("input", () => {
      paintSlider(input, Number(input.value));
      pct.textContent = input.value;
      run(() => setAppVolume(app.id, Number(input.value) / 100));
    });
    li.append(mute, label, input, pct);
    return li;
  }

  /** Atualiza as linhas no lugar (recriar a cada leitura soltaria o controle da mão). */
  function paintApps(apps: AppVolume[]) {
    const rows = new Map([...list.querySelectorAll<HTMLLIElement>("li[data-id]")].map((li) => [li.dataset.id!, li]));
    list.querySelector(".vl-empty")?.remove();
    for (const app of apps) {
      const li = rows.get(app.id) ?? row(app);
      rows.delete(app.id);
      if (!li.isConnected) list.append(li);
      li.toggleAttribute("data-active", app.active && !app.muted);
      li.toggleAttribute("data-muted", app.muted);
      const input = li.querySelector("input")!;
      paintSlider(input, Math.round(app.level * 100));
      li.querySelector("output")!.textContent = input.value;
    }
    rows.forEach((li) => li.remove());
    if (!apps.length) {
      const li = document.createElement("li");
      li.className = "vl-empty";
      li.textContent = t("Nenhum app tocando");
      list.append(li);
    }
  }

  async function refresh() {
    const v = await getVolume();
    if (v) paintMaster(v);
    if (open) paintApps(await getMixer());
  }

  level.addEventListener("input", () => {
    level.style.setProperty("--v", `${level.value}%`);
    $("vl-pct").textContent = level.value;
    run(() => setVolume(Number(level.value) / 100));
  });
  $("vl-mute").addEventListener("click", () => run(async () => {
    await toggleMute();
    await refresh();
  }));
  expand.addEventListener("click", () => run(() => volumeExpand(!open)));
  card.addEventListener("pointerdown", (e) => {
    if (e.target instanceof HTMLInputElement) held = e.target;
  });
  addEventListener("pointerup", () => (held = null));

  return {
    /** O Rust mandou mostrar o volume, com o mixer aberto ou fechado. */
    show(expanded: boolean, accent?: string) {
      open = expanded;
      expand.setAttribute("aria-expanded", String(open));
      list.hidden = !open;
      if (accent) card.style.setProperty("--sys", accent);
      run(refresh);
    },
    /** Relê os volumes só enquanto o painel está na tela. */
    watch(on: boolean) {
      window.clearInterval(timer);
      timer = on ? window.setInterval(() => run(refresh), REFRESH_MS) : undefined;
    },
  };
}

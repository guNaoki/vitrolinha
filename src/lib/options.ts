// Tela de opções do painel: o menu da bandeja desenhado com a cara do app. O Rust manda o menu como
// dados (tray.rs `model`) e cada clique volta pelo mesmo caminho do menu da bandeja; a tela só
// redesenha o estado novo. Nada fica guardado aqui, só quais seções estão abertas.
//
// Organização (princípios de UX para telas de configuração): opções agrupadas por função, em
// seções que abrem e fecham (revelação progressiva: só o grupo em uso fica aberto, os outros
// mostram o valor atual no título); ligar/desligar em interruptores, escolha entre poucas
// opções em botões marcáveis; rótulo curto com a explicação numa segunda linha discreta; o que
// se usa mais fica no topo e o que é raro ou destrutivo (logs, sair) fica no pé.
import { getMenu, menuClick, type MenuEntry } from "./ipc";
import { t } from "./i18n";
import { previewAccent } from "./accent";
import { ColorWheel } from "./wheel";
import { getLook, setLook } from "./ipc";
import { paintLook } from "./look";
import { glyphFor, langBadge } from "./glyphs";

type Sub = Extract<MenuEntry, { kind: "sub" }>;
type Check = Extract<MenuEntry, { kind: "check" }>;
type Item = Extract<MenuEntry, { kind: "item" }>;
type Real = Exclude<MenuEntry, { kind: "separator" }>;

/** Item do menu da bandeja que abre a janela de configurações: não é uma opção, fica fora das seções. */
export const SETTINGS_ID = "settings";

/** Ícone do título de alguns grupos (id do grupo → id do ícone). */
const GROUP_ICON: Record<string, string> = { "popup-menu": "popup", "panel-menu": "panel", visualizer: "visualizer", shelf: "history" };

/** Seções por função, na ordem de uso. `ids` são os ids do menu (ver tray.rs). */
const SECTIONS: { id: string; title: string; ids: string[] }[] = [
  { id: "play", title: "Reprodução", ids: ["sources", "ignored", "music-volume", "sleep"] },
  { id: "disc", title: "Disco e som", ids: ["fx", "vinyl-rpm", "vinyl-crackle"] },
  { id: "look", title: "Visual e conteúdo", ids: ["accent", "lyrics", "hd-cover"] },
  { id: "windows", title: "Janelas", ids: ["panel-menu", "popup-menu", "lockkeys", "volume-flyout", "visualizer"] },
  { id: "links", title: "Integrações", ids: ["discord", "discord-presence", "overlay", "shortcuts"] },
  { id: "general", title: "Geral", ids: ["autostart", "hide-fullscreen", "hide-tray", "language", "shelf", "logs", "quit"] },
];

/** "Letras sincronizadas (consulta lrclib.net)" → ["Letras sincronizadas", "consulta lrclib.net"]. */
function splitHint(label: string): [string, string] {
  const m = /^(.*?)\s*\((.*)\)\s*$/.exec(label);
  return m && m[1] ? [m[1], m[2]] : [label, ""];
}

export type SectionData = { id: string; title: string; entries: Real[] };

/** Agrupa o menu (vindo do Rust) nas seções por função; o que não tem seção vai para "Outros". */
export function sectionsOf(model: MenuEntry[]): SectionData[] {
  // Grupo que só tem grupos dentro (ex.: Vinil → Rotação, Som) é desfeito: cada um vai para a
  // seção certa.
  const flat = model.flatMap((e) => (e.kind === "sub" && e.children.every((c) => c.kind === "sub") ? e.children : [e]));
  const byId = new Map<string, Real>();
  for (const e of flat) if (e.kind !== "separator" && e.id !== SETTINGS_ID) byId.set(e.id, e);

  const used = new Set<string>();
  const out: SectionData[] = [];
  for (const s of SECTIONS) {
    const entries = s.ids.map((id) => byId.get(id)).filter((e): e is Real => !!e);
    entries.forEach((e) => used.add(e.id));
    if (entries.length) out.push({ id: s.id, title: t(s.title), entries });
  }
  // Opção nova que ainda não tem seção não some: vai para "Outros".
  const rest = [...byId.values()].filter((e) => !used.has(e.id));
  if (rest.length) out.push({ id: "other", title: t("Outros"), entries: rest });
  return out;
}

/** Desenha as opções (interruptores, botões marcáveis, cor, sliders). Cada clique volta por `click`. */
export class OptionsKit {
  constructor(private readonly click: (id: string) => void | Promise<void>) {}

  /** O que aparece junto do título da seção: os valores escolhidos, ou quantas opções estão ligadas. */
  summary(entries: MenuEntry[]): string {
    const values: string[] = [];
    let on = 0;
    let toggles = 0;
    const walk = (list: MenuEntry[], top = false) => {
      // Marcas soltas no topo da seção são interruptores; dentro de um grupo só de marcas, é uma escolha.
      const radio = !top && list.length > 0 && list.every((c) => c.kind === "check");
      for (const e of list) {
        if (e.kind === "check" && !radio) {
          toggles++;
          if (e.checked) on++;
        } else if (e.kind === "check" && e.checked) {
          values.push(splitHint(e.label)[0]);
        } else if (e.kind === "sub") walk(e.children);
      }
    };
    walk(entries, true);
    if (toggles === 1) values.push(t(on ? "ligado" : "desligado"));
    else if (toggles > 1) values.push(t("{on} de {n} ligados", { on, n: toggles }));
    return values.slice(0, 3).join(" · ");
  }

  entries(list: MenuEntry[]): HTMLElement[] {
    const out: HTMLElement[] = [];
    let toggles: HTMLElement | null = null; // interruptores seguidos formam um bloco só
    let actions: HTMLElement | null = null;
    for (const e of list) {
      if (e.kind === "check") {
        toggles ??= out[out.push(el("div", "opt-toggles")) - 1];
        toggles.append(this.switch(e));
      } else if (e.kind === "sub") {
        out.push(this.group(e));
        toggles = null;
      } else if (e.kind === "item") {
        // "Sair" fica sozinho, afastado das ações comuns (NN/g: separar o que tem consequência do que é inofensivo).
        if (e.id === "quit") {
          out.push(el("div", "opt-actions opt-apart"));
          out[out.length - 1].append(this.action(e));
          actions = null;
          continue;
        }
        actions ??= out[out.push(el("div", "opt-actions")) - 1];
        actions.append(this.action(e));
      }
    }
    return out;
  }

  private group(g: Sub): HTMLElement {
    const box = el("div", "opt-group");
    const [title, hint] = splitHint(g.label);
    const head = el("div", "opt-title");
    const icon = GROUP_ICON[g.id] ? glyphFor(GROUP_ICON[g.id], title) : null;
    const h3 = text("h3", "", title);
    if (icon) h3.prepend(icon.el);
    head.append(h3);
    if (hint) head.append(text("span", "opt-hint", hint));
    box.append(head);

    // O conteúdo vai numa "superfície" (uma placa só, com as linhas dentro); o título fica fora.
    const surface = el("div", "opt-surface");
    box.append(surface);

    // Separadores só importam ao menu da bandeja: aqui o que decide o desenho é o tipo das linhas.
    const kids = g.children.filter((c) => c.kind !== "separator");
    if (g.id === "accent") {
      surface.append(this.palette(kids as Check[]));
    } else if ((g.id === "popup-position" || g.id === "viz-position") && kids.every((c) => c.kind === "check")) {
      surface.append(this.placement(kids as Check[], g.id === "popup-position" ? "screen" : "bar"));
    } else if (kids.length && kids.every((c) => c.kind === "check")) {
      // Escolha entre poucas opções: botões marcáveis.
      surface.append(this.chips((kids as Check[]).map((c) => this.chip(c.label, c.checked, c.enabled, c.id))));
    } else if (kids.length && kids.every((c) => c.kind === "item")) {
      surface.append(this.chips((kids as Item[]).map((c) => this.chip(c.label, false, c.enabled, c.id))));
    } else {
      // Misto: interruptores e ações primeiro, grupos menores depois.
      const order = { check: 0, item: 1, sub: 2, separator: 3 } as const;
      const sorted = [...kids].sort((a, b) => order[a.kind] - order[b.kind]);
      if (g.id === "visualizer") surface.append(this.vizPreview(g));
      surface.append(...this.entries(sorted));
    }
    return box;
  }

  /**
   * Prévia do widget da barra de tarefas: uma faixa de barra com a bandeja à direita e o widget como
   * ficará (capa, nome da música, barrinhas), no lugar e na largura escolhidos.
   */
  private vizPreview(g: Sub): HTMLElement {
    const flag = (id: string) => g.children.some((c) => c.kind === "check" && c.id === id && c.checked);
    const pick = (sub: string, fallback: string) => {
      const group = g.children.find((c): c is Sub => c.kind === "sub" && c.id === sub);
      const on = group?.children.find((c): c is Check => c.kind === "check" && c.checked);
      return on ? on.id.slice(on.id.lastIndexOf(":") + 1) : fallback;
    };
    const text = pick("viz-text", "off");
    const cover = flag("viz-cover");
    const controls = flag("viz-controls");
    const bars = flag("viz-bars") || (!cover && !controls && text === "off");
    const live = flag("viz");

    const box = el("div", "vp");
    box.dataset.where = pick("viz-position", "right");
    if (!live) box.dataset.off = "";
    const strip = el("div", "vp-taskbar");
    const widget = el("div", "vp-widget");
    widget.toggleAttribute("data-bare", text === "off" && !cover && !controls);
    widget.dataset.bg = pick("viz-bg", "solid");
    widget.toggleAttribute("data-controls-left", flag("viz-controls-left"));
    if (cover) widget.append(el("i", "vp-cover"));
    if (text !== "off") {
      const words = el("div", "vp-text");
      words.dataset.size = pick("viz-size", "normal");
      words.append(text_("b", "", t("Nome da música")));
      if (text === "both") words.append(text_("span", "", t("Artista")));
      widget.append(words);
    }
    if (controls) widget.append(text_("span", "vp-ctl", "⏮ ⏯ ⏭"));
    if (bars) {
      const eq = el("div", "vp-bars");
      eq.toggleAttribute("data-centered", flag("viz-centered"));
      const heights = [8, 14, 10, 17, 12, 7, 15, 9, 13, 6];
      heights.slice(0, { "8": 5, "16": 8 }[pick("viz-count", "24")] ?? 10).forEach((h, i) => {
        const bar = el("i", "");
        bar.style.setProperty("--h", `${h}px`);
        bar.style.setProperty("--d", `${(i % 5) * 0.13}s`);
        eq.append(bar);
      });
      widget.append(eq);
    }
    const tray = el("div", "vp-tray");
    tray.append(el("i", ""), el("i", ""), el("i", ""));
    strip.append(widget, tray);
    box.append(strip, text_("span", "vp-note", t(live ? "Assim aparece na barra de tarefas" : "Desligado: nada aparece na barra de tarefas")));
    return box;
  }

  /**
   * Cor de destaque: "Da capa" e "Âmbar" em botões, as cores prontas em bolinhas e, embaixo, um
   * seletor de matiz para qualquer outra cor (a prévia é ao vivo; grava ao soltar).
   */
  private palette(kids: Check[]): HTMLElement {
    const box = el("div", "opt-palette");
    const modes = kids.filter((c) => !c.id.includes("#"));
    const colors = kids.filter((c) => c.id.includes("#"));
    box.append(this.chips(modes.map((c) => this.chip(c.label, c.checked, c.enabled, c.id))));

    const dots = el("div", "opt-swatches");
    for (const c of colors) {
      const hex = c.id.slice(c.id.indexOf("#"));
      const b = el("button", "swatch") as HTMLButtonElement;
      b.type = "button";
      b.style.setProperty("--swatch", hex);
      b.title = splitHint(c.label)[0];
      b.setAttribute("aria-label", b.title);
      b.setAttribute("aria-pressed", String(c.checked));
      b.addEventListener("click", () => void this.click(c.id));
      dots.append(b);
    }
    box.append(dots);

    // Roda de cores: parte da cor escolhida à mão (ou do âmbar), com prévia ao vivo.
    const on = colors.find((c) => c.checked)?.id;
    const wheel = new ColorWheel(on ? on.slice(on.indexOf("#")) : "#e8a33d", !!on, previewAccent, (hex) => void this.click(`accent:${hex}`));
    box.append(wheel.el, this.atmosphere());
    return box;
  }

  /** Brilho da cor no fundo e granulado de filme: dois controles deslizantes, gravados ao soltar. */
  private atmosphere(): HTMLElement {
    const box = el("div", "opt-atmos");
    const state = { glow: 25, grain: 33 };
    const slider = (key: "glow" | "grain", label: string) => {
      const row = el("label", "opt-slider");
      const out = el("output", "") as HTMLOutputElement;
      const input = el("input", "") as HTMLInputElement;
      input.type = "range";
      input.min = "0";
      input.max = "100";
      const show = () => (out.textContent = `${state[key]}%`);
      input.addEventListener("input", () => {
        state[key] = Number(input.value);
        show();
        paintLook(state); // prévia ao vivo
      });
      input.addEventListener("change", () => void setLook(state).catch((e) => console.warn(e)));
      row.append(text("span", "", label), out, input);
      return { row, set: (v: number) => ((state[key] = v), (input.value = String(v)), show()) };
    };
    const glow = slider("glow", t("Brilho do fundo"));
    const grain = slider("grain", t("Granulado"));
    box.append(glow.row, grain.row);
    void getLook()
      .then((l) => {
        glow.set(l.glow);
        grain.set(l.grain);
      })
      .catch(() => {});
    return box;
  }

  /**
   * Onde o aviso aparece: um desenho da tela (ou da barra de tarefas) com um ponto por lugar; o
   * ponto marcado é o escolhido. O nome do lugar fica na dica de cada ponto.
   */
  private placement(kids: Check[], kind: "screen" | "bar"): HTMLElement {
    const box = el("div", `opt-place opt-place-${kind}`);
    box.setAttribute("role", "group");
    for (const c of kids) {
      const where = c.id.slice(c.id.lastIndexOf(":") + 1); // "top-left", "center", "right"…
      const b = el("button", "place-dot") as HTMLButtonElement;
      b.type = "button";
      b.dataset.where = where;
      b.title = splitHint(c.label)[0];
      b.setAttribute("aria-label", b.title);
      b.setAttribute("aria-pressed", String(c.checked));
      b.disabled = !c.enabled;
      b.addEventListener("click", () => void this.click(c.id));
      box.append(b);
    }
    const name = kids.find((c) => c.checked);
    const wrap = el("div", "opt-place-wrap");
    wrap.append(box, text("span", "opt-place-name", name ? splitHint(name.label)[0] : ""));
    return wrap;
  }

  private chips(items: HTMLElement[]): HTMLElement {
    const row = el("div", "opt-chips");
    row.append(...items);
    return row;
  }

  private chip(label: string, on: boolean, enabled: boolean, id: string): HTMLElement {
    const b = text("button", "chip", splitHint(label)[0]) as HTMLButtonElement;
    const g = glyphFor(id, label);
    const badge = langBadge(id);
    if (g) {
      b.prepend(g.el);
      b.classList.toggle("tile", g.tile);
    } else if (badge) b.prepend(badge);
    b.type = "button";
    b.disabled = !enabled;
    b.setAttribute("aria-pressed", String(on));
    b.addEventListener("click", () => void this.click(id));
    return b;
  }

  private switch(c: Check): HTMLElement {
    const [label, hint] = splitHint(c.label);
    const row = el("button", "opt-toggle") as HTMLButtonElement;
    row.type = "button";
    row.disabled = !c.enabled;
    row.setAttribute("role", "switch");
    row.setAttribute("aria-checked", String(c.checked));
    const words = el("span", "opt-words");
    words.append(text("span", "opt-label", label));
    if (hint) words.append(text("span", "opt-hint", hint));
    const g = glyphFor(c.id, c.label);
    if (g) row.append(g.el);
    row.append(words, el("i", "opt-switch"));
    row.addEventListener("click", () => void this.click(c.id));
    return row;
  }

  private action(i: Item): HTMLElement {
    const b = text("button", "opt-action", splitHint(i.label)[0]) as HTMLButtonElement;
    const g = glyphFor(i.id, i.label);
    if (g) b.prepend(g.el);
    b.type = "button";
    b.disabled = !i.enabled;
    b.addEventListener("click", () => void this.click(i.id));
    return b;
  }
}

/** O que a gaveta do painel mostra: só o que se usa na hora (o resto fica na janela de configurações). */
const QUICK_IDS = ["sleep", "sources"];

/**
 * Gaveta "Rápido" do painel: timer para dormir e fonte de mídia, sem sair da música. As demais
 * opções ficam na janela de configurações (settings.ts), que o botão de menu do painel abre.
 */
export class OptionsPanel {
  private readonly kit = new OptionsKit((id) => this.click(id));
  private open = false;

  constructor(
    private readonly root: HTMLElement,
    private readonly body: HTMLElement,
    private readonly button: HTMLElement,
    private readonly onOpen: () => void,
  ) {
    addEventListener("keydown", (e) => {
      if (e.key === "Escape" && this.open) this.close();
    });
    root.querySelector("#options-close")?.addEventListener("click", () => this.close());
    // Clicar fora (no fundo da janela) fecha.
    root.addEventListener("pointerdown", (e) => {
      if (e.target === root) this.close();
    });
  }

  isOpen() {
    return this.open;
  }

  toggle() {
    if (this.open) this.close();
    else void this.show();
  }

  async show() {
    this.onOpen();
    await this.refresh();
    this.root.hidden = false;
    void this.root.offsetWidth; // fixa o estado inicial para a transição rodar
    this.root.classList.add("show");
    this.button.setAttribute("aria-pressed", "true");
    this.open = true;
  }

  close() {
    this.open = false;
    this.root.classList.remove("show");
    this.button.setAttribute("aria-pressed", "false");
    window.setTimeout(() => {
      if (!this.open) {
        this.root.hidden = true;
        this.body.replaceChildren();
      }
    }, 320);
  }

  /** Busca o estado atual e redesenha, mantendo a rolagem onde estava. */
  async refresh() {
    const model = await getMenu().catch(() => [] as MenuEntry[]);
    const top = this.root.scrollTop;
    const all = sectionsOf(model).flatMap((s) => s.entries);
    const cards = QUICK_IDS.map((id) => all.find((e) => e.id === id))
      .filter((e): e is Real => !!e)
      .map((e) => {
        const card = el("div", "opt-quick");
        card.append(...this.kit.entries([e]));
        return card;
      });
    this.body.replaceChildren(...cards);
    this.root.scrollTop = top;
  }

  private async click(id: string) {
    await menuClick(id).catch((e) => console.warn(e));
    if (this.open) await this.refresh(); // reflete o novo estado nas marcas
  }
}

function el(tag: string, cls: string): HTMLElement {
  const e = document.createElement(tag);
  e.className = cls;
  return e;
}

const text_ = text;
function text(tag: string, cls: string, content: string): HTMLElement {
  const e = el(tag, cls);
  e.textContent = content;
  return e;
}


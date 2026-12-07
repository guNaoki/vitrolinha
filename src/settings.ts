// Janela de configurações: as mesmas opções do menu da bandeja, com uma lista de seções à
// esquerda (ícone + nome + o que está escolhido) e a seção escolhida inteira à direita, em
// cartões. O Rust manda o menu como dados; cada clique volta pelo mesmo caminho do menu da
// bandeja e a janela só redesenha o estado novo.
import "./lib/dev-mock";
import { applyAccent, initAccent } from "./lib/accent";
import { getMenu, getState, menuClick, onNowPlaying, type MenuEntry } from "./lib/ipc";
import { initI18n, t } from "./lib/i18n";
import { initLook } from "./lib/look";
import { OptionsKit, sectionsOf } from "./lib/options";

await initI18n(); // idioma antes de qualquer texto desenhado pelo código

const nav = document.getElementById("nav")!;
const page = document.getElementById("page")!;
document.title = `Vitrolinha — ${t("Configurações")}`;

/** Ícone (traço, 24×24) e frase curta de cada seção: dizem para que ela serve antes de abrir. */
const INFO: Record<string, { icon: string; desc: string }> = {
  play: {
    icon: '<circle cx="12" cy="12" r="9"/><path d="M10 8.5v7l6-3.5z"/>',
    desc: "O que a Vitrolinha mostra e o timer para dormir",
  },
  disc: {
    icon: '<circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="3"/><path d="M12 3a9 9 0 0 1 6.4 2.6"/>',
    desc: "Como o disco gira, brilha e soa",
  },
  look: {
    icon: '<path d="M12 3s6 6.2 6 10.5a6 6 0 0 1-12 0C6 9.2 12 3 12 3z"/>',
    desc: "Cor, letras e capas",
  },
  windows: {
    icon: '<rect x="3.5" y="5" width="17" height="14" rx="2"/><path d="M3.5 9h17"/>',
    desc: "Painel, popup e avisos na tela",
  },
  links: {
    icon: '<path d="M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1"/>',
    desc: "Discord, OBS e atalhos do teclado",
  },
  general: {
    icon: '<path d="M4 7h10M18 7h2M4 17h2M10 17h10"/><circle cx="16" cy="7" r="2"/><circle cx="8" cy="17" r="2"/>',
    desc: "Idioma, início com o Windows e dados",
  },
  other: { icon: '<circle cx="6" cy="12" r="1.4"/><circle cx="12" cy="12" r="1.4"/><circle cx="18" cy="12" r="1.4"/>', desc: "" },
};

function icon(id: string): SVGElement {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("aria-hidden", "true");
  svg.innerHTML = (INFO[id] ?? INFO.other).icon;
  return svg;
}

let current = "";

const kit = new OptionsKit(async (id) => {
  await menuClick(id).catch((e) => console.warn(e));
  await refresh(); // reflete o novo estado nas marcas
});

/** Só a última chamada de `refresh` desenha: respostas antigas que chegam atrasadas são descartadas. */
let seq = 0;

/** Qual controle está em foco (posição entre os da página ou da lista), para devolver o foco depois de redesenhar. */
function focusSpot(): { area: "nav" | "page"; index: number } | null {
  const a = document.activeElement;
  if (!(a instanceof HTMLElement)) return null;
  for (const [area, root] of [["nav", nav], ["page", page]] as const) {
    if (!root.contains(a)) continue;
    return { area, index: [...root.querySelectorAll<HTMLElement>("button, input")].indexOf(a) };
  }
  return null;
}

/** Busca o estado atual e redesenha, mantendo a rolagem e o foco onde estavam. */
async function refresh() {
  const mine = ++seq;
  const model: MenuEntry[] = await getMenu().catch(() => []);
  if (mine !== seq) return;
  const spot = focusSpot();
  const sections = sectionsOf(model);
  if (!sections.some((s) => s.id === current)) current = sections[0]?.id ?? "";

  nav.replaceChildren(
    ...sections.map((s) => {
      const b = document.createElement("button");
      b.type = "button";
      b.className = "nav-item";
      b.toggleAttribute("data-current", s.id === current);
      if (s.id === current) b.setAttribute("aria-current", "page");
      const ico = document.createElement("span");
      ico.className = "nav-icon";
      ico.append(icon(s.id));
      const title = document.createElement("span");
      title.className = "nav-title";
      title.textContent = s.title;
      b.append(ico, title);
      b.addEventListener("click", () => {
        if (current === s.id) return;
        current = s.id;
        page.scrollTop = 0;
        void refresh();
      });
      return b;
    }),
  );

  const top = page.scrollTop;
  const active = sections.find((s) => s.id === current);
  const head = document.createElement("header");
  head.className = "page-head";
  const h1 = document.createElement("h1");
  h1.textContent = active?.title ?? "";
  const desc = document.createElement("p");
  desc.textContent = INFO[current]?.desc ? t(INFO[current].desc) : "";
  head.append(h1, desc);
  page.replaceChildren(head, ...(active ? kit.entries(active.entries) : []));
  page.scrollTop = top;
  // Redesenhar troca os elementos: sem isto, quem usa o teclado perderia o foco a cada clique.
  if (spot) {
    const root = spot.area === "nav" ? nav : page;
    root.querySelectorAll<HTMLElement>("button, input")[spot.index]?.focus({ preventScroll: true });
  }
}

// Lista de seções com as setas (↑/↓, Home/End), como em qualquer lista do Windows.
nav.addEventListener("keydown", (e) => {
  const items = [...nav.querySelectorAll<HTMLElement>(".nav-item")];
  const at = items.indexOf(document.activeElement as HTMLElement);
  if (at < 0) return;
  const to = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: items.length - 1 }[e.key];
  if (to === undefined) return;
  e.preventDefault();
  items[(to + items.length) % items.length].focus();
});

initAccent();
initLook();
void onNowPlaying((s) => applyAccent(s.accentColor));
void getState().then((s) => s && applyAccent(s.accentColor));
await refresh();
// A bandeja também muda opções: ao voltar para esta janela, mostra o estado de agora.
addEventListener("focus", () => void refresh());

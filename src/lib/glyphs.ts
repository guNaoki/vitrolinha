// Ícones e desenhos das opções: cada opção ganha uma figura que mostra o que ela faz (os sulcos do
// disco para o chiado, as marcas de velocidade para as rotações, o relógio que enche para o timer...).
// Tudo é SVG desenhado aqui, em traço (cor = `currentColor`), sem imagens nem fontes extras. As marcas
// do Spotify e do YouTube Music são traços simplificados, só para reconhecer a fonte de mídia; os
// nomes e logotipos pertencem aos donos.

const NS = "http://www.w3.org/2000/svg";

function svg(box: string, inner: string, cls: string): SVGElement {
  const s = document.createElementNS(NS, "svg");
  s.setAttribute("viewBox", box);
  s.setAttribute("aria-hidden", "true");
  s.setAttribute("class", `g ${cls}`);
  s.innerHTML = inner;
  return s;
}

/** Ícones de traço 24×24 das opções "de interruptor" e das ações. */
const LINE: Record<string, string> = {
  lockkeys: '<rect x="3.5" y="6.5" width="17" height="11" rx="3"/><path d="M10 14.5l2-5 2 5M10.8 13h2.4"/>',
  lyrics: '<path d="M5 7h14M5 12h9M5 17h12"/>',
  "hd-cover": '<rect x="3.5" y="5" width="17" height="14" rx="2"/><circle cx="9" cy="10" r="1.6"/><path d="M4 17l5-4 4 3 3-2 4 3"/>',
  discord: '<path d="M5 8a3 3 0 0 1 3-3h8a3 3 0 0 1 3 3v6a3 3 0 0 1-3 3h-3.5L9 20v-3H8a3 3 0 0 1-3-3z"/><path d="M9.5 11h.01M14.5 11h.01"/>',
  "discord-presence": '<circle cx="10" cy="9" r="3"/><path d="M4.5 19a5.5 5.5 0 0 1 11 0M17 7.5a4 4 0 0 1 0 5M19.6 5.5a7 7 0 0 1 0 9"/>',
  overlay: '<rect x="3" y="5" width="18" height="12" rx="2"/><path d="M8 21h8M12 17v4"/><circle cx="12" cy="11" r="2" fill="currentColor"/>',
  shortcuts: '<rect x="2.5" y="6.5" width="19" height="11" rx="2"/><path d="M6.5 10.5h.01M10 10.5h.01M14 10.5h.01M17.5 10.5h.01M8 14h8"/>',
  autostart: '<path d="M12 3.5v8M7.2 6.6a7 7 0 1 0 9.6 0"/>',
  visualizer: '<path d="M6 18v-5M10 18V7M14 18v-8M18 18V5"/>',
  panel: '<rect x="3.5" y="4.5" width="17" height="15" rx="2"/><circle cx="10.5" cy="12" r="3.6"/><path d="M10.5 12h.01M16.5 8.5v7"/>',
  popup: '<rect x="3" y="13" width="18" height="7" rx="2"/><path d="M7 16.5h6M12 3.5v6M9.5 7.5L12 10l2.5-2.5"/>',
  fill: '<path d="M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5"/>',
  history: '<circle cx="12" cy="12" r="8.5"/><path d="M12 7.5V12l3 2"/>',
  "clear-history": '<path d="M5 7h14M10 7V4.5h4V7M7 7l1 12.5h8L17 7M10.5 11v5M13.5 11v5"/>',
  "viz-bars": '<path d="M6 18v-5M10 18V7M14 18v-8M18 18V5"/>',
  "viz-cover": '<circle cx="12" cy="12" r="8.5"/><circle cx="12" cy="12" r="3"/><path d="M12 3.5v0"/>',
  "viz-scroll": '<path d="M4 12h16M8 8l-4 4 4 4M16 8l4 4-4 4"/>',
  "viz-controls": '<path d="M5 7v10M13 7l-6 5 6 5zM16 7v10M20 7v10"/>',
  "viz-controls-left": '<path d="M4 6v12M9 12h11M13 8l-4 4 4 4"/>',
  "viz-click": '<path d="M9 9l10 4-4.5 1.5L13 19zM6 4v3M4 6h3M12 5l-1.5 2"/>',
  "viz-wheel": '<rect x="7" y="3" width="10" height="18" rx="5"/><path d="M12 7v4"/>',
  "viz-pause-overlay": '<circle cx="12" cy="12" r="8.5"/><path d="M10 9v6M14 9v6"/>',
  "viz-progress": '<path d="M4 16h16" opacity=".4"/><path d="M4 16h9"/><circle cx="13" cy="16" r="2"/>',
  "viz-centered": '<path d="M5 10v4M9 7v10M13 5v14M17 8v8M21 11v2"/>',
  "viz-hide-paused": '<path d="M3 12s3.5-6 9-6 9 6 9 6-3.5 6-9 6-9-6-9-6zM5 19L19 5"/>',
  "music-volume": '<path d="M4 9.5h3L11 6v12l-4-3.5H4zM15 16.5a2 2 0 1 0 4 0V8l2 1.5"/>',
  "volume-flyout": '<path d="M4 9.5h3.5L12 6v12l-4.5-3.5H4zM15.5 9a4.2 4.2 0 0 1 0 6M18 6.5a8 8 0 0 1 0 11"/>',
  "hide-fullscreen": '<path d="M4 9V4h5M15 4h5v5M20 15v5h-5M9 20H4v-5"/>',
  "hide-tray": '<rect x="3" y="14" width="18" height="6" rx="1.5"/><path d="M8 10l8-6M16 10L8 4"/>',
  logs: '<path d="M7 3.5h7l4 4V20.5H7z"/><path d="M14 3.5v4h4M9.5 12h5M9.5 15.5h5"/>',
  quit: '<path d="M10 4.5H6.5a2 2 0 0 0-2 2v11a2 2 0 0 0 2 2H10M15 8l4 4-4 4M19 12H9.5"/>',
};

/** Número do id: "sleep:45" → 45, "rpm:33" → 33. */
const num = (id: string) => Number(id.slice(id.lastIndexOf(":") + 1));

/** Disco visto de cima: borda, sulcos e selo; as partes que giram ficam no grupo `.g-spin`. */
function record(cx: number, cy: number, r: number, extra = ""): string {
  return (
    `<g class="g-spin"><circle cx="${cx}" cy="${cy}" r="${r}"/>` +
    `<circle cx="${cx}" cy="${cy}" r="${r * 0.76}" opacity=".5"/><circle cx="${cx}" cy="${cy}" r="${r * 0.54}" opacity=".35"/>` +
    `<circle cx="${cx}" cy="${cy}" r="${r * 0.2}" fill="currentColor" stroke="none"/>${extra}</g>`
  );
}

/** Riscos no disco: mais riscos = mais desgaste (o chiado de disco antigo). */
function scratches(n: number, cx: number, cy: number, r: number): string {
  const angles = [0.6, 3.6, 2.1, 5.2, 1.2, 4.3];
  let out = "";
  for (const a of angles.slice(0, n)) {
    const [r1, r2] = [r * 0.58, r * 0.94];
    const p = (rad: number, ang: number) => `${(cx + rad * Math.cos(ang)).toFixed(1)} ${(cy + rad * Math.sin(ang)).toFixed(1)}`;
    out += `<path class="g-scratch" d="M${p(r1, a)}L${p(r2, a + 0.16)}"/>`;
  }
  return out;
}

/** Marcas de velocidade ao lado do disco: quanto mais rápido, mais arcos. */
function speedArcs(n: number, cx: number, cy: number, r: number): string {
  let out = "";
  for (let i = 0; i < n; i++) {
    const rad = r + 4.5 + i * 3.4;
    const a = 0.62; // meio ângulo do arco
    const x = (ang: number) => (cx + rad * Math.cos(ang)).toFixed(1);
    const y = (ang: number) => (cy + rad * Math.sin(ang)).toFixed(1);
    out += `<path class="g-speed" d="M${x(-a)} ${y(-a)}A${rad} ${rad} 0 0 1 ${x(a)} ${y(a)}"/>`;
  }
  return out;
}

/** Brilho do disco: pontas de luz em volta (nenhuma, quatro ou oito). */
function rays(n: number, cx: number, cy: number, r: number): string {
  let out = "";
  for (let i = 0; i < n; i++) {
    const a = (i / n) * Math.PI * 2 + Math.PI / n;
    const l = (rad: number) => `${(cx + rad * Math.cos(a)).toFixed(1)} ${(cy + rad * Math.sin(a)).toFixed(1)}`;
    out += `<path class="g-ray" d="M${l(r + 3.5)}L${l(r + 8)}"/>`;
  }
  return out;
}

/** Marcas dos apps de mídia mais comuns (traço simplificado) e um globo para navegadores. */
function appMark(label: string): SVGElement | null {
  const l = label.toLowerCase();
  if (l.includes("spotify")) {
    return svg(
      "0 0 24 24",
      '<circle cx="12" cy="12" r="11" fill="#1ed760" stroke="none"/><g stroke="#0b0b0b" fill="none" stroke-linecap="round"><path d="M6.4 9c4.2-1.2 8.9-.9 12.4 1.1" stroke-width="2"/><path d="M7.2 12.4c3.5-1 7.2-.6 10 1" stroke-width="1.7"/><path d="M8 15.5c2.8-.8 5.4-.5 7.5.7" stroke-width="1.4"/></g>',
      "g-brand",
    );
  }
  if (l.includes("youtube") || l.includes("ytm")) {
    return svg(
      "0 0 24 24",
      '<circle cx="12" cy="12" r="11" fill="#ff0000" stroke="none"/><circle cx="12" cy="12" r="6.4" fill="none" stroke="#fff" stroke-width="1.3"/><path d="M10.4 8.9v6.2l5.3-3.1z" fill="#fff" stroke="none"/>',
      "g-brand",
    );
  }
  if (/(opera|chrome|edge|firefox|brave|vivaldi|navegador|browser|zen)/.test(l)) {
    return svg("0 0 24 24", '<circle cx="12" cy="12" r="8.5"/><path d="M3.5 12h17M12 3.5c2.6 2.4 3.6 5.4 3.6 8.5s-1 6.1-3.6 8.5c-2.6-2.4-3.6-5.4-3.6-8.5s1-6.1 3.6-8.5z"/>', "g-lead");
  }
  return null;
}

/**
 * O desenho de uma opção, ou `null` se ela não tem. `id` é o id do menu e `label` o texto (alguns
 * desenhos, como as marcas dos apps, vêm do nome). `tile` diz que o desenho é grande (acima do texto).
 */
export function glyphFor(id: string, label: string): { el: Element; tile: boolean } | null {
  // Opções de interruptor e ações: ícone de traço.
  if (LINE[id]) return { el: svg("0 0 24 24", LINE[id], "g-lead"), tile: false };
  if (id === "viz") return { el: svg("0 0 24 24", LINE.visualizer, "g-lead"), tile: false };

  // Widget da barra de tarefas: a "faixa" com o que cada escolha mostra.
  if (id.startsWith("viz-text:")) {
    const kind = id.slice(9);
    const lines =
      kind === "title"
        ? '<path d="M17 12h22" stroke-width="2.4"/>'
        : kind === "both"
          ? '<path d="M17 9.5h22" stroke-width="2.4"/><path d="M17 15h14" opacity=".6"/>'
          : "";
    return { el: svg("0 0 52 24", `<rect x="2" y="2" width="48" height="20" rx="5" opacity=".5"/><circle cx="10" cy="12" r="3.4"/>${lines}`, "g-tile g-strip"), tile: true };
  }
  if (id.startsWith("viz-size:")) {
    const w = { compact: 22, normal: 34, wide: 46 }[id.slice(9)] ?? 34;
    return { el: svg("0 0 52 24", `<rect x="2" y="2" width="48" height="20" rx="5" opacity=".3"/><path d="M${6} 12h${w}" stroke-width="3"/>`, "g-tile g-strip"), tile: true };
  }

  // Fonte de mídia e apps ignorados.
  if (id.startsWith("source:")) {
    if (id === "source:") return { el: svg("0 0 24 24", '<path d="M12 4l8 4-8 4-8-4zM4 12l8 4 8-4M4 16l8 4 8-4"/>', "g-lead"), tile: false };
    const m = appMark(`${id} ${label}`);
    return m ? { el: m, tile: false } : null;
  }
  if (id.startsWith("ignore:")) {
    const m = appMark(`${id} ${label}`);
    return m ? { el: m, tile: false } : null;
  }

  // Rotação: o disco com arcos de velocidade (16 → 1, 33 → 2, 45 → 3); o selecionado gira de verdade.
  if (id.startsWith("rpm:")) {
    const rpm = num(id);
    const n = rpm >= 45 ? 3 : rpm >= 33 ? 2 : 1;
    const s = svg("0 0 60 60", record(30, 30, 18, scratches(1, 30, 30, 18)) + speedArcs(n, 30, 30, 18), "g-tile");
    s.style.setProperty("--spin", `${(60 / rpm).toFixed(2)}s`);
    return { el: s, tile: true };
  }

  // Chiado: o mesmo disco com mais riscos a cada nível.
  if (id.startsWith("crackle:")) {
    const n = { off: 0, soft: 1, medium: 3, strong: 6 }[id.slice(8)] ?? 0;
    return { el: svg("0 0 60 60", record(30, 30, 24, scratches(n, 30, 30, 24)), "g-tile"), tile: true };
  }

  // Efeitos do disco: brilho em volta (nenhum, suave, forte).
  if (id.startsWith("fx:")) {
    const n = { off: 0, soft: 4, strong: 8 }[id.slice(3)] ?? 0;
    return { el: svg("0 0 60 60", record(30, 30, 16) + rays(n, 30, 30, 16), "g-tile"), tile: true };
  }

  // Timer: um relógio que enche até a fração dos 90 minutos.
  if (id === "sleep-cancel") {
    return { el: svg("0 0 36 36", '<circle cx="18" cy="18" r="13"/><path d="M13 13l10 10M23 13L13 23"/>', "g-tile g-small"), tile: true };
  }
  if (id.startsWith("sleep:")) {
    const pct = Math.min(100, (num(id) / 90) * 100);
    return {
      el: svg(
        "0 0 36 36",
        `<circle cx="18" cy="18" r="13" opacity=".3"/><circle class="g-fill" cx="18" cy="18" r="13" pathLength="100" stroke-dasharray="${pct.toFixed(1)} 100" transform="rotate(-90 18 18)"/><path d="M18 11v7l4 2.5" opacity=".7"/>`,
        "g-tile g-small",
      ),
      tile: true,
    };
  }

  // Tempo do popup: uma barra que enche até a fração dos 6 s.
  if (id.startsWith("popup-style:")) {
    const art =
      id === "popup-style:large"
        ? '<rect x="2" y="2" width="48" height="20" rx="4" opacity=".5"/><circle cx="12" cy="12" r="7"/><path d="M23 9h14M23 15h9"/>'
        : '<rect x="9" y="6" width="34" height="12" rx="3" opacity=".5"/><circle cx="15" cy="12" r="3"/><path d="M21 12h11"/><path d="M36 9.5l4 2.5-4 2.5z"/>';
    return { el: svg("0 0 52 24", art, "g-tile g-strip"), tile: true };
  }

  if (id.startsWith("popup-dur:")) {
    const w = Math.min(1, num(id) / 6000) * 44;
    return {
      el: svg("0 0 52 16", `<rect x="4" y="5" width="44" height="6" rx="3" opacity=".3"/><rect class="g-fill-solid" x="4" y="5" width="${w.toFixed(1)}" height="6" rx="3" stroke="none"/>`, "g-tile g-bar"),
      tile: true,
    };
  }

  return null;
}

/** Selinho de texto para o idioma (PT, EN, A). */
export function langBadge(id: string): HTMLElement | null {
  const code = { "lang:auto": "A", "lang:pt": "PT", "lang:en": "EN" }[id];
  if (!code) return null;
  const b = document.createElement("span");
  b.className = "g g-badge";
  b.setAttribute("aria-hidden", "true");
  b.textContent = code;
  return b;
}

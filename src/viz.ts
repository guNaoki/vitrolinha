// Widget da barra de tarefas: barrinhas que dançam (visualizer.rs manda os níveis), mais a capa e o
// nome da música, conforme o estilo escolhido nas configurações.
import "./lib/dev-mock";
import { applyAccent, initAccent } from "./lib/accent";
import { setCover } from "./lib/disc";
import { initI18n, t } from "./lib/i18n";
import { getState, getPlayerVolume, getVizStyle, next, onNowPlaying, onViz, onVizStyle, previous, setPlayerVolume, showPopup, togglePlayPause, type VizStyle } from "./lib/ipc";
import { livePositionMs, type NowPlaying } from "./lib/state";

await initI18n(); // idioma antes de qualquer texto desenhado pelo código

const $ = (id: string) => document.getElementById(id)!;
const canvas = $("viz") as HTMLCanvasElement;
const ctx = canvas.getContext("2d")!;
let bands: number[] = [];
let style: VizStyle = {
  bars: true, cover: false, text: "off", size: "normal", scroll: true, controls: false,
  controlsLeft: false, click: false, wheel: false, centered: false, pauseOverlay: true, progress: false, hidePaused: false,
  background: "solid", barCount: "24", sensitivity: "normal",
};
let playing: NowPlaying | null = null;

function size() {
  const dpr = window.devicePixelRatio || 1;
  canvas.width = Math.round(canvas.clientWidth * dpr);
  canvas.height = Math.round(canvas.clientHeight * dpr);
}

const GAIN = { low: 0.7, normal: 1, high: 1.45 };

/** Os 24 níveis do Rust juntados na quantidade escolhida, com a sensibilidade aplicada. */
function levels(): number[] {
  if (!bands.length) return [];
  const n = Number(style.barCount) || bands.length;
  return Array.from({ length: n }, (_, i) => {
    const from = Math.floor((i * bands.length) / n);
    const to = Math.max(from + 1, Math.floor(((i + 1) * bands.length) / n));
    const part = bands.slice(from, to);
    return Math.min(255, (part.reduce((a, v) => a + v, 0) / part.length) * GAIN[style.sensitivity]);
  });
}

function draw() {
  const w = canvas.width;
  const h = canvas.height;
  ctx.clearRect(0, 0, w, h);
  const values = levels();
  const n = values.length;
  if (!n || !style.bars) return;
  const color = getComputedStyle(document.documentElement).getPropertyValue("--amber").trim() || "#e8a33d";
  const gap = w / n;
  const bar = gap * 0.6;
  ctx.fillStyle = color;
  for (let i = 0; i < n; i++) {
    const v = values[i] / 255;
    const bh = Math.max(bar * 0.6, v * h); // sempre um tracinho, para a barra não sumir
    const x = i * gap + (gap - bar) / 2;
    ctx.globalAlpha = 0.45 + 0.55 * v;
    ctx.beginPath();
    ctx.roundRect(x, style.centered ? (h - bh) / 2 : h - bh, bar, bh, bar / 2);
    ctx.fill();
  }
  ctx.globalAlpha = 1;
}

/** Texto maior que a caixa: rola até o fim e volta (ou fica cortado com "…" se o rolar estiver desligado). */
function fit(row: HTMLElement) {
  const span = row.firstElementChild as HTMLElement;
  row.removeAttribute("data-marquee");
  span.style.removeProperty("--dx");
  const extra = span.offsetWidth - row.clientWidth;
  if (!style.scroll || extra <= 1) return;
  row.setAttribute("data-marquee", "");
  span.style.setProperty("--dx", `-${extra}px`);
  span.style.setProperty("--dur", `${Math.max(4, extra / 18 + 3).toFixed(1)}s`);
}

let timer: number | undefined;

function renderProgress() {
  const s = playing;
  const show = style.progress && !!s && s.durationMs > 0;
  $("prog-row").hidden = !show;
  if (show) $("prog").style.transform = `scaleX(${Math.min(1, livePositionMs(s) / s.durationMs).toFixed(4)})`;
}

/** 1 vez por segundo, só tocando e com o fio ligado. */
function syncTimer() {
  window.clearInterval(timer);
  timer = style.progress && playing?.status === "playing" ? window.setInterval(renderProgress, 1000) : undefined;
}

function render() {
  const bare = style.text === "off" && !style.cover && !style.controls;
  $("w").toggleAttribute("data-bare", bare);
  $("w").dataset.bg = bare ? "none" : style.background;
  $("w").toggleAttribute("data-controls-left", style.controlsLeft);
  $("w").toggleAttribute("data-click", style.click);
  $("w").toggleAttribute("data-pause-overlay", style.pauseOverlay);
  $("cover").hidden = !style.cover;
  $("txt").hidden = style.text === "off";
  $("artist-row").hidden = style.text !== "both";
  canvas.hidden = !style.bars;
  $("ctl").hidden = !style.controls;
  if (playing) {
    document.body.dataset.status = playing.status;
    $("btn-play").setAttribute("aria-label", t(playing.status === "playing" ? "Pausar" : "Tocar"));
    if (playing.status !== "playing") bands = bands.map(() => 0); // pausado: barrinhas deitadas
    $("title").textContent = playing.title || "—";
    $("artist").textContent = playing.artist;
    setCover($("cover"), playing.artworkPath);
    applyAccent(playing.accentColor);
  }
  size();
  if (style.text !== "off") {
    fit($("title").parentElement!);
    fit($("artist").parentElement!);
  }
  draw();
  renderProgress();
  syncTimer();
}

initAccent();
void onNowPlaying((s) => {
  playing = s;
  render();
});
void onVizStyle((s) => {
  style = s;
  render();
});
void getVizStyle().then((s) => {
  style = s;
  render();
});
void getState().then((s) => {
  if (s) {
    playing = s;
    render();
  }
});
size();
addEventListener("resize", () => {
  size();
  draw();
});
void onViz((b) => {
  bands = b;
  draw();
});

const run = (fn: () => Promise<void>) => () => void fn().catch((e) => console.warn(e));
$("btn-play").addEventListener("click", run(togglePlayPause));
$("btn-prev").addEventListener("click", run(previous));
$("btn-next").addEventListener("click", run(next));
for (const id of ["cover", "txt"]) {
  $(id).addEventListener("click", () => {
    if (style.click) run(showPopup)();
  });
}
// Rodinha do mouse sobre o widget: volume da música, 4% por clique.
addEventListener(
  "wheel",
  (e) => {
    if (!style.wheel || !e.deltaY) return;
    run(async () => {
      const v = await getPlayerVolume();
      if (v) await setPlayerVolume(Math.min(1, Math.max(0, v.level + (e.deltaY < 0 ? 0.04 : -0.04))));
    })();
  },
  { passive: true },
);

// Widget da barra de tarefas: barrinhas que dançam (visualizer.rs manda os níveis), mais a capa e o
// nome da música, conforme o estilo escolhido nas configurações.
import "./lib/dev-mock";
import { applyAccent, initAccent } from "./lib/accent";
import { setCover } from "./lib/disc";
import { getState, getVizStyle, onNowPlaying, onViz, onVizStyle, type VizStyle } from "./lib/ipc";
import type { NowPlaying } from "./lib/state";

const $ = (id: string) => document.getElementById(id)!;
const canvas = $("viz") as HTMLCanvasElement;
const ctx = canvas.getContext("2d")!;
let bands: number[] = [];
let style: VizStyle = { bars: true, cover: false, text: "off", size: "normal", scroll: true };
let playing: NowPlaying | null = null;

function size() {
  const dpr = window.devicePixelRatio || 1;
  canvas.width = Math.round(canvas.clientWidth * dpr);
  canvas.height = Math.round(canvas.clientHeight * dpr);
}

function draw() {
  const w = canvas.width;
  const h = canvas.height;
  ctx.clearRect(0, 0, w, h);
  const n = bands.length;
  if (!n || !style.bars) return;
  const color = getComputedStyle(document.documentElement).getPropertyValue("--amber").trim() || "#e8a33d";
  const gap = w / n;
  const bar = gap * 0.6;
  ctx.fillStyle = color;
  for (let i = 0; i < n; i++) {
    const v = bands[i] / 255;
    const bh = Math.max(bar * 0.6, v * h); // sempre um tracinho, para a barra não sumir
    const x = i * gap + (gap - bar) / 2;
    ctx.globalAlpha = 0.45 + 0.55 * v;
    ctx.beginPath();
    ctx.roundRect(x, h - bh, bar, bh, bar / 2);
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

function render() {
  const bare = style.text === "off" && !style.cover;
  $("w").toggleAttribute("data-bare", bare);
  $("cover").hidden = !style.cover;
  $("txt").hidden = style.text === "off";
  $("artist-row").hidden = style.text !== "both";
  canvas.hidden = !style.bars;
  if (playing) {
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

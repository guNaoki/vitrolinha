// Visualizador da barra de tarefas: desenha as barrinhas que o Rust manda (visualizer.rs).
import "./lib/dev-mock";
import { applyAccent, initAccent } from "./lib/accent";
import { getState, onNowPlaying, onViz } from "./lib/ipc";

const canvas = document.getElementById("viz") as HTMLCanvasElement;
const ctx = canvas.getContext("2d")!;
let bands: number[] = [];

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
  if (!n) return;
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

initAccent();
void onNowPlaying((s) => applyAccent(s.accentColor));
void getState().then((s) => s && applyAccent(s.accentColor));
size();
addEventListener("resize", () => {
  size();
  draw();
});
void onViz((b) => {
  bands = b;
  draw();
});

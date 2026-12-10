// invoke/listen tipados — único ponto de contato com o Rust.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { Lyrics } from "./lyrics";
import type { NowPlaying } from "./state";

export const getState = () => invoke<NowPlaying | null>("get_state");

export const getLyrics = () => invoke<Lyrics | null>("get_lyrics");

/** Letra da faixa atual (null = limpar). Chega depois do now-playing da faixa. */
export const onLyrics = (cb: (l: Lyrics | null) => void): Promise<UnlistenFn> =>
  listen<Lyrics | null>("lyrics", (e) => cb(e.payload));

export const togglePlayPause = () => invoke<void>("toggle_play_pause");
export const next = () => invoke<void>("next");
export const previous = () => invoke<void>("previous");
export const toggleShuffle = () => invoke<void>("toggle_shuffle");
export const cycleRepeat = () => invoke<void>("cycle_repeat");
/** Pula para `positionMs` (desde o início da faixa). */
export const seek = (positionMs: number) => invoke<void>("seek", { positionMs });

/** Opções do app (o mesmo menu da bandeja, como dados) e clique numa delas. */
export type MenuEntry =
  | { kind: "check"; id: string; label: string; checked: boolean; enabled: boolean }
  | { kind: "item"; id: string; label: string; enabled: boolean }
  | { kind: "sub"; id: string; label: string; children: MenuEntry[] }
  | { kind: "separator" };
export const getMenu = () => invoke<MenuEntry[]>("get_menu");
export const menuClick = (id: string) => invoke<void>("menu_click", { id });

/** Minimiza o painel (volta pela barra de tarefas ou pelo ícone da bandeja). */
export const minimizePanel = () => invoke<void>("minimize_panel");

/** Alterna entre ocupar o monitor inteiro e a janela livre (menor, redimensionável). */
export const togglePanelSize = () => invoke<void>("toggle_panel_size");

export const onNowPlaying =(cb: (s: NowPlaying) => void): Promise<UnlistenFn> =>
  listen<NowPlaying>("now-playing", (e) => cb(e.payload));

/** Popup: `true` logo após aparecer (toca a entrada), `false` logo antes de esconder. */
export const onPopupVisible = (cb: (visible: boolean) => void): Promise<UnlistenFn> =>
  listen<boolean>("popup-visible", (e) => cb(e.payload));

/** Popup: começar a animação de saída (a janela some um instante depois). */
export const onPopupLeave = (cb: () => void): Promise<UnlistenFn> =>
  listen("popup-leave", () => cb());

/** Estante: um disco ouvido (espelha `Record` em history.rs). */
export type ShelfRecord = {
  title: string;
  artist: string;
  album: string;
  coverPath: string | null;
  plays: number;
  lastMs: number;
};
export const getHistory = () => invoke<ShelfRecord[]>("get_history");

/** Volume do sistema (0–1). `null` se não há dispositivo de saída. */
export type Volume = { level: number; muted: boolean };
export const getVolume = () => invoke<Volume | null>("get_volume");
export const setVolume = (level: number) => invoke<Volume | null>("set_volume", { level });
export const toggleMute = () => invoke<Volume | null>("toggle_mute");

/** Volume de cada app (mixer). `name` vazio = sons do sistema. */
export type AppVolume = { id: string; name: string; level: number; muted: boolean; active: boolean; music: boolean };
/** O volume da vitrola e do widget: o do app de música (`app` = nome dele) ou o do computador (`null`). */
export type PlayerVolume = Volume & { app: string | null };
export const getPlayerVolume = () => invoke<PlayerVolume | null>("get_player_volume");
export const setPlayerVolume = (level: number) => invoke<PlayerVolume | null>("set_player_volume", { level });
export const togglePlayerMute = () => invoke<PlayerVolume | null>("toggle_player_mute");
export const getMixer = () => invoke<AppVolume[]>("get_mixer");
export const setAppVolume = (id: string, level: number) => invoke<void>("set_app_volume", { id, level });
export const toggleAppMute = (id: string) => invoke<void>("toggle_app_mute", { id });
/** Abre ou fecha o mixer (a janela muda de altura). */
export const volumeExpand = (expanded: boolean) => invoke<void>("volume_expand", { expanded });

/** Call de voz do Discord (espelha `Voice` em discord.rs). */
export type VoiceMember = {
  id: string;
  name: string;
  avatarUrl: string | null;
  muted: boolean;
  deafened: boolean;
  speaking: boolean;
};
export type Voice = {
  status: "off" | "setup" | "waiting" | "authorizing" | "refused" | "connected";
  channel: string | null;
  members: VoiceMember[];
};
export const getVoice = () => invoke<Voice>("get_voice");
export const onVoice = (cb: (v: Voice) => void): Promise<UnlistenFn> =>
  listen<Voice>("voice", (e) => cb(e.payload));

/** Efeitos do disco: "off" | "soft" | "strong" (menu da bandeja). */
export type DiskFx = "off" | "soft" | "strong";
export const getDiskFx = () => invoke<DiskFx>("get_disk_fx");
export const onDiskFx = (cb: (level: DiskFx) => void): Promise<UnlistenFn> =>
  listen<DiskFx>("disk-fx", (e) => cb(e.payload));

/** Idioma da interface ("pt" | "en", já resolvido); trocar no menu da bandeja recarrega as janelas. */
export const getLang = () => invoke<"pt" | "en">("get_lang");
export const onLang = (cb: (lang: string) => void): Promise<UnlistenFn> =>
  listen<string>("lang", (e) => cb(e.payload));

/** Vinil: rotação do disco (16/33/45) e chiado ("off" | "soft" | "strong"); menu da bandeja. */
export type Vinyl = { rpm: number; crackle: "off" | "soft" | "medium" | "strong" };
export const getVinyl = () => invoke<Vinyl>("get_vinyl");
export const onVinyl = (cb: (v: Vinyl) => void): Promise<UnlistenFn> =>
  listen<Vinyl>("vinyl", (e) => cb(e.payload));

/** O popup mostra a faixa ou o aviso de uma tecla de trava (o Rust avisa antes de abrir a janela). */
export type PopupKind = { kind: "media" | "lock" | "volume"; expanded?: boolean; style: "compact" | "large"; key?: "caps" | "num" | "scroll"; on?: boolean; accent?: string; h: string; v: string };
export const onPopupKind = (cb: (k: PopupKind) => void): Promise<UnlistenFn> =>
  listen<PopupKind>("popup-kind", (e) => cb(e.payload));

/** Visualizador da barra de tarefas: níveis (0–255) de cada barrinha, ~30 vezes por segundo. */
export const onViz = (cb: (bands: number[]) => void): Promise<UnlistenFn> =>
  listen<number[]>("viz", (e) => cb(e.payload));

/** Estilo do widget da barra de tarefas (o que ele mostra); o Rust avisa a cada mudança no menu. */
export type VizStyle = { bars: boolean; cover: boolean; text: "off" | "title" | "both"; size: "compact" | "normal" | "wide"; scroll: boolean; controls: boolean;
  controlsLeft: boolean; click: boolean; wheel: boolean; centered: boolean; pauseOverlay: boolean; progress: boolean; hidePaused: boolean;
  background: "solid" | "glass" | "none"; barCount: "8" | "16" | "24"; sensitivity: "low" | "normal" | "high" };
/** Clique no widget: mostra o popup da faixa. */
export const showPopup = () => invoke<void>("show_popup");
export const getVizStyle = () => invoke<VizStyle>("get_viz_style");
export const onVizStyle = (cb: (s: VizStyle) => void): Promise<UnlistenFn> =>
  listen<VizStyle>("viz-style", (e) => cb(e.payload));

/** Cor de destaque escolhida à mão ("#rrggbb") ou nenhuma (da capa / âmbar); menu da bandeja. */
export const getAccent = () => invoke<string | null>("get_accent");
export const onAccent = (cb: (c: string | null) => void): Promise<UnlistenFn> =>
  listen<string | null>("accent", (e) => cb(e.payload));

/** "Atmosfera" do painel: brilho da cor no fundo e granulado (0–100). */
export type Look = { glow: number; grain: number };
export const getLook = () => invoke<Look>("get_look");
export const setLook = (look: Look) => invoke<void>("set_look", look);
export const onLook = (cb: (l: Look) => void): Promise<UnlistenFn> =>
  listen<Look>("look", (e) => cb(e.payload));

/** Modo de janela livre (arrastar/redimensionar) ligado? */
export const isPanelFree = () => invoke<boolean>("panel_is_free");
export const onPanelFree = (cb: (free: boolean) => void): Promise<UnlistenFn> =>
  listen<boolean>("panel-free", (e) => cb(e.payload));

/** O Rust avisa antes de esconder e depois de mostrar a janela do painel. */
export const onPanelVisible = (cb: (visible: boolean) => void): Promise<UnlistenFn> =>
  listen<boolean>("panel-visible", (e) => cb(e.payload));

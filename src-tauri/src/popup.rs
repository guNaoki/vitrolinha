//! Popup que aparece quando a faixa troca (e, se ligado, ao pausar/tocar).
//!
//! Uma thread dona do ciclo de vida: fica bloqueada (0% de CPU) enquanto o
//! popup está oculto; só enquanto ele está na tela acorda a cada `TICK` para
//! tratar o auto-hide e o click-through. Nada roda com o popup escondido.

use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager, Monitor, PhysicalPosition, PhysicalSize, WebviewWindow};
use windows::UI::ViewManagement::{UIColorType, UISettings};

use crate::{fullscreen, mixer, settings};

const LABEL: &str = "popup";
/// Medidas (lógicas) de um desenho do popup: a janela é o card mais a margem para a sombra.
struct Frame {
    w: f64,
    h: f64,
    /// Margem transparente em volta do card.
    inset: f64,
    /// Distância do card até a borda da área de trabalho.
    edge: f64,
}

/// Tamanho do popup grande em relação ao desenho original (card 616×120 + 30px de margem).
/// Tem que ser o mesmo `--s` do popup.css, que encolhe o desenho todo por essa escala.
const SCALE: f64 = 0.8;
const LARGE: Frame = Frame { w: 676.0 * SCALE, h: 180.0 * SCALE, inset: 30.0 * SCALE, edge: 24.0 * SCALE };
/// Compacto: card 356×72 com 18px de margem (as mesmas medidas do popup.css).
const COMPACT: Frame = Frame { w: 392.0, h: 108.0, inset: 18.0, edge: 12.0 };

fn frame(app: &AppHandle) -> &'static Frame {
    if settings::popup_style(app) == "large" {
        &LARGE
    } else {
        &COMPACT
    }
}

/// Quanto tempo o aviso de uma tecla de trava fica na tela.
const LOCK_MS: u64 = 2_000;
/// Painel de volume: card de 300px de largura; a altura cresce com o mixer aberto (as mesmas medidas
/// do popup.css). Fica no mesmo lugar do aviso das teclas.
const VOLUME_W: f64 = 340.0;
const VOLUME_CARD_H: f64 = 52.0;
const VOLUME_ROW_H: f64 = 36.0;
/// Quanto tempo o painel de volume fica na tela depois do último ajuste.
const VOLUME_MS: u64 = 3_000;
/// Margens da janela em volta dos cards de baixo (aviso das teclas e volume).
const BOTTOM_TOP: f64 = 12.0;
const BOTTOM_SIDE: f64 = 20.0;

/// Aviso das teclas: card de 50px de altura numa janela com 12px acima e 28px abaixo (ele sobe 20px
/// ao entrar). Fica sempre embaixo, no centro, a 16px da barra de tarefas.
const LOCK: Frame = Frame { w: 260.0, h: 90.0, inset: 12.0, edge: 16.0 };
const LOCK_BELOW: f64 = 28.0;

/// Passo de verificação enquanto visível.
const TICK: Duration = Duration::from_millis(100);
/// Duração da animação de saída no front (deixe um pouco acima do CSS).
const EXIT: Duration = Duration::from_millis(340);
/// Com o mouse em cima, o popup não some antes disso.
const HOVER_GRACE: Duration = Duration::from_millis(1_500);

/// O que o popup deve mostrar.
pub enum Msg {
    /// A faixa que está tocando.
    Media,
    /// Uma tecla de trava mudou (`key`: "caps" | "num" | "scroll").
    Lock { key: &'static str, on: bool },
    /// O volume mudou. `expand`: abrir ou fechar o mixer; `None` mantém como está.
    Volume { expand: Option<bool> },
}

/// O que está na tela: cada um tem o seu tamanho e lugar.
#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Media,
    Lock,
    /// Altura do card do volume (muda ao abrir o mixer).
    Volume(f64),
}

pub struct PopupHandle(Mutex<Sender<Msg>>);

pub fn init(app: &AppHandle) {
    let (tx, rx) = channel();
    app.manage(PopupHandle(Mutex::new(tx)));
    let app = app.clone();
    thread::Builder::new()
        .name("popup".into())
        .spawn(move || run(app, rx))
        .expect("não foi possível criar a thread do popup");
}

/// Pede para mostrar (ou renovar) o popup.
pub fn trigger(app: &AppHandle) {
    send(app, Msg::Media);
}

/// Pede o aviso de uma tecla de trava.
pub fn trigger_lock(app: &AppHandle, key: &'static str, on: bool) {
    send(app, Msg::Lock { key, on });
}

/// Pede o painel de volume.
pub fn trigger_volume(app: &AppHandle, expand: Option<bool>) {
    send(app, Msg::Volume { expand });
}

fn send(app: &AppHandle, msg: Msg) {
    if let Some(h) = app.try_state::<PopupHandle>() {
        let _ = h.0.lock().unwrap().send(msg);
    }
}

enum Phase {
    Hidden,
    Visible { deadline: Instant },
    Leaving { until: Instant },
}

fn run(app: AppHandle, rx: Receiver<Msg>) {
    let mut phase = Phase::Hidden;
    let mut click_through = true; // estado atual de ignore_cursor_events
    let mut shape = Shape::Media; // o que está na tela
    let mut expanded = false; // mixer aberto no painel de volume

    loop {
        let msg = match phase {
            Phase::Hidden => match rx.recv() {
                Ok(m) => Some(m),
                Err(_) => return,
            },
            _ => match rx.recv_timeout(TICK) {
                Ok(m) => Some(m),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            },
        };
        let now = Instant::now();

        if let Some(mut msg) = msg {
            while let Ok(m) = rx.try_recv() {
                msg = m; // agrupa pedidos em rajada: vale o último
            }
            // Cada aviso tem a sua opção e a sua duração.
            let (allowed, duration_ms) = match msg {
                Msg::Media => (settings::popup_enabled(&app), settings::popup_duration_ms(&app)),
                Msg::Lock { .. } => (settings::lock_keys_enabled(&app), LOCK_MS),
                Msg::Volume { .. } => (settings::volume_flyout(&app), VOLUME_MS),
            };
            if allowed {
                let suppressed = settings::hide_in_fullscreen(&app).then(fullscreen::suppress_reason).flatten();
                if let Some(why) = suppressed {
                    eprintln!("[popup] suprimido: {why}");
                } else {
                    let visible = matches!(phase, Phase::Visible { .. });
                    let was_volume = visible && matches!(shape, Shape::Volume(_));
                    let next = match msg {
                        Msg::Media => Shape::Media,
                        Msg::Lock { .. } => Shape::Lock,
                        Msg::Volume { expand } => {
                            expanded = expand.unwrap_or(was_volume && expanded);
                            Shape::Volume(volume_height(expanded))
                        }
                    };
                    announce(&app, &msg, expanded);
                    let duration = Duration::from_millis(duration_ms);
                    if visible && next == shape {
                        phase = Phase::Visible { deadline: now + duration }; // renova
                    } else if was_volume && matches!(next, Shape::Volume(_)) {
                        // Abriu ou fechou o mixer: só muda o tamanho, sem repetir a animação de entrada.
                        if let Some(win) = window(&app) {
                            place(&app, &win, next);
                        }
                        shape = next;
                        phase = Phase::Visible { deadline: now + duration };
                    } else if show(&app, next) {
                        shape = next;
                        click_through = true;
                        phase = Phase::Visible { deadline: now + duration };
                    }
                }
            }
        }

        match phase {
            Phase::Visible { deadline } => {
                let hover = shape != Shape::Lock && hovering(&app, shape);
                // Click-through, exceto com o mouse em cima (para o botão funcionar).
                if hover == click_through {
                    set_click_through(&app, !hover);
                    click_through = !hover;
                }
                let deadline = if hover { deadline.max(now + HOVER_GRACE) } else { deadline };
                phase = if now >= deadline {
                    let _ = app.emit_to(LABEL, "popup-leave", ());
                    Phase::Leaving { until: now + EXIT }
                } else {
                    Phase::Visible { deadline }
                };
            }
            Phase::Leaving { until } if now >= until => {
                hide(&app);
                phase = Phase::Hidden;
            }
            _ => {}
        }
    }
}

/// Diz ao front o que desenhar (antes de a janela aparecer): a faixa ou o aviso de uma tecla, e
/// em que canto da janela o card fica (o aviso é menor que a janela).
fn announce(app: &AppHandle, msg: &Msg, expanded: bool) {
    let position = settings::popup_position(app);
    let (v, h) = position.split_once('-').unwrap_or(("bottom", "center"));
    let style = settings::popup_style(app);
    let payload = match msg {
        Msg::Media => serde_json::json!({ "kind": "media", "style": style, "h": h, "v": v }),
        Msg::Lock { key, on } => {
            serde_json::json!({ "kind": "lock", "style": style, "key": key, "on": on, "accent": system_accent(), "h": h, "v": v })
        }
        Msg::Volume { .. } => {
            serde_json::json!({ "kind": "volume", "style": style, "expanded": expanded, "accent": system_accent(), "h": h, "v": v })
        }
    };
    let _ = app.emit_to(LABEL, "popup-kind", payload);
}

/// Cor de destaque do Windows, no tom claro que o sistema usa sobre fundo escuro ("#rrggbb").
fn system_accent() -> Option<String> {
    let c = UISettings::new().ok()?.GetColorValue(UIColorType::AccentLight2).ok()?;
    Some(format!("#{:02x}{:02x}{:02x}", c.R, c.G, c.B))
}

fn window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(LABEL)
}

/// Altura do card do volume: a barra principal e, com o mixer aberto, uma linha por app.
fn volume_height(expanded: bool) -> f64 {
    if !expanded {
        return VOLUME_CARD_H;
    }
    let rows = mixer::list(None).len().max(1);
    VOLUME_CARD_H + 11.0 + rows as f64 * VOLUME_ROW_H
}

fn show(app: &AppHandle, shape: Shape) -> bool {
    let Some(win) = window(app) else { return false };
    place(app, &win, shape);
    let _ = win.set_ignore_cursor_events(true);
    let _ = win.show(); // a janela é `focusable: false`: não rouba o foco
    let _ = app.emit_to(LABEL, "popup-visible", true);
    true
}

fn hide(app: &AppHandle) {
    // Avisa antes: o front pausa animações e timers.
    let _ = app.emit_to(LABEL, "popup-visible", false);
    if let Some(win) = window(app) {
        let _ = win.hide();
    }
}

fn set_click_through(app: &AppHandle, on: bool) {
    if let Some(win) = window(app) {
        let _ = win.set_ignore_cursor_events(on);
    }
}

/// O cursor está sobre o card (não só sobre a margem transparente)?
fn hovering(app: &AppHandle, shape: Shape) -> bool {
    let Some(win) = window(app) else { return false };
    let (Ok(cur), Ok(pos), Ok(size)) = (app.cursor_position(), win.outer_position(), win.outer_size())
    else {
        return false;
    };
    // Margens transparentes: (lados, em cima, embaixo).
    let (side, top, bottom) = match shape {
        Shape::Media => {
            let inset = frame(app).inset;
            (inset, inset, inset)
        }
        _ => (BOTTOM_SIDE, BOTTOM_TOP, LOCK_BELOW),
    };
    let k = win.scale_factor().unwrap_or(1.0);
    let (x0, y0) = (pos.x as f64 + side * k, pos.y as f64 + top * k);
    let (x1, y1) = (pos.x as f64 + size.width as f64 - side * k, pos.y as f64 + size.height as f64 - bottom * k);
    cur.x >= x0 && cur.x <= x1 && cur.y >= y0 && cur.y <= y1
}

/// Monitor "ativo": o que tem o cursor; senão o principal.
fn active_monitor(app: &AppHandle) -> Option<Monitor> {
    let monitors = app.available_monitors().unwrap_or_default();
    if let Ok(cur) = app.cursor_position() {
        let hit = monitors.iter().find(|m| {
            let (p, s) = (m.position(), m.size());
            cur.x >= p.x as f64
                && cur.x < p.x as f64 + s.width as f64
                && cur.y >= p.y as f64
                && cur.y < p.y as f64 + s.height as f64
        });
        if let Some(m) = hit {
            return Some(m.clone());
        }
    }
    app.primary_monitor().ok().flatten().or_else(|| monitors.into_iter().next())
}

fn place(app: &AppHandle, win: &WebviewWindow, shape: Shape) {
    // A faixa segue o mouse; o volume e as teclas ficam sempre na tela principal, onde o Windows põe os dele.
    let monitor = match shape {
        Shape::Media => active_monitor(app),
        _ => app.primary_monitor().ok().flatten().or_else(|| active_monitor(app)),
    };
    let Some(mon) = monitor else { return };
    let k = mon.scale_factor();
    let wa = mon.work_area();
    let (wa_x, wa_y) = (wa.position.x, wa.position.y);
    let (wa_w, wa_h) = (wa.size.width as i32, wa.size.height as i32);

    // O aviso das teclas e o volume ficam embaixo, no centro; a faixa, onde foi escolhido.
    let volume;
    let f = match shape {
        Shape::Media => frame(app),
        Shape::Lock => &LOCK,
        Shape::Volume(card) => {
            volume = Frame { w: VOLUME_W, h: card + BOTTOM_TOP + LOCK_BELOW, inset: BOTTOM_TOP, edge: LOCK.edge };
            &volume
        }
    };
    let w = (f.w * k).round() as i32;
    let h = (f.h * k).round() as i32;
    // O card fica `edge` px da borda: a janela sobra `inset − edge` para fora.
    let out = ((f.inset - f.edge) * k).round() as i32;

    let position = settings::popup_position(app);
    let (v, hz) = position.split_once('-').unwrap_or(("bottom", "center"));
    let (x, y) = if shape != Shape::Media {
        (wa_x + (wa_w - w) / 2, wa_y + wa_h - h + ((LOCK_BELOW - f.edge) * k).round() as i32)
    } else {
        let x = match hz {
            "left" => wa_x - out,
            "right" => wa_x + wa_w - w + out,
            _ => wa_x + (wa_w - w) / 2,
        };
        let y = match v {
            "top" => wa_y - out,
            _ => wa_y + wa_h - h + out,
        };
        (x, y)
    };

    let _ = win.set_size(PhysicalSize::new(w as u32, h as u32));
    let _ = win.set_position(PhysicalPosition::new(x, y));
    // DPI misto: repete a posição depois do tamanho (o sistema pode reescalar
    // ao cruzar para um monitor de outra escala).
    let _ = win.set_position(PhysicalPosition::new(x, y));
}

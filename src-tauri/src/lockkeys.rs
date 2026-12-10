//! Teclas que a Vitrolinha observa: as de trava (Caps, Num e Scroll Lock), para mostrar no popup se
//! ficaram ligadas ou desligadas, e as de volume, quando o painel de volume próprio está ligado.
//!
//! Para perceber que a tecla foi apertada, a Vitrolinha instala um gancho de teclado do Windows
//! (`WH_KEYBOARD_LL`) numa thread própria. O gancho olha só o código da tecla e só reage a essas;
//! nada do que você digita é lido, guardado ou enviado. Com as duas opções desligadas no menu, o
//! gancho nem é instalado.
//!
//! As teclas de volume são "engolidas" (não seguem para o Windows) para o aviso de volume dele não
//! aparecer junto; quem muda o volume é a Vitrolinha. Em tela cheia, quando o painel não aparece,
//! elas seguem normalmente para o Windows.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::Duration;

use tauri::AppHandle;
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VK_CAPITAL, VK_NUMLOCK, VK_SCROLL, VK_VOLUME_DOWN, VK_VOLUME_MUTE, VK_VOLUME_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, PostThreadMessageW, SetWindowsHookExW, TranslateMessage,
    UnhookWindowsHookEx, KBDLLHOOKSTRUCT, MSG, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_QUIT, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

use crate::{fullscreen, popup, settings, volume};

/// Teclas observadas: (código virtual, nome para o front).
const KEYS: [(u32, &str); 3] = [(VK_CAPITAL.0 as u32, "caps"), (VK_NUMLOCK.0 as u32, "num"), (VK_SCROLL.0 as u32, "scroll")];

/// Quanto cada toque muda o volume: 2%, o mesmo passo do Windows.
const STEPS: f32 = 50.0;

#[derive(Clone, Copy)]
enum Event {
    /// Índice em `KEYS`.
    Lock(usize),
    /// +1 sobe, -1 desce, 0 liga/desliga o mudo.
    Volume(i8),
    /// Tecla de volume deixada para o Windows (o motivo vai para o log).
    VolumePassed(&'static str),
}

/// Fila do gancho para a thread que decide o que mostrar (o gancho precisa ser rápido).
static EVENTS: OnceLock<Sender<Event>> = OnceLock::new();
/// O painel de volume próprio está ligado? (o gancho consulta a cada tecla)
static VOLUME_ON: AtomicBool = AtomicBool::new(false);
/// Cópia da opção "esconder em tela cheia", para o gancho.
static HIDE_IN_FULLSCREEN: AtomicBool = AtomicBool::new(true);
/// Cada tecla está pressionada agora? (a repetição automática não conta como novo aperto)
static DOWN: [AtomicBool; 3] = [AtomicBool::new(false), AtomicBool::new(false), AtomicBool::new(false)];
/// Id da thread do gancho, se ele está instalado.
static HOOK_THREAD: Mutex<Option<u32>> = Mutex::new(None);

unsafe extern "system" fn hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let info = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        if VOLUME_ON.load(Ordering::Relaxed)
            && let Some(step) = volume_step(info.vkCode)
        {
            let pressed = matches!(wparam.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
            let busy = HIDE_IN_FULLSCREEN.load(Ordering::Relaxed).then(fullscreen::suppress_reason).flatten();
            // Segurar a tecla repete, como no Windows.
            if pressed && let Some(tx) = EVENTS.get() {
                let _ = tx.send(busy.map_or(Event::Volume(step), Event::VolumePassed));
            }
            if busy.is_none() {
                return LRESULT(1); // não segue adiante: o Windows não mostra o aviso dele
            }
        }
        if let Some(idx) = KEYS.iter().position(|(vk, _)| *vk == info.vkCode) {
            match wparam.0 as u32 {
                WM_KEYDOWN | WM_SYSKEYDOWN => {
                    if !DOWN[idx].swap(true, Ordering::Relaxed)
                        && let Some(tx) = EVENTS.get() {
                            let _ = tx.send(Event::Lock(idx));
                        }
                }
                WM_KEYUP | WM_SYSKEYUP => DOWN[idx].store(false, Ordering::Relaxed),
                _ => {}
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

fn volume_step(vk: u32) -> Option<i8> {
    match vk {
        v if v == VK_VOLUME_UP.0 as u32 => Some(1),
        v if v == VK_VOLUME_DOWN.0 as u32 => Some(-1),
        v if v == VK_VOLUME_MUTE.0 as u32 => Some(0),
        _ => None,
    }
}

/// Liga ou desliga o gancho conforme as opções do menu (chamada na inicialização e ao mudar).
pub fn apply(app: &AppHandle) {
    let volume_on = settings::volume_flyout(app);
    VOLUME_ON.store(volume_on, Ordering::Relaxed);
    HIDE_IN_FULLSCREEN.store(settings::hide_in_fullscreen(app), Ordering::Relaxed);
    let want = volume_on || settings::lock_keys_enabled(app);
    let mut running = HOOK_THREAD.lock().unwrap();
    match (want, *running) {
        (true, None) => {
            for d in &DOWN {
                d.store(false, Ordering::Relaxed);
            }
            let (tx, rx) = channel::<Event>();
            let _ = EVENTS.set(tx); // a fila vale para o processo todo; a 2ª vez já está lá
            let id = start_hook_thread();
            *running = id;
            // A thread que decide o que mostrar nasce uma vez só (a fila fica com ela).
            static WORKER: OnceLock<()> = OnceLock::new();
            if WORKER.set(()).is_ok() {
                let app = app.clone();
                thread::Builder::new().name("lockkeys".into()).spawn(move || worker(app, rx)).ok();
            } else {
                drop(rx);
            }
        }
        (false, Some(id)) => {
            unsafe {
                let _ = PostThreadMessageW(id, WM_QUIT, WPARAM(0), LPARAM(0));
            }
            *running = None;
        }
        _ => {}
    }
}

/// Thread com a fila de mensagens que o gancho de baixo nível exige. Devolve o id dela.
fn start_hook_thread() -> Option<u32> {
    let (id_tx, id_rx) = channel::<u32>();
    thread::Builder::new()
        .name("lockkeys-hook".into())
        .spawn(move || unsafe {
            let handle = match SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), None, 0) {
                Ok(h) => h,
                Err(e) => {
                    eprintln!("[teclas] não consegui instalar o gancho de teclado: {e}");
                    return;
                }
            };
            let _ = id_tx.send(GetCurrentThreadId());
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let _ = UnhookWindowsHookEx(handle);
        })
        .ok()?;
    id_rx.recv_timeout(Duration::from_secs(2)).ok()
}

/// Trata o que o gancho viu: muda o volume ou lê o estado novo da tecla de trava.
fn worker(app: AppHandle, rx: std::sync::mpsc::Receiver<Event>) {
    while let Ok(event) = rx.recv() {
        let idx = match event {
            Event::VolumePassed(why) => {
                eprintln!("[volume] tecla deixada para o Windows: {why}");
                continue;
            }
            Event::Volume(step) => {
                eprintln!("[volume] tecla recebida ({step})");
                change_volume(step);
                popup::trigger_volume(&app, None);
                continue;
            }
            Event::Lock(idx) => idx,
        };
        if !settings::lock_keys_enabled(&app) {
            continue;
        }
        thread::sleep(Duration::from_millis(60)); // o gancho roda antes de a tecla fazer efeito
        let (vk, name) = KEYS[idx];
        let on = unsafe { GetKeyState(vk as i32) } & 1 != 0;
        eprintln!("[teclas] {name} {}", if on { "ligada" } else { "desligada" });
        popup::trigger_lock(&app, name, on);
    }
}

fn change_volume(step: i8) {
    if step == 0 {
        volume::toggle_mute();
    } else if let Some(now) = volume::get() {
        volume::set(next_level(now.level, step));
    }
}

/// O próximo degrau de 2% (arredonda antes, para o erro do ponto flutuante não acumular).
fn next_level(level: f32, step: i8) -> f32 {
    (((level * STEPS).round() + f32::from(step)) / STEPS).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_anda_de_2_em_2_por_cento() {
        assert!((next_level(0.50, 1) - 0.52).abs() < 1e-6);
        assert!((next_level(0.499_999, -1) - 0.48).abs() < 1e-6);
        assert_eq!(next_level(1.0, 1), 1.0);
        assert_eq!(next_level(0.0, -1), 0.0);
    }
}

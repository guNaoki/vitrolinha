//! Aviso das teclas de trava (Caps Lock, Num Lock, Scroll Lock): mostra no popup se ficou ligada
//! ou desligada.
//!
//! Para perceber que a tecla foi apertada, a Vitrolinha instala um gancho de teclado do Windows
//! (`WH_KEYBOARD_LL`) numa thread própria. O gancho olha só o código da tecla e só reage a estas
//! três; nada do que você digita é lido, guardado ou enviado. Com a opção desligada no menu, o
//! gancho nem é instalado.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::Duration;

use tauri::AppHandle;
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CAPITAL, VK_NUMLOCK, VK_SCROLL};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, PostThreadMessageW, SetWindowsHookExW, TranslateMessage,
    UnhookWindowsHookEx, KBDLLHOOKSTRUCT, MSG, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_QUIT, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

use crate::{popup, settings};

/// Teclas observadas: (código virtual, nome para o front).
const KEYS: [(u32, &str); 3] = [(VK_CAPITAL.0 as u32, "caps"), (VK_NUMLOCK.0 as u32, "num"), (VK_SCROLL.0 as u32, "scroll")];

/// Fila do gancho para a thread que decide o que mostrar (o gancho precisa ser rápido).
static EVENTS: OnceLock<Sender<usize>> = OnceLock::new();
/// Cada tecla está pressionada agora? (a repetição automática não conta como novo aperto)
static DOWN: [AtomicBool; 3] = [AtomicBool::new(false), AtomicBool::new(false), AtomicBool::new(false)];
/// Id da thread do gancho, se ele está instalado.
static HOOK_THREAD: Mutex<Option<u32>> = Mutex::new(None);

unsafe extern "system" fn hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let info = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        if let Some(idx) = KEYS.iter().position(|(vk, _)| *vk == info.vkCode) {
            match wparam.0 as u32 {
                WM_KEYDOWN | WM_SYSKEYDOWN => {
                    if !DOWN[idx].swap(true, Ordering::Relaxed) {
                        if let Some(tx) = EVENTS.get() {
                            let _ = tx.send(idx);
                        }
                    }
                }
                WM_KEYUP | WM_SYSKEYUP => DOWN[idx].store(false, Ordering::Relaxed),
                _ => {}
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

/// Liga ou desliga o gancho conforme a opção do menu (chamada na inicialização e ao mudar).
pub fn apply(app: &AppHandle) {
    let want = settings::lock_keys_enabled(app);
    let mut running = HOOK_THREAD.lock().unwrap();
    match (want, *running) {
        (true, None) => {
            for d in &DOWN {
                d.store(false, Ordering::Relaxed);
            }
            let (tx, rx) = channel::<usize>();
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

/// Espera o sistema aplicar a mudança e lê o estado novo da tecla.
fn worker(app: AppHandle, rx: std::sync::mpsc::Receiver<usize>) {
    while let Ok(idx) = rx.recv() {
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

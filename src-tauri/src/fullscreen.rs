//! Detecta jogo/tela cheia/apresentação, quando o popup e o widget não devem aparecer.

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Shell::{
    SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId};

/// `Some(motivo)` se o popup deve ser suprimido agora.
pub fn suppress_reason() -> Option<&'static str> {
    // Falha ao consultar → não suprime (melhor mostrar do que sumir para sempre).
    match unsafe { SHQueryUserNotificationState() }.ok()? {
        // "Ocupado" às vezes fica preso sem nada em tela cheia (sobreposições, papel de parede animado):
        // só vale se a janela da frente cobre mesmo o monitor inteiro.
        s if s == QUNS_BUSY => foreground_is_fullscreen().then_some("tela cheia (QUNS_BUSY)"),
        s if s == QUNS_RUNNING_D3D_FULL_SCREEN => Some("jogo em tela cheia (QUNS_RUNNING_D3D_FULL_SCREEN)"),
        s if s == QUNS_PRESENTATION_MODE => Some("modo apresentação (QUNS_PRESENTATION_MODE)"),
        _ => None,
    }
}

/// A janela da frente é de outro programa (não a área de trabalho nem a barra) e cobre o monitor todo?
fn foreground_is_fullscreen() -> bool {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_invalid() {
            return false;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == GetCurrentProcessId() {
            return false;
        }
        let mut class = [0u16; 64];
        let len = GetClassNameW(hwnd, &mut class).max(0) as usize;
        if is_shell_class(&String::from_utf16_lossy(&class[..len])) {
            return false;
        }
        let mut window = RECT::default();
        if GetWindowRect(hwnd, &mut window).is_err() {
            return false;
        }
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info).as_bool() {
            return false;
        }
        covers(&window, &info.rcMonitor)
    }
}

/// Área de trabalho, barra de tarefas e telas do próprio Windows.
fn is_shell_class(class: &str) -> bool {
    matches!(class, "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Windows.UI.Core.CoreWindow")
}

fn covers(window: &RECT, monitor: &RECT) -> bool {
    window.left <= monitor.left && window.top <= monitor.top && window.right >= monitor.right && window.bottom >= monitor.bottom
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT { left, top, right, bottom }
    }

    #[test]
    fn so_tela_cheia_de_verdade_cobre_o_monitor() {
        let monitor = rect(0, 0, 1920, 1080);
        assert!(covers(&rect(0, 0, 1920, 1080), &monitor));
        // Janela maximizada: sobra a barra de tarefas embaixo.
        assert!(!covers(&rect(-8, -8, 1928, 1040), &monitor));
        // Sobreposição com 1 px a menos.
        assert!(!covers(&rect(0, 0, 1919, 1080), &monitor));
    }
}

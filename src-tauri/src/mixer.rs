//! Volume de cada app (o "mixer"), pelas sessões de áudio do Core Audio.
//!
//! Um app pode ter várias sessões (um navegador abre várias): aqui elas viram uma linha só, agrupadas
//! pelo nome do executável, e um ajuste vale para todas. Nada roda em segundo plano: o painel de
//! volume consulta enquanto está aberto.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use serde::Serialize;
use windows::core::{Interface, BOOL, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, S_OK};
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::{
    eConsole, eRender, AudioSessionStateExpired, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator,
    ISimpleAudioVolume, MMDeviceEnumerator,
};
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowThreadProcessId};

/// Identificador da linha "sons do sistema".
const SYSTEM: &str = "system";
/// Linhas que cabem no painel.
pub const MAX_ROWS: usize = 8;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppVolume {
    pub id: String,
    /// Nome do app; vazio nos sons do sistema (o front traduz).
    pub name: String,
    /// 0.0 – 1.0
    pub level: f32,
    pub muted: bool,
    /// Está saindo som dele agora.
    pub active: bool,
    /// É o app da música que a Vitrolinha está mostrando.
    pub music: bool,
}

struct Session {
    id: String,
    path: String,
    volume: ISimpleAudioVolume,
    meter: Option<IAudioMeterInformation>,
}

/// Sessões de áudio abertas no dispositivo de saída padrão.
fn sessions() -> windows::core::Result<Vec<Session>> {
    // Chamado de threads do Tauri: garante COM (o erro "já inicializado de outro modo" não importa).
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let mut out = Vec::new();
    unsafe {
        let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?;
        let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
        let list = manager.GetSessionEnumerator()?;
        for i in 0..list.GetCount()? {
            // Uma sessão que falhe (app fechando) não derruba a lista.
            let Ok(control) = list.GetSession(i) else { continue };
            if control.GetState().is_ok_and(|s| s == AudioSessionStateExpired) {
                continue;
            }
            let Ok(control2) = control.cast::<IAudioSessionControl2>() else { continue };
            let Ok(volume) = control.cast::<ISimpleAudioVolume>() else { continue };
            let (id, path) = if control2.IsSystemSoundsSession() == S_OK {
                (SYSTEM.to_string(), String::new())
            } else {
                let Some(path) = control2.GetProcessId().ok().and_then(process_path) else { continue };
                (file_name(&path).to_lowercase(), path)
            };
            out.push(Session { id, path, volume, meter: control.cast::<IAudioMeterInformation>().ok() });
        }
    }
    Ok(out)
}

/// Uma linha por app: o da música primeiro, os outros em ordem alfabética, os sons do sistema por
/// último. `source` é o identificador de mídia do app que está tocando.
pub fn list(source: Option<&str>) -> Vec<AppVolume> {
    let Ok(sessions) = sessions() else { return Vec::new() };
    let music = source.and_then(exe_for_source);
    let mut rows: Vec<AppVolume> = Vec::new();
    for s in sessions {
        let level = unsafe { s.volume.GetMasterVolume() }.unwrap_or(1.0);
        let muted = unsafe { s.volume.GetMute() }.is_ok_and(|m| m.as_bool());
        let active = s.meter.as_ref().is_some_and(|m| unsafe { m.GetPeakValue() }.is_ok_and(|p| p > 0.001));
        match rows.iter_mut().find(|r| r.id == s.id) {
            Some(row) => {
                row.muted &= muted;
                row.active |= active;
            }
            None => {
                let is_music = music.as_deref() == Some(s.id.as_str());
                let name = if s.id == SYSTEM {
                    String::new()
                } else if is_music && source.is_some_and(|a| a.to_lowercase().contains("music.youtube.com")) {
                    // Para o Windows é o navegador; aqui aparece pelo nome do que está tocando.
                    "YouTube Music".to_string()
                } else {
                    display_name(&s.path)
                };
                rows.push(AppVolume { id: s.id, name, level, muted, active, music: is_music });
            }
        }
    }
    rows.sort_by_key(|r| (!r.music, r.id == SYSTEM, r.name.to_lowercase()));
    rows.truncate(MAX_ROWS);
    rows
}

/// A linha do app que está tocando, se ele tem som aberto.
pub fn music(source: &str) -> Option<AppVolume> {
    list(Some(source)).into_iter().find(|r| r.music)
}

/// De qual executável é a mídia: "Spotify.exe", "MSEdge", "music.youtube.com-XXXX!App"...
fn exe_for_source(source: &str) -> Option<String> {
    if let Some(exe) = known_exe(source) {
        return Some(exe);
    }
    // Um site instalado como app não diz qual é o navegador: pergunta de quem é a janela dele.
    static CACHE: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    if let Some(exe) = cache.lock().unwrap().get(source) {
        return Some(exe.clone());
    }
    let exe = window_exe(source)?;
    cache.lock().unwrap().insert(source.to_string(), exe.clone());
    Some(exe)
}

/// Os casos em que o próprio identificador já diz o executável.
fn known_exe(source: &str) -> Option<String> {
    let lower = source.to_lowercase();
    if lower.ends_with(".exe") {
        return Some(file_name(&lower).to_string());
    }
    [
        ("spotify", "spotify.exe"),
        ("opera", "opera.exe"),
        ("msedge", "msedge.exe"),
        ("chrome", "chrome.exe"),
        ("firefox", "firefox.exe"),
        ("vlc", "vlc.exe"),
    ]
    .iter()
    .find(|(part, _)| lower.contains(part))
    .map(|(_, exe)| (*exe).to_string())
}

/// Executável dono da janela que tem esse identificador de app.
fn window_exe(source: &str) -> Option<String> {
    struct Search<'a> {
        source: &'a str,
        pid: u32,
    }
    unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> BOOL {
        // SAFETY: `data` aponta para o `Search` que vive durante todo o EnumWindows.
        let search = unsafe { &mut *(data.0 as *mut Search) };
        if app_id(hwnd).is_some_and(|id| id == search.source) {
            unsafe { GetWindowThreadProcessId(hwnd, Some(&mut search.pid)) };
            return BOOL(0); // achou: para de procurar
        }
        BOOL(1)
    }
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let mut search = Search { source, pid: 0 };
    // Parar no meio faz o EnumWindows devolver erro: o que vale é o pid.
    let _ = unsafe { EnumWindows(Some(visit), LPARAM(&mut search as *mut Search as isize)) };
    process_path(search.pid).map(|path| file_name(&path).to_lowercase())
}

fn app_id(hwnd: HWND) -> Option<String> {
    unsafe {
        let store: IPropertyStore = SHGetPropertyStoreForWindow(hwnd).ok()?;
        let value = store.GetValue(&PKEY_AppUserModel_ID).ok()?;
        let text = PropVariantToStringAlloc(&value).ok()?;
        let id = text.to_string().ok();
        CoTaskMemFree(Some(text.0 as *const _));
        id.filter(|s| !s.is_empty())
    }
}

/// Ajusta o volume (0–1) de um app. Subir tira do mudo, como o mixer do Windows.
pub fn set(id: &str, level: f32) {
    let level = level.clamp(0.0, 1.0);
    for s in sessions().unwrap_or_default().iter().filter(|s| s.id == id) {
        unsafe {
            let _ = s.volume.SetMasterVolume(level, std::ptr::null());
            if level > 0.0 {
                let _ = s.volume.SetMute(false, std::ptr::null());
            }
        }
    }
}

pub fn toggle_mute(id: &str) {
    let all = sessions().unwrap_or_default();
    let mine: Vec<&Session> = all.iter().filter(|s| s.id == id).collect();
    let muted = mine.iter().all(|s| unsafe { s.volume.GetMute() }.is_ok_and(|m| m.as_bool()));
    for s in mine {
        let _ = unsafe { s.volume.SetMute(!muted, std::ptr::null()) };
    }
}

fn process_path(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let result = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(process);
        result.ok()?;
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    }
}

fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

/// "C:\...\msedge.exe" → "Microsoft Edge" (a descrição gravada no executável), com cache.
fn display_name(path: &str) -> String {
    static CACHE: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    if let Some(name) = cache.lock().unwrap().get(path) {
        return name.clone();
    }
    let name = description(path).unwrap_or_else(|| plain_name(path));
    cache.lock().unwrap().insert(path.to_string(), name.clone());
    name
}

/// Sem descrição no arquivo: o nome do executável sem ".exe", com a primeira letra maiúscula.
fn plain_name(path: &str) -> String {
    let stem = Path::new(file_name(path)).file_stem().and_then(|s| s.to_str()).unwrap_or("App");
    let mut chars = stem.chars();
    chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

fn description(path: &str) -> Option<String> {
    let path = HSTRING::from(path);
    unsafe {
        let size = GetFileVersionInfoSizeW(&path, None);
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        GetFileVersionInfoW(&path, None, size, data.as_mut_ptr().cast()).ok()?;

        let query = |key: &str| {
            let key = HSTRING::from(key);
            let mut value = std::ptr::null_mut();
            let mut len = 0u32;
            let found = VerQueryValueW(data.as_ptr().cast(), PCWSTR(key.as_ptr()), &mut value, &mut len).as_bool();
            (found && len > 0).then_some((value, len))
        };
        // O primeiro idioma do arquivo: dois números de 16 bits (idioma e página de código).
        let (translation, len) = query(r"\VarFileInfo\Translation")?;
        if len < 4 {
            return None;
        }
        let pair = std::slice::from_raw_parts(translation as *const u16, 2);
        let (value, len) = query(&format!(r"\StringFileInfo\{:04x}{:04x}\FileDescription", pair[0], pair[1]))?;
        let text = String::from_utf16_lossy(std::slice::from_raw_parts(value as *const u16, len as usize));
        let text = text.trim_end_matches('\0').trim();
        (!text.is_empty()).then(|| text.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nome_vem_do_executavel_quando_nao_ha_descricao() {
        assert_eq!(plain_name(r"C:\Jogos\fortnite.exe"), "Fortnite");
        assert_eq!(file_name(r"C:\Jogos\fortnite.exe"), "fortnite.exe");
    }

    #[test]
    fn identificador_de_midia_vira_executavel() {
        assert_eq!(known_exe("Spotify.exe").as_deref(), Some("spotify.exe"));
        assert_eq!(known_exe("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify").as_deref(), Some("spotify.exe"));
        assert_eq!(known_exe("OperaSoftware.OperaGXWebBrowser.1756016046").as_deref(), Some("opera.exe"));
        assert_eq!(known_exe("MSEdge").as_deref(), Some("msedge.exe"));
        // Site instalado como app: só a janela sabe.
        assert_eq!(known_exe("music.youtube.com-5929F88E_vezhnr0wkvrcy!App"), None);
    }
}

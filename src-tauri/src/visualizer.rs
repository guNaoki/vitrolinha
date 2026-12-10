//! Visualizador de áudio na barra de tarefas: barrinhas que dançam com o som que sai do
//! computador.
//!
//! Captura o que o dispositivo de saída padrão está tocando (WASAPI "loopback", sem microfone),
//! calcula as faixas de frequência com uma FFT própria e manda os valores para uma janelinha
//! transparente, sem borda e que ignora o mouse, posta em cima da barra de tarefas. Só gasta
//! CPU enquanto está ligado, algo toca e nenhuma tela cheia está na frente; fora disso a
//! captura é fechada e a janela escondida. O áudio nunca é gravado nem sai do programa.

use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use windows::core::w;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Media::Audio::{
    eConsole, eRender, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator, MMDeviceEnumerator, AUDCLNT_BUFFERFLAGS_SILENT,
    AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK,
};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, FindWindowW, GetWindowRect, SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
};

use crate::{fullscreen, media, settings};

const LABEL: &str = "viz";
/// Barrinhas desenhadas.
pub const BANDS: usize = 24;
/// Tamanho da janela (lógico): a altura é fixa; a largura depende do que o widget mostra.
const WIN_H: f64 = 32.0;
/// Só as barrinhas (o visual de sempre).
const BARS_ONLY_W: f64 = 132.0;
/// Peças do widget com texto ou capa: margem, capa, espaço entre peças, barrinhas e largura do texto.
const PAD: f64 = 6.0;
const COVER_W: f64 = 24.0;
const GAP: f64 = 8.0;
const BARS_W: f64 = 64.0;
/// Três botões de 22px com 3px entre eles.
const CONTROLS_W: f64 = 72.0;

/// Largura lógica da janela para o estilo escolhido (deve bater com o CSS de `viz.html`).
fn width_for(style: &settings::VizStyle) -> f64 {
    let text_w = match (style.text.as_str(), style.size.as_str()) {
        ("off", _) => 0.0,
        (_, "compact") => 96.0,
        (_, "wide") => 240.0,
        _ => 160.0,
    };
    if style.text == "off" && !style.cover && !style.controls {
        return BARS_ONLY_W;
    }
    let parts =
        [(style.cover, COVER_W), (text_w > 0.0, text_w), (style.controls, CONTROLS_W), (style.bars, BARS_W)];
    let shown: Vec<f64> = parts.iter().filter(|(on, _)| *on).map(|(_, w)| *w).collect();
    2.0 * PAD + shown.iter().sum::<f64>() + GAP * (shown.len().saturating_sub(1)) as f64
}

/// O estilo mudou no menu: avisa o widget e reposiciona a janela (o tamanho muda com o estilo).
pub fn apply_style(app: &AppHandle) {
    let style = settings::viz_style(app);
    let _ = app.emit_to(LABEL, "viz-style", style);
    if let Some(win) = app.get_webview_window(LABEL) {
        place(app, &win);
    }
}
/// De quanto em quanto tempo o widget volta para cima da barra de tarefas.
const RAISE_EVERY: Duration = Duration::from_millis(250);

/// A barra de tarefas também é "sempre no topo" e passa por cima quando é clicada. O
/// `set_always_on_top` do Tauri não faz nada se a janela já está marcada assim, por isso a chamada direta.
fn raise(win: &WebviewWindow) {
    if let Ok(hwnd) = win.hwnd() {
        let _ = unsafe { SetWindowPos(HWND(hwnd.0), Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
    }
}
/// Amostras por FFT (potência de 2).
const FFT_N: usize = 1024;
/// Intervalo entre quadros enviados (≈ 30 por segundo).
const FRAME: Duration = Duration::from_millis(33);
/// Faixa de frequências mostrada.
const F_LO: f32 = 60.0;
const F_HI: f32 = 14_000.0;

#[derive(Default)]
pub struct VizState {
    generation: AtomicU64,
}

/// (Re)começa conforme a configuração: chamada na inicialização e ao mudar no menu.
pub fn reload(app: &AppHandle) {
    let generation = app.state::<VizState>().generation.fetch_add(1, Ordering::SeqCst) + 1;
    if !settings::visualizer_enabled(app) {
        close_window(app);
        return;
    }
    let app = app.clone();
    thread::Builder::new()
        .name("visualizador".into())
        .spawn(move || run(app, generation))
        .ok();
}

fn stale(app: &AppHandle, generation: u64) -> bool {
    app.state::<VizState>().generation.load(Ordering::SeqCst) != generation
}

fn close_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window(LABEL) {
        let _ = win.destroy();
    }
}

/// ("playing" | "paused" | ...) da faixa atual, se há uma com título.
fn status(app: &AppHandle) -> Option<String> {
    let state = app.state::<media::SharedState>();
    let now = state.now.lock().unwrap();
    now.as_ref().filter(|n| !n.title.is_empty()).map(|n| n.status.to_string())
}

fn run(app: AppHandle, generation: u64) {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    eprintln!("[visualizador] ligado (geração {generation})");
    let mut win: Option<WebviewWindow> = None;
    let mut capture: Option<Capture> = None;
    let mut dsp = Dsp::new();
    let mut shown = false;
    let mut last_place = Instant::now() - Duration::from_secs(10);
    let mut last_frame = Instant::now();
    let mut style = settings::viz_style(&app);
    let mut last_raise = Instant::now();

    while !stale(&app, generation) {
        let status = status(&app);
        let playing = status.as_deref() == Some("playing");
        // Se dá para clicar nele, o widget continua na barra pausado (para voltar a tocar por ali).
        let paused = status.as_deref() == Some("paused");
        let wanted = playing || (paused && style.interactive() && !style.hide_paused);
        let active = wanted && !(settings::hide_in_fullscreen(&app) && fullscreen::suppress_reason().is_some());
        if !active {
            // Parado, pausado ou com uma tela cheia na frente: nada de captura, janela escondida.
            capture = None;
            if shown {
                if let Some(w) = &win {
                    let _ = w.hide();
                    crate::windows::set_memory_low(w, true); // escondida por muito tempo: o navegador embutido encolhe
                }
                shown = false;
            }
            thread::sleep(Duration::from_millis(750)); // ocioso: sem pressa para voltar
            style = settings::viz_style(&app);
            continue;
        }

        if win.is_none() {
            win = create_window(&app);
            if win.is_none() {
                thread::sleep(Duration::from_secs(2));
                continue;
            }
        }
        let w = win.as_ref().unwrap();
        // Repete a posição de tempos em tempos (a bandeja muda de largura).
        if !shown || last_place.elapsed() > Duration::from_secs(1) {
            place(&app, w);
            style = settings::viz_style(&app);
            if !shown {
                crate::windows::set_memory_low(w, false);
                let _ = w.show();
                shown = true;
            }
            last_place = Instant::now();
        }
        if last_raise.elapsed() >= RAISE_EVERY {
            raise(w);
            last_raise = Instant::now();
        }

        if !style.bars || !playing {
            // Pausado ou sem barrinhas: não precisa ouvir o áudio do computador.
            capture = None;
            thread::sleep(Duration::from_millis(250));
            continue;
        }
        if capture.is_none() {
            capture = Capture::open().map_err(|e| eprintln!("[visualizador] sem captura de áudio: {e}")).ok();
            if capture.is_none() {
                thread::sleep(Duration::from_secs(2));
                continue;
            }
        }
        let cap = capture.as_mut().unwrap();
        match cap.drain(&mut dsp) {
            Ok(()) => {}
            Err(e) => {
                eprintln!("[visualizador] captura interrompida ({e}); reabrindo");
                capture = None;
                continue;
            }
        }
        // O dispositivo de saída padrão mudou (fones, HDMI...)? Reabre na próxima volta.
        if cap.device_changed() {
            capture = None;
            continue;
        }

        if last_frame.elapsed() >= FRAME {
            last_frame = Instant::now();
            let bands = dsp.bands();
            let _ = app.emit_to(LABEL, "viz", bands);
        }
        thread::sleep(Duration::from_millis(10));
    }
    eprintln!("[visualizador] desligado (geração {generation})");
}

fn create_window(app: &AppHandle) -> Option<WebviewWindow> {
    if let Some(w) = app.get_webview_window(LABEL) {
        return Some(w);
    }
    let built = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("viz.html".into()))
        .title("Vitrolinha — visualizador")
        .inner_size(width_for(&settings::viz_style(app)), WIN_H)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .focusable(false)
        .visible(false)
        .build();
    match built {
        Ok(w) => {
            // Sem nenhuma função de clique, o mouse passa direto para a barra de tarefas.
            let _ = w.set_ignore_cursor_events(!settings::viz_style(app).interactive());
            Some(w)
        }
        Err(e) => {
            eprintln!("[visualizador] não consegui criar a janela: {e}");
            None
        }
    }
}

/// Retângulo (px físicos) de uma janela do sistema pelo nome da classe.
fn class_rect(parent: Option<HWND>, class: windows::core::PCWSTR) -> Option<RECT> {
    unsafe {
        let hwnd = match parent {
            None => FindWindowW(class, None).ok()?,
            Some(p) => FindWindowExW(Some(p), None, class, None).ok()?,
        };
        let mut r = RECT::default();
        GetWindowRect(hwnd, &mut r).ok()?;
        Some(r)
    }
}

/// Barras de tarefas do Windows: a principal primeiro, depois a de cada outra tela.
pub fn taskbars() -> Vec<HWND> {
    let mut list = Vec::new();
    unsafe {
        if let Ok(main) = FindWindowW(w!("Shell_TrayWnd"), None) {
            list.push(main);
        }
        let mut previous = None;
        while let Ok(other) = FindWindowExW(None, previous, w!("Shell_SecondaryTrayWnd"), None) {
            if other.is_invalid() || list.len() > 8 {
                break;
            }
            list.push(other);
            previous = Some(other);
        }
    }
    list
}

/// Põe a janela dentro da barra de tarefas escolhida: perto da bandeja (padrão), à esquerda ou no centro.
/// Com a barra na lateral, fica no pé dela.
fn place(app: &AppHandle, win: &WebviewWindow) {
    let list = taskbars();
    let index = settings::viz_monitor(app).min(list.len().saturating_sub(1));
    let Some(&taskbar) = list.get(index) else { return };
    let mut bar = RECT::default();
    if unsafe { GetWindowRect(taskbar, &mut bar) }.is_err() {
        return;
    }
    let (bw, bh) = (bar.right - bar.left, bar.bottom - bar.top);
    // Escala da tela onde a barra está.
    let (cx, cy) = (bar.left + bw / 2, bar.top + bh / 2);
    let k = app
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .find(|m| {
            let (p, s) = (m.position(), m.size());
            cx >= p.x && cx < p.x + s.width as i32 && cy >= p.y && cy < p.y + s.height as i32
        })
        .map_or(1.0, |m| m.scale_factor());

    let style = settings::viz_style(app);
    let _ = win.set_ignore_cursor_events(!style.interactive());
    let (w, h) = ((width_for(&style) * k).round() as i32, (WIN_H * k).round() as i32);
    let _ = win.set_size(PhysicalSize::new(w as u32, h as u32));
    let offset = (style.offset.parse::<f64>().unwrap_or(0.0) * k) as i32;

    let (x, y) = if bw >= bh {
        // Barra horizontal (embaixo ou em cima). Só a principal tem a bandeja como janela própria;
        // nas outras, o relógio ocupa os últimos ~120px.
        let tray_left = class_rect(Some(taskbar), w!("TrayNotifyWnd"))
            .map(|r| r.left)
            .filter(|l| *l > bar.left + bw / 2) // a bandeja fica na metade da direita
            .unwrap_or(bar.right - ((if index == 0 { 320.0 } else { 120.0 }) * k) as i32);
        let x = match settings::visualizer_position(app).as_str() {
            "left" => bar.left + (16.0 * k) as i32 + offset,
            "center" => bar.left + (bw - w) / 2 + offset,
            _ => tray_left - w - (12.0 * k) as i32 - offset,
        };
        (x, bar.top + (bh - h) / 2)
    } else {
        (bar.left + (bw - w) / 2, bar.bottom - h - (16.0 * k) as i32 - offset)
    };
    let _ = win.set_position(PhysicalPosition::new(x, y));
    // DPI diferente entre telas: o Windows pode reescalar ao cruzar, então repete o tamanho.
    let _ = win.set_size(PhysicalSize::new(w as u32, h as u32));
}

// ---------------------------------------------------------------- captura

/// Captura do que toca no dispositivo de saída padrão (loopback).
struct Capture {
    client: IAudioClient,
    reader: IAudioCaptureClient,
    channels: usize,
    float: bool,
    rate: f32,
    device_id: String,
    last_check: Instant,
}

fn default_device_id() -> windows::core::Result<(IMMDeviceEnumerator, windows::Win32::Media::Audio::IMMDevice, String)> {
    unsafe {
        let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole)?;
        let id = device.GetId()?;
        let text = id.to_string().unwrap_or_default();
        CoTaskMemFree(Some(id.0 as *const _));
        Ok((enumerator, device, text))
    }
}

impl Capture {
    fn open() -> windows::core::Result<Self> {
        unsafe {
            let (_enumerator, device, device_id) = default_device_id()?;
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
            let format = client.GetMixFormat()?;
            let (tag, channels, rate, bits) = ((*format).wFormatTag, (*format).nChannels, (*format).nSamplesPerSec, (*format).wBitsPerSample);
            // O formato de mistura do Windows quase sempre é float de 32 bits; o resto é PCM de 16.
            let float = bits == 32 && (tag == 3 || tag == 0xFFFE);
            let init = client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 10_000_000, 0, format, None);
            CoTaskMemFree(Some(format as *const _));
            init?;
            let reader: IAudioCaptureClient = client.GetService()?;
            client.Start()?;
            let now = Instant::now();
            eprintln!("[visualizador] captura aberta ({channels} canais, {rate} Hz, {bits} bits)");
            Ok(Self { client, reader, channels: channels.max(1) as usize, float: float || bits != 16, rate: rate as f32, device_id, last_check: now })
        }
    }

    /// Lê tudo o que chegou e entrega, em mono, ao processador.
    fn drain(&mut self, dsp: &mut Dsp) -> windows::core::Result<()> {
        dsp.rate = self.rate;
        let mut got_any = false;
        unsafe {
            loop {
                if self.reader.GetNextPacketSize()? == 0 {
                    break;
                }
                let (mut data, mut frames, mut flags) = (std::ptr::null_mut::<u8>(), 0u32, 0u32);
                self.reader.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
                let n = frames as usize;
                if flags & (AUDCLNT_BUFFERFLAGS_SILENT.0 as u32) != 0 || data.is_null() {
                    dsp.push_silence(n);
                } else if self.float {
                    let s = std::slice::from_raw_parts(data as *const f32, n * self.channels);
                    dsp.push(s.chunks(self.channels).map(|f| f.iter().sum::<f32>() / self.channels as f32));
                } else {
                    let s = std::slice::from_raw_parts(data as *const i16, n * self.channels);
                    dsp.push(s.chunks(self.channels).map(|f| f.iter().map(|&v| v as f32 / 32768.0).sum::<f32>() / self.channels as f32));
                }
                self.reader.ReleaseBuffer(frames)?;
                got_any = true;
            }
        }
        if !got_any {
            dsp.push_silence((self.rate * 0.010) as usize); // 10 ms sem pacote = silêncio (o loopback não manda nada)
        }
        Ok(())
    }

    /// A cada poucos segundos, confere se o dispositivo padrão ainda é o mesmo.
    fn device_changed(&mut self) -> bool {
        if self.last_check.elapsed() < Duration::from_secs(3) {
            return false;
        }
        self.last_check = Instant::now();
        default_device_id().map(|(_, _, id)| id != self.device_id).unwrap_or(false)
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        unsafe {
            let _ = self.client.Stop();
        }
    }
}

// ---------------------------------------------------------------- sinal

/// Guarda as últimas amostras e transforma em `BANDS` valores de 0 a 255.
struct Dsp {
    rate: f32,
    ring: Vec<f32>,
    pos: usize,
    smooth: [f32; BANDS],
    window: Vec<f32>,
}

impl Dsp {
    fn new() -> Self {
        let window = (0..FFT_N).map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / (FFT_N as f32 - 1.0)).cos()).collect();
        Self { rate: 48_000.0, ring: vec![0.0; FFT_N], pos: 0, smooth: [0.0; BANDS], window }
    }

    fn push(&mut self, samples: impl Iterator<Item = f32>) {
        for s in samples {
            self.ring[self.pos] = s;
            self.pos = (self.pos + 1) % FFT_N;
        }
    }

    fn push_silence(&mut self, n: usize) {
        self.push(std::iter::repeat_n(0.0, n.min(FFT_N)));
    }

    fn bands(&mut self) -> Vec<u8> {
        let mut re: Vec<f32> = (0..FFT_N).map(|i| self.ring[(self.pos + i) % FFT_N] * self.window[i]).collect();
        let mut im = vec![0.0f32; FFT_N];
        fft(&mut re, &mut im);
        let bin_hz = self.rate / FFT_N as f32;
        let scale = 4.0 / FFT_N as f32; // janela de Hann, espectro de um lado só
        let mut out = Vec::with_capacity(BANDS);
        for b in 0..BANDS {
            let lo_f = F_LO * (F_HI / F_LO).powf(b as f32 / BANDS as f32);
            let hi_f = F_LO * (F_HI / F_LO).powf((b + 1) as f32 / BANDS as f32);
            let lo = ((lo_f / bin_hz) as usize).clamp(1, FFT_N / 2 - 1);
            let hi = ((hi_f / bin_hz) as usize).clamp(lo + 1, FFT_N / 2);
            let mag = (lo..hi).map(|k| (re[k] * re[k] + im[k] * im[k]).sqrt()).sum::<f32>() / (hi - lo) as f32 * scale;
            // dB (0 = volume máximo) → 0..1; as agudas têm menos energia, então ganham um reforço.
            let db = 20.0 * (mag + 1e-9).log10() + 10.0 * b as f32 / BANDS as f32;
            let level = ((db + 72.0) / 52.0).clamp(0.0, 1.0);
            // Sobe rápido, desce devagar.
            let s = &mut self.smooth[b];
            *s = if level > *s { *s + (level - *s) * 0.7 } else { *s * 0.86 };
            out.push((*s * 255.0) as u8);
        }
        out
    }
}

/// FFT radix-2 no lugar (`re`/`im` com tamanho potência de 2).
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -2.0 * std::f32::consts::PI / len as f32;
        let (wr, wi) = (ang.cos(), ang.sin());
        for start in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0f32, 0.0f32);
            for k in 0..len / 2 {
                let (a, b) = (start + k, start + k + len / 2);
                let (tr, ti) = (re[b] * cr - im[b] * ci, re[b] * ci + im[b] * cr);
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
                let next = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = next;
            }
        }
        len <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::{fft, Dsp, BANDS, FFT_N};

    #[test]
    fn fft_finds_a_pure_tone() {
        let k = 40; // bin 40 de 1024
        let mut re: Vec<f32> = (0..FFT_N).map(|i| (2.0 * std::f32::consts::PI * k as f32 * i as f32 / FFT_N as f32).sin()).collect();
        let mut im = vec![0.0; FFT_N];
        fft(&mut re, &mut im);
        let mags: Vec<f32> = (0..FFT_N / 2).map(|i| (re[i] * re[i] + im[i] * im[i]).sqrt()).collect();
        let peak = mags.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap().0;
        assert_eq!(peak, k);
    }

    #[test]
    fn silence_is_zero_and_a_tone_lights_one_region() {
        let mut dsp = Dsp::new();
        dsp.push_silence(FFT_N);
        assert!(dsp.bands().iter().all(|&b| b == 0));
        // Um tom de 1 kHz acende barras perto dele e deixa as das pontas apagadas.
        let tone = (0..FFT_N * 2).map(|i| 0.5 * (2.0 * std::f32::consts::PI * 1000.0 * i as f32 / 48_000.0).sin());
        dsp.push(tone);
        let mut bands = dsp.bands();
        for _ in 0..4 {
            bands = dsp.bands();
        }
        let max = bands.iter().copied().max().unwrap();
        let at = bands.iter().position(|&b| b == max).unwrap();
        assert!(max > 100, "tom forte devia acender: {bands:?}");
        assert!(at > 3 && at < BANDS - 6, "1 kHz fica no meio do espectro: {at}");
        assert!(bands[0] < max / 2 && bands[BANDS - 1] < max / 2);
    }
}

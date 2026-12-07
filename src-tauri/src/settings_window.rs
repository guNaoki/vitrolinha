//! Janela de configurações: as mesmas opções do menu da bandeja e da gaveta do painel, numa janela
//! própria (lista de seções à esquerda, a seção escolhida à direita). É criada na primeira vez que
//! se pede e destruída ao fechar; pedir de novo com ela aberta só traz ela para a frente.

use std::thread;

use tauri::{AppHandle, Manager, Theme, WebviewUrl, WebviewWindowBuilder};

use crate::i18n::tr;

const LABEL: &str = "settings";

pub fn open(app: &AppHandle) {
    if let Some(win) = app.get_webview_window(LABEL) {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
        return;
    }
    // Numa thread à parte: criar uma janela dentro do tratador do menu (thread principal) trava o
    // Windows até a janela responder.
    let app = app.clone();
    thread::Builder::new()
        .name("settings-window".into())
        .spawn(move || {
            let title = format!("Vitrolinha — {}", tr(&app, "Configurações"));
            let built = WebviewWindowBuilder::new(&app, LABEL, WebviewUrl::App("settings.html".into()))
                .title(title)
                .inner_size(920.0, 660.0)
                .min_inner_size(640.0, 460.0)
                .center()
                .theme(Some(Theme::Dark))
                .build();
            match built {
                Ok(win) => {
                    let _ = win.set_focus();
                }
                Err(e) => eprintln!("[configurações] não consegui abrir a janela: {e}"),
            }
        })
        .ok();
}

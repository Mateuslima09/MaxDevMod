//! Botões de volante e controle nos atalhos (dono, 2026-12-01: "configurar uma tecla do volante, ou de um controle do
//! Xbox, ou do PlayStation"): a tela de Controles espera o jogador apertar um botão e mostra o nome dele.
//!
//! A leitura é a mesma do plugin no jogo (`westplay_shared::pad`): DirectInput para volantes e controles em geral,
//! XInput para os de Xbox. Ela só começa quando a tela pede, e funciona com o jogo fechado.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::Serialize;
use westplay_shared::pad::{PadButton, Pads};

/// Quanto a tela espera o jogador apertar um botão.
const ESPERA: Duration = Duration::from_secs(15);

static CONTROLES: OnceLock<Pads> = OnceLock::new();
static CANCELAR: AtomicBool = AtomicBool::new(false);

/// Os controles, lidos desde a primeira vez que a tela pediu (a primeira leitura leva um instante).
fn controles() -> &'static Pads {
    let mut novo = false;
    let pads = CONTROLES.get_or_init(|| {
        novo = true;
        Pads::start(None)
    });
    if novo {
        std::thread::sleep(Duration::from_millis(250));
    }
    pads
}

/// Um botão para a tela: o que vai nas configurações (`button`, `device`) e como mostrar.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Botao {
    button: u32,
    device: u32,
    /// "Botão 5", "A", "Direcional ↑".
    nome: String,
    /// O aparelho ("Logitech G29 Driving Force Racing Wheel USB", "Controle Xbox"); `None`: não está ligado agora.
    aparelho: Option<String>,
}

fn botao(b: PadButton) -> Botao {
    Botao {
        button: b.value(),
        device: b.device(),
        nome: b.name(),
        aparelho: controles().state().device_name(b.device()),
    }
}

/// Espera o jogador apertar um botão de volante ou controle; `None`: não apertou a tempo, ou a tela cancelou.
#[tauri::command]
pub async fn escutar_botao() -> Option<Botao> {
    CANCELAR.store(false, Ordering::Release);
    tauri::async_runtime::spawn_blocking(|| controles().wait_press(ESPERA, &CANCELAR).map(botao)).await.ok().flatten()
}

/// Para de esperar o botão (Esc, ou outro clique na tela).
#[tauri::command]
pub fn parar_escuta_botao() {
    CANCELAR.store(true, Ordering::Release);
}

/// O nome de um botão guardado nas configurações, e do aparelho dele se estiver ligado; `None`: não é um botão.
#[tauri::command]
pub async fn nome_botao(button: u32, device: u32) -> Option<Botao> {
    let b = PadButton::of(button, device)?;
    tauri::async_runtime::spawn_blocking(move || botao(b)).await.ok()
}

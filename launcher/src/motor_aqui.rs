//! O motor do MaxDevMod rodando **dentro** do Launcher (docs/launcher/MIGRACAO.md, Etapa 4): a tela do caminhão, o
//! celular, as contas, os mapas e a conversa com o plugin, sem abrir o app antigo. É o mesmo código do app
//! (`maxdev_motor`), com os mesmos dados (`app.westplay`).
//!
//! Só um motor por vez no PC (a trava `Local\WestPlay.Instance`, a mesma do app antigo e a que o plugin olha para não
//! abrir outro): se o app antigo já estiver aberto, o Launcher fica sem motor e avisa; "Ligar agora" tenta de novo.
//!
//! O motor grava o caminho de quem o liga em `Documents\WestPlay\auto_launch.txt` (quando "Abrir junto com o jogo" está
//! ligado): o plugin passa a abrir o Launcher com o jogo, sem mudar nada no plugin. Abrir o app antigo de novo grava o
//! caminho dele de volta.

use std::path::PathBuf;
use std::sync::Mutex;

use maxdev_launcher::registro;
use maxdev_motor::Lugares;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Listener, Manager};

/// O último relatório do motor (`host-status`: contas, mapa, jogo conectado, QR codes), para quem pergunta.
#[derive(Default)]
pub struct Situacao(pub Mutex<Option<Value>>);

/// Onde o motor acha as coisas quando roda no Launcher: as pastas de dados em uso (as novas, `MaxDevMod`, depois
/// da mudança da Etapa 6; até lá as de sempre, `app.westplay`: [`maxdev_launcher::dados`]), e as páginas da cabine
/// e o plugin ao lado do Launcher ou, se não houver, na pasta do app antigo instalado.
fn lugares() -> Option<Lugares> {
    let local = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    let pastas = maxdev_launcher::dados::em_uso()?;
    let ao_lado = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.to_path_buf()));
    let app_antigo = local.join("MaxDevMod");
    let achar = |nome: &str| -> Option<PathBuf> {
        ao_lado.iter().chain([&app_antigo]).map(|d| d.join(nome)).find(|p| p.exists())
    };
    Some(Lugares {
        config: pastas.config,
        dados: pastas.dados,
        plugin: achar(westplay_setup::plugin::FILE_NAME).or_else(|| achar(westplay_setup::plugin::BUILT_FILE_NAME)),
        ui: achar("ui").filter(|d| d.join("cabin.html").is_file()),
        programa: None,
    })
}

/// Se o motor está ligado neste Launcher.
pub fn ligado(app: &AppHandle) -> bool {
    maxdev_motor::ligado(app)
}

/// Liga o motor, se a trava estiver livre. `Ok(false)`: outro MaxDevMod (o app antigo) já está com ela.
pub fn ligar(app: &AppHandle, from_game: bool) -> Result<bool, String> {
    if ligado(app) {
        return Ok(true);
    }
    // Enquanto as pastas de dados são copiadas para as de nome novo (Etapa 6), o motor espera: ele liga sozinho no fim.
    if maxdev_launcher::dados::estado().fase == "copiando" {
        return Err("copiandoDados".into());
    }
    let Some(trava) = westplay_host::Instance::claim() else {
        registro::linha("motor: o MaxDevMod antigo já está aberto; o Launcher fica sem motor");
        return Ok(false);
    };
    // A trava fica com o Launcher até ele fechar (o Windows a solta junto com o processo).
    std::mem::forget(trava);
    westplay_host::log::init();
    westplay_host::startup::mark("launcher: motor ligado");
    let lugares = lugares().ok_or("semPastas")?;
    registro::linha(&format!(
        "motor: ligando (páginas da cabine: {}, plugin: {})",
        lugares.ui.as_deref().map(registro::sem_usuario).unwrap_or_else(|| "do repositório".into()),
        lugares.plugin.as_deref().map(registro::sem_usuario).unwrap_or_else(|| "nenhum".into())
    ));
    // O jogo fechou com "Abrir junto com o jogo": com a janela escondida (aberto pelo jogo ou fechado pelo jogador),
    // o Launcher sai junto; com ela à vista, o jogador está usando: fica.
    let ao_fechar: maxdev_motor::AoFecharOJogo = Box::new(|app| {
        // Antes de sair: o plugin que ficou de outra versão é trocado agora, com o jogo já fechado.
        maxdev_launcher::plugin_no_jogo::trocar();
        let visivel = app.get_webview_window("principal").is_some_and(|j| j.is_visible().unwrap_or(false));
        if visivel {
            registro::linha("motor: o jogo fechou; a janela está aberta, o Launcher fica");
        } else {
            registro::linha("motor: o jogo fechou; saindo");
            app.exit(0);
        }
    });
    maxdev_motor::iniciar(app, lugares, from_game, ao_fechar).map_err(|e| {
        registro::linha(&format!("motor: não ligou: {e}"));
        e.to_string()
    })?;
    registro::linha("motor: ligado");
    let tela = app.clone();
    maxdev_launcher::plugin_no_jogo::quando_o_jogo_fechar(move || {
        let _ = tela.emit("plugin-conferido", ());
    });
    Ok(true)
}

/// Guarda cada relatório do motor e avisa a tela de Contas quando uma conta entra ou sai.
pub fn ouvir(app: &AppHandle) {
    let handle = app.clone();
    app.listen("host-status", move |evento| {
        let Ok(novo) = serde_json::from_str::<Value>(evento.payload()) else { return };
        let Some(situacao) = handle.try_state::<Situacao>() else { return };
        let mut guardado = situacao.0.lock().unwrap_or_else(|e| e.into_inner());
        let contas = |v: &Value| {
            ["youtubeSignedIn", "spotifySignedIn", "appleMusicSignedIn", "tiktokSignedIn", "youtubeSigningIn"]
                .map(|k| v.get(k).cloned().unwrap_or(Value::Null))
        };
        let mudou = guardado.as_ref().is_none_or(|antes| contas(antes) != contas(&novo));
        *guardado = Some(novo);
        drop(guardado);
        if mudou {
            let _ = handle.emit("contas-mudaram", ());
        }
    });
}

/// O último relatório do motor.
pub fn situacao(app: &AppHandle) -> Option<Value> {
    app.try_state::<Situacao>()?.0.lock().ok()?.clone()
}

/// "Ligar agora" na Visão geral: liga o motor neste Launcher (o app antigo já fechado).
#[tauri::command]
pub fn ligar_motor(app: AppHandle) -> Result<(), String> {
    if ligar(&app, false)? { Ok(()) } else { Err("appAntigoAberto".into()) }
}

/// O relatório do motor para a tela (contas, mapa, jogo conectado, QR codes do celular e do volante).
#[tauri::command]
pub fn situacao_motor(app: AppHandle) -> Option<Value> {
    situacao(&app)
}

/// Um código QR como grade de pontos, para a tela desenhar no estilo do MaxDevMod (pontos redondos, olhos com o centro
/// vermelho, o logo no meio). Correção de erro alta (H, 30%): o logo no centro cobre bem menos que isso.
#[derive(serde::Serialize)]
pub struct Qr {
    /// Pontos por lado.
    pub tamanho: usize,
    /// Linha por linha, `true` = ponto escuro.
    pub pontos: Vec<bool>,
}

#[tauri::command]
pub fn qr_pontos(texto: String) -> Result<Qr, String> {
    if texto.len() > 512 {
        return Err("textoGrande".into());
    }
    let codigo = qrcode::QrCode::with_error_correction_level(texto.as_bytes(), qrcode::EcLevel::H)
        .map_err(|e| e.to_string())?;
    let pontos = codigo.to_colors().into_iter().map(|c| c == qrcode::Color::Dark).collect();
    Ok(Qr { tamanho: codigo.width(), pontos })
}

#[cfg(test)]
mod testes_qr_previa {
    /// Imprime a grade real dos endereços da prévia (para a prévia mostrar códigos de verdade). Só à mão:
    /// `cargo test -p maxdev-launcher --bin maxdev-launcher grades_da_previa -- --ignored --nocapture`.
    #[test]
    #[ignore = "gera dados para a prévia"]
    fn grades_da_previa() {
        for url in ["https://192.168.0.10:47800/p", "https://192.168.0.10:47801/v", "https://192.168.0.10:47800/c"] {
            let q = super::qr_pontos(url.into()).unwrap();
            let bits: String = q.pontos.iter().map(|&p| if p { '1' } else { '0' }).collect();
            println!("GRADE {url} {} {bits}", q.tamanho);
        }
    }
}

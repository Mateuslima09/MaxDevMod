//! Comandos da tela "Minhas configurações" (`ui/js/15-minhas-configuracoes.js`); a lógica fica em
//! `maxdev_launcher::copia_config`.

use maxdev_launcher::copia_config::{self, Arquivo, Lugares};
use maxdev_launcher::{config_app, deteccao, registro};
use maxdev_motor::SettingsStore;
use serde::Serialize;
use tauri::{AppHandle, Manager, WebviewWindow};
use westplay_host::settings::SettingsFile;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Situacao {
    pasta: String,
    arquivos: Vec<Arquivo>,
    jogo_aberto: bool,
}

fn lugares() -> Result<Lugares, String> {
    Lugares::deste_pc().ok_or_else(|| "semPasta".into())
}

#[tauri::command]
pub async fn ajustes_situacao() -> Result<Situacao, String> {
    let l = lugares()?;
    Ok(Situacao {
        pasta: registro::sem_usuario(&l.pasta),
        arquivos: l.arquivos(),
        jogo_aberto: westplay_setup::game::running(),
    })
}

/// Salva uma cópia e mostra o arquivo no Explorer. Devolve o nome dele.
#[tauri::command]
pub async fn ajustes_salvar() -> Result<String, String> {
    let arquivo = {
        let _trava = copia_config::travar();
        lugares()?.salvar("MaxDevMod-Configuracoes").map_err(|e| e.to_string())?
    };
    registro::linha("configurações: cópia salva");
    let _ = std::process::Command::new("explorer.exe").arg(format!("/select,{}", arquivo.display())).spawn();
    Ok(arquivo.file_name().unwrap_or_default().to_string_lossy().into_owned())
}

/// Escolher um arquivo em qualquer lugar: ele é conferido e copiado para a pasta. `None`: cancelou.
#[tauri::command]
pub async fn ajustes_trazer(janela: WebviewWindow) -> Result<Option<String>, String> {
    let dono = janela.hwnd().map(|h| h.0 as isize).unwrap_or(0);
    let escolhidos = westplay_setup::pick::files(
        dono,
        "Escolha o arquivo de configurações do MaxDevMod",
        "Configurações do MaxDevMod",
        &["json"],
        false,
    );
    let Some(arquivo) = escolhidos.first() else { return Ok(None) };
    lugares()?.trazer(arquivo).map(Some).map_err(|e| e.to_string())
}

/// Recupera o arquivo `nome` da pasta. Depois dele a tela reinicia o Launcher, para as telas pegarem as delas.
#[tauri::command]
pub async fn ajustes_recuperar(app: AppHandle, nome: String) -> Result<(), String> {
    if westplay_setup::game::running() {
        return Err("jogoAberto".into());
    }
    let _trava = copia_config::travar();
    let l = lugares()?;
    if crate::motor_aqui::ligado(&app)
        && let Some(store) = app.try_state::<SettingsStore>()
    {
        let atual = store.shared.get();
        l.recuperar(&nome, &atual, |novas| maxdev_motor::aplicar(novas, &store, &app).map(|_| ()))?;
    } else {
        if deteccao::app_aberto() {
            return Err("appAberto".into());
        }
        let arquivo = SettingsFile::in_dir(&config_app::pasta().ok_or("semPasta")?);
        let atual = arquivo.load();
        l.recuperar(&nome, &atual, |novas| arquivo.save(&novas).map_err(|e| e.to_string()))?;
    }
    // Até reiniciar, os ajustes das telas ainda são os de antes: não vão para a cópia automática.
    copia_config::parar();
    registro::linha("configurações: recuperadas de um arquivo");
    Ok(())
}

/// "Agora não": não oferece de novo os arquivos que já estão na pasta.
#[tauri::command]
pub async fn ajustes_ignorar() -> Result<(), String> {
    let _trava = copia_config::travar();
    lugares()?.ignorar().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn ajustes_abrir_pasta() -> Result<(), String> {
    let pasta = lugares()?.pasta;
    std::fs::create_dir_all(&pasta).map_err(|e| e.to_string())?;
    std::process::Command::new("explorer.exe").arg(&pasta).spawn().map(|_| ()).map_err(|e| e.to_string())
}

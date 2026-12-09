//! Comandos do modo administrador. A liberação fica aqui (no Rust), não na tela: cada comando confere de novo,
//! então esconder ou mostrar a tela pelo JavaScript não dá acesso a nada. A lógica está em `maxdev_launcher::admin`.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use maxdev_launcher::admin::{self, Alteracao, Perfil, Resumo};
use maxdev_launcher::registro;
use tauri::{AppHandle, State};

/// Erros seguidos antes de travar, e por quanto tempo trava.
const TENTATIVAS: u32 = 5;
const TRAVA: Duration = Duration::from_secs(120);

#[derive(Default)]
pub struct Admin {
    liberado: AtomicBool,
    /// Erros seguidos, e quando a trava acaba.
    erros: Mutex<(u32, Option<Instant>)>,
}

fn exige(estado: &Admin) -> Result<(), String> {
    if estado.liberado.load(Ordering::SeqCst) { Ok(()) } else { Err("bloqueado".into()) }
}

#[tauri::command]
pub fn admin_estado(estado: State<'_, Admin>) -> bool {
    estado.liberado.load(Ordering::SeqCst)
}

/// Confere a senha (fora da thread da janela: o hash é lento de propósito). Erros: `senhaErrada`, `travado:<s>`.
#[tauri::command]
pub async fn admin_entrar(senha: String, estado: State<'_, Admin>) -> Result<(), String> {
    travado(&estado)?;
    let certa = tauri::async_runtime::spawn_blocking(move || admin::senha_confere(&senha)).await.unwrap_or(false);
    let resposta = registrar(&estado, certa);
    if resposta.as_ref().err().is_some_and(|e| e == "senhaErrada") {
        // Atraso a cada erro: tentar muitas senhas fica lento.
        tokio_sleep(Duration::from_millis(800)).await;
    }
    resposta
}

/// Anota o resultado da tentativa (fora de qualquer espera: a trava não atravessa um `await`).
fn registrar(estado: &Admin, certa: bool) -> Result<(), String> {
    let mut e = estado.erros.lock().map_err(|_| "travado:0")?;
    if certa {
        *e = (0, None);
        estado.liberado.store(true, Ordering::SeqCst);
        registro::linha("admin: modo administrador liberado");
        return Ok(());
    }
    e.0 += 1;
    registro::linha(&format!("admin: senha errada ({} seguidas)", e.0));
    if e.0 >= TENTATIVAS {
        e.1 = Some(Instant::now() + TRAVA);
        return Err(format!("travado:{}", TRAVA.as_secs()));
    }
    Err("senhaErrada".into())
}

fn travado(estado: &Admin) -> Result<(), String> {
    let mut e = estado.erros.lock().map_err(|_| "travado:0")?;
    if let Some(ate) = e.1 {
        let agora = Instant::now();
        if agora < ate {
            return Err(format!("travado:{}", (ate - agora).as_secs() + 1));
        }
        *e = (0, None);
    }
    Ok(())
}

async fn tokio_sleep(d: Duration) {
    let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(d)).await;
}

#[tauri::command]
pub fn admin_sair(estado: State<'_, Admin>) {
    estado.liberado.store(false, Ordering::SeqCst);
}

/// As chaves das sondas e diagnósticos do plugin (`westplay_shared::probes`): grava e, com o motor ligado, vale na hora
/// no jogo. Só no modo administrador. Devolve como ficou.
#[tauri::command]
pub fn admin_sondas(app: AppHandle, valor: u32, estado: State<'_, Admin>) -> Result<u32, String> {
    exige(&estado)?;
    let valor = valor & westplay_shared::probes::KNOWN;
    let mudancas = serde_json::json!({ "probes": valor });
    let salvo = crate::janelas::gravar_config(&app, &mudancas, maxdev_launcher::config_app::SO_ADMIN)?;
    let ficou = salvo["probes"].as_u64().unwrap_or(0) as u32;
    registro::linha(&format!("admin: sondas e diagnósticos {ficou:#x}"));
    Ok(ficou)
}

#[tauri::command]
pub async fn admin_perfis(estado: State<'_, Admin>) -> Result<Vec<Perfil>, String> {
    exige(&estado)?;
    Ok(tauri::async_runtime::spawn_blocking(admin::perfis).await.unwrap_or_default())
}

#[tauri::command]
pub async fn admin_resumo(caminho: String, estado: State<'_, Admin>) -> Result<Resumo, String> {
    exige(&estado)?;
    tauri::async_runtime::spawn_blocking(move || admin::resumo(&caminho).map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn admin_aplicar(caminho: String, alteracao: Alteracao, estado: State<'_, Admin>) -> Result<Resumo, String> {
    exige(&estado)?;
    tauri::async_runtime::spawn_blocking(move || admin::aplicar(&caminho, &alteracao).map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?
}

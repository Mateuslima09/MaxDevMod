//! Comandos do modo administrador. A liberação fica aqui (no Rust), não na tela: cada comando confere de novo,
//! então esconder ou mostrar a tela pelo JavaScript não dá acesso a nada. A lógica está em `maxdev_launcher::admin`.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use maxdev_launcher::admin::{self, Alteracao, Perfil, Resumo};
use maxdev_launcher::admin_senha::{Arquivo, Situacao};
use maxdev_launcher::registro;
use tauri::{AppHandle, State};

/// Erros seguidos antes de travar, e por quanto tempo trava.
const TENTATIVAS: u32 = 5;
const TRAVA: Duration = Duration::from_secs(120);
/// Senha do modo administrador desabilitada temporariamente a pedido do dono (19/12/2026): a tela abre direto.
/// Volte para `false` antes de publicar uma versão se quiser exigir senha novamente.
const SENHA_DESABILITADA: bool = true;

#[derive(Default)]
pub struct Admin {
    liberado: AtomicBool,
    /// O dono saiu do modo administrador nesta sessão: com a senha desligada, não entra sozinho de novo até o
    /// Launcher ser aberto outra vez.
    saiu: AtomicBool,
    /// A senha original, enquanto liberado: desligar a senha e redefinir precisam dela (`admin_senha`).
    original: Mutex<Option<String>>,
    /// Erros seguidos, e quando a trava acaba.
    erros: Mutex<(u32, Option<Instant>)>,
}

fn exige(estado: &Admin) -> Result<(), String> {
    if estado.liberado.load(Ordering::SeqCst) { Ok(()) } else { Err("bloqueado".into()) }
}

fn original(estado: &Admin) -> Result<String, String> {
    exige(estado)?;
    estado.original.lock().ok().and_then(|o| o.clone()).ok_or_else(|| "bloqueado".into())
}

fn liberar(estado: &Admin, original: String) {
    if let Ok(mut o) = estado.original.lock() {
        *o = Some(original);
    }
    estado.liberado.store(true, Ordering::SeqCst);
}

/// Se está liberado. Com a senha desligada (e o dono não tendo saído nesta sessão), libera sozinho.
#[tauri::command]
pub async fn admin_estado(estado: State<'_, Admin>) -> Result<bool, String> {
    if SENHA_DESABILITADA {
        estado.liberado.store(true, Ordering::SeqCst);
        return Ok(true);
    }
    if estado.liberado.load(Ordering::SeqCst) {
        return Ok(true);
    }
    if estado.saiu.load(Ordering::SeqCst) {
        return Ok(false);
    }
    let original =
        tauri::async_runtime::spawn_blocking(|| Arquivo::deste_pc()?.entrar_sem_senha()).await.ok().flatten();
    let Some(original) = original else { return Ok(false) };
    liberar(&estado, original);
    registro::linha("admin: modo administrador liberado (senha desligada)");
    Ok(true)
}

/// Confere a senha (fora da thread da janela: o hash é lento de propósito). Erros: `senhaErrada`, `travado:<s>`.
#[tauri::command]
pub async fn admin_entrar(senha: String, estado: State<'_, Admin>) -> Result<(), String> {
    travado(&estado)?;
    let original = tauri::async_runtime::spawn_blocking(move || match Arquivo::deste_pc() {
        Some(a) => a.entrar(&senha),
        None => admin::senha_confere(&senha).then_some(senha),
    })
    .await
    .ok()
    .flatten();
    let resposta = registrar(&estado, original);
    if resposta.as_ref().err().is_some_and(|e| e == "senhaErrada") {
        // Atraso a cada erro: tentar muitas senhas fica lento.
        tokio_sleep(Duration::from_millis(800)).await;
    }
    resposta
}

/// Anota o resultado da tentativa (fora de qualquer espera: a trava não atravessa um `await`).
fn registrar(estado: &Admin, original: Option<String>) -> Result<(), String> {
    let mut e = estado.erros.lock().map_err(|_| "travado:0")?;
    if let Some(original) = original {
        *e = (0, None);
        liberar(estado, original);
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
    estado.saiu.store(true, Ordering::SeqCst);
    if let Ok(mut o) = estado.original.lock() {
        *o = None;
    }
}

/// Se a senha está sendo pedida e se há uma senha nova no lugar da original.
#[tauri::command]
pub fn admin_senha_situacao(estado: State<'_, Admin>) -> Result<Situacao, String> {
    exige(&estado)?;
    if SENHA_DESABILITADA {
        return Ok(Situacao { pede_senha: false, senha_propria: false });
    }
    Ok(Arquivo::deste_pc().map(|a| a.situacao()).unwrap_or(Situacao { pede_senha: true, senha_propria: false }))
}

/// Liga (`pedir`) ou desliga a senha do modo administrador.
#[tauri::command]
pub async fn admin_pedir_senha(pedir: bool, estado: State<'_, Admin>) -> Result<Situacao, String> {
    let original = original(&estado)?;
    let s = tauri::async_runtime::spawn_blocking(move || {
        Arquivo::deste_pc().ok_or("sem a pasta do Launcher")?.pedir_senha(pedir, &original)
    })
    .await
    .map_err(|e| e.to_string())??;
    registro::linha(if pedir { "admin: senha ligada" } else { "admin: senha desligada" });
    Ok(s)
}

/// Troca a senha do modo administrador por `nova` (a original continua valendo, para quando esquecer).
#[tauri::command]
pub async fn admin_redefinir_senha(nova: String, estado: State<'_, Admin>) -> Result<Situacao, String> {
    let original = original(&estado)?;
    let s = tauri::async_runtime::spawn_blocking(move || {
        Arquivo::deste_pc().ok_or("sem a pasta do Launcher")?.redefinir(&original, &nova)
    })
    .await
    .map_err(|e| e.to_string())??;
    registro::linha("admin: senha redefinida");
    Ok(s)
}

/// Volta a usar só a senha original.
#[tauri::command]
pub fn admin_voltar_senha_original(estado: State<'_, Admin>) -> Result<Situacao, String> {
    exige(&estado)?;
    let s = Arquivo::deste_pc().ok_or("sem a pasta do Launcher")?.voltar_a_original()?;
    registro::linha("admin: voltou à senha original");
    Ok(s)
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

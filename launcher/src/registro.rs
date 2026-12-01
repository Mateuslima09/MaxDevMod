//! Registro de operações do Launcher, para diagnóstico: `%LOCALAPPDATA%\MaxDevMod Launcher\registro\launcher.log`.
//! Sem dados pessoais: a pasta do usuário vira `%USERPROFILE%`, e nada é enviado para lugar nenhum.
//! Passou de 512 KB, o arquivo vira `launcher.1.log` (só uma cópia antiga é mantida).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const LIMITE: u64 = 512 * 1024;
static TRAVA: Mutex<()> = Mutex::new(());

pub fn pasta() -> Option<PathBuf> {
    crate::pasta_dados().map(|dir| dir.join("registro"))
}

/// `caminho` com a pasta do usuário trocada por `%USERPROFILE%`.
pub fn sem_usuario(caminho: &Path) -> String {
    let texto = caminho.display().to_string();
    match std::env::var("USERPROFILE") {
        Ok(perfil) if !perfil.is_empty() && texto.to_lowercase().starts_with(&perfil.to_lowercase()) => {
            format!("%USERPROFILE%{}", &texto[perfil.len()..])
        }
        _ => texto,
    }
}

/// Acrescenta uma linha, com a hora (UTC, segundos desde 1970). Falhar aqui nunca atrapalha o Launcher.
pub fn linha(texto: &str) {
    let Some(dir) = pasta() else { return };
    let _trava = TRAVA.lock();
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let arquivo = dir.join("launcher.log");
    if std::fs::metadata(&arquivo).is_ok_and(|m| m.len() > LIMITE) {
        let _ = std::fs::rename(&arquivo, dir.join("launcher.1.log"));
    }
    let agora = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&arquivo) {
        let _ = writeln!(f, "{agora} {}", texto.replace('\n', " "));
    }
}

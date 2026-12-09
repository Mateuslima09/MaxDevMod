//! Boas-vindas (dono 2026-12-09): a apresentação do MaxDevMod (`ui/js/13-boas-vindas.js`) só na primeira
//! instalação. Quem já usava o Launcher antes desta versão não a vê.
//!
//! O arquivo `boas-vindas.txt` na pasta de dados do Launcher guarda o estado: `mostrar` (primeira vez, ainda não
//! vista: fechar o Launcher antes de ver não perde) ou `vista`. Sem ele, é a primeira vez só se a pasta não tiver
//! sinal de uso anterior (o registro `registro\launcher.log` ou as preferências `config.json`), olhado antes da
//! primeira linha do registro desta abertura.

use std::path::Path;

const ARQUIVO: &str = "boas-vindas.txt";
const MOSTRAR: &str = "mostrar";
const VISTA: &str = "vista";

/// Grava `mostrar` ou `vista` na primeira abertura desta versão (antes de o registro escrever a sua linha).
pub fn decidir() {
    if let Some(pasta) = maxdev_launcher::pasta_dados() {
        decidir_em(&pasta);
    }
}

fn decidir_em(pasta: &Path) {
    let arquivo = pasta.join(ARQUIVO);
    if arquivo.exists() {
        return;
    }
    let usado = pasta.join("registro").join("launcher.log").exists() || pasta.join("config.json").exists();
    let _ = std::fs::create_dir_all(pasta);
    let _ = std::fs::write(arquivo, if usado { VISTA } else { MOSTRAR });
}

fn mostrar_em(pasta: &Path) -> bool {
    std::fs::read_to_string(pasta.join(ARQUIVO)).is_ok_and(|t| t.trim() == MOSTRAR)
}

/// Se as boas-vindas aparecem nesta abertura.
#[tauri::command]
pub fn boas_vindas() -> bool {
    maxdev_launcher::pasta_dados().is_some_and(|p| mostrar_em(&p))
}

/// Vistas (ou puladas): não aparecem mais sozinhas.
#[tauri::command]
pub fn boas_vindas_vista() -> Result<(), String> {
    let pasta = maxdev_launcher::pasta_dados().ok_or("semPasta")?;
    std::fs::create_dir_all(&pasta).map_err(|e| e.to_string())?;
    std::fs::write(pasta.join(ARQUIVO), VISTA).map_err(|e| e.to_string())
}

#[cfg(test)]
mod testes {
    use super::*;

    fn pasta_vazia(nome: &str) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("maxdev-boas-vindas-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        p
    }

    #[test]
    fn so_aparecem_na_primeira_instalacao_ate_serem_vistas() {
        // Instalação nova: pasta sem nada.
        let nova = pasta_vazia("nova");
        decidir_em(&nova);
        assert!(mostrar_em(&nova));
        // Fechou sem ver: na próxima abertura (o registro já existe) continuam.
        std::fs::create_dir_all(nova.join("registro")).unwrap();
        std::fs::write(nova.join("registro").join("launcher.log"), "x").unwrap();
        decidir_em(&nova);
        assert!(mostrar_em(&nova));
        // Vistas: não voltam.
        std::fs::write(nova.join(ARQUIVO), VISTA).unwrap();
        decidir_em(&nova);
        assert!(!mostrar_em(&nova));

        // Quem já usava o Launcher (registro ou preferências): não aparecem.
        let antiga = pasta_vazia("antiga");
        std::fs::create_dir_all(&antiga).unwrap();
        std::fs::write(antiga.join("config.json"), "{}").unwrap();
        decidir_em(&antiga);
        assert!(!mostrar_em(&antiga));
        let _ = std::fs::remove_dir_all(&nova);
        let _ = std::fs::remove_dir_all(&antiga);
    }
}

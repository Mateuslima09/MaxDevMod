//! Papel de parede da tela do caminhão, pelo Launcher. Usa o **mesmo código** do MaxDevMod
//! (`westplay_host::customize` para a pasta de papéis, `westplay_host::settings` para o escolhido), então o que o
//! Launcher faz é exatamente o que a janela do app faria: as mesmas regras de imagem, o mesmo arquivo.
//!
//! Adicionar e remover só mexem na pasta de papéis (o app lê de novo quando mostra). Escolher o papel grava as
//! configurações do app, então só com o MaxDevMod fechado (aberto, ele regravaria as dele por cima).

use std::path::{Path, PathBuf};

use serde::Serialize;
use westplay_host::customize;
use westplay_host::settings::SettingsFile;

/// A pasta `customize` do app (papéis e ícones).
pub fn pasta_personalizar() -> Option<PathBuf> {
    crate::contas::pasta_dados_app().map(|d| d.join(customize::FOLDER))
}

/// A pasta das configurações do app (`settings.json`). Em build de desenvolvimento, `MAXDEV_CONFIG_APP_TESTE`.
pub fn pasta_config_app() -> Option<PathBuf> {
    #[cfg(debug_assertions)]
    if let Some(dir) = std::env::var_os("MAXDEV_CONFIG_APP_TESTE") {
        return Some(PathBuf::from(dir));
    }
    std::env::var_os("APPDATA").map(|dir| PathBuf::from(dir).join("app.westplay"))
}

/// Onde ficam os arquivos dos papéis (servidos à tela do Launcher).
pub fn pasta_papeis() -> Option<PathBuf> {
    pasta_personalizar().map(|d| d.join("wallpapers"))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Papeis {
    pub papeis: Vec<customize::Wallpaper>,
    /// O escolhido: o id de um papel, ou `None` (o padrão do MaxDevMod).
    pub escolhido: Option<String>,
}

pub fn listar() -> Papeis {
    let papeis = pasta_personalizar().map(|d| customize::list(&d).wallpapers).unwrap_or_default();
    let escolhido = pasta_config_app().and_then(|d| SettingsFile::in_dir(&d).load().look.wallpaper);
    Papeis { papeis, escolhido }
}

pub fn adicionar(arquivos: &[PathBuf]) -> std::io::Result<customize::Added> {
    let dir = pasta_personalizar().ok_or_else(|| std::io::Error::other("sem pasta do app"))?;
    customize::add_wallpapers(&dir, arquivos)
}

pub fn remover(id: &str) -> std::io::Result<bool> {
    let dir = pasta_personalizar().ok_or_else(|| std::io::Error::other("sem pasta do app"))?;
    customize::remove_wallpaper(&dir, id)
}

/// Grava o papel escolhido nas configurações do app (`None`: o padrão). Só com o app fechado.
pub fn escolher(id: Option<String>) -> std::io::Result<()> {
    let dir = pasta_config_app().ok_or_else(|| std::io::Error::other("sem pasta de configurações"))?;
    escolher_em(&dir, id)
}

pub fn escolher_em(dir: &Path, id: Option<String>) -> std::io::Result<()> {
    let arquivo = SettingsFile::in_dir(dir);
    let mut config = arquivo.load();
    config.look.wallpaper = id;
    arquivo.save(&config)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn escolher_muda_so_o_papel_e_mantem_o_resto() {
        let tmp = tempfile::tempdir().unwrap();
        let arquivo = SettingsFile::in_dir(tmp.path());
        let mut config = arquivo.load();
        config.look.icon_set = Some("Meus ícones".into());
        arquivo.save(&config).unwrap();
        escolher_em(tmp.path(), Some("custom:Pôr do sol".into())).unwrap();
        let lido = arquivo.load();
        assert_eq!(lido.look.wallpaper.as_deref(), Some("custom:Pôr do sol"));
        assert_eq!(lido.look.icon_set.as_deref(), Some("Meus ícones"));
        escolher_em(tmp.path(), None).unwrap();
        assert_eq!(arquivo.load().look.wallpaper, None);
    }
}

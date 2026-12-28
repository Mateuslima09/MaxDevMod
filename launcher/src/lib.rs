//! O núcleo do MaxDevMod Launcher, separado da janela para poder ser testado sozinho.
//!
//! - [`deteccao`]: o que está instalado (só leitura).
//! - [`manifesto`]: o que uma release contém e as regras que ela tem de cumprir.
//! - [`confianca`]: assinatura do manifesto com a chave do MaxDevMod.
//! - [`pacote`]: download com limite de tamanho, SHA-256 e cancelamento.
//! - [`instalador`]: extração conferida, backup, troca dos arquivos, verificação e rollback.
//! - [`desinstalar`]: tira o MaxDevMod do PC inteiro (plugin, mods, contas, dados, app).
//! - [`copia_config`]: salvar e recuperar as configurações num arquivo.
//! - [`dados`]: as pastas de dados do MaxDevMod e a mudança delas para o nome novo (Etapa 6).
//! - [`plugin_no_jogo`]: troca sozinho o plugin antigo do jogo pelo deste Launcher.
//! - [`registro`]: registro de operações para diagnóstico.

pub mod admin;
pub mod admin_senha;
pub mod atualizacao;
pub mod config_app;
pub mod confianca;
pub mod contas;
pub mod copia_config;
pub mod dados;
pub mod deteccao;
pub mod desinstalar;
pub mod instalador;
pub mod manifesto;
pub mod mapas;
pub mod pacote;
pub mod papel;
pub mod plugin_no_jogo;
pub mod publicacao;
pub mod registro;
pub mod sensor_re;
pub mod versao;

use std::path::PathBuf;

/// Onde o Launcher guarda o que é dele (registro, downloads em preparo, backups, transação em andamento).
pub fn pasta_dados() -> Option<PathBuf> {
    #[cfg(debug_assertions)]
    if let Some(dir) = std::env::var_os("MAXDEV_DADOS_TESTE") {
        return Some(PathBuf::from(dir));
    }
    std::env::var_os("LOCALAPPDATA").map(|dir| PathBuf::from(dir).join("MaxDevMod Launcher"))
}

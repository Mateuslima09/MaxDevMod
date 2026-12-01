//! As contas que o MaxDevMod usa no jogo (YouTube e YouTube Music, Spotify, TikTok, Apple Music), entradas pelo
//! Launcher: fora do jogo, com teclado de verdade.
//!
//! O login é guardado pelo WebView2 (os cookies do serviço), no **mesmo perfil** que o MaxDevMod usa para aquele
//! serviço (`%LOCALAPPDATA%\app.westplay\webview2…`, `westplay_host::services`). Assim, o que se entra aqui vale
//! no jogo. Nada da conta passa pelo Launcher: a página é a do próprio serviço. Como o MaxDevMod aberto segura
//! esses perfis, contas só são mexidas com ele fechado.

use std::path::PathBuf;

use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Servico {
    Youtube,
    Spotify,
    Tiktok,
    AppleMusic,
}

pub const TODOS: [Servico; 4] = [Servico::Youtube, Servico::Spotify, Servico::Tiktok, Servico::AppleMusic];

/// Como o MaxDevMod entra em cada serviço (as mesmas páginas de `westplay_host::signin`).
pub struct Site {
    pub nome: &'static str,
    /// Pasta do perfil, dentro da pasta de dados do app.
    pub perfil: &'static str,
    pub entrar: &'static str,
    /// A página do serviço: chegar nela é ter entrado (a não ser no passo `ainda_nao`).
    pub inicio: &'static str,
    pub ainda_nao: Option<&'static str>,
    /// Endereço cujos cookies dizem se há conta, e os nomes dos cookies de sessão.
    pub cookies_de: &'static str,
    pub sessao: &'static [&'static str],
}

impl Servico {
    pub fn site(self) -> &'static Site {
        match self {
            Servico::Youtube => &Site {
                nome: "YouTube e YouTube Music",
                perfil: "webview2",
                entrar: "https://accounts.google.com/ServiceLogin?service=youtube&continue=https%3A%2F%2Fwww.youtube.com%2F",
                inicio: "https://www.youtube.com/",
                ainda_nao: Some("signin"),
                cookies_de: "https://www.youtube.com/",
                sessao: &["SAPISID", "__Secure-3PAPISID", "LOGIN_INFO"],
            },
            Servico::Spotify => &Site {
                nome: "Spotify",
                perfil: "webview2-spotify",
                entrar: "https://accounts.spotify.com/login?continue=https%3A%2F%2Fopen.spotify.com%2F",
                inicio: "https://open.spotify.com/",
                ainda_nao: None,
                cookies_de: "https://open.spotify.com/",
                sessao: &["sp_dc"],
            },
            Servico::Tiktok => &Site {
                nome: "TikTok",
                perfil: "webview2-tiktok",
                entrar: "https://www.tiktok.com/login",
                inicio: "https://www.tiktok.com/",
                ainda_nao: Some("login"),
                cookies_de: "https://www.tiktok.com/",
                sessao: &["sessionid", "sessionid_ss"],
            },
            // O login do Apple Music é uma janela dentro do próprio player, sem mudar de endereço: o jogador fecha
            // a janela quando terminar, e o Launcher confere pelos cookies.
            Servico::AppleMusic => &Site {
                nome: "Apple Music",
                perfil: "webview2-apple-music",
                entrar: "https://music.apple.com/",
                inicio: "https://music.apple.com/__nunca__",
                ainda_nao: None,
                cookies_de: "https://music.apple.com/",
                sessao: &["media-user-token"],
            },
        }
    }
}

/// A pasta de dados do app (onde ficam os perfis). Em build de desenvolvimento, `MAXDEV_DADOS_APP_TESTE`.
pub fn pasta_dados_app() -> Option<PathBuf> {
    #[cfg(debug_assertions)]
    if let Some(dir) = std::env::var_os("MAXDEV_DADOS_APP_TESTE") {
        return Some(PathBuf::from(dir));
    }
    std::env::var_os("LOCALAPPDATA").map(|dir| PathBuf::from(dir).join("app.westplay"))
}

pub fn perfil(servico: Servico) -> Option<PathBuf> {
    pasta_dados_app().map(|d| d.join(servico.site().perfil))
}

/// Se o endereço `carregado` (a última página aberta na janela de login) já é o serviço com a conta entrada.
pub fn entrou(servico: Servico, carregado: &str) -> bool {
    let site = servico.site();
    carregado
        .strip_prefix(site.inicio)
        .is_some_and(|resto| site.ainda_nao.is_none_or(|passo| !resto.starts_with(passo)))
}

/// Se, entre os cookies `nomes` do serviço, há um de sessão.
pub fn tem_sessao(servico: Servico, nomes: &[String]) -> bool {
    servico.site().sessao.iter().any(|s| nomes.iter().any(|n| n == s))
}

/// Cada conta, como a tela mostra.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Conta {
    pub servico: Servico,
    pub nome: &'static str,
    /// `None`: não deu para saber (perfil em uso).
    pub entrou: Option<bool>,
    /// Toca sem anúncio no MaxDevMod mesmo sem conta.
    pub sem_anuncios: bool,
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn entrou_quando_volta_ao_servico_mas_nao_no_passo_do_meio() {
        assert!(!entrou(Servico::Youtube, Servico::Youtube.site().entrar));
        assert!(!entrou(Servico::Youtube, "https://www.youtube.com/signin?app=desktop"));
        assert!(entrou(Servico::Youtube, "https://www.youtube.com/"));
        assert!(!entrou(Servico::Spotify, "https://accounts.spotify.com/en/status"));
        assert!(entrou(Servico::Spotify, "https://open.spotify.com/"));
        assert!(!entrou(Servico::Tiktok, "https://www.tiktok.com/login/phone"));
        assert!(entrou(Servico::Tiktok, "https://www.tiktok.com/foryou"));
        // Apple Music não muda de endereço: só a janela fechada e os cookies dizem.
        assert!(!entrou(Servico::AppleMusic, "https://music.apple.com/br/home"));
    }

    #[test]
    fn os_perfis_sao_os_mesmos_do_app() {
        // westplay_host::services: webview2 (YouTube + YouTube Music), webview2-spotify, webview2-tiktok,
        // webview2-apple-music. Se o app mudar, este teste lembra de mudar aqui.
        let fonte = include_str!("../../crates/host/src/services.rs");
        for s in TODOS {
            assert!(fonte.contains(&format!("join(\"{}\")", s.site().perfil)), "{:?}", s);
        }
        let entrar = include_str!("../../crates/host/src/signin.rs");
        for s in [Servico::Youtube, Servico::Spotify, Servico::Tiktok] {
            assert!(entrar.contains(s.site().entrar), "{:?}", s);
        }
    }

    #[test]
    fn sessao_pelos_cookies() {
        assert!(tem_sessao(Servico::Spotify, &["sp_t".into(), "sp_dc".into()]));
        assert!(!tem_sessao(Servico::Spotify, &["sp_t".into()]));
        assert!(tem_sessao(Servico::Youtube, &["SAPISID".into()]));
    }
}

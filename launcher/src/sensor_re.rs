//! O sensor de ré (os raios pela física do jogo, `crates/plugin/src/ray.rs`) tem uma proteção: se o jogo fechar 3
//! vezes seguidas enquanto eles ainda estão em teste, o plugin os desliga e escreve "off" em `rays.txt` (na pasta do
//! jogo em `Documentos\MaxDevMod`: `ets2\` para o ETS2, a raiz para o ATS). Fechar o jogo para atualizar também
//! conta, então o dono pediu (2026-12-06) um botão no Launcher para religar sem precisar pedir: ele escreve "ok" no
//! arquivo, e o sensor volta na próxima vez que o jogo abrir.

use std::path::{Path, PathBuf};

use serde::Serialize;

/// Um jogo e se a proteção desligou o sensor nele.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Estado {
    pub jogo: &'static str,
    pub desligado: bool,
    /// Quantas vezes o jogo fechou durante o teste (o que o arquivo diz).
    pub fechamentos: u32,
}

/// Os arquivos da proteção: ETS2 e ATS.
fn arquivos() -> Vec<(&'static str, PathBuf)> {
    let Some(raiz) = westplay_setup::places::maxdevmod_documents() else { return Vec::new() };
    vec![("ETS2", raiz.join("ets2").join("rays.txt")), ("ATS", raiz.join("rays.txt"))]
}

/// O que o texto do arquivo diz: desligado (`off N …`) e os fechamentos contados.
pub fn ler(texto: &str) -> (bool, u32) {
    let numero = |resto: &str| {
        resto.split_whitespace().next().and_then(|n| n.trim_end_matches(':').parse::<u32>().ok()).unwrap_or(0)
    };
    if let Some(resto) = texto.strip_prefix("off") {
        return (true, numero(resto));
    }
    if let Some(resto) = texto.strip_prefix("testing").or_else(|| texto.strip_prefix("retry")) {
        return (false, numero(resto));
    }
    (false, 0)
}

fn estado_de(jogo: &'static str, arquivo: &Path) -> Option<Estado> {
    let texto = std::fs::read_to_string(arquivo).ok()?;
    let (desligado, fechamentos) = ler(&texto);
    Some(Estado { jogo, desligado, fechamentos })
}

/// Cada jogo que tem o arquivo da proteção.
pub fn estados() -> Vec<Estado> {
    arquivos().into_iter().filter_map(|(jogo, arquivo)| estado_de(jogo, &arquivo)).collect()
}

/// Zera a proteção nos jogos em que ela contou fechamentos ou desligou: o sensor é testado de novo ao abrir o jogo.
/// Os jogos zerados.
pub fn reativar() -> Result<Vec<&'static str>, String> {
    let mut zerados = Vec::new();
    for (jogo, arquivo) in arquivos() {
        let Some(estado) = estado_de(jogo, &arquivo) else { continue };
        if estado.desligado || estado.fechamentos > 0 {
            std::fs::write(&arquivo, "ok: reset by the Launcher (Reativar sensor de ré)\n").map_err(|e| e.to_string())?;
            zerados.push(jogo);
        }
    }
    Ok(zerados)
}

#[cfg(test)]
mod testes {
    use super::ler;

    #[test]
    fn le_o_que_o_plugin_escreve() {
        let off = "off 3 v2.5.3: the game closed 3 times in a row while WestPlay's physics rays were being tested; delete this file to try again\n";
        assert_eq!(ler(off), (true, 3));
        assert_eq!(ler("testing 1\n"), (false, 1));
        assert_eq!(ler("retry 2: the game closed while the rays were tested\n"), (false, 2));
        assert_eq!(ler("ok: WestPlay's physics rays worked\n"), (false, 0));
        assert_eq!(ler(""), (false, 0));
    }
}

//! O manifesto de uma release (`maxdevmod-manifesto.json`): a fonte de verdade do que ela contém. O Launcher
//! nunca deduz a lista de arquivos do que está no PC; só instala o que está aqui, conferido arquivo a arquivo.
//! Formato descrito em docs/launcher/UPDATE-PROTOCOL.md.

use std::cmp::Ordering;
use std::collections::HashSet;

use serde::{Deserialize, Serialize};

/// Versão do formato que este Launcher entende.
pub const FORMATO: u32 = 1;
pub const PRODUTO: &str = "maxdevmod";
/// Releases oficiais. O manifesto da mais recente fica sempre no mesmo endereço.
pub const URL_MANIFESTO: &str =
    "https://github.com/Mateuslima09/MaxDevMod/releases/latest/download/maxdevmod-manifesto.json";
/// De onde um pacote pode vir.
pub const ORIGEM_PACOTES: &str = "https://github.com/Mateuslima09/MaxDevMod/releases/download/";
/// Nome do arquivo de assinatura, ao lado do manifesto.
pub const SUFIXO_ASSINATURA: &str = ".sig";
/// Arquivos da pasta do app que não são do pacote (o desinstalador é do instalador do Windows).
pub const PROTEGIDOS: &[&str] = &["uninstall.exe"];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Manifesto {
    pub formato: u32,
    pub produto: String,
    /// Versão do MaxDevMod: `2.5.4`.
    pub versao: String,
    /// `estavel` ou `beta`.
    pub canal: String,
    /// `AAAA-MM-DD`.
    pub data: String,
    /// O que mudou (Markdown simples).
    pub notas: String,
    /// Launcher mais antigo que sabe instalar esta release.
    pub launcher_minimo: String,
    /// Versões do jogo testadas: `1.62.*`.
    pub jogos_testados: String,
    pub pacote: Pacote,
    /// Cada arquivo que vai para a pasta do app, com caminho relativo a ela.
    pub arquivos: Vec<Arquivo>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Pacote {
    pub url: String,
    pub tamanho: u64,
    pub sha256: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Arquivo {
    /// Relativo à pasta do app, com `/`: `ui/assets/index.js`.
    pub caminho: String,
    pub tamanho: u64,
    pub sha256: String,
}

/// Por que um manifesto foi recusado (o código vai para a interface e o registro).
#[derive(Debug, PartialEq, Eq)]
pub enum Recusa {
    Formato(u32),
    Produto,
    Versao,
    Canal,
    Origem,
    Hash(String),
    Vazio,
    Caminho(String),
    Repetido(String),
    Protegido(String),
}

impl std::fmt::Display for Recusa {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Recusa::Formato(n) => write!(f, "formato {n} não suportado"),
            Recusa::Produto => write!(f, "produto não é o MaxDevMod"),
            Recusa::Versao => write!(f, "versão inválida"),
            Recusa::Canal => write!(f, "canal desconhecido"),
            Recusa::Origem => write!(f, "pacote fora das releases oficiais"),
            Recusa::Hash(c) => write!(f, "SHA-256 inválido em {c}"),
            Recusa::Vazio => write!(f, "nenhum arquivo"),
            Recusa::Caminho(c) => write!(f, "caminho não permitido: {c}"),
            Recusa::Repetido(c) => write!(f, "arquivo repetido: {c}"),
            Recusa::Protegido(c) => write!(f, "arquivo protegido: {c}"),
        }
    }
}

fn hash_valido(h: &str) -> bool {
    h.len() == 64 && h.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Um caminho relativo seguro: sem raiz, sem unidade, sem `..`, sem `\`, só dentro da pasta do app.
pub fn caminho_seguro(caminho: &str) -> bool {
    if caminho.is_empty() || caminho.len() > 240 || caminho.contains(['\\', ':', '\0']) || caminho.starts_with('/') {
        return false;
    }
    caminho.split('/').all(|parte| {
        !parte.is_empty()
            && parte != "."
            && parte != ".."
            && !parte.ends_with(['.', ' '])
            && !parte.chars().any(|c| c.is_control() || matches!(c, '<' | '>' | '"' | '|' | '?' | '*'))
    })
}

impl Manifesto {
    /// Confere todas as regras antes de qualquer coisa ser baixada. `origem`: de onde o pacote pode vir.
    pub fn validar(&self, origem: &str) -> Result<(), Recusa> {
        if self.formato != FORMATO {
            return Err(Recusa::Formato(self.formato));
        }
        if self.produto != PRODUTO {
            return Err(Recusa::Produto);
        }
        if partes(&self.versao).is_none() || partes(&self.launcher_minimo).is_none() {
            return Err(Recusa::Versao);
        }
        if !matches!(self.canal.as_str(), "estavel" | "beta") {
            return Err(Recusa::Canal);
        }
        if !self.pacote.url.starts_with(origem) || self.pacote.url.contains("..") {
            return Err(Recusa::Origem);
        }
        if !hash_valido(&self.pacote.sha256) {
            return Err(Recusa::Hash("pacote".into()));
        }
        if self.arquivos.is_empty() {
            return Err(Recusa::Vazio);
        }
        let mut vistos = HashSet::new();
        for a in &self.arquivos {
            if !caminho_seguro(&a.caminho) {
                return Err(Recusa::Caminho(a.caminho.clone()));
            }
            if !hash_valido(&a.sha256) {
                return Err(Recusa::Hash(a.caminho.clone()));
            }
            if PROTEGIDOS.iter().any(|p| p.eq_ignore_ascii_case(&a.caminho)) {
                return Err(Recusa::Protegido(a.caminho.clone()));
            }
            // O Windows não diferencia maiúsculas: `UI/a.js` e `ui/a.js` seriam o mesmo arquivo.
            if !vistos.insert(a.caminho.to_lowercase()) {
                return Err(Recusa::Repetido(a.caminho.clone()));
            }
        }
        Ok(())
    }

    /// Bytes que a pasta do app vai ocupar.
    pub fn tamanho_total(&self) -> u64 {
        self.arquivos.iter().map(|a| a.tamanho).sum()
    }

    pub fn arquivo(&self, caminho: &str) -> Option<&Arquivo> {
        self.arquivos.iter().find(|a| a.caminho.eq_ignore_ascii_case(caminho))
    }
}

/// `2.5.3` → `[2, 5, 3]` (de 1 a 4 números).
pub fn partes(versao: &str) -> Option<Vec<u64>> {
    let p: Option<Vec<u64>> = versao.trim().split('.').map(|n| n.parse().ok()).collect();
    p.filter(|p| (1..=4).contains(&p.len()))
}

/// Compara versões (`2.5` = `2.5.0`). `None`: alguma não é uma versão.
pub fn comparar(a: &str, b: &str) -> Option<Ordering> {
    let (mut a, mut b) = (partes(a)?, partes(b)?);
    let n = a.len().max(b.len());
    a.resize(n, 0);
    b.resize(n, 0);
    Some(a.cmp(&b))
}

#[cfg(test)]
mod testes {
    use super::*;

    fn exemplo() -> Manifesto {
        Manifesto {
            formato: 1,
            produto: "maxdevmod".into(),
            versao: "2.5.4".into(),
            canal: "estavel".into(),
            data: "2026-12-01".into(),
            notas: "- teste".into(),
            launcher_minimo: "0.2.0".into(),
            jogos_testados: "1.62.*".into(),
            pacote: Pacote { url: format!("{ORIGEM_PACOTES}v2.5.4/maxdevmod-2.5.4.zip"), tamanho: 10, sha256: "a".repeat(64) },
            arquivos: vec![Arquivo { caminho: "westplay.exe".into(), tamanho: 3, sha256: "b".repeat(64) }],
        }
    }

    #[test]
    fn aceita_um_manifesto_correto() {
        assert_eq!(exemplo().validar(ORIGEM_PACOTES), Ok(()));
    }

    #[test]
    fn recusa_caminhos_perigosos() {
        for ruim in ["../x.dll", "a/../../x", "C:/Windows/x.dll", "/x", "a\\b", "", "a//b", "ui/./a", "con.", "a/b "] {
            assert!(!caminho_seguro(ruim), "{ruim}");
        }
        for bom in ["westplay.exe", "ui/assets/index-abc.js", "ui/fonts/a b.woff2"] {
            assert!(caminho_seguro(bom), "{bom}");
        }
        let mut m = exemplo();
        m.arquivos[0].caminho = "../../evil.dll".into();
        assert!(matches!(m.validar(ORIGEM_PACOTES), Err(Recusa::Caminho(_))));
    }

    #[test]
    fn recusa_pacote_de_outro_lugar_e_hash_mal_formado() {
        let mut m = exemplo();
        m.pacote.url = "https://github.com/enes-less/WestPlay/releases/download/v1/x.zip".into();
        assert_eq!(m.validar(ORIGEM_PACOTES), Err(Recusa::Origem));
        let mut m = exemplo();
        m.arquivos[0].sha256 = "B".repeat(64);
        assert!(matches!(m.validar(ORIGEM_PACOTES), Err(Recusa::Hash(_))));
    }

    #[test]
    fn recusa_repetidos_protegidos_e_produto_errado() {
        let mut m = exemplo();
        m.arquivos.push(Arquivo { caminho: "WestPlay.exe".into(), tamanho: 1, sha256: "c".repeat(64) });
        assert!(matches!(m.validar(ORIGEM_PACOTES), Err(Recusa::Repetido(_))));
        let mut m = exemplo();
        m.arquivos[0].caminho = "Uninstall.exe".into();
        assert!(matches!(m.validar(ORIGEM_PACOTES), Err(Recusa::Protegido(_))));
        let mut m = exemplo();
        m.produto = "westplay".into();
        assert_eq!(m.validar(ORIGEM_PACOTES), Err(Recusa::Produto));
    }

    #[test]
    fn compara_versoes() {
        assert_eq!(comparar("2.5.4", "2.5.3"), Some(Ordering::Greater));
        assert_eq!(comparar("2.5", "2.5.0"), Some(Ordering::Equal));
        assert_eq!(comparar("2.10.0", "2.9.9"), Some(Ordering::Greater));
        assert_eq!(comparar("x", "1"), None);
    }
}

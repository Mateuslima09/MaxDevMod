//! Downloads: só de endereços permitidos, por HTTPS, com limite de tamanho, SHA-256 calculado enquanto baixa,
//! progresso real (bytes) e cancelamento. Um download só vira arquivo final depois de completo e conferido;
//! antes disso fica como `.parcial` e é apagado se algo falhar.

use std::path::Path;
use std::sync::Once;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use futures_util::StreamExt;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

/// Por que um download não deu certo.
#[derive(Debug)]
pub enum ErroRede {
    /// Sem internet, DNS, TLS, tempo esgotado.
    SemConexao(String),
    /// Não existe (ainda não há release com manifesto, por exemplo).
    NaoEncontrado,
    Status(u16),
    /// Endereço fora dos permitidos.
    NaoPermitido,
    /// Maior do que o esperado.
    Grande,
    Tamanho { esperado: u64, recebido: u64 },
    Hash,
    Cancelado,
    Disco(String),
}

impl std::fmt::Display for ErroRede {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ErroRede::SemConexao(e) => write!(f, "sem conexão: {e}"),
            ErroRede::NaoEncontrado => write!(f, "não encontrado (404)"),
            ErroRede::Status(s) => write!(f, "resposta HTTP {s}"),
            ErroRede::NaoPermitido => write!(f, "endereço não permitido"),
            ErroRede::Grande => write!(f, "arquivo maior que o permitido"),
            ErroRede::Tamanho { esperado, recebido } => write!(f, "tamanho {recebido}, esperado {esperado}"),
            ErroRede::Hash => write!(f, "SHA-256 não confere"),
            ErroRede::Cancelado => write!(f, "cancelado"),
            ErroRede::Disco(e) => write!(f, "disco: {e}"),
        }
    }
}

impl ErroRede {
    /// Código para a interface.
    pub fn codigo(&self) -> &'static str {
        match self {
            ErroRede::SemConexao(_) => "semConexao",
            ErroRede::NaoEncontrado => "naoEncontrado",
            ErroRede::Status(_) => "respostaInesperada",
            ErroRede::NaoPermitido => "origemNaoPermitida",
            ErroRede::Grande | ErroRede::Tamanho { .. } => "tamanhoErrado",
            ErroRede::Hash => "hashIncorreto",
            ErroRede::Cancelado => "cancelado",
            ErroRede::Disco(_) => "disco",
        }
    }
}

/// Se o Launcher pode baixar de `url`: só HTTPS dentro de `origem`. Em build de desenvolvimento, também um
/// servidor local de teste (`http://127.0.0.1:`).
pub fn permitida(url: &str, origem: &str) -> bool {
    let local = cfg!(debug_assertions) && url.starts_with("http://127.0.0.1:");
    (url.starts_with("https://") && url.starts_with(origem) && !url.contains("..")) || local
}

fn cliente() -> Result<reqwest::Client, ErroRede> {
    static TLS: Once = Once::new();
    TLS.call_once(|| {
        if rustls::crypto::CryptoProvider::get_default().is_none() {
            let _ = rustls::crypto::ring::default_provider().install_default();
        }
    });
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(Duration::from_secs(60))
        .user_agent(concat!("MaxDevMod-Launcher/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| ErroRede::SemConexao(e.to_string()))
}

async fn pedir(url: &str) -> Result<reqwest::Response, ErroRede> {
    let resposta = cliente()?.get(url).send().await.map_err(|e| ErroRede::SemConexao(e.to_string()))?;
    match resposta.status().as_u16() {
        200 => Ok(resposta),
        404 => Err(ErroRede::NaoEncontrado),
        s => Err(ErroRede::Status(s)),
    }
}

/// Um arquivo pequeno (o manifesto, a assinatura), inteiro na memória, até `limite` bytes.
pub async fn baixar_bytes(url: &str, limite: u64) -> Result<Vec<u8>, ErroRede> {
    let resposta = pedir(url).await?;
    if resposta.content_length().is_some_and(|n| n > limite) {
        return Err(ErroRede::Grande);
    }
    let mut dados = Vec::new();
    let mut fluxo = resposta.bytes_stream();
    while let Some(parte) = fluxo.next().await {
        let parte = parte.map_err(|e| ErroRede::SemConexao(e.to_string()))?;
        if dados.len() as u64 + parte.len() as u64 > limite {
            return Err(ErroRede::Grande);
        }
        dados.extend_from_slice(&parte);
    }
    Ok(dados)
}

/// Baixa `url` para `destino`, exigindo exatamente `tamanho` bytes e o `sha256` (hex minúsculo). `progresso`
/// recebe (bytes recebidos, total). Pode ser cancelado por `cancelar` a qualquer momento.
pub async fn baixar_para(
    url: &str,
    destino: &Path,
    tamanho: u64,
    sha256: &str,
    cancelar: &AtomicBool,
    progresso: impl Fn(u64, u64),
) -> Result<(), ErroRede> {
    let parcial = destino.with_extension("parcial");
    let resultado = baixar_parcial(url, &parcial, tamanho, sha256, cancelar, progresso).await;
    match resultado {
        Ok(()) => tokio::fs::rename(&parcial, destino).await.map_err(|e| ErroRede::Disco(e.to_string())),
        Err(e) => {
            let _ = tokio::fs::remove_file(&parcial).await;
            Err(e)
        }
    }
}

async fn baixar_parcial(
    url: &str,
    parcial: &Path,
    tamanho: u64,
    sha256: &str,
    cancelar: &AtomicBool,
    progresso: impl Fn(u64, u64),
) -> Result<(), ErroRede> {
    if cancelar.load(Ordering::Relaxed) {
        return Err(ErroRede::Cancelado);
    }
    let resposta = pedir(url).await?;
    if resposta.content_length().is_some_and(|n| n != tamanho) {
        return Err(ErroRede::Tamanho { esperado: tamanho, recebido: resposta.content_length().unwrap_or(0) });
    }
    let mut arquivo = tokio::fs::File::create(parcial).await.map_err(|e| ErroRede::Disco(e.to_string()))?;
    let mut hash = Sha256::new();
    let mut recebido = 0u64;
    let mut fluxo = resposta.bytes_stream();
    progresso(0, tamanho);
    while let Some(parte) = fluxo.next().await {
        if cancelar.load(Ordering::Relaxed) {
            return Err(ErroRede::Cancelado);
        }
        let parte = parte.map_err(|e| ErroRede::SemConexao(e.to_string()))?;
        recebido += parte.len() as u64;
        if recebido > tamanho {
            return Err(ErroRede::Grande);
        }
        hash.update(&parte);
        arquivo.write_all(&parte).await.map_err(|e| ErroRede::Disco(e.to_string()))?;
        progresso(recebido, tamanho);
    }
    arquivo.flush().await.map_err(|e| ErroRede::Disco(e.to_string()))?;
    arquivo.sync_all().await.map_err(|e| ErroRede::Disco(e.to_string()))?;
    if recebido != tamanho {
        return Err(ErroRede::Tamanho { esperado: tamanho, recebido });
    }
    if hex::encode(hash.finalize()) != sha256 {
        return Err(ErroRede::Hash);
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn so_baixa_das_releases_oficiais_por_https() {
        let origem = crate::manifesto::ORIGEM_PACOTES;
        assert!(permitida(&format!("{origem}v2.5.4/maxdevmod-2.5.4.zip"), origem));
        assert!(!permitida("https://github.com/enes-less/WestPlay/releases/download/v1/x.zip", origem));
        assert!(!permitida("http://github.com/Mateuslima09/MaxDevMod/releases/download/v1/x.zip", origem));
        assert!(!permitida(&format!("{origem}../../evil/x.zip"), origem));
    }
}

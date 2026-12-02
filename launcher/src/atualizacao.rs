//! O fluxo de atualização do plano, em 8 etapas, cada uma com sua condição para avançar:
//! 1 Consultar (manifesto + assinatura oficiais) · 2 Comparar (versão, Launcher mínimo) · 3 Preparar (espaço,
//! download para a pasta do Launcher) · 4 Validar (SHA-256 do pacote e de cada arquivo) · 5 Backup · 6 Aplicar ·
//! 7 Verificar · 8 Confirmar. Até a etapa 4 dá para cancelar sem efeito nenhum; da 5 em diante só o rollback.

use std::cmp::Ordering;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};

use serde::Serialize;

use crate::instalador::{self, ErroInstalacao, Etapa, Pastas};
use crate::manifesto::{self, Manifesto};
use crate::pacote::{self, ErroRede};
use crate::{confianca, registro};

const LIMITE_MANIFESTO: u64 = 4 * 1024 * 1024;
const LIMITE_ASSINATURA: u64 = 16 * 1024;

/// De onde vem o manifesto (em build de desenvolvimento, um servidor de teste pode tomar o lugar).
pub fn url_manifesto() -> String {
    #[cfg(debug_assertions)]
    if let Ok(url) = std::env::var("MAXDEV_MANIFESTO_TESTE") {
        return url;
    }
    manifesto::URL_MANIFESTO.to_owned()
}

/// De onde os pacotes podem vir.
pub fn origem_pacotes() -> String {
    #[cfg(debug_assertions)]
    if let Ok(origem) = std::env::var("MAXDEV_ORIGEM_TESTE") {
        return origem;
    }
    manifesto::ORIGEM_PACOTES.to_owned()
}

#[derive(Debug)]
pub enum Falha {
    /// Este Launcher não tem a chave pública do MaxDevMod: não confia em nada.
    SemChave,
    AssinaturaInvalida(String),
    ManifestoInvalido(String),
    LauncherAntigo(String),
    AppAusente,
    Rede(ErroRede),
    Instalacao(ErroInstalacao),
}

impl Falha {
    pub fn codigo(&self) -> &'static str {
        match self {
            Falha::SemChave => "semChave",
            Falha::AssinaturaInvalida(_) => "assinaturaInvalida",
            Falha::ManifestoInvalido(_) => "manifestoInvalido",
            Falha::LauncherAntigo(_) => "launcherAntigo",
            Falha::AppAusente => "appAusente",
            Falha::Rede(e) => e.codigo(),
            Falha::Instalacao(e) => e.codigo(),
        }
    }

    pub fn detalhe(&self) -> String {
        match self {
            Falha::SemChave => "sem chave pública".into(),
            Falha::AssinaturaInvalida(e) | Falha::ManifestoInvalido(e) | Falha::LauncherAntigo(e) => e.clone(),
            Falha::AppAusente => "Launcher não instalado (cópia solta)".into(),
            Falha::Rede(e) => e.to_string(),
            Falha::Instalacao(e) => e.to_string(),
        }
    }
}

/// O que a interface recebe de uma falha.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FalhaParaTela {
    pub codigo: &'static str,
    pub detalhe: String,
}

impl From<Falha> for FalhaParaTela {
    fn from(f: Falha) -> Self {
        registro::linha(&format!("falha: {} ({})", f.codigo(), f.detalhe()));
        Self { codigo: f.codigo(), detalhe: f.detalhe() }
    }
}

/// Uma versão nova, como a interface a mostra.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Oferta {
    pub versao: String,
    pub canal: String,
    pub data: String,
    pub notas: String,
    pub tamanho: u64,
    pub jogos_testados: String,
    /// O que a release troca nesta instalação (preenchido por [`mudancas`], que lê os arquivos do PC).
    pub mudancas: Option<Mudancas>,
}

/// O que uma release troca na pasta do Launcher, para a tela dizer antes de instalar.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Mudancas {
    /// O executável do Launcher (`MaxDevMod.exe`).
    pub launcher: bool,
    /// O plugin (`maxdevmod.dll`): depois, ele precisa ser instalado no jogo.
    pub plugin: bool,
    /// Arquivos das telas da cabine (`ui/`).
    pub telas: u32,
    /// Outros arquivos (licenças, notas).
    pub outros: u32,
}

/// Compara cada arquivo do manifesto com o da pasta (tamanho, depois SHA-256). Só lê.
pub fn mudancas(m: &Manifesto, pasta: &std::path::Path) -> Mudancas {
    let mut r = Mudancas::default();
    for a in &m.arquivos {
        let local = pasta.join(a.caminho.replace('/', "\\"));
        let igual = std::fs::metadata(&local).is_ok_and(|md| md.len() == a.tamanho)
            && instalador::sha256_arquivo(&local).is_ok_and(|h| h.eq_ignore_ascii_case(&a.sha256));
        if igual {
            continue;
        }
        let caminho = a.caminho.to_ascii_lowercase();
        if caminho == crate::deteccao::EXE_LAUNCHER.to_ascii_lowercase() {
            r.launcher = true;
        } else if caminho == westplay_setup::plugin::FILE_NAME.to_ascii_lowercase() {
            r.plugin = true;
        } else if caminho.starts_with("ui/") {
            r.telas += 1;
        } else {
            r.outros += 1;
        }
    }
    r
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase", tag = "tipo")]
pub enum Busca {
    EmDia { versao: String },
    Disponivel(Oferta),
}

/// Andamento, para a interface: etapa de 1 a 8, e quanto dela já foi (bytes no download, arquivos depois).
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progresso {
    pub etapa: u8,
    pub feitos: u64,
    pub total: u64,
}

/// Etapas 1 e 2: busca o manifesto oficial, confere a assinatura e as regras, e compara com `instalada`.
pub async fn procurar(instalada: Option<&str>) -> Result<(Manifesto, Busca), Falha> {
    let chave = confianca::chave_publica().ok_or(Falha::SemChave)?;
    let url = url_manifesto();
    let dados = pacote::baixar_bytes(&url, LIMITE_MANIFESTO).await.map_err(Falha::Rede)?;
    let assinatura = pacote::baixar_bytes(&format!("{url}{}", manifesto::SUFIXO_ASSINATURA), LIMITE_ASSINATURA)
        .await
        .map_err(Falha::Rede)?;
    let assinatura = String::from_utf8(assinatura).map_err(|_| Falha::AssinaturaInvalida("texto inválido".into()))?;
    confianca::conferir(&dados, &assinatura, &chave).map_err(Falha::AssinaturaInvalida)?;
    // Só depois da assinatura o conteúdo é lido.
    let m: Manifesto = serde_json::from_slice(&dados).map_err(|e| Falha::ManifestoInvalido(e.to_string()))?;
    let origem = origem_pacotes();
    m.validar(&origem).map_err(|e| Falha::ManifestoInvalido(e.to_string()))?;
    if !pacote::permitida(&m.pacote.url, &origem) {
        return Err(Falha::ManifestoInvalido("pacote fora da origem permitida".into()));
    }
    if manifesto::comparar(&m.launcher_minimo, env!("CARGO_PKG_VERSION")) == Some(Ordering::Greater) {
        return Err(Falha::LauncherAntigo(format!("precisa do Launcher {}", m.launcher_minimo)));
    }
    registro::linha(&format!("consulta: release {} ({}) assinada e válida", m.versao, m.canal));
    let nova = instalada.is_none_or(|v| manifesto::comparar(&m.versao, v) == Some(Ordering::Greater));
    let busca = if nova {
        Busca::Disponivel(Oferta {
            versao: m.versao.clone(),
            canal: m.canal.clone(),
            data: m.data.clone(),
            notas: m.notas.clone(),
            tamanho: m.pacote.tamanho,
            jogos_testados: m.jogos_testados.clone(),
            mudancas: None,
        })
    } else {
        Busca::EmDia { versao: m.versao.clone() }
    };
    Ok((m, busca))
}

/// Etapas 3 a 8, para um manifesto já conferido por [`procurar`].
pub async fn instalar(
    m: Manifesto,
    pastas: Pastas,
    instalada: Option<String>,
    cancelar: Arc<AtomicBool>,
    avisar: Arc<dyn Fn(Progresso) + Send + Sync>,
) -> Result<(), Falha> {
    // A pasta é a do Launcher instalado (o executável dele precisa estar lá): é ele que a release troca.
    if !pastas.app.join(crate::deteccao::EXE_LAUNCHER).is_file() {
        return Err(Falha::AppAusente);
    }
    if instalador::transacao_pendente(&pastas).is_some() {
        return Err(Falha::Instalacao(ErroInstalacao::TransacaoPendente));
    }
    registro::linha(&format!("atualização {} -> {}: início", instalada.as_deref().unwrap_or("?"), m.versao));

    // 3 · Preparar
    avisar(Progresso { etapa: 3, feitos: 0, total: m.pacote.tamanho });
    instalador::conferir_espaco(&pastas, &m).map_err(Falha::Instalacao)?;
    // MaxDevMod aberto: avisar já, antes de baixar dezenas de MB à toa (conferido de novo antes da troca).
    instalador::conferir_em_uso(&pastas, &m).map_err(Falha::Instalacao)?;
    let preparo: PathBuf = pastas.preparo().join(&m.versao);
    std::fs::create_dir_all(&preparo).map_err(|e| Falha::Instalacao(ErroInstalacao::Disco(e.to_string())))?;
    let zip = preparo.join(crate::publicacao::nome_pacote(&m.versao));
    let aviso = avisar.clone();
    pacote::baixar_para(&m.pacote.url, &zip, m.pacote.tamanho, &m.pacote.sha256, &cancelar, move |feitos, total| {
        aviso(Progresso { etapa: 3, feitos, total })
    })
    .await
    .map_err(Falha::Rede)?;
    registro::linha("pacote baixado; tamanho e SHA-256 conferem");

    // 4 · Validar (cada arquivo do pacote contra o manifesto)
    avisar(Progresso { etapa: 4, feitos: 0, total: m.arquivos.len() as u64 });
    let arquivos = preparo.join("arquivos");
    let (mz, za, ar) = (m.clone(), zip.clone(), arquivos.clone());
    tokio::task::spawn_blocking(move || instalador::extrair_e_conferir(&za, &mz, &ar))
        .await
        .map_err(|e| Falha::Instalacao(ErroInstalacao::Disco(e.to_string())))?
        .map_err(Falha::Instalacao)?;
    if cancelar.load(AtomicOrdering::Relaxed) {
        let _ = std::fs::remove_dir_all(&preparo);
        return Err(Falha::Rede(ErroRede::Cancelado));
    }
    registro::linha(&format!("{} arquivos conferidos", m.arquivos.len()));

    // 5 · Backup, 6 · Aplicar, 7 · Verificar (sem cancelamento daqui em diante)
    let (mz, pz, aviso) = (m.clone(), pastas.clone(), avisar.clone());
    let anterior = instalada.clone();
    tokio::task::spawn_blocking(move || {
        instalador::aplicar(&pz, &mz, &arquivos, anterior.as_deref(), &mut |etapa, feitos, total| {
            let etapa = match etapa {
                Etapa::Backup => 5,
                Etapa::Aplicar => 6,
                Etapa::Verificar => 7,
            };
            aviso(Progresso { etapa, feitos, total })
        })
    })
    .await
    .map_err(|e| Falha::Instalacao(ErroInstalacao::Disco(e.to_string())))?
    .map_err(Falha::Instalacao)?;

    // 8 · Confirmar
    let _ = std::fs::remove_dir_all(&preparo);
    avisar(Progresso { etapa: 8, feitos: 1, total: 1 });
    registro::linha(&format!("atualização para {} confirmada", m.versao));
    Ok(())
}

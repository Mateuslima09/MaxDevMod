//! Aplicar uma release na pasta do app, sem nunca deixar o MaxDevMod pela metade.
//!
//! 1. [`extrair_e_conferir`]: o pacote é aberto numa pasta de preparo; cada arquivo precisa estar no manifesto,
//!    ter o tamanho e o SHA-256 dele, e nenhum pode faltar. A instalação ativa nem é tocada.
//! 2. [`aplicar`]: confere que nenhum arquivo está em uso, faz backup de tudo que será substituído (conferido
//!    por SHA-256), grava a transação em disco e só então troca arquivo por arquivo (escreve ao lado e renomeia
//!    por cima, então nunca há arquivo pela metade). Depois confere tudo de novo.
//! 3. Qualquer falha depois de começar a troca: [`restaurar`] devolve cada arquivo do backup e apaga os novos.
//!    Se o Launcher for fechado no meio (queda de energia), a transação fica em disco e a próxima abertura
//!    oferece a restauração; nada é reinstalado sozinho.
//!
//! Só arquivos listados no manifesto são escritos, e só dentro da pasta do app. Nada fora dela (jogo, perfis,
//! saves, outros mods) é tocado. Arquivos antigos que a nova versão não usa ficam onde estão.
//!
//! O Launcher troca a si mesmo: o Windows não deixa escrever por cima de um executável em uso, mas deixa
//! renomeá-lo. Então o `MaxDevMod.exe` aberto vira `MaxDevMod.exe.maxdev-velho` e o novo entra no lugar; o Launcher
//! reinicia com o novo, e o velho é apagado na próxima abertura ([`limpar_velhos`]).

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::manifesto::{Manifesto, caminho_seguro};

/// Backups mantidos (os mais novos).
const BACKUPS_MANTIDOS: usize = 3;
/// Folga de disco além do necessário.
const FOLGA: u64 = 64 * 1024 * 1024;
const SUFIXO_NOVO: &str = ".maxdev-novo";
const SUFIXO_VOLTA: &str = ".maxdev-volta";
/// O executável em uso, posto de lado durante a troca (apagado na próxima abertura).
const SUFIXO_VELHO: &str = ".maxdev-velho";

/// Se `caminho` (do manifesto) é o executável do Launcher, o único arquivo que pode estar em uso durante a troca
/// (o Launcher que atualiza é ele mesmo) e é trocado por renomeação.
fn e_o_launcher(caminho: &str) -> bool {
    caminho.eq_ignore_ascii_case(crate::deteccao::EXE_LAUNCHER)
}

/// Põe `novo` no lugar de `destino`. Se `destino` não puder ser sobrescrito (o Launcher em uso) e for renomeável,
/// ele vira `.maxdev-velho` primeiro; se a segunda troca falhar, o velho volta ao nome dele.
fn trocar(novo: &Path, destino: &Path, renomeavel: bool) -> io::Result<()> {
    match fs::rename(novo, destino) {
        Ok(()) => Ok(()),
        Err(_) if renomeavel && destino.exists() => {
            let velho = com_sufixo(destino, SUFIXO_VELHO);
            let _ = fs::remove_file(&velho);
            fs::rename(destino, &velho)?;
            fs::rename(novo, destino).inspect_err(|_| {
                let _ = fs::rename(&velho, destino);
            })
        }
        Err(e) => Err(e),
    }
}

/// Se dá para renomear `destino` agora (abre só com o direito de renomear, deixando os outros ler, escrever e
/// renomear também): um executável rodando passa; um arquivo trancado por outro programa, não. Não altera nada.
fn pode_renomear(destino: &Path) -> io::Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    const DELETE: u32 = 0x0001_0000;
    const COMPARTILHAR_TUDO: u32 = 0x1 | 0x2 | 0x4;
    fs::OpenOptions::new().access_mode(DELETE).share_mode(COMPARTILHAR_TUDO).open(destino).map(drop)
}

/// Apaga o que uma troca anterior deixou de lado (o executável velho, que não podia ser apagado enquanto rodava).
pub fn limpar_velhos(pasta_app: &Path) {
    let Ok(lidos) = fs::read_dir(pasta_app) else { return };
    for e in lidos.flatten() {
        if e.file_name().to_string_lossy().ends_with(SUFIXO_VELHO) {
            let _ = fs::remove_file(e.path());
        }
    }
}

/// As pastas envolvidas: a do app (onde os arquivos vão) e a do Launcher (preparo, backups, transação).
#[derive(Clone, Debug)]
pub struct Pastas {
    pub app: PathBuf,
    pub dados: PathBuf,
}

impl Pastas {
    pub fn preparo(&self) -> PathBuf {
        self.dados.join("preparo")
    }
    pub fn backups(&self) -> PathBuf {
        self.dados.join("backups")
    }
    fn transacao(&self) -> PathBuf {
        self.dados.join("transacao.json")
    }
}

#[derive(Debug)]
pub enum ErroInstalacao {
    EspacoInsuficiente { precisa: u64, livre: u64 },
    ArquivoEmUso(String),
    SemPermissao(String),
    PacoteInvalido(String),
    ArquivoInesperado(String),
    ArquivoFaltando(String),
    HashIncorreto(String),
    BackupInvalido(String),
    /// Uma atualização anterior não terminou: restaurar antes de qualquer outra.
    TransacaoPendente,
    /// A troca falhou; `restaurado` diz se o rollback devolveu tudo.
    FalhaAoAplicar { caminho: String, erro: String, restaurado: bool },
    FalhaNaVerificacao { caminho: String, restaurado: bool },
    Disco(String),
}

impl ErroInstalacao {
    pub fn codigo(&self) -> &'static str {
        match self {
            ErroInstalacao::EspacoInsuficiente { .. } => "espacoInsuficiente",
            ErroInstalacao::ArquivoEmUso(_) => "arquivoEmUso",
            ErroInstalacao::SemPermissao(_) => "semPermissao",
            ErroInstalacao::PacoteInvalido(_) => "pacoteInvalido",
            ErroInstalacao::ArquivoInesperado(_) => "arquivoInesperado",
            ErroInstalacao::ArquivoFaltando(_) => "arquivoFaltando",
            ErroInstalacao::HashIncorreto(_) => "hashIncorreto",
            ErroInstalacao::BackupInvalido(_) => "backupInvalido",
            ErroInstalacao::TransacaoPendente => "transacaoPendente",
            ErroInstalacao::FalhaAoAplicar { restaurado: true, .. }
            | ErroInstalacao::FalhaNaVerificacao { restaurado: true, .. } => "falhaRestaurada",
            ErroInstalacao::FalhaAoAplicar { .. } | ErroInstalacao::FalhaNaVerificacao { .. } => "falhaSemRestaurar",
            ErroInstalacao::Disco(_) => "disco",
        }
    }
}

impl std::fmt::Display for ErroInstalacao {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ErroInstalacao::EspacoInsuficiente { precisa, livre } => {
                write!(f, "espaço insuficiente: precisa {precisa} bytes, livre {livre}")
            }
            ErroInstalacao::ArquivoEmUso(c) => write!(f, "arquivo em uso: {c}"),
            ErroInstalacao::SemPermissao(c) => write!(f, "sem permissão: {c}"),
            ErroInstalacao::PacoteInvalido(e) => write!(f, "pacote inválido: {e}"),
            ErroInstalacao::ArquivoInesperado(c) => write!(f, "arquivo fora do manifesto: {c}"),
            ErroInstalacao::ArquivoFaltando(c) => write!(f, "arquivo faltando no pacote: {c}"),
            ErroInstalacao::HashIncorreto(c) => write!(f, "SHA-256 não confere: {c}"),
            ErroInstalacao::BackupInvalido(c) => write!(f, "backup não confere: {c}"),
            ErroInstalacao::TransacaoPendente => write!(f, "há uma atualização interrompida para restaurar"),
            ErroInstalacao::FalhaAoAplicar { caminho, erro, restaurado } => {
                write!(f, "falha ao trocar {caminho}: {erro}; restaurado: {restaurado}")
            }
            ErroInstalacao::FalhaNaVerificacao { caminho, restaurado } => {
                write!(f, "verificação falhou em {caminho}; restaurado: {restaurado}")
            }
            ErroInstalacao::Disco(e) => write!(f, "disco: {e}"),
        }
    }
}

/// A transação em andamento, gravada antes da primeira troca.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Transacao {
    pub versao_nova: String,
    pub versao_anterior: Option<String>,
    /// Pasta do backup desta transação.
    pub backup: PathBuf,
    pub arquivos: Vec<Entrada>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entrada {
    pub caminho: String,
    /// Se já existia antes (então está no backup); senão, o rollback apaga.
    pub existia: bool,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ListaBackup {
    versao: Option<String>,
    arquivos: Vec<ItemBackup>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ItemBackup {
    caminho: String,
    sha256: String,
}

/// Em que ponto da troca está (para a barra de progresso).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Etapa {
    Backup,
    Aplicar,
    Verificar,
}

/// `pasta` + caminho do manifesto (`/`).
pub fn juntar(pasta: &Path, caminho: &str) -> PathBuf {
    caminho.split('/').fold(pasta.to_path_buf(), |p, parte| p.join(parte))
}

fn com_sufixo(path: &Path, sufixo: &str) -> PathBuf {
    let mut nome = path.file_name().unwrap_or_default().to_os_string();
    nome.push(sufixo);
    path.with_file_name(nome)
}

pub fn sha256_arquivo(path: &Path) -> io::Result<String> {
    let mut f = File::open(path)?;
    let mut hash = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
    }
    Ok(hex::encode(hash.finalize()))
}

/// Grava ao lado e renomeia por cima: quem ler o arquivo nunca o encontra pela metade.
fn gravar_atomico(destino: &Path, conteudo: &[u8]) -> io::Result<()> {
    let tmp = com_sufixo(destino, ".tmp");
    {
        let mut f = File::create(&tmp)?;
        f.write_all(conteudo)?;
        f.sync_all()?;
    }
    fs::rename(tmp, destino)
}

fn agora() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Bytes livres no disco de `pasta` (ou da pasta existente mais próxima).
pub fn espaco_livre(pasta: &Path) -> Option<u64> {
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let mut p = pasta;
    while !p.exists() {
        p = p.parent()?;
    }
    let caminho = windows_core::HSTRING::from(p.as_os_str());
    let mut livre = 0u64;
    // SAFETY: `caminho` é uma string terminada em zero que vive até o fim da chamada; `livre` é um u64 local.
    unsafe { GetDiskFreeSpaceExW(&caminho, Some(&mut livre), None, None) }.ok()?;
    Some(livre)
}

/// Confere, antes de baixar qualquer coisa, se cabe: o pacote e a extração na pasta do Launcher, o backup e os
/// arquivos novos na pasta do app.
pub fn conferir_espaco(pastas: &Pastas, manifesto: &Manifesto) -> Result<(), ErroInstalacao> {
    let total = manifesto.tamanho_total();
    for (pasta, precisa) in [(&pastas.dados, manifesto.pacote.tamanho + 2 * total + FOLGA), (&pastas.app, total + FOLGA)] {
        if let Some(livre) = espaco_livre(pasta)
            && livre < precisa
        {
            return Err(ErroInstalacao::EspacoInsuficiente { precisa, livre });
        }
    }
    Ok(())
}

/// Abre o pacote em `destino` (apagado antes), conferindo cada arquivo contra o manifesto.
pub fn extrair_e_conferir(zip: &Path, manifesto: &Manifesto, destino: &Path) -> Result<(), ErroInstalacao> {
    let disco = |e: io::Error| ErroInstalacao::Disco(e.to_string());
    if destino.exists() {
        fs::remove_dir_all(destino).map_err(disco)?;
    }
    fs::create_dir_all(destino).map_err(disco)?;
    let arquivo = File::open(zip).map_err(disco)?;
    let mut pacote = zip::ZipArchive::new(arquivo).map_err(|e| ErroInstalacao::PacoteInvalido(e.to_string()))?;
    let mut vistos = std::collections::HashSet::new();
    for i in 0..pacote.len() {
        let mut entrada = pacote.by_index(i).map_err(|e| ErroInstalacao::PacoteInvalido(e.to_string()))?;
        if entrada.is_dir() {
            continue;
        }
        let nome = entrada.name().to_owned();
        let Some(esperado) = manifesto.arquivos.iter().find(|a| a.caminho == nome) else {
            return Err(ErroInstalacao::ArquivoInesperado(nome));
        };
        if !caminho_seguro(&nome) || entrada.enclosed_name().is_none() || !vistos.insert(nome.clone()) {
            return Err(ErroInstalacao::ArquivoInesperado(nome));
        }
        if entrada.size() != esperado.tamanho {
            return Err(ErroInstalacao::HashIncorreto(nome));
        }
        let alvo = juntar(destino, &nome);
        if let Some(pai) = alvo.parent() {
            fs::create_dir_all(pai).map_err(disco)?;
        }
        let mut saida = File::create(&alvo).map_err(disco)?;
        let mut hash = Sha256::new();
        let mut lidos = 0u64;
        let mut buf = vec![0u8; 1 << 16];
        loop {
            let n = entrada.read(&mut buf).map_err(|e| ErroInstalacao::PacoteInvalido(e.to_string()))?;
            if n == 0 {
                break;
            }
            lidos += n as u64;
            if lidos > esperado.tamanho {
                return Err(ErroInstalacao::HashIncorreto(nome));
            }
            hash.update(&buf[..n]);
            saida.write_all(&buf[..n]).map_err(disco)?;
        }
        if lidos != esperado.tamanho || hex::encode(hash.finalize()) != esperado.sha256 {
            return Err(ErroInstalacao::HashIncorreto(nome));
        }
    }
    if let Some(falta) = manifesto.arquivos.iter().find(|a| !vistos.contains(&a.caminho)) {
        return Err(ErroInstalacao::ArquivoFaltando(falta.caminho.clone()));
    }
    Ok(())
}

/// A transação que ficou em disco (o Launcher foi fechado no meio de uma troca), se houver.
pub fn transacao_pendente(pastas: &Pastas) -> Option<Transacao> {
    let texto = fs::read(pastas.transacao()).ok()?;
    serde_json::from_slice(&texto).ok()
}

fn em_uso(caminho: &str, e: &io::Error) -> ErroInstalacao {
    match e.raw_os_error() {
        Some(32 | 33) => ErroInstalacao::ArquivoEmUso(caminho.to_owned()),
        _ if e.kind() == io::ErrorKind::PermissionDenied => ErroInstalacao::SemPermissao(caminho.to_owned()),
        _ => ErroInstalacao::Disco(format!("{caminho}: {e}")),
    }
}

/// Confere que nenhum arquivo que será trocado está aberto por outro programa. Abrir para escrita sem truncar não
/// altera nada. O executável do Launcher é a exceção: ele roda durante a troca (é quem atualiza), então basta
/// poder renomeá-lo.
pub fn conferir_em_uso(pastas: &Pastas, manifesto: &Manifesto) -> Result<(), ErroInstalacao> {
    for a in &manifesto.arquivos {
        let destino = juntar(&pastas.app, &a.caminho);
        if !destino.exists() {
            continue;
        }
        let teste = if e_o_launcher(&a.caminho) {
            pode_renomear(&destino)
        } else {
            fs::OpenOptions::new().write(true).open(&destino).map(drop)
        };
        if let Err(e) = teste {
            return Err(em_uso(&a.caminho, &e));
        }
    }
    Ok(())
}

/// Aplica os arquivos já conferidos em `preparado` na pasta do app (ver o topo deste módulo).
pub fn aplicar(
    pastas: &Pastas,
    manifesto: &Manifesto,
    preparado: &Path,
    versao_anterior: Option<&str>,
    progresso: &mut dyn FnMut(Etapa, u64, u64),
) -> Result<(), ErroInstalacao> {
    aplicar_com(pastas, manifesto, preparado, versao_anterior, progresso, &mut |_| Ok(()))
}

/// [`aplicar`], com um gancho chamado antes de cada troca (os testes o usam para simular falhas).
pub fn aplicar_com(
    pastas: &Pastas,
    manifesto: &Manifesto,
    preparado: &Path,
    versao_anterior: Option<&str>,
    progresso: &mut dyn FnMut(Etapa, u64, u64),
    antes_de_trocar: &mut dyn FnMut(&str) -> io::Result<()>,
) -> Result<(), ErroInstalacao> {
    let disco = |e: io::Error| ErroInstalacao::Disco(e.to_string());
    if pastas.transacao().exists() {
        return Err(ErroInstalacao::TransacaoPendente);
    }
    let total = manifesto.arquivos.len() as u64;

    // Nada em uso (o MaxDevMod aberto segura o executável dele), antes de mexer em qualquer coisa.
    conferir_em_uso(pastas, manifesto)?;

    // Backup de tudo que vai ser substituído, conferido.
    let backup = pastas.backups().join(format!("{}-{}", versao_anterior.unwrap_or("desconhecida"), agora()));
    fs::create_dir_all(&backup).map_err(disco)?;
    let mut lista = ListaBackup { versao: versao_anterior.map(str::to_owned), arquivos: Vec::new() };
    let mut entradas = Vec::new();
    for (i, a) in manifesto.arquivos.iter().enumerate() {
        progresso(Etapa::Backup, i as u64, total);
        let destino = juntar(&pastas.app, &a.caminho);
        let existia = destino.is_file();
        if existia {
            let copia = juntar(&backup, &a.caminho);
            if let Some(pai) = copia.parent() {
                fs::create_dir_all(pai).map_err(disco)?;
            }
            fs::copy(&destino, &copia).map_err(|e| em_uso(&a.caminho, &e))?;
            let original = sha256_arquivo(&destino).map_err(disco)?;
            if sha256_arquivo(&copia).map_err(disco)? != original {
                return Err(ErroInstalacao::BackupInvalido(a.caminho.clone()));
            }
            lista.arquivos.push(ItemBackup { caminho: a.caminho.clone(), sha256: original });
        }
        entradas.push(Entrada { caminho: a.caminho.clone(), existia });
    }
    gravar_atomico(&backup.join("backup.json"), &serde_json::to_vec_pretty(&lista).map_err(|e| disco(e.into()))?)
        .map_err(disco)?;

    // A partir daqui, a transação fica em disco: se o Launcher morrer, a próxima abertura sabe restaurar.
    let transacao = Transacao {
        versao_nova: manifesto.versao.clone(),
        versao_anterior: versao_anterior.map(str::to_owned),
        backup: backup.clone(),
        arquivos: entradas,
    };
    gravar_atomico(&pastas.transacao(), &serde_json::to_vec_pretty(&transacao).map_err(|e| disco(e.into()))?)
        .map_err(disco)?;

    for (i, a) in manifesto.arquivos.iter().enumerate() {
        progresso(Etapa::Aplicar, i as u64, total);
        let destino = juntar(&pastas.app, &a.caminho);
        let novo = com_sufixo(&destino, SUFIXO_NOVO);
        let troca = (|| {
            antes_de_trocar(&a.caminho)?;
            if let Some(pai) = destino.parent() {
                fs::create_dir_all(pai)?;
            }
            fs::copy(juntar(preparado, &a.caminho), &novo)?;
            trocar(&novo, &destino, e_o_launcher(&a.caminho))
        })();
        if let Err(e) = troca {
            let _ = fs::remove_file(&novo);
            let restaurado = restaurar(pastas).is_ok();
            return Err(ErroInstalacao::FalhaAoAplicar { caminho: a.caminho.clone(), erro: e.to_string(), restaurado });
        }
    }

    for (i, a) in manifesto.arquivos.iter().enumerate() {
        progresso(Etapa::Verificar, i as u64, total);
        let destino = juntar(&pastas.app, &a.caminho);
        if sha256_arquivo(&destino).ok().as_deref() != Some(a.sha256.as_str()) {
            let restaurado = restaurar(pastas).is_ok();
            return Err(ErroInstalacao::FalhaNaVerificacao { caminho: a.caminho.clone(), restaurado });
        }
    }
    progresso(Etapa::Verificar, total, total);

    // Confirmado: a transação acaba, o preparo some e só os backups mais novos ficam.
    fs::remove_file(pastas.transacao()).map_err(disco)?;
    let _ = fs::remove_dir_all(preparado);
    podar_backups(pastas);
    Ok(())
}

/// Desfaz a transação em disco: devolve cada arquivo do backup (conferido) e apaga os que não existiam. Só
/// apaga a transação se tudo voltar; senão ela fica, com o backup, para outra tentativa ou ajuda manual.
pub fn restaurar(pastas: &Pastas) -> Result<(), String> {
    let transacao = transacao_pendente(pastas).ok_or("nenhuma transação pendente")?;
    let lista: ListaBackup = fs::read(transacao.backup.join("backup.json"))
        .ok()
        .and_then(|t| serde_json::from_slice(&t).ok())
        .ok_or("lista do backup ilegível")?;
    let mut falhas = Vec::new();
    for e in &transacao.arquivos {
        let destino = juntar(&pastas.app, &e.caminho);
        let _ = fs::remove_file(com_sufixo(&destino, SUFIXO_NOVO));
        let resultado = if e.existia {
            (|| -> Result<(), String> {
                let item = lista.arquivos.iter().find(|i| i.caminho == e.caminho).ok_or("fora da lista do backup")?;
                let copia = juntar(&transacao.backup, &e.caminho);
                if sha256_arquivo(&copia).map_err(|e| e.to_string())? != item.sha256 {
                    return Err("cópia do backup não confere".into());
                }
                if sha256_arquivo(&destino).ok().as_deref() == Some(item.sha256.as_str()) {
                    return Ok(());
                }
                let volta = com_sufixo(&destino, SUFIXO_VOLTA);
                fs::copy(&copia, &volta).map_err(|e| e.to_string())?;
                // Restaurando na abertura seguinte, o executável em uso pode ser o novo: ele também sai por renomeação.
                trocar(&volta, &destino, e_o_launcher(&e.caminho)).map_err(|e| e.to_string())?;
                if sha256_arquivo(&destino).map_err(|e| e.to_string())? != item.sha256 {
                    return Err("restaurado não confere".into());
                }
                Ok(())
            })()
        } else {
            match fs::remove_file(&destino) {
                Ok(()) => Ok(()),
                Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
                Err(err) => Err(err.to_string()),
            }
        };
        if let Err(motivo) = resultado {
            falhas.push(format!("{}: {motivo}", e.caminho));
        }
    }
    if falhas.is_empty() {
        fs::remove_file(pastas.transacao()).map_err(|e| e.to_string())
    } else {
        Err(falhas.join("; "))
    }
}

fn podar_backups(pastas: &Pastas) {
    let Ok(lidos) = fs::read_dir(pastas.backups()) else { return };
    let mut dirs: Vec<(SystemTime, PathBuf)> = lidos
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    dirs.sort_by_key(|d| std::cmp::Reverse(d.0));
    for (_, dir) in dirs.into_iter().skip(BACKUPS_MANTIDOS) {
        let _ = fs::remove_dir_all(dir);
    }
}

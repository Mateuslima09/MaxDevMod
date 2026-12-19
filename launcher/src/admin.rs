//! Modo administrador: ferramentas de teste do dono (nível, dinheiro, garagens, habilidades) no save do jogo.
//!
//! - A senha nunca fica escrita: só um hash PBKDF2-HMAC-SHA256 (600 mil iterações, sal aleatório) e a
//!   comparação é em tempo constante. Quem tem o .exe não lê a senha; para trocar, gere outro sal e hash
//!   (`docs/launcher/ADMIN.md`).
//! - O save é editado tanto em texto (`SiiN`) quanto em binário (`BSII`, formato padrão do jogo), só com o jogo
//!   fechado e sempre com backup em `Documentos\MaxDevMod-backups\admin`.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use westplay_mapdata::save;
use westplay_setup::game::Kind;

// ---------------------------------------------------------------- senha

const SAL: [u8; 16] = hex_literal(b"b439700af5b3e0348da43eec7b737c79");
const HASH: [u8; 32] = hex_literal(b"0c24ed8b2f0cc64e8ea5db839d622188532e0f3b29c2c455213381c90cab56dd");
pub const ITERACOES: u32 = 600_000;

const fn hex_literal<const N: usize>(texto: &[u8]) -> [u8; N] {
    const fn valor(c: u8) -> u8 {
        match c {
            b'0'..=b'9' => c - b'0',
            b'a'..=b'f' => c - b'a' + 10,
            _ => panic!("hex"),
        }
    }
    assert!(texto.len() == N * 2);
    let mut saida = [0u8; N];
    let mut i = 0;
    while i < N {
        saida[i] = valor(texto[2 * i]) << 4 | valor(texto[2 * i + 1]);
        i += 1;
    }
    saida
}

/// PBKDF2-HMAC-SHA256 com 32 bytes de saída (um bloco).
pub fn pbkdf2_sha256(senha: &[u8], sal: &[u8], iteracoes: u32) -> [u8; 32] {
    let mut chave = [0u8; 64];
    if senha.len() > 64 {
        chave[..32].copy_from_slice(&Sha256::digest(senha));
    } else {
        chave[..senha.len()].copy_from_slice(senha);
    }
    let mut ipad = Sha256::new();
    ipad.update(chave.map(|b| b ^ 0x36));
    let mut opad = Sha256::new();
    opad.update(chave.map(|b| b ^ 0x5c));
    let hmac = |partes: &[&[u8]]| -> [u8; 32] {
        let mut dentro = ipad.clone();
        for p in partes {
            dentro.update(p);
        }
        let mut fora = opad.clone();
        fora.update(dentro.finalize());
        fora.finalize().into()
    };
    let mut u = hmac(&[sal, &1u32.to_be_bytes()]);
    let mut t = u;
    for _ in 1..iteracoes {
        u = hmac(&[&u]);
        for (a, b) in t.iter_mut().zip(u) {
            *a ^= b;
        }
    }
    t
}

/// Se `senha` é a do dono. Compara sem atalho (o tempo não diz quantos bytes acertou).
pub fn senha_confere(senha: &str) -> bool {
    let calculado = pbkdf2_sha256(senha.as_bytes(), &SAL, ITERACOES);
    calculado.iter().zip(HASH).fold(0u8, |dif, (a, b)| dif | (a ^ b)) == 0
}

// ---------------------------------------------------------------- perfis e saves

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Perfil {
    pub jogo: &'static str,
    pub nome: String,
    pub saves: Vec<SaveInfo>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveInfo {
    /// A pasta do save (`autosave`, `1`, `quicksave`…).
    pub pasta: String,
    pub caminho: String,
    /// Segundos desde 1970.
    pub modificado: u64,
}

fn sigla(kind: Kind) -> &'static str {
    match kind {
        Kind::Ets2 => "ets2",
        Kind::Ats => "ats",
    }
}

fn segundos(t: SystemTime) -> u64 {
    t.duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Os perfis dos dois jogos (Documentos: `profiles` e `steam_profiles`), cada um com seus saves, o mais novo
/// primeiro; os perfis também do mais novo para o mais velho.
pub fn perfis() -> Vec<Perfil> {
    let mut lista = Vec::new();
    let mut vistos = std::collections::HashSet::new();
    for docs in westplay_setup::places::documents_folders() {
        for kind in Kind::ALL {
            for sub in ["profiles", "steam_profiles"] {
                let pasta = docs.join(kind.name()).join(sub);
                for entrada in std::fs::read_dir(&pasta).into_iter().flatten().flatten() {
                    let dir = entrada.path();
                    let Ok(canon) = dir.canonicalize() else { continue };
                    if !vistos.insert(canon) {
                        continue;
                    }
                    let mut saves: Vec<SaveInfo> = std::fs::read_dir(dir.join("save"))
                        .into_iter()
                        .flatten()
                        .flatten()
                        .filter_map(|slot| {
                            let arquivo = slot.path().join("game.sii");
                            let quando = std::fs::metadata(&arquivo).ok()?.modified().ok()?;
                            Some(SaveInfo {
                                pasta: slot.file_name().to_string_lossy().into_owned(),
                                caminho: arquivo.to_string_lossy().into_owned(),
                                modificado: segundos(quando),
                            })
                        })
                        .collect();
                    if saves.is_empty() {
                        continue;
                    }
                    saves.sort_by_key(|s| std::cmp::Reverse(s.modificado));
                    let pasta_nome = dir.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_owned();
                    let nome = nome_do_perfil(&dir)
                        .or_else(|| westplay_setup::profiles::name_from_folder(&pasta_nome))
                        .unwrap_or(pasta_nome);
                    lista.push(Perfil { jogo: sigla(kind), nome, saves });
                }
            }
        }
    }
    lista.sort_by_key(|p| std::cmp::Reverse(p.saves.first().map_or(0, |s| s.modificado)));
    lista
}

fn nome_do_perfil(dir: &Path) -> Option<String> {
    let units = save::read(&std::fs::read(dir.join("profile.sii")).ok()?).ok()?;
    units.iter().find(|u| u.class == "user_profile")?.get("profile_name").map(str::to_owned)
}

/// O save só se estiver na lista de [`perfis`]: a tela não escreve em qualquer caminho.
pub fn save_conhecido(caminho: &str) -> Option<PathBuf> {
    perfis().into_iter().flat_map(|p| p.saves).find(|s| s.caminho == caminho).map(|s| PathBuf::from(s.caminho))
}

// ---------------------------------------------------------------- níveis

/// Experiência para chegar a cada nível (tabela do jogo, trucksimulator.wiki.gg "Levels", 2026-11). Entre os
/// marcos, reta: como cada nível custa mais que o anterior, a reta fica um pouco acima do valor real e o nível
/// pedido é sempre alcançado.
const MARCOS: [(u32, u64); 10] = [
    (0, 0),
    (5, 3_400),
    (10, 11_900),
    (15, 25_400),
    (20, 44_200),
    (25, 70_200),
    (30, 103_700),
    (40, 176_700),
    (50, 249_700),
    (100, 575_700),
];
/// Depois do nível 100, o mesmo por nível que de 50 a 100.
const POR_NIVEL_DEPOIS: u64 = (575_700 - 249_700) / 50;

pub fn limiar(nivel: u32) -> u64 {
    for par in MARCOS.windows(2) {
        let ((n0, x0), (n1, x1)) = (par[0], par[1]);
        if nivel <= n1 {
            return x0 + ((x1 - x0) * u64::from(nivel - n0)).div_ceil(u64::from(n1 - n0));
        }
    }
    let (n, x) = MARCOS[MARCOS.len() - 1];
    x + POR_NIVEL_DEPOIS * u64::from(nivel - n)
}

pub fn nivel(xp: u64) -> u32 {
    // Busca binária: a tabela é crescente.
    let (mut baixo, mut alto) = (0u32, 1_000_000u32);
    while baixo < alto {
        let meio = (baixo + alto).div_ceil(2);
        if limiar(meio) <= xp {
            baixo = meio;
        } else {
            alto = meio - 1;
        }
    }
    baixo
}

// ---------------------------------------------------------------- o save como texto

/// As linhas de um `game.sii` em texto, com o fim de linha original.
struct Doc {
    linhas: Vec<String>,
    nl: &'static str,
}

fn indent(linha: &str) -> &str {
    &linha[..linha.len() - linha.trim_start().len()]
}

/// `chave: valor` → valor, se a linha é dessa chave (não de `chave[0]`).
fn valor_de<'a>(linha: &'a str, chave: &str) -> Option<&'a str> {
    linha.trim_start().strip_prefix(chave)?.strip_prefix(':').map(str::trim)
}

fn eh_item(linha: &str, chave: &str) -> bool {
    linha.trim_start().strip_prefix(chave).is_some_and(|r| r.starts_with('['))
}

impl Doc {
    fn ler(texto: &str) -> Self {
        let nl = if texto.contains("\r\n") { "\r\n" } else { "\n" };
        Self { linhas: texto.split(nl).map(str::to_owned).collect(), nl }
    }

    fn texto(&self) -> String {
        self.linhas.join(self.nl)
    }

    /// Início (a linha `classe : nome {`) e fim (a linha `}`) da primeira unidade da classe (e do nome, se dado).
    fn bloco(&self, classe: &str, nome: Option<&str>) -> Option<(usize, usize)> {
        let inicio = self.linhas.iter().position(|l| {
            let t = l.trim();
            let Some(resto) = t.strip_prefix(classe).and_then(|r| r.strip_prefix(" : ")) else { return false };
            let Some(n) = resto.strip_suffix('{').map(str::trim) else { return false };
            nome.is_none_or(|nome| n == nome)
        })?;
        let fim = inicio + self.linhas[inicio..].iter().position(|l| l.trim() == "}")?;
        Some((inicio, fim))
    }

    fn pegar(&self, (i, f): (usize, usize), chave: &str) -> Option<&str> {
        self.linhas[i + 1..f].iter().find_map(|l| valor_de(l, chave))
    }

    fn por(&mut self, (i, f): (usize, usize), chave: &str, valor: &str) -> bool {
        for l in &mut self.linhas[i + 1..f] {
            if valor_de(l, chave).is_some() {
                *l = format!("{}{chave}: {valor}", indent(l));
                return true;
            }
        }
        false
    }

    fn lista(&self, (i, f): (usize, usize), chave: &str) -> Vec<String> {
        self.linhas[i + 1..f]
            .iter()
            .filter(|l| eh_item(l, chave))
            .filter_map(|l| l.split_once(':').map(|(_, v)| v.trim().to_owned()))
            .collect()
    }

    /// Troca a lista `chave` (a contagem e os itens) por `itens`, no lugar da contagem.
    fn por_lista(&mut self, (i, f): (usize, usize), chave: &str, itens: &[String]) -> bool {
        let Some(pos) = (i + 1..f).find(|&k| valor_de(&self.linhas[k], chave).is_some()) else { return false };
        let recuo = indent(&self.linhas[pos]).to_owned();
        let mut novas = vec![format!("{recuo}{chave}: {}", itens.len())];
        novas.extend(itens.iter().enumerate().map(|(n, v)| format!("{recuo}{chave}[{n}]: {v}")));
        let mut k = i + 1;
        let mut inserido = false;
        let mut resto = Vec::with_capacity(f - i);
        while k < f {
            let l = &self.linhas[k];
            if k == pos {
                resto.append(&mut novas);
                inserido = true;
            } else if !eh_item(l, chave) {
                resto.push(l.clone());
            }
            k += 1;
        }
        self.linhas.splice(i + 1..f, resto);
        inserido
    }
}

// ---------------------------------------------------------------- leitura

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Habilidades {
    /// Bits das 6 classes de ADR (0 a 63).
    pub adr: u8,
    pub long_dist: u8,
    pub heavy: u8,
    pub fragile: u8,
    pub urgent: u8,
    pub mechanical: u8,
}

const CAMPOS_HAB: [&str; 5] = ["long_dist", "heavy", "fragile", "urgent", "mechanical"];

impl Habilidades {
    fn gastos(&self) -> u32 {
        (self.adr & 63).count_ones()
            + [self.long_dist, self.heavy, self.fragile, self.urgent, self.mechanical].iter().map(|&v| u32::from(v.min(6))).sum::<u32>()
    }
    fn valores(&self) -> [u8; 5] {
        [self.long_dist, self.heavy, self.fragile, self.urgent, self.mechanical]
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Garagem {
    pub cidade: String,
    pub status: u32,
    /// `nenhuma`, `minuscula`, `pequena`, `grande` ou `desconhecido`.
    pub tamanho: &'static str,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Resumo {
    pub dinheiro: i64,
    pub xp: u64,
    pub nivel: u32,
    pub pontos_gastos: u32,
    pub pontos_livres: i64,
    pub habilidades: Habilidades,
    pub sede: Option<String>,
    pub garagens: Vec<Garagem>,
}

/// Status do save: 0 sem garagem; 6 minúscula (1 vaga, visto nos saves do dono); 2 pequena (3 vagas); 3 grande
/// (5 vagas, visto nos saves do dono).
fn tamanho(status: u32) -> &'static str {
    match status {
        0 => "nenhuma",
        6 => "minuscula",
        2 => "pequena",
        3 => "grande",
        _ => "desconhecido",
    }
}

fn status_de(tamanho: &str) -> Option<(u32, usize)> {
    match tamanho {
        "minuscula" => Some((6, 1)),
        "pequena" => Some((2, 3)),
        "grande" => Some((3, 5)),
        _ => None,
    }
}

#[derive(Debug, PartialEq)]
pub enum Falha {
    JogoAberto,
    SaveDesconhecido,
    Binario,
    Ilegivel(String),
    SemUnidade(&'static str),
    Invalido(String),
    Escrita(String),
}

impl std::fmt::Display for Falha {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::JogoAberto => write!(f, "jogoAberto"),
            Self::SaveDesconhecido => write!(f, "saveDesconhecido"),
            Self::Binario => write!(f, "binario"),
            Self::Ilegivel(e) => write!(f, "ilegivel: {e}"),
            Self::SemUnidade(u) => write!(f, "semUnidade: {u}"),
            Self::Invalido(e) => write!(f, "invalido: {e}"),
            Self::Escrita(e) => write!(f, "escrita: {e}"),
        }
    }
}

fn texto_do_save(bytes: &[u8]) -> Result<String, Falha> {
    let plano = save::plain(bytes).map_err(|e| Falha::Ilegivel(e.to_string()))?;
    match plano.get(..4) {
        Some(b"SiiN") => String::from_utf8(plano).map_err(|_| Falha::Ilegivel("não é UTF-8".into())),
        Some(b"BSII") => Err(Falha::Binario),
        _ => Err(Falha::Ilegivel("formato desconhecido".into())),
    }
}

pub fn resumo_do_texto(texto: &str) -> Result<Resumo, Falha> {
    let doc = Doc::ler(texto);
    let eco = doc.bloco("economy", None).ok_or(Falha::SemUnidade("economy"))?;
    let banco = doc.bloco("bank", None).ok_or(Falha::SemUnidade("bank"))?;
    let num = |b, k| doc.pegar(b, k).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
    let xp = num(eco, "experience_points");
    let h = Habilidades {
        adr: num(eco, "adr").min(63) as u8,
        long_dist: num(eco, "long_dist").min(6) as u8,
        heavy: num(eco, "heavy").min(6) as u8,
        fragile: num(eco, "fragile").min(6) as u8,
        urgent: num(eco, "urgent").min(6) as u8,
        mechanical: num(eco, "mechanical").min(6) as u8,
    };
    let n = nivel(xp);
    let sede = doc
        .bloco("player", None)
        .and_then(|p| doc.pegar(p, "hq_city"))
        .filter(|c| !c.is_empty() && *c != "null" && *c != "\"\"")
        .map(str::to_owned);
    let mut garagens = Vec::new();
    for (k, l) in doc.linhas.iter().enumerate() {
        let Some(cidade) = l.trim().strip_prefix("garage : garage.").and_then(|r| r.strip_suffix('{')) else { continue };
        let fim = k + doc.linhas[k..].iter().position(|l| l.trim() == "}").unwrap_or(0);
        let status = doc.pegar((k, fim), "status").and_then(|v| v.parse().ok()).unwrap_or(0);
        garagens.push(Garagem { cidade: cidade.trim().to_owned(), status, tamanho: tamanho(status) });
    }
    garagens.sort_by(|a, b| (a.status == 0).cmp(&(b.status == 0)).then(a.cidade.cmp(&b.cidade)));
    Ok(Resumo {
        dinheiro: doc.pegar(banco, "money_account").and_then(|v| v.parse().ok()).unwrap_or(0),
        xp,
        nivel: n,
        pontos_gastos: h.gastos(),
        pontos_livres: i64::from(n) - i64::from(h.gastos()),
        habilidades: h,
        sede,
        garagens,
    })
}

fn resumo_das_unidades(units: &[westplay_mapdata::sii::Unit]) -> Result<Resumo, Falha> {
    let eco = units.iter().find(|u| u.class == "economy").ok_or(Falha::SemUnidade("economy"))?;
    let banco = units.iter().find(|u| u.class == "bank").ok_or(Falha::SemUnidade("bank"))?;
    let num = |u: &westplay_mapdata::sii::Unit, k| u.get(k).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
    let xp = num(eco, "experience_points");
    let h = Habilidades {
        adr: num(eco, "adr").min(63) as u8,
        long_dist: num(eco, "long_dist").min(6) as u8,
        heavy: num(eco, "heavy").min(6) as u8,
        fragile: num(eco, "fragile").min(6) as u8,
        urgent: num(eco, "urgent").min(6) as u8,
        mechanical: num(eco, "mechanical").min(6) as u8,
    };
    let n = nivel(xp);
    let sede = units
        .iter()
        .find(|u| u.class == "player")
        .and_then(|p| p.get("hq_city"))
        .filter(|c| !c.is_empty() && *c != "null" && *c != "\"\"")
        .map(str::to_owned);
    let mut garagens = Vec::new();
    for u in units.iter().filter(|u| u.class == "garage") {
        let Some(cidade) = u.name.strip_prefix("garage.") else { continue };
        let status = u.get("status").and_then(|v| v.parse().ok()).unwrap_or(0);
        garagens.push(Garagem { cidade: cidade.trim().to_owned(), status, tamanho: tamanho(status) });
    }
    garagens.sort_by(|a, b| (a.status == 0).cmp(&(b.status == 0)).then(a.cidade.cmp(&b.cidade)));
    Ok(Resumo {
        dinheiro: banco.get("money_account").and_then(|v| v.parse().ok()).unwrap_or(0),
        xp,
        nivel: n,
        pontos_gastos: h.gastos(),
        pontos_livres: i64::from(n) - i64::from(h.gastos()),
        habilidades: h,
        sede,
        garagens,
    })
}

fn resumo_dos_bytes(bytes: &[u8]) -> Result<Resumo, Falha> {
    let plano = save::plain(bytes).map_err(|e| Falha::Ilegivel(e.to_string()))?;
    match plano.get(..4) {
        Some(b"SiiN") => {
            let texto = String::from_utf8(plano).map_err(|_| Falha::Ilegivel("não é UTF-8".into()))?;
            resumo_do_texto(&texto)
        }
        Some(b"BSII") => {
            let units = save::read(&plano).map_err(|e| Falha::Ilegivel(e.to_string()))?;
            resumo_das_unidades(&units)
        }
        _ => Err(Falha::Ilegivel("formato desconhecido".into())),
    }
}

pub fn resumo(caminho: &str) -> Result<Resumo, Falha> {
    let arquivo = save_conhecido(caminho).ok_or(Falha::SaveDesconhecido)?;
    let bytes = std::fs::read(&arquivo).map_err(|e| Falha::Ilegivel(e.to_string()))?;
    resumo_dos_bytes(&bytes)
}

// ---------------------------------------------------------------- alterações

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "tipo", rename_all = "camelCase")]
pub enum Alteracao {
    /// Soma ao saldo (pode ser negativo).
    Dinheiro { valor: i64 },
    /// Sobe N níveis (cada nível dá 1 ponto de habilidade).
    Niveis { quantidade: u32 },
    /// Escolhe as habilidades (ADR em bits, as outras de 0 a 6).
    Habilidades { habilidades: Habilidades },
    ComprarGaragem { cidade: String, tamanho: String },
    MelhorarGaragem { cidade: String },
}

/// O save alterado, e a experiência nova (para o `profile.sii`), se mudou.
pub fn alterar_texto(texto: &str, alt: &Alteracao) -> Result<(String, Option<u64>), Falha> {
    let mut doc = Doc::ler(texto);
    let mut xp_novo = None;
    match alt {
        Alteracao::Dinheiro { valor } => {
            let b = doc.bloco("bank", None).ok_or(Falha::SemUnidade("bank"))?;
            let agora: i64 = doc.pegar(b, "money_account").and_then(|v| v.parse().ok()).ok_or(Falha::SemUnidade("money_account"))?;
            // O jogo guarda o saldo num inteiro de 32 bits com sinal: não passar disso.
            let novo = agora.saturating_add(*valor).clamp(-2_000_000_000, 2_000_000_000);
            doc.por(b, "money_account", &novo.to_string());
        }
        Alteracao::Niveis { quantidade } => {
            if *quantidade == 0 || *quantidade > 1000 {
                return Err(Falha::Invalido("níveis de 1 a 1000".into()));
            }
            let e = doc.bloco("economy", None).ok_or(Falha::SemUnidade("economy"))?;
            let xp: u64 = doc.pegar(e, "experience_points").and_then(|v| v.parse().ok()).unwrap_or(0);
            let alvo = limiar(nivel(xp) + quantidade).max(xp + 1).min(u64::from(u32::MAX));
            doc.por(e, "experience_points", &alvo.to_string());
            xp_novo = Some(alvo);
        }
        Alteracao::Habilidades { habilidades: h } => {
            if h.adr > 63 || h.valores().iter().any(|&v| v > 6) {
                return Err(Falha::Invalido("ADR de 0 a 63; as outras de 0 a 6".into()));
            }
            let e = doc.bloco("economy", None).ok_or(Falha::SemUnidade("economy"))?;
            doc.por(e, "adr", &h.adr.to_string());
            for (campo, v) in CAMPOS_HAB.iter().zip(h.valores()) {
                doc.por(e, campo, &v.to_string());
            }
        }
        Alteracao::ComprarGaragem { cidade, tamanho } => {
            let (status, vagas) = status_de(tamanho).ok_or_else(|| Falha::Invalido(format!("tamanho {tamanho}")))?;
            let nome = format!("garage.{cidade}");
            let g = doc.bloco("garage", Some(&nome)).ok_or(Falha::SemUnidade("garage"))?;
            if doc.pegar(g, "status") != Some("0") {
                return Err(Falha::Invalido("essa garagem já é sua".into()));
            }
            doc.por(g, "status", &status.to_string());
            let nulos = vec!["null".to_owned(); vagas];
            doc.por_lista(g, "vehicles", &nulos);
            let g = doc.bloco("garage", Some(&nome)).ok_or(Falha::SemUnidade("garage"))?;
            doc.por_lista(g, "drivers", &nulos);
            // Sem sede ainda: esta vira a sede.
            if let Some(p) = doc.bloco("player", None) {
                let sede = doc.pegar(p, "hq_city").unwrap_or("");
                if sede.is_empty() || sede == "null" || sede == "\"\"" {
                    doc.por(p, "hq_city", cidade);
                }
            }
        }
        Alteracao::MelhorarGaragem { cidade } => {
            let nome = format!("garage.{cidade}");
            let g = doc.bloco("garage", Some(&nome)).ok_or(Falha::SemUnidade("garage"))?;
            let status: u32 = doc.pegar(g, "status").and_then(|v| v.parse().ok()).unwrap_or(0);
            let proximo = match status {
                6 => "pequena",
                2 => "grande",
                0 => return Err(Falha::Invalido("compre a garagem primeiro".into())),
                3 => return Err(Falha::Invalido("já é grande (o maior tamanho)".into())),
                _ => return Err(Falha::Invalido(format!("tamanho desconhecido ({status})"))),
            };
            let (novo, vagas) = status_de(proximo).expect("tamanho conhecido");
            doc.por(g, "status", &novo.to_string());
            for chave in ["vehicles", "drivers"] {
                let g = doc.bloco("garage", Some(&nome)).ok_or(Falha::SemUnidade("garage"))?;
                let mut itens = doc.lista(g, chave);
                itens.resize(vagas.max(itens.len()), "null".to_owned());
                doc.por_lista(g, chave, &itens);
            }
        }
    }
    Ok((doc.texto(), xp_novo))
}

/// Aplica a alteração num save binário (`BSII` já decriptado), trocando apenas os bytes dos campos alterados.
fn alterar_binario(plano: &[u8], alt: &Alteracao) -> Result<(Vec<u8>, Option<u64>), Falha> {
    use save::{BinaryEdit, BinaryValue};
    let units = save::read(plano).map_err(|e| Falha::Ilegivel(e.to_string()))?;
    let mut xp_novo = None;
    let mut edits: Vec<BinaryEdit<'_>> = Vec::new();
    let nome_garagem: String;
    match alt {
        Alteracao::Dinheiro { valor } => {
            let banco = units.iter().find(|u| u.class == "bank").ok_or(Falha::SemUnidade("bank"))?;
            let agora: i64 = banco
                .get("money_account")
                .and_then(|v| v.parse().ok())
                .ok_or(Falha::SemUnidade("money_account"))?;
            let novo = agora.saturating_add(*valor).clamp(-2_000_000_000, 2_000_000_000);
            edits.push(BinaryEdit { class: "bank", unit_name: None, field: "money_account", value: BinaryValue::Int(novo) });
        }
        Alteracao::Niveis { quantidade } => {
            if *quantidade == 0 || *quantidade > 1000 {
                return Err(Falha::Invalido("níveis de 1 a 1000".into()));
            }
            let eco = units.iter().find(|u| u.class == "economy").ok_or(Falha::SemUnidade("economy"))?;
            let xp: u64 = eco.get("experience_points").and_then(|v| v.parse().ok()).unwrap_or(0);
            let alvo = limiar(nivel(xp) + quantidade).max(xp + 1).min(u64::from(u32::MAX));
            edits.push(BinaryEdit {
                class: "economy",
                unit_name: None,
                field: "experience_points",
                value: BinaryValue::Int(alvo as i64),
            });
            xp_novo = Some(alvo);
        }
        Alteracao::Habilidades { habilidades: h } => {
            if h.adr > 63 || h.valores().iter().any(|&v| v > 6) {
                return Err(Falha::Invalido("ADR de 0 a 63; as outras de 0 a 6".into()));
            }
            if !units.iter().any(|u| u.class == "economy") {
                return Err(Falha::SemUnidade("economy"));
            }
            edits.push(BinaryEdit { class: "economy", unit_name: None, field: "adr", value: BinaryValue::Int(i64::from(h.adr)) });
            for (campo, v) in CAMPOS_HAB.iter().zip(h.valores()) {
                edits.push(BinaryEdit { class: "economy", unit_name: None, field: campo, value: BinaryValue::Int(i64::from(v)) });
            }
        }
        Alteracao::ComprarGaragem { cidade, tamanho } => {
            let (status, vagas) = status_de(tamanho).ok_or_else(|| Falha::Invalido(format!("tamanho {tamanho}")))?;
            nome_garagem = format!("garage.{cidade}");
            let g = units
                .iter()
                .find(|u| u.class == "garage" && u.name == nome_garagem)
                .ok_or(Falha::SemUnidade("garage"))?;
            if g.get("status") != Some("0") {
                return Err(Falha::Invalido("essa garagem já é sua".into()));
            }
            edits.push(BinaryEdit {
                class: "garage",
                unit_name: Some(&nome_garagem),
                field: "status",
                value: BinaryValue::Int(i64::from(status)),
            });
            edits.push(BinaryEdit {
                class: "garage",
                unit_name: Some(&nome_garagem),
                field: "vehicles",
                value: BinaryValue::PadIdArray(vagas),
            });
            edits.push(BinaryEdit {
                class: "garage",
                unit_name: Some(&nome_garagem),
                field: "drivers",
                value: BinaryValue::PadIdArray(vagas),
            });
            if let Some(p) = units.iter().find(|u| u.class == "player") {
                let sede = p.get("hq_city").unwrap_or("");
                if sede.is_empty() || sede == "null" || sede == "\"\"" {
                    edits.push(BinaryEdit {
                        class: "player",
                        unit_name: None,
                        field: "hq_city",
                        value: BinaryValue::Text(cidade.clone()),
                    });
                }
            }
        }
        Alteracao::MelhorarGaragem { cidade } => {
            nome_garagem = format!("garage.{cidade}");
            let g = units
                .iter()
                .find(|u| u.class == "garage" && u.name == nome_garagem)
                .ok_or(Falha::SemUnidade("garage"))?;
            let status: u32 = g.get("status").and_then(|v| v.parse().ok()).unwrap_or(0);
            let proximo = match status {
                6 => "pequena",
                2 => "grande",
                0 => return Err(Falha::Invalido("compre a garagem primeiro".into())),
                3 => return Err(Falha::Invalido("já é grande (o maior tamanho)".into())),
                _ => return Err(Falha::Invalido(format!("tamanho desconhecido ({status})"))),
            };
            let (novo, vagas) = status_de(proximo).expect("tamanho conhecido");
            edits.push(BinaryEdit {
                class: "garage",
                unit_name: Some(&nome_garagem),
                field: "status",
                value: BinaryValue::Int(i64::from(novo)),
            });
            edits.push(BinaryEdit {
                class: "garage",
                unit_name: Some(&nome_garagem),
                field: "vehicles",
                value: BinaryValue::PadIdArray(vagas),
            });
            edits.push(BinaryEdit {
                class: "garage",
                unit_name: Some(&nome_garagem),
                field: "drivers",
                value: BinaryValue::PadIdArray(vagas),
            });
        }
    }
    let novo = save::patch_binary(plano, &edits).map_err(|e| Falha::Ilegivel(e.to_string()))?;
    Ok((novo, xp_novo))
}

/// O `profile.sii` com a experiência que a tela de perfis mostra igual à do save (texto ou binário).
fn perfil_com_xp(bytes: &[u8], xp: u64) -> Option<Vec<u8>> {
    let plano = save::plain(bytes).ok()?;
    match plano.get(..4) {
        Some(b"SiiN") => {
            let texto = String::from_utf8(plano).ok()?;
            let mut doc = Doc::ler(&texto);
            let b = doc.bloco("user_profile", None)?;
            doc.por(b, "cached_experience", &xp.to_string()).then(|| doc.texto().into_bytes())
        }
        Some(b"BSII") => save::patch_binary(
            &plano,
            &[save::BinaryEdit {
                class: "user_profile",
                unit_name: None,
                field: "cached_experience",
                value: save::BinaryValue::Int(xp as i64),
            }],
        )
        .ok(),
        _ => None,
    }
}

fn backup(arquivos: &[&Path]) -> Result<PathBuf, Falha> {
    let docs = westplay_setup::places::documents().ok_or(Falha::Escrita("sem pasta Documentos".into()))?;
    let pasta = docs.join("MaxDevMod-backups").join("admin").join(segundos(SystemTime::now()).to_string());
    std::fs::create_dir_all(&pasta).map_err(|e| Falha::Escrita(e.to_string()))?;
    for (n, a) in arquivos.iter().enumerate() {
        let nome = format!("{n}-{}", a.file_name().and_then(|n| n.to_str()).unwrap_or("arquivo"));
        std::fs::copy(a, pasta.join(nome)).map_err(|e| Falha::Escrita(e.to_string()))?;
    }
    std::fs::write(
        pasta.join("origem.txt"),
        arquivos.iter().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>().join("\r\n"),
    )
    .map_err(|e| Falha::Escrita(e.to_string()))?;
    Ok(pasta)
}

/// Aplica a alteração no save (com o jogo fechado e backup antes) e devolve o resumo novo.
pub fn aplicar(caminho: &str, alt: &Alteracao) -> Result<Resumo, Falha> {
    if westplay_setup::game::running() {
        return Err(Falha::JogoAberto);
    }
    let arquivo = save_conhecido(caminho).ok_or(Falha::SaveDesconhecido)?;
    let bytes = std::fs::read(&arquivo).map_err(|e| Falha::Ilegivel(e.to_string()))?;
    let plano = save::plain(&bytes).map_err(|e| Falha::Ilegivel(e.to_string()))?;
    let (novo_bytes, xp) = match plano.get(..4) {
        Some(b"SiiN") => {
            let texto = String::from_utf8(plano).map_err(|_| Falha::Ilegivel("não é UTF-8".into()))?;
            let (novo, xp) = alterar_texto(&texto, alt)?;
            (novo.into_bytes(), xp)
        }
        Some(b"BSII") => alterar_binario(&plano, alt)?,
        _ => return Err(Falha::Ilegivel("formato desconhecido".into())),
    };
    let perfil = save::profile_of(&arquivo).filter(|p| p.is_file());
    let perfil_novo = match (xp, &perfil) {
        (Some(xp), Some(p)) => std::fs::read(p).ok().and_then(|b| perfil_com_xp(&b, xp)),
        _ => None,
    };
    let mut copiar: Vec<&Path> = vec![&arquivo];
    if let (Some(p), Some(_)) = (&perfil, &perfil_novo) {
        copiar.push(p);
    }
    let onde = backup(&copiar)?;
    std::fs::write(&arquivo, &novo_bytes).map_err(|e| Falha::Escrita(e.to_string()))?;
    if let (Some(p), Some(b)) = (&perfil, perfil_novo) {
        let _ = std::fs::write(p, b);
    }
    crate::registro::linha(&format!("admin: {alt:?} em {} (backup {})", arquivo.display(), onde.display()));
    resumo_dos_bytes(&novo_bytes)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn pbkdf2_confere_com_o_vetor_conhecido() {
        let h = pbkdf2_sha256(b"password", b"salt", 2);
        assert_eq!(hex::encode(h), "ae4d0c95af6b46d32d0adff928f06dd02a303f8ef3c251dfd6e2d85a95474c43");
        let h = pbkdf2_sha256(b"password", b"salt", 1);
        assert_eq!(hex::encode(h), "120fb6cffcf8b32c43e7225256c4f837a86548c92ccc35480805987cb70be17b");
    }

    #[test]
    fn senha_errada_nao_passa() {
        assert!(!senha_confere(""));
        assert!(!senha_confere("senha"));
    }

    /// A senha certa só por variável de ambiente (nunca escrita no código): `MAXDEV_SENHA_TESTE=… cargo test`.
    #[test]
    fn senha_certa_pela_variavel() {
        if let Ok(senha) = std::env::var("MAXDEV_SENHA_TESTE") {
            assert!(senha_confere(&senha));
            assert!(!senha_confere(&format!("{senha} ")));
        }
    }

    /// Um save real decriptado (`MAXDEV_SAVE_TESTE=<arquivo>`): lê e aplica cada alteração só na memória.
    #[test]
    fn save_real_pela_variavel() {
        let Ok(caminho) = std::env::var("MAXDEV_SAVE_TESTE") else { return };
        let texto = texto_do_save(&std::fs::read(caminho).unwrap()).unwrap();
        let r = resumo_do_texto(&texto).unwrap();
        println!("{r:?}");
        let livre = r.garagens.iter().find(|g| g.status == 0).unwrap().cidade.clone();
        let altera = [
            Alteracao::Dinheiro { valor: 1000 },
            Alteracao::Niveis { quantidade: 3 },
            Alteracao::Habilidades { habilidades: Habilidades { adr: 63, long_dist: 6, heavy: 6, fragile: 6, urgent: 6, mechanical: 6 } },
            Alteracao::ComprarGaragem { cidade: livre.clone(), tamanho: "minuscula".into() },
        ];
        for a in &altera {
            let (t, _) = alterar_texto(&texto, a).unwrap();
            assert!(t.len().abs_diff(texto.len()) < 400, "{a:?}");
            println!("{a:?} -> {:?}", resumo_do_texto(&t).unwrap().dinheiro);
        }
        let (t, _) = alterar_texto(&texto, &altera[3]).unwrap();
        let (t, _) = alterar_texto(&t, &Alteracao::MelhorarGaragem { cidade: livre.clone() }).unwrap();
        let r2 = resumo_do_texto(&t).unwrap();
        assert_eq!(r2.garagens.iter().find(|g| g.cidade == livre).unwrap().tamanho, "pequena");
    }

    #[test]
    fn niveis_batem_com_os_marcos() {
        assert_eq!(limiar(5), 3_400);
        assert_eq!(limiar(30), 103_700);
        assert_eq!(nivel(0), 0);
        assert_eq!(nivel(3_399), 4);
        assert_eq!(nivel(3_400), 5);
        assert_eq!(nivel(575_700), 100);
        for n in 0..300 {
            assert_eq!(nivel(limiar(n)), n);
        }
    }

    const SAVE: &str = "SiiNunit\r\n{\r\neconomy : _nameless.1 {\r\n bank: _nameless.2\r\n experience_points: 3400\r\n adr: 1\r\n long_dist: 2\r\n heavy: 0\r\n fragile: 0\r\n urgent: 0\r\n mechanical: 0\r\n}\r\n\r\nbank : _nameless.2 {\r\n money_account: 1000\r\n loans: 0\r\n}\r\n\r\nplayer : _nameless.3 {\r\n hq_city: \"\"\r\n}\r\n\r\ngarage : garage.berlin {\r\n vehicles: 0\r\n drivers: 0\r\n trailers: 0\r\n status: 0\r\n productivity: 0\r\n}\r\n\r\ngarage : garage.praha {\r\n vehicles: 1\r\n vehicles[0]: _nameless.9\r\n drivers: 1\r\n drivers[0]: driver.1\r\n trailers: 0\r\n status: 6\r\n}\r\n\r\n}\r\n";

    #[test]
    fn le_o_resumo() {
        let r = resumo_do_texto(SAVE).unwrap();
        assert_eq!(r.dinheiro, 1000);
        assert_eq!(r.nivel, 5);
        assert_eq!(r.pontos_gastos, 3);
        assert_eq!(r.pontos_livres, 2);
        assert_eq!(r.sede, None);
        assert_eq!(r.garagens[0].cidade, "praha");
        assert_eq!(r.garagens[0].tamanho, "minuscula");
    }

    #[test]
    fn dinheiro_e_niveis() {
        let (t, xp) = alterar_texto(SAVE, &Alteracao::Dinheiro { valor: 500 }).unwrap();
        assert!(t.contains(" money_account: 1500\r\n"));
        assert_eq!(xp, None);
        let (t, xp) = alterar_texto(SAVE, &Alteracao::Niveis { quantidade: 5 }).unwrap();
        assert_eq!(xp, Some(11_900));
        assert_eq!(resumo_do_texto(&t).unwrap().nivel, 10);
    }

    #[test]
    fn habilidades() {
        let h = Habilidades { adr: 63, long_dist: 6, heavy: 6, fragile: 6, urgent: 6, mechanical: 6 };
        let (t, _) = alterar_texto(SAVE, &Alteracao::Habilidades { habilidades: h }).unwrap();
        assert_eq!(resumo_do_texto(&t).unwrap().habilidades, h);
        let ruim = Habilidades { long_dist: 7, ..h };
        assert!(alterar_texto(SAVE, &Alteracao::Habilidades { habilidades: ruim }).is_err());
    }

    #[test]
    fn compra_e_melhora_garagem() {
        let compra = Alteracao::ComprarGaragem { cidade: "berlin".into(), tamanho: "minuscula".into() };
        let (t, _) = alterar_texto(SAVE, &compra).unwrap();
        assert!(t.contains("garage : garage.berlin {\r\n vehicles: 1\r\n vehicles[0]: null\r\n drivers: 1\r\n drivers[0]: null\r\n trailers: 0\r\n status: 6\r\n"));
        assert!(t.contains(" hq_city: berlin\r\n"));
        assert!(alterar_texto(&t, &compra).is_err());
        let (t, _) = alterar_texto(&t, &Alteracao::MelhorarGaragem { cidade: "praha".into() }).unwrap();
        assert!(t.contains("garage : garage.praha {\r\n vehicles: 3\r\n vehicles[0]: _nameless.9\r\n vehicles[1]: null\r\n vehicles[2]: null\r\n drivers: 3\r\n drivers[0]: driver.1\r\n drivers[1]: null\r\n drivers[2]: null\r\n trailers: 0\r\n status: 2\r\n"));
        let (t, _) = alterar_texto(&t, &Alteracao::MelhorarGaragem { cidade: "praha".into() }).unwrap();
        let r = resumo_do_texto(&t).unwrap();
        assert_eq!(r.garagens.iter().find(|g| g.cidade == "praha").unwrap().tamanho, "grande");
        assert!(alterar_texto(&t, &Alteracao::MelhorarGaragem { cidade: "praha".into() }).is_err());
        // O resto do arquivo fica igual.
        assert!(t.ends_with("}\r\n\r\n}\r\n"));
    }
}

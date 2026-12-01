//! A tela de Mapas do Launcher (dono 2026-12-01): de onde vem o mapa do GPS de cada perfil, o **mapa do jogo** (os
//! arquivos do jogo e dos mods) ou o **Mapa Vivo** (o que o plugin leu da memória do jogo), com uma prévia de cada um
//! e o que tem nele.
//!
//! Só lê o que já está no PC (a pasta `maps` do MaxDevMod): o mapa montado (`map.json`, os blocos `tiles-*`) e o
//! Mapa Vivo guardado (`mapa-vivo.txt`). A escolha fica em `fonte.txt` na pasta do mapa
//! ([`westplay_setup::map::choose_source`]); o motor monta o mapa de novo com ela.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

use serde::Serialize;
use serde_json::Value;
use westplay_setup::map::{self as mapa, MapSource};

/// A pasta dos mapas do MaxDevMod (a mesma do motor).
fn pasta_mapas() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("app.westplay").join("maps"))
}

/// A pasta de um mapa pelo nome, sem sair da pasta dos mapas.
fn pasta_do_mapa(nome: &str) -> Result<PathBuf, String> {
    if nome.is_empty() || nome.contains(['/', '\\', ':']) || nome.starts_with('.') {
        return Err("nomeInvalido".into());
    }
    let pasta = pasta_mapas().ok_or("semPastas")?.join(nome);
    if !pasta.is_dir() {
        return Err("mapaNaoExiste".into());
    }
    Ok(pasta)
}

fn segundos(caminho: &Path) -> Option<u64> {
    let quando = std::fs::metadata(caminho).ok()?.modified().ok()?;
    Some(quando.duration_since(UNIX_EPOCH).ok()?.as_secs())
}

/// O que se sabe de um mapa do PC.
#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct InfoMapa {
    /// O nome da pasta (como o motor a chama em `profileMaps[].folder`).
    pub pasta: String,
    /// O mapa do jogo: `europe` ou o de um mod (`MinasGerais`, `eldorado`).
    pub mapa: String,
    /// `ets2` ou `ats`.
    pub jogo: &'static str,
    /// A escolha do jogador: `auto`, `jogo` ou `vivo`.
    pub fonte: &'static str,
    pub montado: Option<Montado>,
    pub vivo: Option<Vivo>,
}

/// O mapa montado que o GPS mostra agora.
#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Montado {
    /// Quando foi montado (segundos desde 1970).
    pub quando: u64,
    /// Montado do Mapa Vivo.
    pub do_vivo: bool,
    /// Se os arquivos do mapa tinham estradas (`false`: um mapa protegido). `None`: montado antes de o motor contar.
    pub arquivos_com_estradas: Option<bool>,
    pub cidades: usize,
    /// Os lugares por tipo (`fuel`, `service`, `rest`, `garage`, ...).
    pub lugares: BTreeMap<String, usize>,
    /// Os blocos do mapa, em bytes.
    pub bytes: u64,
    /// Mods que ficaram de fora (os arquivos não deram para ler).
    pub de_fora: Vec<String>,
}

/// O Mapa Vivo guardado: o mapa como o jogo o tinha na memória.
#[derive(Serialize, Default, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Vivo {
    pub quando: u64,
    pub bytes: u64,
    pub nos: usize,
    pub estradas: usize,
    pub cruzamentos: usize,
    pub cidades: usize,
    pub empresas: usize,
    /// Se tem a parte bruta (postos, descanso, garagens e os cruzamentos dos mods protegidos).
    pub bruto: bool,
}

/// Conta as linhas do Mapa Vivo por tipo.
pub fn contar_vivo(texto: &str) -> Vivo {
    let mut v = Vivo::default();
    for linha in texto.lines() {
        match linha.as_bytes().first() {
            Some(b'N') => v.nos += 1,
            Some(b'R') => v.estradas += 1,
            Some(b'P') => v.cruzamentos += 1,
            Some(b'C') => v.cidades += 1,
            Some(b'E') => v.empresas += 1,
            _ => {}
        }
    }
    v
}

fn info_de(pasta: &Path) -> InfoMapa {
    let nome = pasta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let manifesto: Option<Value> =
        std::fs::read(pasta.join("map.json")).ok().and_then(|b| serde_json::from_slice(&b).ok());
    let jogo = match mapa::game_of_folder(&nome) {
        westplay_setup::game::Kind::Ets2 => "ets2",
        westplay_setup::game::Kind::Ats => "ats",
    };
    let sem_jogo = nome.strip_prefix("ets2-").unwrap_or(&nome);
    let pelo_nome = sem_jogo.rsplit_once('-').map_or(sem_jogo, |(m, _)| m).to_string();
    let mapa_nome = manifesto
        .as_ref()
        .and_then(|m| m["source"]["map"].as_str().or(m["map"].as_str()).map(str::to_owned))
        .unwrap_or(pelo_nome);
    let montado = manifesto.as_ref().and_then(|m| {
        let blocos = pasta.join(m["tiles"].as_str()?);
        let quando = blocos
            .file_name()?
            .to_str()?
            .strip_prefix("tiles-")
            .and_then(|n| n.parse().ok())
            .or_else(|| segundos(&pasta.join("map.json")))?;
        let mut lugares = BTreeMap::new();
        let lista: Vec<Value> = std::fs::read(blocos.join("places.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        for lugar in &lista {
            if let Some(tipo) = lugar["kind"].as_str() {
                *lugares.entry(tipo.to_owned()).or_insert(0) += 1;
            }
        }
        let cidades = m["labels"].as_array().map_or(0, |l| l.iter().filter(|l| l["kind"] == "city").count());
        Some(Montado {
            quando,
            do_vivo: m["live"].as_bool().unwrap_or(false),
            arquivos_com_estradas: m["filesRoads"].as_bool(),
            cidades,
            lugares,
            bytes: tamanho_pasta(&blocos),
            de_fora: mapa::left_out(pasta).into_iter().map(|l| l.name).collect(),
        })
    });
    let arquivo_vivo = pasta.join(mapa::LIVE_FILE);
    let vivo = arquivo_vivo.is_file().then(|| {
        let mut v = vivo_contado(&arquivo_vivo);
        v.bruto = pasta.join(mapa::LIVE_RAW_FILE).is_file();
        v
    });
    InfoMapa { pasta: nome, mapa: mapa_nome, jogo, fonte: mapa::chosen_source(pasta).name(), montado, vivo }
}

fn tamanho_pasta(pasta: &Path) -> u64 {
    let Ok(itens) = std::fs::read_dir(pasta) else { return 0 };
    itens
        .flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => tamanho_pasta(&e.path()),
            _ => e.metadata().map_or(0, |m| m.len()),
        })
        .sum()
}

/// O Mapa Vivo contado, guardado pela data do arquivo (são megabytes: contado uma vez).
fn vivo_contado(arquivo: &Path) -> Vivo {
    static GUARDADOS: Mutex<Option<HashMap<PathBuf, (u64, u64, Vivo)>>> = Mutex::new(None);
    let quando = segundos(arquivo).unwrap_or(0);
    let bytes = std::fs::metadata(arquivo).map_or(0, |m| m.len());
    let mut guardados = GUARDADOS.lock().unwrap_or_else(|e| e.into_inner());
    let mapa = guardados.get_or_insert_with(HashMap::new);
    if let Some((q, b, v)) = mapa.get(arquivo) {
        if *q == quando && *b == bytes {
            return v.clone();
        }
    }
    let mut v = std::fs::read_to_string(arquivo).map(|t| contar_vivo(&t)).unwrap_or_default();
    v.quando = quando;
    v.bytes = bytes;
    mapa.insert(arquivo.to_path_buf(), (quando, bytes, v.clone()));
    v
}

/// Os mapas do PC, do mais recente ao mais antigo.
#[tauri::command]
pub async fn mapas_info() -> Vec<InfoMapa> {
    tauri::async_runtime::spawn_blocking(|| {
        let Some(pasta) = pasta_mapas() else { return Vec::new() };
        let Ok(itens) = std::fs::read_dir(pasta) else { return Vec::new() };
        let mut lista: Vec<InfoMapa> = itens
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .filter(|e| !e.file_name().to_string_lossy().ends_with(".removing"))
            .map(|e| info_de(&e.path()))
            .collect();
        lista.sort_by_key(|i| std::cmp::Reverse(i.montado.as_ref().map_or(0, |m| m.quando)));
        lista
    })
    .await
    .unwrap_or_default()
}

/// Guarda a escolha do jogador para o mapa (`auto`, `jogo` ou `vivo`): o motor o monta de novo com ela.
#[tauri::command]
pub fn escolher_fonte_mapa(pasta: String, fonte: String) -> Result<(), String> {
    let caminho = pasta_do_mapa(&pasta)?;
    let fonte = MapSource::from_name(&fonte).ok_or("fonteInvalida")?;
    mapa::choose_source(&caminho, fonte).map_err(|e| e.to_string())?;
    crate::registro::linha(&format!("mapas: {pasta} agora vem de \"{}\"", fonte.name()));
    Ok(())
}

// ---------------- Prévia ----------------

/// A prévia de um mapa: as estradas como linhas (em graus, x para o leste, y para o sul: como na tela), por classe,
/// e as cidades.
#[derive(Serialize, Default, Clone)]
pub struct Previa {
    /// Por classe (`motorway`, `trunk`, `local`, `minor`, `rail`): linhas, cada uma `[x0, y0, x1, y1, ...]`.
    pub linhas: BTreeMap<String, Vec<Vec<f32>>>,
    /// `[x, y, nome]`.
    pub cidades: Vec<(f32, f32, String)>,
    /// `[oeste, norte, leste, sul]`.
    pub caixa: [f32; 4],
}

/// Metros por grau, o mesmo do mapa (`westplay_mapdata::area::METRES_PER_DEGREE`).
const METROS_POR_GRAU: f64 = 111_319.490_793_273_57;

impl Previa {
    fn fechar(mut self) -> Self {
        let por = |c: &mut [f32; 4], x: f32, y: f32| {
            c[0] = c[0].min(x);
            c[1] = c[1].min(y);
            c[2] = c[2].max(x);
            c[3] = c[3].max(y);
        };
        let mut caixa = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for linha in self.linhas.values().flatten() {
            for p in linha.chunks_exact(2) {
                por(&mut caixa, p[0], p[1]);
            }
        }
        if caixa[0] > caixa[2] {
            for (x, y, _) in &self.cidades {
                por(&mut caixa, *x, *y);
            }
        }
        self.caixa = if caixa[0] <= caixa[2] { caixa } else { [0.0; 4] };
        self
    }
}

/// A prévia do Mapa Vivo: as estradas entre seus nós, os cruzamentos ligando os nós ao meio, e as cidades.
pub fn previa_do_vivo(texto: &str) -> Previa {
    let mut nos: HashMap<&str, (f32, f32)> = HashMap::new();
    let mut aparencias: HashMap<&str, &'static str> = HashMap::new();
    for linha in texto.lines() {
        let f: Vec<&str> = linha.split('\t').collect();
        match f.first() {
            Some(&"N") if f.len() >= 5 => {
                if let (Ok(x), Ok(z)) = (f[2].parse::<f64>(), f[4].parse::<f64>()) {
                    nos.insert(f[1], ((x / METROS_POR_GRAU) as f32, (z / METROS_POR_GRAU) as f32));
                }
            }
            Some(&"L") if f.len() >= 3 => {
                aparencias.insert(f[1], westplay_mapdata::live::look_from_name(f[2]).class.name());
            }
            _ => {}
        }
    }
    let mut previa = Previa::default();
    for linha in texto.lines() {
        let f: Vec<&str> = linha.split('\t').collect();
        match f.first() {
            Some(&"R") if f.len() >= 5 => {
                let (Some(a), Some(b)) = (nos.get(f[3]), nos.get(f[4])) else { continue };
                let classe = aparencias.get(f[2]).copied().unwrap_or("local");
                previa.linhas.entry(classe.to_owned()).or_default().push(vec![a.0, a.1, b.0, b.1]);
            }
            Some(&"P") if f.len() >= 6 => {
                let pontos: Vec<(f32, f32)> = f[5].split(',').filter_map(|n| nos.get(n).copied()).collect();
                if pontos.len() < 2 {
                    continue;
                }
                let n = pontos.len() as f32;
                let meio = pontos.iter().fold((0.0, 0.0), |s, p| (s.0 + p.0 / n, s.1 + p.1 / n));
                let lista = previa.linhas.entry("local".into()).or_default();
                for p in pontos {
                    lista.push(vec![p.0, p.1, meio.0, meio.1]);
                }
            }
            Some(&"C") if f.len() >= 7 => {
                if let Some(p) = nos.get(f[6]) {
                    previa.cidades.push((p.0, p.1, f[2].to_owned()));
                }
            }
            _ => {}
        }
    }
    previa.fechar()
}

/// Lê um inteiro varint do protobuf.
fn varint(b: &[u8], i: &mut usize) -> Option<u64> {
    let mut valor = 0u64;
    for deslocamento in (0..64).step_by(7) {
        let byte = *b.get(*i)?;
        *i += 1;
        valor |= u64::from(byte & 0x7f) << deslocamento;
        if byte & 0x80 == 0 {
            return Some(valor);
        }
    }
    None
}

/// Os campos de uma mensagem protobuf: (número, varint ou bytes).
fn campos(b: &[u8]) -> Vec<(u64, Result<u64, &[u8]>)> {
    let mut i = 0;
    let mut lista = Vec::new();
    while i < b.len() {
        let Some(chave) = varint(b, &mut i) else { break };
        let valor = match chave & 7 {
            0 => match varint(b, &mut i) {
                Some(v) => Ok(v),
                None => break,
            },
            1 => {
                i += 8;
                Ok(0)
            }
            2 => {
                let Some(n) = varint(b, &mut i) else { break };
                let fim = i + n as usize;
                let Some(fatia) = b.get(i..fim) else { break };
                i = fim;
                Err(fatia)
            }
            5 => {
                i += 4;
                Ok(0)
            }
            _ => break,
        };
        lista.push((chave >> 3, valor));
    }
    lista
}

fn compactados(b: &[u8]) -> Vec<u64> {
    let mut i = 0;
    let mut lista = Vec::new();
    while i < b.len() {
        match varint(b, &mut i) {
            Some(v) => lista.push(v),
            None => break,
        }
    }
    lista
}

/// As linhas da camada `road` de um bloco do mapa (Mapbox Vector Tile), em graus, por classe.
pub fn estradas_do_bloco(bytes: &[u8], z: u8, bx: u32, by: u32, previa: &mut Previa) {
    let escala = f64::from(1u32 << z);
    for (n, camada) in campos(bytes) {
        let (3, Err(camada)) = (n, camada) else { continue };
        let campos_camada = campos(camada);
        let nome = campos_camada.iter().find_map(|(n, v)| (*n == 1).then_some(v.err()).flatten());
        if nome != Some(b"road".as_slice()) {
            continue;
        }
        let extensao = campos_camada.iter().find_map(|(n, v)| (*n == 5).then(|| v.ok()).flatten()).unwrap_or(4096);
        let chaves: Vec<&[u8]> = campos_camada.iter().filter(|(n, _)| *n == 3).filter_map(|(_, v)| v.err()).collect();
        let valores: Vec<Option<&[u8]>> = campos_camada
            .iter()
            .filter(|(n, _)| *n == 4)
            .map(|(_, v)| v.err().and_then(|v| campos(v).into_iter().find_map(|(n, v)| (n == 1).then(|| v.err()).flatten())))
            .collect();
        let para_graus = |px: i64, py: i64| -> (f32, f32) {
            let mx = (bx as f64 + px as f64 / extensao as f64) / escala;
            let my = (by as f64 + py as f64 / extensao as f64) / escala;
            let lng = mx * 360.0 - 180.0;
            let lat = (std::f64::consts::PI * (1.0 - 2.0 * my)).sinh().atan().to_degrees();
            (lng as f32, -lat as f32)
        };
        for (n, f) in &campos_camada {
            let (2, Err(f)) = (*n, f) else { continue };
            let partes = campos(f);
            let mut classe = "local".to_owned();
            if let Some(tags) = partes.iter().find_map(|(n, v)| (*n == 2).then(|| v.err()).flatten()) {
                for par in compactados(tags).chunks_exact(2) {
                    if chaves.get(par[0] as usize) == Some(&b"class".as_slice()) {
                        if let Some(Some(v)) = valores.get(par[1] as usize) {
                            classe = String::from_utf8_lossy(v).into_owned();
                        }
                    }
                }
            }
            let Some(geometria) = partes.iter().find_map(|(n, v)| (*n == 4).then(|| v.err()).flatten()) else { continue };
            let comandos = compactados(geometria);
            let (mut cx, mut cy) = (0i64, 0i64);
            let mut atual: Vec<f32> = Vec::new();
            let lista = previa.linhas.entry(classe).or_default();
            let mut i = 0;
            while i < comandos.len() {
                let (id, quantos) = (comandos[i] & 7, (comandos[i] >> 3) as usize);
                i += 1;
                if id == 7 {
                    continue;
                }
                for _ in 0..quantos {
                    let (Some(&dx), Some(&dy)) = (comandos.get(i), comandos.get(i + 1)) else { break };
                    i += 2;
                    cx += ((dx >> 1) as i64) ^ -((dx & 1) as i64);
                    cy += ((dy >> 1) as i64) ^ -((dy & 1) as i64);
                    if id == 1 && atual.len() >= 4 {
                        lista.push(std::mem::take(&mut atual));
                    } else if id == 1 {
                        atual.clear();
                    }
                    let (x, y) = para_graus(cx, cy);
                    atual.extend([x, y]);
                }
            }
            if atual.len() >= 4 {
                lista.push(atual);
            }
        }
    }
}

/// A prévia do mapa montado: as estradas dos blocos de um nível só (o mais detalhado que ainda é leve) e as cidades.
fn previa_montado(pasta: &Path) -> Result<Previa, String> {
    let manifesto: Value = std::fs::read(pasta.join("map.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .ok_or("semMapaMontado")?;
    let blocos = pasta.join(manifesto["tiles"].as_str().ok_or("semMapaMontado")?);
    // O nível mais detalhado até o 11 (onde as estradas locais já aparecem) com até 1 MB de blocos.
    let mut nivel = 6u8;
    for z in 6..=11u8 {
        let t = tamanho_pasta(&blocos.join(z.to_string()));
        if t == 0 || t > 1 << 20 {
            break;
        }
        nivel = z;
    }
    let mut previa = Previa::default();
    for coluna in std::fs::read_dir(blocos.join(nivel.to_string())).map_err(|e| e.to_string())?.flatten() {
        let Some(bx) = coluna.file_name().to_str().and_then(|n| n.parse::<u32>().ok()) else { continue };
        for bloco in std::fs::read_dir(coluna.path()).into_iter().flatten().flatten() {
            let nome = bloco.file_name().to_string_lossy().into_owned();
            let Some(by) = nome.strip_suffix(".pbf").and_then(|n| n.parse::<u32>().ok()) else { continue };
            if let Ok(bytes) = std::fs::read(bloco.path()) {
                estradas_do_bloco(&bytes, nivel, bx, by, &mut previa);
            }
        }
    }
    for rotulo in manifesto["labels"].as_array().into_iter().flatten() {
        if rotulo["kind"] != "city" {
            continue;
        }
        let (Some(x), Some(y)) = (rotulo["at"][0].as_f64(), rotulo["at"][1].as_f64()) else { continue };
        previa.cidades.push((x as f32, -y as f32, rotulo["name"].as_str().unwrap_or("").to_owned()));
    }
    // Só as linhas que se veem numa prévia: as estradas de terra e trilhos ficam, mas um mapa enorme fica leve.
    Ok(previa.fechar())
}

/// A prévia de um mapa: `de` = `vivo` (o Mapa Vivo guardado) ou `montado` (o que o GPS mostra agora). Guardada pela
/// data dos arquivos.
#[tauri::command]
pub async fn mapa_previa(pasta: String, de: String) -> Result<Previa, String> {
    let caminho = pasta_do_mapa(&pasta)?;
    tauri::async_runtime::spawn_blocking(move || {
        static GUARDADAS: Mutex<Option<HashMap<(PathBuf, String), (u64, Previa)>>> = Mutex::new(None);
        let marca = match de.as_str() {
            "vivo" => segundos(&caminho.join(mapa::LIVE_FILE)).ok_or("semVivo")?,
            "montado" => segundos(&caminho.join("map.json")).ok_or("semMapaMontado")?,
            _ => return Err("previaInvalida".to_owned()),
        };
        let chave = (caminho.clone(), de.clone());
        if let Some((m, p)) = GUARDADAS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).get(&chave) {
            if *m == marca {
                return Ok(p.clone());
            }
        }
        let previa = if de == "vivo" {
            let texto = std::fs::read_to_string(caminho.join(mapa::LIVE_FILE)).map_err(|e| e.to_string())?;
            previa_do_vivo(&texto)
        } else {
            previa_montado(&caminho)?
        };
        GUARDADAS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).insert(chave, (marca, previa.clone()));
        Ok(previa)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod testes {
    use super::*;

    const VIVO: &str = "# MaxDevMod mapa vivo 1\n\
N\t1\t0\t0\t0\t1\t0\t0\t0\t0\t0\n\
N\t2\t1113.19\t0\t-1113.19\t1\t0\t0\t0\t0\t0\n\
N\t3\t2226.39\t0\t0\t1\t0\t0\t0\t0\t0\n\
L\t0\tbalt hw 2\t/x.pmd\n\
R\t10\t0\t1\t2\n\
P\t20\t0\tv\t1\t2,3\n\
C\t30\tFormiga\t@@F@@\t10\t10\t3\n";

    #[test]
    fn conta_o_mapa_vivo() {
        let v = contar_vivo(VIVO);
        assert_eq!((v.nos, v.estradas, v.cruzamentos, v.cidades), (3, 1, 1, 1));
    }

    #[test]
    fn desenha_o_mapa_vivo_em_graus() {
        let p = previa_do_vivo(VIVO);
        let auto = &p.linhas["motorway"];
        assert_eq!(auto.len(), 1);
        assert!((auto[0][2] - 0.01).abs() < 1e-4 && (auto[0][3] + 0.01).abs() < 1e-4);
        assert_eq!(p.linhas["local"].len(), 2);
        assert_eq!(p.cidades[0].2, "Formiga");
        assert!((p.caixa[2] - 0.02).abs() < 1e-4);
    }

    #[test]
    fn le_as_estradas_de_um_bloco() {
        // Um bloco feito à mão: camada "road", uma linha de (0,0) a (4096,0), classe "trunk".
        fn vint(b: &mut Vec<u8>, mut v: u64) {
            loop {
                let byte = (v & 0x7f) as u8;
                v >>= 7;
                if v == 0 {
                    b.push(byte);
                    break;
                }
                b.push(byte | 0x80);
            }
        }
        fn bytes(b: &mut Vec<u8>, campo: u64, dados: &[u8]) {
            vint(b, campo << 3 | 2);
            vint(b, dados.len() as u64);
            b.extend(dados);
        }
        let mut geometria = Vec::new();
        for v in [9u64, 0, 0, 10, 8192, 0] {
            vint(&mut geometria, v);
        }
        let mut tags = Vec::new();
        vint(&mut tags, 0);
        vint(&mut tags, 0);
        let mut feicao = Vec::new();
        bytes(&mut feicao, 2, &tags);
        vint(&mut feicao, 3 << 3);
        vint(&mut feicao, 2);
        bytes(&mut feicao, 4, &geometria);
        let mut valor = Vec::new();
        bytes(&mut valor, 1, b"trunk");
        let mut camada = Vec::new();
        bytes(&mut camada, 1, b"road");
        bytes(&mut camada, 2, &feicao);
        bytes(&mut camada, 3, b"class");
        bytes(&mut camada, 4, &valor);
        let mut bloco = Vec::new();
        bytes(&mut bloco, 3, &camada);
        let mut p = Previa::default();
        estradas_do_bloco(&bloco, 1, 1, 0, &mut p);
        let linha = &p.linhas["trunk"][0];
        assert_eq!(linha.len(), 4);
        assert!((linha[0] - 0.0).abs() < 1e-3 && (linha[2] - 180.0).abs() < 1e-3);
    }
}

#[cfg(test)]
mod no_pc {
    /// Mostra o que a tela leria dos mapas deste PC. Só à mão:
    /// `cargo test -p maxdev-launcher --lib mapas_do_pc -- --ignored --nocapture`.
    #[test]
    #[ignore = "lê os mapas do PC"]
    fn mapas_do_pc() {
        let pasta = super::pasta_mapas().unwrap();
        for e in std::fs::read_dir(pasta).unwrap().flatten() {
            let i = super::info_de(&e.path());
            let inicio = std::time::Instant::now();
            println!("{}", serde_json::to_string(&i).unwrap());
            if let Ok(p) = super::previa_montado(&e.path()) {
                let n: usize = p.linhas.values().map(Vec::len).sum();
                println!("  montado: {n} linhas {:?} {:?} {} cidades ({:?})", p.linhas.keys().collect::<Vec<_>>(), p.caixa, p.cidades.len(), inicio.elapsed());
            }
            if let Ok(t) = std::fs::read_to_string(e.path().join("mapa-vivo.txt")) {
                let inicio = std::time::Instant::now();
                let p = super::previa_do_vivo(&t);
                let n: usize = p.linhas.values().map(Vec::len).sum();
                println!("  vivo: {n} linhas {:?} {} cidades ({:?})", p.caixa, p.cidades.len(), inicio.elapsed());
            }
        }
    }
}

#[cfg(test)]
mod exportar_previas {
    /// Grava as prévias reais deste PC em JSON (para as imagens de demonstração). Só à mão.
    #[test]
    #[ignore = "grava arquivos"]
    fn gravar_previas() {
        let destino = std::path::PathBuf::from(std::env::var("PREVIAS_DESTINO").unwrap());
        let pasta = super::pasta_mapas().unwrap();
        for e in std::fs::read_dir(pasta).unwrap().flatten() {
            let nome = e.file_name().to_string_lossy().into_owned();
            if let Ok(p) = super::previa_montado(&e.path()) {
                std::fs::write(destino.join(format!("{nome}-montado.json")), serde_json::to_string(&p).unwrap()).unwrap();
            }
            if let Ok(t) = std::fs::read_to_string(e.path().join("mapa-vivo.txt")) {
                std::fs::write(destino.join(format!("{nome}-vivo.json")), serde_json::to_string(&super::previa_do_vivo(&t)).unwrap()).unwrap();
            }
            std::fs::write(destino.join(format!("{nome}-info.json")), serde_json::to_string(&super::info_de(&e.path())).unwrap()).unwrap();
        }
    }
}

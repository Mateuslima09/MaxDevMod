//! Salvar e recuperar as configurações do MaxDevMod inteiro num arquivo (dono, 25/12/2026: "se eu desinstalo, eu perco
//! as minhas configurações… se eu tiver esse arquivo, eu consigo recuperar").
//!
//! Os arquivos ficam em `Documentos\MaxDevMod Configurações`, que o Desinstalar não apaga:
//! - [`AUTOMATICO`]: mantido em dia sozinho ([`manter_em_dia`]);
//! - os que a pessoa salva, e os que ela põe na pasta. Um arquivo que este Launcher ainda não conhece (o de antes de
//!   desinstalar, ou um trazido de outro PC) é oferecido na abertura. Enquanto a oferta não é respondida, o automático
//!   não é regravado: as configurações de fábrica de uma instalação nova não passam por cima das antigas.
//!
//! Dentro: `settings.json`, os ajustes que o plugin guarda em Documentos ([`DO_PLUGIN`]) e os das telas
//! (`westplay_host::kept_page`). Fora: contas, código e senha da sala, sondas, CNH, assinatura, chaves e mapas.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use westplay_host::kept_page::{self, Items, Recovery};
use westplay_host::settings::{self, Settings};

pub const PASTA: &str = "MaxDevMod Configurações";
pub const AUTOMATICO: &str = "MaxDevMod-Configuracoes-Automatico.json";
/// Na pasta de dados do Launcher: os arquivos que ele já conhece (SHA-256, um por linha).
pub const VISTOS: &str = "configuracoes-vistas.txt";
const FORMATO: &str = "maxdevmod-configuracoes";
const VERSAO: u32 = 1;
const MAIOR: u64 = 8 * 1024 * 1024;
const MAIOR_DO_PLUGIN: usize = 128 * 1024;

/// Os ajustes que o plugin guarda em `Documentos\MaxDevMod` (ATS) e em `ets2` dentro dela.
const DO_PLUGIN: &[&str] =
    &["tela-flutuante.txt", "radio-px.txt", "luz-cabine.txt", "mangueira-ar.txt", "camera-de-re.txt"];

static TRAVA: Mutex<()> = Mutex::new(());
static PARADA: AtomicBool = AtomicBool::new(false);

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Copia {
    formato: String,
    versao: u32,
    /// Segundos desde 1970.
    pub quando: u64,
    pub launcher: String,
    configuracoes: Value,
    #[serde(default)]
    plugin: BTreeMap<String, String>,
    #[serde(default)]
    telas: Items,
}

/// Um arquivo da pasta, para a tela.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Arquivo {
    pub nome: String,
    pub quando: u64,
    pub launcher: String,
    pub automatico: bool,
    /// Ainda não oferecido nem usado neste Launcher.
    pub novo: bool,
}

/// De onde sai e para onde volta cada parte.
pub struct Lugares {
    /// `Documentos\MaxDevMod Configurações`.
    pub pasta: PathBuf,
    /// `%APPDATA%\MaxDevMod`.
    pub config: PathBuf,
    /// `%LOCALAPPDATA%\MaxDevMod Dados`.
    pub dados: PathBuf,
    /// `Documentos\MaxDevMod`.
    pub plugin: PathBuf,
    /// A pasta de dados do Launcher.
    pub launcher: PathBuf,
}

fn agora() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn invalido(texto: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, texto)
}

fn gravar_inteiro(arquivo: &Path, texto: &str) -> io::Result<()> {
    if let Some(pasta) = arquivo.parent() {
        std::fs::create_dir_all(pasta)?;
    }
    let parcial = arquivo.with_extension("parcial");
    std::fs::write(&parcial, texto)?;
    std::fs::rename(parcial, arquivo)
}

/// `configuracoes` sem o que é só deste PC ou não deve andar num arquivo: a sala privada e as sondas.
fn sem_particular(configuracoes: &mut Value) {
    if let Some(mp) = configuracoes.get_mut("multiplayer").and_then(Value::as_object_mut) {
        mp.remove("room");
        mp.remove("roomPassword");
    }
    if let Some(tudo) = configuracoes.as_object_mut() {
        tudo.remove("probes");
    }
}

fn ler_copia(arquivo: &Path) -> io::Result<(Copia, String)> {
    if std::fs::metadata(arquivo)?.len() > MAIOR {
        return Err(invalido("naoECopia"));
    }
    let texto = std::fs::read_to_string(arquivo).map_err(|_| invalido("naoECopia"))?;
    let copia: Copia = serde_json::from_str(texto.trim_start_matches('\u{feff}')).map_err(|_| invalido("naoECopia"))?;
    if copia.formato != FORMATO || !copia.configuracoes.is_object() {
        return Err(invalido("naoECopia"));
    }
    if copia.versao > VERSAO {
        return Err(invalido("versaoMaisNova"));
    }
    Ok((copia, hex::encode(Sha256::digest(texto.as_bytes()))))
}

impl Lugares {
    pub fn deste_pc() -> Option<Self> {
        let em_uso = crate::dados::em_uso()?;
        Some(Self {
            pasta: westplay_setup::places::documents()?.join(PASTA),
            config: em_uso.config,
            dados: em_uso.dados,
            plugin: westplay_setup::places::maxdevmod_documents()?,
            launcher: crate::pasta_dados()?,
        })
    }

    /// As configurações como estão agora. `None`: ainda não há nenhuma.
    pub fn agora(&self) -> Option<Copia> {
        let texto = std::fs::read_to_string(self.config.join("settings.json")).ok()?;
        let mut configuracoes: Value = serde_json::from_str(&texto).ok().filter(Value::is_object)?;
        sem_particular(&mut configuracoes);
        let mut plugin = BTreeMap::new();
        for jogo in ["", "ets2/"] {
            for nome in DO_PLUGIN {
                if let Ok(texto) = std::fs::read_to_string(self.plugin.join(format!("{jogo}{nome}")))
                    && texto.len() <= MAIOR_DO_PLUGIN
                {
                    plugin.insert(format!("{jogo}{nome}"), texto);
                }
            }
        }
        let telas = std::fs::read_to_string(self.dados.join(kept_page::KEPT_FILE))
            .ok()
            .and_then(|t| serde_json::from_str::<Items>(&t).ok())
            .map(kept_page::cleaned)
            .unwrap_or_default();
        Some(Copia {
            formato: FORMATO.into(),
            versao: VERSAO,
            quando: agora(),
            launcher: env!("CARGO_PKG_VERSION").into(),
            configuracoes,
            plugin,
            telas,
        })
    }

    fn vistos(&self) -> Option<Vec<String>> {
        let texto = std::fs::read_to_string(self.launcher.join(VISTOS)).ok()?;
        Some(texto.lines().map(str::to_owned).collect())
    }

    fn marcar_vistos(&self, novos: impl IntoIterator<Item = String>) -> io::Result<()> {
        let mut vistos = self.vistos().unwrap_or_default();
        for novo in novos {
            if !vistos.contains(&novo) {
                vistos.push(novo);
            }
        }
        let sobra = vistos.len().saturating_sub(300);
        gravar_inteiro(&self.launcher.join(VISTOS), &vistos[sobra..].join("\n"))
    }

    /// As cópias da pasta, da mais nova para a mais antiga. O que não é uma cópia não aparece.
    pub fn arquivos(&self) -> Vec<Arquivo> {
        let vistos = self.vistos();
        let mut lista: Vec<Arquivo> = std::fs::read_dir(&self.pasta)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("json")))
            .filter_map(|e| {
                let (copia, marca) = ler_copia(&e.path()).ok()?;
                let nome = e.file_name().to_string_lossy().into_owned();
                let automatico = nome == AUTOMATICO;
                // O automático, com a lista já começada, é o deste Launcher (o OneDrive pode tê-lo regravado).
                let novo = vistos.as_ref().is_none_or(|v| !automatico && !v.contains(&marca));
                Some(Arquivo { nome, quando: copia.quando, launcher: copia.launcher, automatico, novo })
            })
            .collect();
        lista.sort_by_key(|a| std::cmp::Reverse(a.quando));
        lista
    }

    /// Regrava o automático, se algo mudou. `Ok(false)`: nada a fazer, ou há uma oferta esperando resposta.
    pub fn atualizar_automatico(&self) -> io::Result<bool> {
        if self.vistos().is_none() {
            if !self.arquivos().is_empty() {
                return Ok(false);
            }
            self.marcar_vistos([])?;
        }
        let Some(mut copia) = self.agora() else { return Ok(false) };
        let arquivo = self.pasta.join(AUTOMATICO);
        if let Ok((antes, _)) = ler_copia(&arquivo) {
            copia.quando = antes.quando;
            if copia == antes {
                return Ok(false);
            }
            copia.quando = agora();
        }
        gravar_inteiro(&arquivo, &serde_json::to_string_pretty(&copia).map_err(io::Error::other)?)?;
        Ok(true)
    }

    fn nome_livre(&self, base: &str) -> PathBuf {
        (1..)
            .map(|n| self.pasta.join(if n == 1 { format!("{base}.json") } else { format!("{base}-{n}.json") }))
            .find(|p| !p.exists())
            .expect("sempre há um nome livre")
    }

    /// Salva uma cópia com nome próprio na pasta, que nunca é regravada.
    pub fn salvar(&self, base: &str) -> io::Result<PathBuf> {
        let copia = self.agora().ok_or_else(|| invalido("semConfiguracoes"))?;
        let texto = serde_json::to_string_pretty(&copia).map_err(io::Error::other)?;
        // Quem salva antes de responder à oferta não a perde: a lista só cresce se já tiver começado.
        if self.vistos().is_some() || self.arquivos().is_empty() {
            self.marcar_vistos([hex::encode(Sha256::digest(texto.as_bytes()))])?;
        }
        let arquivo = self.nome_livre(base);
        gravar_inteiro(&arquivo, &texto)?;
        Ok(arquivo)
    }

    /// Traz para a pasta um arquivo escolhido em outro lugar, conferido antes. Devolve o nome dele aqui.
    pub fn trazer(&self, de: &Path) -> io::Result<String> {
        ler_copia(de)?;
        let destino = if de.parent().is_some_and(|p| p == self.pasta) {
            de.to_path_buf()
        } else {
            std::fs::create_dir_all(&self.pasta)?;
            let base = de.file_stem().map_or_else(|| "Configuracoes".into(), |n| n.to_string_lossy().into_owned());
            let destino = self.nome_livre(&base);
            std::fs::copy(de, &destino)?;
            destino
        };
        Ok(destino.file_name().unwrap_or_default().to_string_lossy().into_owned())
    }

    /// "Agora não": os arquivos ficam na pasta, sem serem oferecidos de novo. O automático de antes ganha um nome
    /// próprio, para o desta instalação não passar por cima.
    pub fn ignorar(&self) -> io::Result<()> {
        if self.vistos().is_none() {
            self.guardar_automatico_de_antes()?;
        }
        let marcas = std::fs::read_dir(&self.pasta)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| ler_copia(&e.path()).ok().map(|(_, marca)| marca))
            .collect::<Vec<_>>();
        self.marcar_vistos(marcas)
    }

    fn guardar_automatico_de_antes(&self) -> io::Result<()> {
        let automatico = self.pasta.join(AUTOMATICO);
        if automatico.is_file() {
            std::fs::copy(&automatico, self.nome_livre("MaxDevMod-Configuracoes-Anterior"))?;
        }
        Ok(())
    }

    /// Recupera o arquivo `nome` da pasta: guarda antes uma cópia de como está, passa as configurações por `aplicar`
    /// (que as grava) e põe de volta o resto. O jogo fechado, conferido por quem chama. As telas pegam as delas quando
    /// o Launcher abrir de novo.
    pub fn recuperar(
        &self,
        nome: &str,
        atual: &Settings,
        aplicar: impl FnOnce(Settings) -> Result<(), String>,
    ) -> Result<(), String> {
        if Path::new(nome).file_name().is_none_or(|n| n != nome) {
            return Err("naoECopia".into());
        }
        let (copia, _) = ler_copia(&self.pasta.join(nome)).map_err(|e| e.to_string())?;
        let mut novas = copia.configuracoes;
        sem_particular(&mut novas);
        let mut novas = settings::parse(&novas.to_string()).map_err(|_| "naoECopia".to_owned())?;
        novas.multiplayer.room = atual.multiplayer.room.clone();
        novas.multiplayer.room_password = atual.multiplayer.room_password.clone();
        novas.probes = atual.probes.clone();

        let falha = |e: io::Error| e.to_string();
        if self.config.join("settings.json").is_file() {
            self.salvar("MaxDevMod-Configuracoes-Antes-de-recuperar").map_err(falha)?;
        }
        aplicar(novas)?;
        for (caminho, texto) in &copia.plugin {
            let nome = caminho.strip_prefix("ets2/").unwrap_or(caminho);
            if DO_PLUGIN.contains(&nome) && texto.len() <= MAIOR_DO_PLUGIN {
                gravar_inteiro(&self.plugin.join(caminho), texto).map_err(falha)?;
            }
        }
        let recuperar = Recovery { id: format!("{}-{}", agora(), std::process::id()), items: kept_page::cleaned(copia.telas) };
        let texto = serde_json::to_string(&recuperar).map_err(|e| e.to_string())?;
        gravar_inteiro(&self.dados.join(kept_page::RECOVER_FILE), &texto).map_err(falha)?;
        self.ignorar().map_err(falha)
    }
}

/// O automático, sem erro para quem chama. A trava é a mesma de recuperar.
fn automatico() {
    let _trava = travar();
    if PARADA.load(Ordering::SeqCst) {
        return;
    }
    if let Some(Err(e)) = Lugares::deste_pc().map(|l| l.atualizar_automatico()) {
        crate::registro::linha(&format!("cópia das configurações: não deu para gravar: {e}"));
    }
}

/// Um de cada vez: o automático não grava no meio de uma recuperação.
pub fn travar() -> std::sync::MutexGuard<'static, ()> {
    TRAVA.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Não grava mais o automático nesta abertura (recuperou e vai reiniciar, ou está desinstalando).
pub fn parar() {
    PARADA.store(true, Ordering::SeqCst);
}

/// Mantém o automático em dia, a cada minuto, enquanto o Launcher estiver aberto. Não volta.
pub fn manter_em_dia() {
    loop {
        std::thread::sleep(Duration::from_secs(60));
        automatico();
    }
}

/// O automático uma última vez, e mais nenhuma: o que vem depois já são configurações apagadas.
pub fn ultima_antes_de_desinstalar() {
    automatico();
    parar();
}

#[cfg(test)]
mod testes {
    use super::*;

    fn lugares(raiz: &Path) -> Lugares {
        let l = Lugares {
            pasta: raiz.join("Documentos").join(PASTA),
            config: raiz.join("config"),
            dados: raiz.join("dados"),
            plugin: raiz.join("Documentos").join("MaxDevMod"),
            launcher: raiz.join("launcher"),
        };
        std::fs::create_dir_all(&l.config).unwrap();
        std::fs::create_dir_all(&l.dados).unwrap();
        std::fs::create_dir_all(l.plugin.join("ets2")).unwrap();
        l
    }

    fn por_configuracoes(l: &Lugares, sensibilidade: u32, sala: &str) -> Settings {
        let mut s = Settings::default();
        s.character.sensitivity = serde_json::from_value(sensibilidade.into()).unwrap();
        s.multiplayer.room = sala.into();
        s.multiplayer.room_password = "segredo-da-sala".into();
        std::fs::write(l.config.join("settings.json"), settings::to_json(&s)).unwrap();
        s
    }

    fn ler_config(l: &Lugares) -> Settings {
        settings::parse(&std::fs::read_to_string(l.config.join("settings.json")).unwrap()).unwrap()
    }

    fn gravar_em(l: &Lugares) -> impl FnOnce(Settings) -> Result<(), String> + use<> {
        let arquivo = l.config.join("settings.json");
        move |s| std::fs::write(arquivo, settings::to_json(&s)).map_err(|e| e.to_string())
    }

    /// Desinstalou e instalou de novo: o de antes é oferecido, não é regravado enquanto isso, e volta inteiro.
    #[test]
    fn recupera_depois_de_desinstalar() {
        let t = tempfile::tempdir().unwrap();
        let l = lugares(t.path());
        por_configuracoes(&l, 77, "SALAANTIGA");
        std::fs::write(l.plugin.join("ets2").join("radio-px.txt"), "canal=19\n").unwrap();
        std::fs::write(l.dados.join(kept_page::KEPT_FILE), r#"{"westplay.map.view":"2d","maxdev.cnh":"x"}"#).unwrap();
        assert!(l.atualizar_automatico().unwrap());
        assert!(!l.atualizar_automatico().unwrap(), "nada mudou");
        assert!(l.arquivos().iter().all(|a| !a.novo));
        let texto = std::fs::read_to_string(l.pasta.join(AUTOMATICO)).unwrap();
        assert!(!texto.contains("SALAANTIGA") && !texto.contains("segredo-da-sala") && !texto.contains("maxdev.cnh"));

        for pasta in [&l.config, &l.dados, &l.plugin, &l.launcher] {
            std::fs::remove_dir_all(pasta).unwrap();
        }
        let l = lugares(t.path());
        let atual = por_configuracoes(&l, 60, "SALANOVA");
        assert!(!l.atualizar_automatico().unwrap(), "as de fábrica não passam por cima");
        assert_eq!(std::fs::read_to_string(l.pasta.join(AUTOMATICO)).unwrap(), texto);
        assert!(l.arquivos()[0].novo);

        l.recuperar(AUTOMATICO, &atual, gravar_em(&l)).unwrap();
        let agora = ler_config(&l);
        assert_eq!(serde_json::json!(agora.character.sensitivity), 77);
        assert_eq!(agora.multiplayer.room, "SALANOVA", "a sala deste PC fica");
        assert_eq!(std::fs::read_to_string(l.plugin.join("ets2").join("radio-px.txt")).unwrap(), "canal=19\n");
        let telas: Recovery =
            serde_json::from_str(&std::fs::read_to_string(l.dados.join(kept_page::RECOVER_FILE)).unwrap()).unwrap();
        assert_eq!(telas.items["westplay.map.view"], "2d");
        assert!(l.arquivos().iter().all(|a| !a.novo), "não oferece de novo");
        assert!(l.arquivos().iter().any(|a| a.nome.contains("Antes-de-recuperar")));
    }

    #[test]
    fn agora_nao_guarda_o_de_antes_e_libera_o_automatico() {
        let t = tempfile::tempdir().unwrap();
        let l = lugares(t.path());
        por_configuracoes(&l, 77, "");
        l.atualizar_automatico().unwrap();
        std::fs::remove_dir_all(&l.launcher).unwrap();
        por_configuracoes(&l, 60, "");
        l.ignorar().unwrap();
        assert!(l.atualizar_automatico().unwrap());
        let anterior = std::fs::read_to_string(l.pasta.join("MaxDevMod-Configuracoes-Anterior.json")).unwrap();
        assert!(anterior.contains("\"sensitivity\": 77"));
        assert!(l.arquivos().iter().all(|a| !a.novo));
    }

    /// Posto na pasta por fora: oferecido. O que não é uma cópia, ou aponta para fora, não passa.
    #[test]
    fn oferece_o_que_foi_posto_na_pasta_e_recusa_o_resto() {
        let t = tempfile::tempdir().unwrap();
        let l = lugares(t.path());
        let atual = por_configuracoes(&l, 60, "");
        l.atualizar_automatico().unwrap();
        let salvo = l.salvar("Minha").unwrap();
        assert!(l.arquivos().iter().all(|a| !a.novo));

        let mut outra: Value = serde_json::from_str(&std::fs::read_to_string(&salvo).unwrap()).unwrap();
        outra["configuracoes"]["character"]["sensitivity"] = 33.into();
        outra["plugin"] = serde_json::json!({ "../fora.txt": "x", "ets2/../../radio-px.txt": "x", "luz-cabine.txt": "ligada 1\n" });
        std::fs::write(l.pasta.join("do-amigo.json"), outra.to_string()).unwrap();
        std::fs::write(l.pasta.join("qualquer.json"), "{}").unwrap();
        assert_eq!(l.arquivos().iter().filter(|a| a.novo).map(|a| a.nome.as_str()).collect::<Vec<_>>(), ["do-amigo.json"]);
        assert_eq!(l.arquivos().len(), 3);

        assert!(l.recuperar("qualquer.json", &atual, gravar_em(&l)).is_err());
        assert!(l.recuperar("../config/settings.json", &atual, gravar_em(&l)).is_err());
        assert_eq!(serde_json::json!(ler_config(&l).character.sensitivity), 60);
        l.recuperar("do-amigo.json", &atual, gravar_em(&l)).unwrap();
        assert_eq!(serde_json::json!(ler_config(&l).character.sensitivity), 33);
        assert!(l.plugin.join("luz-cabine.txt").is_file());
        assert!(!l.plugin.parent().unwrap().join("fora.txt").exists());
        assert!(!l.plugin.join("radio-px.txt").exists());
    }

    /// O Desinstalar não pode levar a pasta das cópias.
    #[test]
    fn o_desinstalar_nao_apaga_a_pasta() {
        let l = crate::desinstalar::Lugares::deste_pc();
        assert!(l.pastas.iter().all(|(_, p)| !p.ends_with(PASTA)));
    }
}

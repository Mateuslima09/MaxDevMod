//! As pastas de dados do MaxDevMod e a mudança de nome delas (Etapa 6 de `docs/launcher/MIGRACAO.md`).
//!
//! Antes: `%APPDATA%\app.westplay` (configurações) e `%LOCALAPPDATA%\app.westplay` (mapas, contas logadas,
//! carteira, papéis de parede, volante), as pastas do app antigo. Depois: `%APPDATA%\MaxDevMod` e
//! `%LOCALAPPDATA%\MaxDevMod Dados` (não `%LOCALAPPDATA%\MaxDevMod`: lá mora o app antigo, e o desinstalador dele
//! apaga aquela pasta inteira).
//!
//! Na primeira vez, o Launcher **copia** as antigas para as novas (sem apagar nada) antes de ligar o motor, e só
//! no fim grava [`MARCA`] na pasta nova de dados. Até a marca existir, todo mundo continua usando as antigas: uma
//! cópia que falhou no meio (disco cheio, arquivo preso) não muda nada, e é tentada de novo na próxima abertura.
//! Para voltar: apagar as pastas novas (as antigas não foram tocadas).
//!
//! Etapa 7: do mesmo jeito, `Documents\WestPlay` → `Documents\MaxDevMod` ([`migrar_documentos`]), com os mods
//! renomeados (`westplay.scs` → `maxdevmod.scs`...), porque o plugin novo procura lá, pelos nomes novos.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::Serialize;

/// Nome das pastas antigas (as do app antigo, o identificador do Tauri dele).
const ANTIGA: &str = "app.westplay";
/// Nome da pasta nova de configurações, em `%APPDATA%`.
const NOVA_CONFIG: &str = "MaxDevMod";
/// Nome da pasta nova de dados, em `%LOCALAPPDATA%`.
const NOVA_DADOS: &str = "MaxDevMod Dados";
/// Gravada na pasta nova de dados quando a cópia terminou: daí em diante só as pastas novas valem.
pub const MARCA: &str = "migracao-feita.txt";

/// As duas pastas que o motor e as telas usam.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pastas {
    /// Configurações (`settings.json`, `setup.json`).
    pub config: PathBuf,
    /// Dados (mapas, contas, carteira, papéis de parede, volante).
    pub dados: PathBuf,
}

/// As raízes do Windows: `%APPDATA%` (roaming) e `%LOCALAPPDATA%` (local).
#[derive(Clone, Debug)]
pub struct Raizes {
    pub roaming: PathBuf,
    pub local: PathBuf,
}

impl Raizes {
    pub fn deste_pc() -> Option<Self> {
        Some(Self {
            roaming: PathBuf::from(std::env::var_os("APPDATA")?),
            local: PathBuf::from(std::env::var_os("LOCALAPPDATA")?),
        })
    }

    pub fn antigas(&self) -> Pastas {
        Pastas { config: self.roaming.join(ANTIGA), dados: self.local.join(ANTIGA) }
    }

    pub fn novas(&self) -> Pastas {
        Pastas { config: self.roaming.join(NOVA_CONFIG), dados: self.local.join(NOVA_DADOS) }
    }

    /// As pastas que valem agora: as novas depois da cópia feita, as antigas até lá.
    pub fn em_uso(&self) -> Pastas {
        let novas = self.novas();
        if novas.dados.join(MARCA).is_file() { novas } else { self.antigas() }
    }
}

/// As pastas que valem agora neste PC (ver [`Raizes::em_uso`]).
pub fn em_uso() -> Option<Pastas> {
    Raizes::deste_pc().map(|r| r.em_uso())
}

/// Como está a mudança das pastas, para a tela.
#[derive(Serialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Estado {
    /// `naoComecou`, `copiando`, `feita`, `falhou` ou `adiada` (app antigo aberto: fica para a próxima).
    pub fase: &'static str,
    pub copiados: u64,
    pub total: u64,
    /// O que deu errado (com `falhou`).
    pub erro: Option<String>,
}

/// O estado atual, que a tela lê com [`crate::dados::estado`].
static ESTADO: Mutex<Estado> = Mutex::new(Estado { fase: "naoComecou", copiados: 0, total: 0, erro: None });

pub fn estado() -> Estado {
    ESTADO.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn mudar(f: impl FnOnce(&mut Estado)) {
    f(&mut ESTADO.lock().unwrap_or_else(|e| e.into_inner()));
}

/// O que [`migrar`] fez.
#[derive(Debug, PartialEq, Eq)]
pub enum Resultado {
    /// Já tinha sido feita antes.
    JaFeita,
    /// Não havia nada para trazer (PC sem o app antigo): as pastas novas foram criadas vazias.
    NadaParaCopiar,
    /// Copiou `bytes` das pastas antigas.
    Copiada { bytes: u64 },
}

/// Se ainda falta alguma mudança neste PC (as pastas de dados ou a de Documentos).
pub fn falta_neste_pc() -> bool {
    let dados = Raizes::deste_pc().is_some_and(|r| r.em_uso() != r.novas());
    let documentos =
        westplay_setup::places::documents().is_some_and(|d| !d.join(DOCUMENTOS_NOVA).join(MARCA).is_file());
    dados || documentos
}

/// Faz as mudanças neste PC (pastas de dados e a de Documentos), se ainda não foram feitas. Atualiza o [`estado`]
/// enquanto copia; as duas contam juntas na barra.
pub fn migrar_deste_pc() -> Result<Resultado, String> {
    let raizes = Raizes::deste_pc().ok_or("sem as pastas do Windows (APPDATA/LOCALAPPDATA)")?;
    let mostrar = |copiados, total| {
        mudar(|e| {
            e.fase = "copiando";
            e.copiados = copiados;
            e.total = total;
        })
    };
    let resultado = migrar(&raizes, mostrar).and_then(|dados| {
        let Some(documentos) = westplay_setup::places::documents() else { return Ok(dados) };
        migrar_documentos(&documentos, mostrar).map(|docs| match (dados, docs) {
            (Resultado::Copiada { bytes: a }, Resultado::Copiada { bytes: b }) => Resultado::Copiada { bytes: a + b },
            (Resultado::Copiada { bytes }, _) | (_, Resultado::Copiada { bytes }) => Resultado::Copiada { bytes },
            (Resultado::JaFeita, Resultado::JaFeita) => Resultado::JaFeita,
            _ => Resultado::NadaParaCopiar,
        })
    });
    mudar(|e| match &resultado {
        Ok(_) => {
            e.fase = "feita";
            e.copiados = e.total;
            e.erro = None;
        }
        Err(erro) => {
            e.fase = "falhou";
            e.erro = Some(erro.clone());
        }
    });
    resultado
}

/// Marca no estado que a mudança ficou para a próxima abertura (o app antigo está aberto, usando as pastas).
pub fn adiar() {
    mudar(|e| e.fase = "adiada");
}

/// Copia as pastas antigas de `raizes` para as novas (sem apagar nada) e grava a [`MARCA`] no fim.
/// `progresso(copiados, total)` em bytes, a cada arquivo.
pub fn migrar(raizes: &Raizes, mut progresso: impl FnMut(u64, u64)) -> Result<Resultado, String> {
    let novas = raizes.novas();
    if novas.dados.join(MARCA).is_file() {
        return Ok(Resultado::JaFeita);
    }
    let antigas = raizes.antigas();
    let pares = [(&antigas.config, &novas.config), (&antigas.dados, &novas.dados)];
    let total: u64 = pares.iter().map(|(de, _)| tamanho(de)).sum();
    let nada = pares.iter().all(|(de, _)| !de.is_dir());
    let mut copiados = 0;
    progresso(0, total);
    for (de, para) in pares {
        std::fs::create_dir_all(para).map_err(|e| format!("criar {}: {e}", para.display()))?;
        if de.is_dir() {
            copiar(de, para, &mut |bytes| {
                copiados += bytes;
                progresso(copiados, total);
            })?;
        }
    }
    let texto = format!("Pastas trazidas de {} e {}.\n", antigas.config.display(), antigas.dados.display());
    std::fs::write(novas.dados.join(MARCA), texto).map_err(|e| format!("gravar a marca: {e}"))?;
    Ok(if nada { Resultado::NadaParaCopiar } else { Resultado::Copiada { bytes: copiados } })
}

/// O nome da pasta do MaxDevMod em Documentos, agora e antes (`westplay_setup::names`).
const DOCUMENTOS_NOVA: &str = westplay_setup::names::DOCUMENTS_FOLDER;
const DOCUMENTOS_ANTIGA: &str = westplay_setup::names::OLD_DOCUMENTS_FOLDER;

/// Etapa 7: copia `<documentos>\WestPlay` para `<documentos>\MaxDevMod` (sem apagar a antiga), renomeia nela os mods
/// para os nomes novos (`westplay_setup::names::RENAMED_FILES`, na pasta e na de cada jogo) e grava a [`MARCA`] no fim.
pub fn migrar_documentos(documentos: &Path, mut progresso: impl FnMut(u64, u64)) -> Result<Resultado, String> {
    let nova = documentos.join(DOCUMENTOS_NOVA);
    if nova.join(MARCA).is_file() {
        return Ok(Resultado::JaFeita);
    }
    let antiga = documentos.join(DOCUMENTOS_ANTIGA);
    let mut copiados = 0;
    let resultado = if antiga.is_dir() {
        let total = tamanho(&antiga);
        progresso(0, total);
        copiar(&antiga, &nova, &mut |bytes| {
            copiados += bytes;
            progresso(copiados, total);
        })?;
        Resultado::Copiada { bytes: copiados }
    } else {
        std::fs::create_dir_all(&nova).map_err(|e| format!("criar {}: {e}", nova.display()))?;
        Resultado::NadaParaCopiar
    };
    renomear_mods(&nova)?;
    let texto = format!("Pasta trazida de {}.\n", antiga.display());
    std::fs::write(nova.join(MARCA), texto).map_err(|e| format!("gravar a marca: {e}"))?;
    Ok(resultado)
}

/// Os mods com o nome do WestPlay em `pasta` e nas pastas dentro dela (a de cada jogo) passam aos nomes novos.
fn renomear_mods(pasta: &Path) -> Result<(), String> {
    let mut pastas = vec![pasta.to_path_buf()];
    if let Ok(itens) = std::fs::read_dir(pasta) {
        pastas.extend(itens.flatten().filter(|i| i.file_type().is_ok_and(|t| t.is_dir())).map(|i| i.path()));
    }
    for dir in pastas {
        for (antigo, novo) in westplay_setup::names::RENAMED_FILES {
            let de = dir.join(antigo);
            if de.is_file() {
                std::fs::rename(&de, dir.join(novo)).map_err(|e| format!("renomear {}: {e}", de.display()))?;
            }
        }
    }
    Ok(())
}

/// Bytes de todos os arquivos dentro de `pasta` (0 se ela não existe).
fn tamanho(pasta: &Path) -> u64 {
    let Ok(itens) = std::fs::read_dir(pasta) else { return 0 };
    itens
        .flatten()
        .map(|item| match item.file_type() {
            Ok(t) if t.is_dir() => tamanho(&item.path()),
            Ok(t) if t.is_file() => item.metadata().map_or(0, |m| m.len()),
            _ => 0,
        })
        .sum()
}

/// Copia `de` para dentro de `para`, pasta por pasta, por cima do que já estiver lá (uma cópia anterior que
/// parou no meio). Atalhos e ligações simbólicas ficam de fora (o app não cria nenhum).
fn copiar(de: &Path, para: &Path, copiado: &mut impl FnMut(u64)) -> Result<(), String> {
    std::fs::create_dir_all(para).map_err(|e| format!("criar {}: {e}", para.display()))?;
    let itens = std::fs::read_dir(de).map_err(|e| format!("ler {}: {e}", de.display()))?;
    for item in itens {
        let item = item.map_err(|e| format!("ler {}: {e}", de.display()))?;
        let tipo = item.file_type().map_err(|e| format!("ler {}: {e}", item.path().display()))?;
        let destino = para.join(item.file_name());
        if tipo.is_dir() {
            copiar(&item.path(), &destino, copiado)?;
        } else if tipo.is_file() {
            let bytes =
                std::fs::copy(item.path(), &destino).map_err(|e| format!("copiar {}: {e}", item.path().display()))?;
            copiado(bytes);
        }
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    fn raizes(tmp: &Path) -> Raizes {
        Raizes { roaming: tmp.join("Roaming"), local: tmp.join("Local") }
    }

    fn escrever(caminho: &Path, texto: &str) {
        std::fs::create_dir_all(caminho.parent().unwrap()).unwrap();
        std::fs::write(caminho, texto).unwrap();
    }

    #[test]
    fn copia_tudo_e_so_entao_usa_as_novas() {
        let tmp = tempfile::tempdir().unwrap();
        let r = raizes(tmp.path());
        escrever(&r.roaming.join("app.westplay/settings.json"), "{\"a\":1}");
        escrever(&r.local.join("app.westplay/maps/ets2/map.json"), "mapa");
        escrever(&r.local.join("app.westplay/webview2-spotify/Default/Cookies"), "biscoito");
        assert_eq!(r.em_uso(), r.antigas());

        let mut ultimo = (0, 0);
        let feito = migrar(&r, |c, t| ultimo = (c, t)).unwrap();

        assert_eq!(feito, Resultado::Copiada { bytes: 7 + 4 + 8 });
        assert_eq!(ultimo, (19, 19));
        assert_eq!(r.em_uso(), r.novas());
        assert_eq!(r.novas().dados, tmp.path().join("Local").join("MaxDevMod Dados"));
        assert_eq!(std::fs::read_to_string(r.novas().config.join("settings.json")).unwrap(), "{\"a\":1}");
        assert_eq!(std::fs::read_to_string(r.novas().dados.join("maps/ets2/map.json")).unwrap(), "mapa");
        assert_eq!(
            std::fs::read_to_string(r.novas().dados.join("webview2-spotify/Default/Cookies")).unwrap(),
            "biscoito"
        );
        // As antigas continuam lá, intactas.
        assert_eq!(std::fs::read_to_string(r.antigas().config.join("settings.json")).unwrap(), "{\"a\":1}");
        assert!(r.antigas().dados.join("maps/ets2/map.json").is_file());
    }

    #[test]
    fn so_uma_vez() {
        let tmp = tempfile::tempdir().unwrap();
        let r = raizes(tmp.path());
        escrever(&r.roaming.join("app.westplay/settings.json"), "velho");
        migrar(&r, |_, _| {}).unwrap();
        // Depois da cópia, mudanças nas pastas antigas não são trazidas de novo por cima das novas.
        escrever(&r.roaming.join("app.westplay/settings.json"), "mais velho");
        escrever(&r.novas().config.join("settings.json"), "novo");
        assert_eq!(migrar(&r, |_, _| {}).unwrap(), Resultado::JaFeita);
        assert_eq!(std::fs::read_to_string(r.novas().config.join("settings.json")).unwrap(), "novo");
    }

    #[test]
    fn pc_sem_o_app_antigo_comeca_nas_novas() {
        let tmp = tempfile::tempdir().unwrap();
        let r = raizes(tmp.path());
        assert_eq!(migrar(&r, |_, _| {}).unwrap(), Resultado::NadaParaCopiar);
        assert_eq!(r.em_uso(), r.novas());
        assert!(r.novas().config.is_dir());
    }

    #[test]
    fn documentos_vao_para_maxdevmod_com_os_mods_renomeados() {
        let tmp = tempfile::tempdir().unwrap();
        let docs = tmp.path();
        escrever(&docs.join("WestPlay/westplay.scs"), "mod ats");
        escrever(&docs.join("WestPlay/westplay_suspensao.scs"), "suspensao");
        escrever(&docs.join("WestPlay/auto_launch.txt"), "C:\\x\\MaxDevMod.exe");
        escrever(&docs.join("WestPlay/ets2/westplay.scs"), "mod ets2");
        escrever(&docs.join("WestPlay/ets2/westplay_farois.txt"), "feito para");
        escrever(&docs.join("WestPlay/mapa-vivo/ultimo.txt"), "mapa");

        assert!(matches!(migrar_documentos(docs, |_, _| {}).unwrap(), Resultado::Copiada { .. }));

        let nova = docs.join("MaxDevMod");
        assert_eq!(std::fs::read_to_string(nova.join("maxdevmod.scs")).unwrap(), "mod ats");
        assert!(nova.join("maxdevmod_suspensao.scs").is_file());
        assert_eq!(std::fs::read_to_string(nova.join("ets2/maxdevmod.scs")).unwrap(), "mod ets2");
        assert!(nova.join("ets2/maxdevmod_farois.txt").is_file());
        assert!(!nova.join("westplay.scs").exists() && !nova.join("ets2/westplay.scs").exists());
        assert!(nova.join("auto_launch.txt").is_file() && nova.join("mapa-vivo/ultimo.txt").is_file());
        // A antiga fica como estava.
        assert!(docs.join("WestPlay/westplay.scs").is_file());
        assert_eq!(migrar_documentos(docs, |_, _| {}).unwrap(), Resultado::JaFeita);
    }

    #[test]
    fn sem_a_marca_continua_nas_antigas() {
        let tmp = tempfile::tempdir().unwrap();
        let r = raizes(tmp.path());
        escrever(&r.local.join("app.westplay/x.txt"), "x");
        // Uma cópia que parou no meio: a pasta nova existe, mas sem a marca.
        escrever(&r.novas().dados.join("x.txt"), "pela metade");
        assert_eq!(r.em_uso(), r.antigas());
        // A próxima tentativa copia por cima e termina.
        migrar(&r, |_, _| {}).unwrap();
        assert_eq!(std::fs::read_to_string(r.novas().dados.join("x.txt")).unwrap(), "x");
        assert_eq!(r.em_uso(), r.novas());
    }
}

//! O que o Launcher enxerga no PC, **só lendo**: os jogos (ETS2/ATS) encontrados, o plugin em cada um e o app
//! MaxDevMod instalado. Nada aqui grava, move ou apaga arquivo. A detecção dos jogos é a mesma que o app já usa
//! em campo (`westplay_setup::game`), para não repetir bugs que já foram corrigidos lá.

use std::path::{Path, PathBuf};

use serde::Serialize;
use westplay_setup::game::{self, FoundBy, Game, Kind};
use westplay_setup::plugin;

/// Pasta onde o instalador atual (NSIS, modo "usuário atual") coloca o app.
const PASTA_APP: &str = "MaxDevMod";
/// Pasta de instalações antigas, de antes da troca de nome.
const PASTA_APP_LEGADO: &str = "WestPlay";
/// Executável do app (nome herdado; o Launcher o reconhece como está).
pub const EXE_APP: &str = "westplay.exe";
/// Executável do Launcher instalado (o instalador renomeia o `maxdev-launcher.exe` da compilação para este nome).
pub const EXE_LAUNCHER: &str = "MaxDevMod.exe";

/// Tudo o que a tela inicial precisa.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Situacao {
    pub launcher: String,
    pub app: Option<App>,
    /// Instalação antiga encontrada (só informada; o Launcher não mexe nela).
    pub app_legado: Option<App>,
    pub jogos: Vec<Jogo>,
    /// Jogo aberto agora (`ets2`/`ats`), se houver.
    pub jogo_aberto: Option<&'static str>,
    /// Versões do jogo já testadas com o plugin.
    pub versoes_testadas: &'static str,
    /// Uma atualização interrompida no meio (precisa de restauração).
    pub transacao_pendente: Option<Pendente>,
    /// Se este Launcher tem a chave pública do MaxDevMod (sem ela, não atualiza).
    pub tem_chave: bool,
    /// Se este Launcher está instalado (pasta `Programs\MaxDevMod` ou com desinstalador): só assim ele se atualiza.
    /// Uma cópia solta (a compilação em `target\`, por exemplo) nunca se troca sozinha.
    pub launcher_instalado: bool,
    /// Se o MaxDevMod está aberto agora (contas e papel escolhido só com ele fechado).
    pub app_aberto: bool,
    /// Onde está o motor (a tela do caminhão): `launcher` (dentro deste), `appAntigo` ou `desligado`. Quem preenche é
    /// o comando `situacao`, que sabe do motor deste Launcher.
    pub motor: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pendente {
    pub versao_nova: String,
    pub versao_anterior: Option<String>,
}

/// As pastas de uma atualização: a do Launcher instalado (que recebe os arquivos novos) e a de dados do Launcher
/// (preparo, backups, transação). Desde a 0.4.1 a atualização troca o próprio Launcher, não o app antigo.
pub fn pastas() -> Option<crate::instalador::Pastas> {
    Some(crate::instalador::Pastas { app: pasta_launcher()?, dados: crate::pasta_dados()? })
}

/// A pasta do Launcher instalado, a que a atualização troca: a deste executável, se ele estiver em
/// `%LOCALAPPDATA%\Programs\MaxDevMod` (onde o instalador e o `etapa.ps1` o põem) ou ao lado de um desinstalador.
/// Em build de desenvolvimento, `MAXDEV_PASTA_APP_TESTE` a troca por uma cópia, para testar sem tocar na real.
pub fn pasta_launcher() -> Option<PathBuf> {
    #[cfg(debug_assertions)]
    if let Some(dir) = std::env::var_os("MAXDEV_PASTA_APP_TESTE") {
        return Some(PathBuf::from(dir));
    }
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let padrao = local_app_data().map(|d| d.join("Programs").join(PASTA_APP));
    let no_lugar = padrao.is_some_and(|p| p.as_os_str().eq_ignore_ascii_case(dir.as_os_str()));
    (dir.join(EXE_LAUNCHER).is_file() && (no_lugar || dir.join("uninstall.exe").is_file())).then_some(dir)
}

fn pendente() -> Option<Pendente> {
    let t = crate::instalador::transacao_pendente(&pastas()?)?;
    Some(Pendente { versao_nova: t.versao_nova, versao_anterior: t.versao_anterior })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct App {
    pub pasta: String,
    pub versao: Option<String>,
    pub tem_plugin: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Jogo {
    /// `ets2` ou `ats`.
    pub tipo: &'static str,
    pub nome: &'static str,
    pub pasta: String,
    pub versao: Option<String>,
    pub testado: bool,
    /// `steam`, `instalado` ou `escolhido`.
    pub encontrado_por: &'static str,
    /// `ausente`, `igual` (ao do app instalado), `diferente`, `sem_referencia` (sem app para comparar) ou `erro`.
    pub plugin: &'static str,
    /// Outros apps de tela que disputam as telas do caminhão.
    pub conflitos: Vec<&'static str>,
}

fn tipo(kind: Kind) -> &'static str {
    match kind {
        Kind::Ets2 => "ets2",
        Kind::Ats => "ats",
    }
}

fn local_app_data() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
}

/// A pasta do app MaxDevMod (exista ou não). Em build de desenvolvimento, `MAXDEV_PASTA_APP_TESTE` a troca por
/// uma cópia, para testar atualizações sem tocar na instalação real.
pub fn pasta_app() -> Option<PathBuf> {
    #[cfg(debug_assertions)]
    if let Some(dir) = std::env::var_os("MAXDEV_PASTA_APP_TESTE") {
        return Some(PathBuf::from(dir));
    }
    local_app_data().map(|dir| dir.join(PASTA_APP))
}

/// O app instalado em `%LOCALAPPDATA%\<pasta>`, se o executável estiver lá.
fn app_em(dir: PathBuf) -> Option<App> {
    let exe = dir.join(EXE_APP);
    exe.is_file().then(|| App {
        pasta: crate::registro::sem_usuario(&dir),
        versao: crate::versao::do_arquivo(&exe),
        tem_plugin: plugin_em(&dir).is_some(),
    })
}

/// O executável do app, para abri-lo.
pub fn exe_do_app() -> Option<PathBuf> {
    let exe = pasta_app()?.join(EXE_APP);
    exe.is_file().then_some(exe)
}

/// O plugin numa pasta de programa: com o nome de agora (`maxdevmod.dll`) ou com o que a compilação e o app antigo
/// dão a ele (`westplay.dll`). É o mesmo arquivo; no jogo ele entra sempre com o nome de agora.
pub fn plugin_em(dir: &Path) -> Option<PathBuf> {
    [plugin::FILE_NAME, plugin::BUILT_FILE_NAME].into_iter().map(|nome| dir.join(nome)).find(|dll| dll.is_file())
}

/// O plugin de referência para dizer se o do jogo é "igual": o que vem ao lado do Launcher, senão o do app antigo.
fn plugin_do_app() -> Option<PathBuf> {
    let ao_lado = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.to_path_buf()));
    ao_lado.and_then(|dir| plugin_em(&dir)).or_else(|| plugin_em(&pasta_app()?))
}

/// Nome do arquivo do plugin quando o jogador escolhe não iniciá-lo junto com o jogo.
pub const PLUGIN_DESATIVADO: &str = "maxdevmod.dll.desativado";

pub fn jogo(game: &Game) -> Jogo {
    let desativado = game.plugins_dir().join(PLUGIN_DESATIVADO).is_file();
    let estado_plugin = match plugin_do_app() {
        None => {
            if [plugin::FILE_NAME, plugin::OLD_FILE_NAME].iter().any(|n| game.plugins_dir().join(n).is_file()) {
                "sem_referencia"
            } else if desativado {
                "desativado"
            } else {
                "ausente"
            }
        }
        Some(nosso) => match plugin::state(game, &nosso) {
            Ok(plugin::State::Missing) if desativado => "desativado",
            Ok(plugin::State::Missing) => "ausente",
            Ok(plugin::State::Current) => "igual",
            Ok(plugin::State::Different) => "diferente",
            Err(_) => "erro",
        },
    };
    Jogo {
        tipo: tipo(game.kind),
        nome: game.kind.name(),
        pasta: crate::registro::sem_usuario(&game.dir),
        versao: game.version.map(|v| v.to_string()),
        testado: game.tested(),
        encontrado_por: match game.found_by {
            FoundBy::Steam => "steam",
            FoundBy::Installed => "instalado",
            FoundBy::Chosen => "escolhido",
        },
        plugin: estado_plugin,
        conflitos: plugin::other_apps(game),
    }
}

pub fn situacao() -> Situacao {
    let jogos: Vec<Jogo> = game::find().iter().map(jogo).collect();
    let s = Situacao {
        launcher: env!("CARGO_PKG_VERSION").to_owned(),
        app: pasta_app().and_then(app_em),
        app_legado: local_app_data().and_then(|d| app_em(d.join(PASTA_APP_LEGADO))),
        transacao_pendente: pendente(),
        tem_chave: crate::confianca::chave_publica().is_some(),
        launcher_instalado: pasta_launcher().is_some(),
        app_aberto: app_aberto(),
        motor: "desligado",
        jogos,
        jogo_aberto: game::running_game().map(tipo),
        versoes_testadas: game::TESTED_VERSIONS,
    };
    crate::registro::linha(&format!(
        "deteccao: app={} legado={} jogos=[{}] aberto={:?}",
        s.app.as_ref().and_then(|a| a.versao.as_deref()).unwrap_or("-"),
        s.app_legado.as_ref().and_then(|a| a.versao.as_deref()).unwrap_or("-"),
        s.jogos
            .iter()
            .map(|j| format!("{} {} plugin={}", j.tipo, j.versao.as_deref().unwrap_or("?"), j.plugin))
            .collect::<Vec<_>>()
            .join("; "),
        s.jogo_aberto,
    ));
    s
}

/// A pasta escolhida pelo jogador, se for uma instalação do jogo.
pub fn reconhecer(dir: &Path) -> Option<Jogo> {
    Game::recognise(dir).map(|game| jogo(&game))
}

/// Ativa ou desativa o plugin (`maxdevmod.dll`) na pasta de plugins dos jogos encontrados, para o jogador escolher
/// explicitamente se o plugin inicia junto com o Euro Truck / ATS.
pub fn alternar_plugin_jogo(ativo: bool) -> Result<(), String> {
    if game::running_game().is_some() {
        return Err("Feche o jogo antes de ativar ou desativar o plugin.".into());
    }
    let jogos = game::find();
    if jogos.is_empty() {
        return Err("Nenhum jogo (ETS2/ATS) encontrado.".into());
    }
    let referencia = plugin_do_app();
    for g in &jogos {
        let dir = g.plugins_dir();
        let dll = dir.join(plugin::FILE_NAME);
        let off = dir.join(PLUGIN_DESATIVADO);
        let legado = dir.join(plugin::OLD_FILE_NAME);
        if ativo {
            if !dll.is_file() {
                if off.is_file() {
                    std::fs::rename(&off, &dll)
                        .map_err(|e| format!("Não deu para reativar o plugin em {}: {e}", g.kind.name()))?;
                } else if let Some(ref origem) = referencia {
                    std::fs::create_dir_all(&dir)
                        .map_err(|e| format!("Não deu para criar a pasta de plugins em {}: {e}", g.kind.name()))?;
                    std::fs::copy(origem, &dll)
                        .map_err(|e| format!("Não deu para copiar o plugin em {}: {e}", g.kind.name()))?;
                } else {
                    return Err("Não foi encontrado um arquivo do plugin para ativar.".into());
                }
            }
        } else {
            if dll.is_file() {
                if off.is_file() {
                    let _ = std::fs::remove_file(&off);
                }
                std::fs::rename(&dll, &off)
                    .map_err(|e| format!("Não deu para desativar o plugin em {}: {e}", g.kind.name()))?;
            }
            if legado.is_file() {
                let legado_off = dir.join("westplay.dll.desativado");
                if legado_off.is_file() {
                    let _ = std::fs::remove_file(&legado_off);
                }
                let _ = std::fs::rename(&legado, &legado_off);
            }
        }
    }
    crate::registro::linha(&format!(
        "plugin no jogo: {}",
        if ativo { "ativado (inicia com o jogo)" } else { "desativado (não inicia com o jogo)" }
    ));
    Ok(())
}

/// Se o MaxDevMod está aberto (o processo `westplay.exe`, de qualquer pasta).
pub fn app_aberto() -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
    };
    // SAFETY: uma foto dos processos do PC, fechada abaixo.
    let Ok(foto) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else { return false };
    let mut entrada = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
    let mut achou = false;
    // SAFETY: a foto está aberta; `entrada` é local, com o tamanho preenchido como a chamada exige.
    let mut mais = unsafe { Process32FirstW(foto, &mut entrada) }.is_ok();
    while mais {
        let fim = entrada.szExeFile.iter().position(|&c| c == 0).unwrap_or(entrada.szExeFile.len());
        if String::from_utf16_lossy(&entrada.szExeFile[..fim]).eq_ignore_ascii_case(EXE_APP) {
            achou = true;
            break;
        }
        // SAFETY: como acima.
        mais = unsafe { Process32NextW(foto, &mut entrada) }.is_ok();
    }
    // SAFETY: a foto é fechada uma vez, depois do último uso.
    unsafe {
        let _ = CloseHandle(foto);
    }
    achou
}
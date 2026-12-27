//! Desinstalar o MaxDevMod do PC inteiro, deixando o PC e os jogos como eram antes dele (dono, 30/11/2026: "tudo
//! que tiver a gente apaga").
//!
//! O que sai:
//! - o plugin (`westplay.dll`) de cada jogo encontrado;
//! - o mod de telas (`westplay.scs`) da pasta `mod` de cada jogo em Documentos, e a linha dele na lista de mods de
//!   cada perfil (pelo código que o app já usa, `westplay_setup::uninstall`, que confere o perfil antes de gravar);
//! - o console e o modo desenvolvedor do jogo (`g_console`, `g_developer`), que o Modo Personagem liga no
//!   `config.cfg`: voltam a desligados, o padrão do jogo;
//! - as pastas de dados: contas logadas (YouTube, YouTube Music, Spotify, TikTok, Apple Music), mapas (inclusive o
//!   Mapa Vivo), carteira, papéis de parede, volante, configurações, logs, frota, fretes, pessoas do Modo Personagem;
//! - o app (`%LOCALAPPDATA%\MaxDevMod`), pelo desinstalador dele (que também tira o atalho e a entrada do Windows).
//!
//! Primeiro [`plano`] diz o que existe e vai sair (só leitura); depois [`executar`] apaga. O jogo fechado e o app
//! fechado são conferidos por quem chama (`main.rs`), não aqui, para que os testes rodem em pastas de mentira.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::Serialize;
use westplay_setup::game::{FoundBy, Game, Kind};
use westplay_setup::{game_mod, places, plugin, profiles, uninstall};

/// Opções do jogo que o Modo Personagem liga, e como ficam desligadas.
const OPCOES_DESLIGADAS: [(&str, &str); 2] =
    [("g_developer", "uset g_developer \"0\""), ("g_console", "uset g_console \"0\"")];

/// Quanto tempo uma pasta presa (um navegador que acabou de fechar) é tentada de novo.
const PRESA_POR: Duration = Duration::from_secs(20);

/// Tudo o que o MaxDevMod pode ter deixado no PC.
pub struct Lugares {
    /// Os jogos encontrados (o plugin fica na pasta `bin\win_x64\plugins` de cada um).
    pub jogos: Vec<Game>,
    /// As pastas de cada jogo em Documentos (perfis, mods, `config.cfg`), com o tipo do jogo.
    pub documentos_jogos: Vec<(Kind, PathBuf)>,
    /// `Steam\userdata` (perfis no Steam Cloud).
    pub steam_userdata: Option<PathBuf>,
    /// Pastas de dados, com o que são.
    pub pastas: Vec<(&'static str, PathBuf)>,
    /// A pasta do app (com o `uninstall.exe` dele).
    pub programa: Option<PathBuf>,
    /// A pasta do próprio Launcher instalado (`ProgramsMaxDevMod`): só mostrada aqui; sai depois que ele fecha.
    pub launcher: Option<PathBuf>,
}

impl Lugares {
    /// Os lugares deste PC.
    pub fn deste_pc() -> Self {
        let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
        let roaming = places::roaming().or_else(|| std::env::var_os("APPDATA").map(PathBuf::from));
        let mut documentos_jogos = Vec::new();
        for documentos in places::documents_folders() {
            for tipo in Kind::ALL {
                let pasta = documentos.join(tipo.name());
                if pasta.is_dir() && !documentos_jogos.iter().any(|(_, p): &(Kind, PathBuf)| mesma(p, &pasta)) {
                    documentos_jogos.push((tipo, pasta));
                }
            }
        }
        let mut pastas: Vec<(&'static str, PathBuf)> = Vec::new();
        if let Some(local) = &local {
            pastas.push(("Contas logadas, mapas, carteira, papéis de parede e volante", local.join("app.westplay")));
            pastas.push(("Pessoas do Modo Personagem", local.join("WestPlay")));
        }
        if let Some(roaming) = &roaming {
            pastas.push(("Configurações e atalhos", roaming.join("app.westplay")));
        }
        // As mesmas, com os nomes novos (Etapa 6: copiadas das antigas, que continuam lá).
        if let (Some(local), Some(roaming)) = (&local, &roaming) {
            let novas = crate::dados::Raizes { roaming: roaming.clone(), local: local.clone() }.novas();
            pastas.push(("Contas logadas, mapas, carteira, papéis de parede e volante (nome novo)", novas.dados));
            pastas.push(("Configurações e atalhos (nome novo)", novas.config));
        }
        // Só a pasta Documentos do Windows (e a do perfil do usuário): é onde o app e o plugin a criam.
        let mut documentos: Vec<PathBuf> = places::documents().into_iter().collect();
        if let Some(home) = std::env::var_os("USERPROFILE") {
            documentos.push(PathBuf::from(home).join("Documents"));
        }
        for docs in documentos {
            // A pasta com o nome de agora e a do WestPlay (até a Etapa 7), que pode ter ficado.
            for nome in [westplay_setup::names::DOCUMENTS_FOLDER, westplay_setup::names::OLD_DOCUMENTS_FOLDER] {
                let pasta = docs.join(nome);
                if !pastas.iter().any(|(_, p)| mesma(p, &pasta)) {
                    pastas.push(("Logs, frota, fretes, mod de telas, Mapa Vivo e abrir com o jogo", pasta));
                }
            }
        }
        Self {
            jogos: westplay_setup::game::find(),
            documentos_jogos,
            steam_userdata: places::steam().map(|s| s.join("userdata")),
            pastas,
            programa: crate::deteccao::pasta_app(),
            launcher: pasta_programa_launcher(),
        }
    }
}

fn mesma(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy())
}

/// Uma coisa que vai sair, para a tela mostrar antes de confirmar.
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    /// `plugin`, `mod`, `perfis`, `opcoes`, `pasta` ou `programa`.
    pub tipo: &'static str,
    pub descricao: String,
    pub caminho: String,
    /// Tamanho em bytes (pastas e programa).
    pub bytes: Option<u64>,
}

/// O que existe e vai sair. Só lê.
pub fn plano(l: &Lugares) -> Vec<Item> {
    let mut itens = Vec::new();
    for jogo in &l.jogos {
        // O plugin com o nome de agora ou o do WestPlay (até a Etapa 7): o mesmo item, e sai do mesmo jeito.
        let Some(dll) = [plugin::FILE_NAME, plugin::OLD_FILE_NAME]
            .into_iter()
            .map(|nome| jogo.plugins_dir().join(nome))
            .find(|dll| dll.is_file())
        else {
            continue;
        };
        itens.push(Item {
            tipo: "plugin",
            descricao: format!("Plugin no {}", jogo.kind.name()),
            caminho: crate::registro::sem_usuario(&dll),
            bytes: std::fs::metadata(&dll).ok().map(|m| m.len()),
        });
    }
    for (tipo, docs) in &l.documentos_jogos {
        let scs = docs.join("mod").join(game_mod::OLD_FILE_NAME);
        if scs.is_file() {
            itens.push(Item {
                tipo: "mod",
                descricao: format!("Mod de telas na pasta de mods do {}", tipo.name()),
                caminho: crate::registro::sem_usuario(&scs),
                bytes: std::fs::metadata(&scs).ok().map(|m| m.len()),
            });
        }
        let perfis = perfis_com_o_mod(*tipo, docs, l.steam_userdata.as_deref());
        if !perfis.is_empty() {
            itens.push(Item {
                tipo: "perfis",
                descricao: format!(
                    "{} {} do {} com o MaxDevMod na lista de mods (só essa linha sai; o perfil e os saves ficam)",
                    perfis.len(),
                    if perfis.len() == 1 { "perfil" } else { "perfis" },
                    tipo.name()
                ),
                caminho: crate::registro::sem_usuario(docs),
                bytes: None,
            });
        }
        let cfg = docs.join("config.cfg");
        if std::fs::read_to_string(&cfg).is_ok_and(|t| desligadas(&t).is_some()) {
            itens.push(Item {
                tipo: "opcoes",
                descricao: format!("Console e modo desenvolvedor do {} voltam a desligados", tipo.name()),
                caminho: crate::registro::sem_usuario(&cfg),
                bytes: None,
            });
        }
    }
    for (descricao, pasta) in &l.pastas {
        if pasta.exists() {
            itens.push(Item {
                tipo: "pasta",
                descricao: (*descricao).to_owned(),
                caminho: crate::registro::sem_usuario(pasta),
                bytes: Some(alvos(pasta).iter().map(|alvo| tamanho(alvo)).sum()),
            });
        }
    }
    if let Some(programa) = l.programa.as_ref().filter(|p| p.exists()) {
        itens.push(Item {
            tipo: "programa",
            descricao: "O programa MaxDevMod (atalhos e entrada em Aplicativos instalados)".into(),
            caminho: crate::registro::sem_usuario(programa),
            bytes: Some(tamanho(programa)),
        });
    }
    if let Some(launcher) = l.launcher.as_ref().filter(|p| p.exists()) {
        itens.push(Item {
            tipo: "programa",
            descricao: "O próprio MaxDevMod Launcher e os atalhos dele (apagados quando ele fechar)".into(),
            caminho: crate::registro::sem_usuario(launcher),
            bytes: Some(tamanho(launcher)),
        });
    }
    itens
}

/// Os `profile.sii` deste jogo que listam o mod do MaxDevMod.
fn perfis_com_o_mod(tipo: Kind, docs: &Path, userdata: Option<&Path>) -> Vec<PathBuf> {
    let jogo = Game { kind: tipo, dir: PathBuf::new(), found_by: FoundBy::Chosen, version: None, dlcs: Vec::new() };
    profiles::find(docs, userdata, Some(&jogo))
        .into_iter()
        .map(|p| p.dir.join("profile.sii"))
        .filter(|arquivo| {
            std::fs::read(arquivo).is_ok_and(|dados| {
                matches!(westplay_mapdata::save::without_mods(&dados, uninstall::is_westplay), Ok(Some(_)))
            })
        })
        .collect()
}

/// O `config.cfg` com o console e o modo desenvolvedor desligados, se algum estiver ligado.
fn desligadas(texto: &str) -> Option<String> {
    let mut mudou = false;
    let linhas: String = texto
        .split_inclusive('\n')
        .map(|linha| {
            let conteudo = linha.trim_end_matches(['\r', '\n']);
            let fim = &linha[conteudo.len()..];
            let mut palavras = conteudo.split_whitespace();
            if palavras.next() == Some("uset")
                && let Some(nome) = palavras.next()
                && let Some((_, desligada)) = OPCOES_DESLIGADAS.iter().find(|(o, _)| *o == nome)
                && conteudo.trim() != *desligada
            {
                mudou = true;
                return format!("{desligada}{fim}");
            }
            linha.to_owned()
        })
        .collect();
    mudou.then_some(linhas)
}

/// Bytes de um arquivo ou de uma pasta inteira.
fn tamanho(caminho: &Path) -> u64 {
    let Ok(meta) = std::fs::symlink_metadata(caminho) else { return 0 };
    if !meta.is_dir() {
        return meta.len();
    }
    std::fs::read_dir(caminho).into_iter().flatten().flatten().map(|e| tamanho(&e.path())).sum()
}

/// Como terminou.
#[derive(Serialize, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Relatorio {
    /// O que saiu.
    pub feitos: Vec<String>,
    /// O que não saiu, e por quê.
    pub falhas: Vec<String>,
    /// Plugins que precisam de permissão de administrador (o Windows pergunta) para sair.
    pub precisa_admin: Vec<String>,
}

/// Apaga tudo de [`plano`]. Com `admin`, pede ao Windows permissão para tirar o plugin de uma pasta protegida
/// (Arquivos de Programas). O jogo e o app já têm de estar fechados.
pub fn executar(l: &Lugares, admin: bool) -> Relatorio {
    let mut r = Relatorio::default();
    for jogo in &l.jogos {
        let tem = [plugin::FILE_NAME, plugin::OLD_FILE_NAME].iter().any(|nome| jogo.plugins_dir().join(nome).is_file());
        if !tem {
            continue;
        }
        let nome = format!("plugin do {}", jogo.kind.name());
        let tirado = if admin { plugin::uninstall_as_administrator(jogo) } else { plugin::uninstall(jogo) };
        match tirado {
            Ok(()) => r.feitos.push(nome),
            Err(plugin::InstallError::NeedsAdministrator) => r.precisa_admin.push(nome),
            Err(plugin::InstallError::InUse) => r.falhas.push(format!("{nome}: o jogo ainda está usando")),
            Err(plugin::InstallError::Declined) => r.falhas.push(format!("{nome}: permissão negada no Windows")),
            Err(plugin::InstallError::Io(e)) => r.falhas.push(format!("{nome}: {e}")),
        }
    }
    for (tipo, docs) in &l.documentos_jogos {
        match uninstall::remove_mod(docs) {
            Ok(()) => {}
            Err(e) => r.falhas.push(format!("mod do {}: {e}", tipo.name())),
        }
        for perfil in perfis_com_o_mod(*tipo, docs, l.steam_userdata.as_deref()) {
            match uninstall::remove_from_profile(&perfil) {
                Ok(_) => r.feitos.push(format!("perfil {}", nome_do_perfil(&perfil))),
                Err(e) => r.falhas.push(format!("perfil {}: {e}", nome_do_perfil(&perfil))),
            }
        }
        let cfg = docs.join("config.cfg");
        if let Ok(texto) = std::fs::read_to_string(&cfg)
            && let Some(novo) = desligadas(&texto)
        {
            match std::fs::write(&cfg, novo) {
                Ok(()) => r.feitos.push(format!("opções do {}", tipo.name())),
                Err(e) => r.falhas.push(format!("opções do {}: {e}", tipo.name())),
            }
        }
    }
    let ate = Instant::now() + PRESA_POR;
    for (_, pasta) in &l.pastas {
        for alvo in alvos(pasta) {
            if alvo.exists() {
                match apagar(&alvo, ate) {
                    Ok(()) => r.feitos.push(crate::registro::sem_usuario(&alvo)),
                    Err(e) => r.falhas.push(format!("{}: {e}", crate::registro::sem_usuario(&alvo))),
                }
            }
        }
    }
    if let Some(programa) = l.programa.as_ref().filter(|p| p.exists()) {
        rodar_desinstalador(programa);
        match apagar(programa, Instant::now() + PRESA_POR) {
            Ok(()) => r.feitos.push(crate::registro::sem_usuario(programa)),
            Err(e) => r.falhas.push(format!("{}: {e}", crate::registro::sem_usuario(programa))),
        }
    }
    r
}

fn nome_do_perfil(arquivo: &Path) -> String {
    arquivo.parent().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Roda o desinstalador do app em silêncio, na pasta dele (`_?=`: senão o NSIS passa o trabalho para uma cópia e
/// volta na hora), e espera. Ele tira o atalho e a entrada em "Aplicativos instalados".
fn rodar_desinstalador(programa: &Path) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let exe = programa.join("uninstall.exe");
    if !exe.is_file() {
        return;
    }
    // Um argumento só, sem aspas: o NSIS lê `_?=` até o fim (o nome do usuário pode ter espaço).
    let _ = std::process::Command::new(&exe)
        .raw_arg(format!("/S _?={}", programa.display()))
        .creation_flags(CREATE_NO_WINDOW)
        .status();
}

/// O que sai de uma das `pastas`: ela inteira, menos a `Documentos\MaxDevMod`, de onde saem só os arquivos do
/// MaxDevMod quando há outras coisas nela (no PC do dono, o código do projeto: decisão dele, 01/12/2026).
fn alvos(pasta: &Path) -> Vec<PathBuf> {
    if pasta.file_name().is_some_and(|nome| nome.eq_ignore_ascii_case(westplay_setup::names::DOCUMENTS_FOLDER)) {
        westplay_setup::uninstall::documents_removal(pasta)
    } else {
        vec![pasta.to_path_buf()]
    }
}

/// Apaga um arquivo ou uma pasta, tentando de novo enquanto estiver preso, até `ate`.
fn apagar(caminho: &Path, ate: Instant) -> std::io::Result<()> {
    loop {
        let feito =
            if caminho.is_dir() { std::fs::remove_dir_all(caminho) } else { std::fs::remove_file(caminho) };
        match feito {
            Ok(()) => return Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) if Instant::now() >= ate => return Err(e),
            Err(_) => std::thread::sleep(Duration::from_millis(300)),
        }
    }
}

/// Fecha o app (`westplay.exe` e os navegadores dele) e espera ele sair (até 15 s). Se ele não estava aberto, nada.
pub fn fechar_app() -> bool {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    if !crate::deteccao::app_aberto() {
        return true;
    }
    let _ = std::process::Command::new("taskkill")
        .args(["/F", "/T", "/IM", crate::deteccao::EXE_APP])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    let ate = Instant::now() + Duration::from_secs(15);
    while crate::deteccao::app_aberto() {
        if Instant::now() >= ate {
            return false;
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    // Os navegadores do app largam os arquivos um pouco depois do processo sair.
    std::thread::sleep(Duration::from_secs(1));
    true
}

/// A pasta onde o Launcher é instalado (`%LOCALAPPDATA%\Programs\MaxDevMod`), com o motor, as páginas da cabine e o
/// plugin ao lado dele.
pub fn pasta_programa_launcher() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Programs").join("MaxDevMod"))
}

/// Os atalhos do Launcher (Menu Iniciar e Área de Trabalho).
pub fn atalhos_launcher() -> Vec<PathBuf> {
    let mut atalhos = Vec::new();
    if let Some(roaming) = std::env::var_os("APPDATA") {
        atalhos.push(PathBuf::from(roaming).join(r"Microsoft\Windows\Start Menu\Programs\MaxDevMod Launcher.lnk"));
    }
    if let Some(home) = std::env::var_os("USERPROFILE") {
        atalhos.push(PathBuf::from(home).join(r"Desktop\MaxDevMod Launcher.lnk"));
    }
    atalhos
}

/// Já na hora (sem esperar o "Fechar o Launcher"): as preferências e a marca das boas-vindas do Launcher saem, para a
/// próxima instalação começar do zero mesmo se a janela for fechada pelo X (dono 2026-12-09: depois de desinstalar
/// e instalar de novo, as boas-vindas não apareceram, porque a pasta de dados tinha ficado).
pub fn esquecer_launcher() {
    let Some(dados) = crate::pasta_dados() else { return };
    for nome in ["boas-vindas.txt", "config.json", crate::copia_config::VISTOS] {
        let _ = std::fs::remove_file(dados.join(nome));
    }
    let _ = std::fs::write(dados.join("desinstalado.txt"), "");
}

/// Depois que o Launcher fechar: apaga a pasta de dados dele (registro, backups de atualização) e, se ele estiver
/// instalado em `Programs\MaxDevMod`, também essa pasta (com o próprio `.exe`, pelo desinstalador dele quando há
/// um) e os atalhos. Um passo sem janela espera 3 s e apaga. Rodando de outro lugar (uma pasta de compilação), o
/// `.exe` fica onde está.
pub fn apagar_dados_do_launcher_ao_sair() {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let Some(dados) = crate::pasta_dados() else { return };
    let mut passos = format!("ping -n 4 127.0.0.1 >nul & rmdir /s /q \"{}\"", dados.display());
    let exe_dir = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.to_path_buf()));
    if let (Some(programa), Some(exe_dir)) = (pasta_programa_launcher(), exe_dir)
        && mesma(&programa, &exe_dir)
    {
        // Instalado pelo instalador próprio (Etapa 8): o desinstalador dele tira também a entrada em "Aplicativos
        // instalados". Na pasta dele (`_?=`) e esperado, para a pasta só sair depois.
        let desinstalador = programa.join("uninstall.exe");
        if desinstalador.is_file() {
            passos.push_str(&format!(
                " & start \"\" /wait \"{}\" /S _?={}",
                desinstalador.display(),
                programa.display()
            ));
        }
        passos.push_str(&format!(" & rmdir /s /q \"{}\"", programa.display()));
        for atalho in atalhos_launcher() {
            passos.push_str(&format!(" & del /f /q \"{}\"", atalho.display()));
        }
    }
    let _ = std::process::Command::new("cmd.exe").raw_arg(format!("/C {passos}")).creation_flags(CREATE_NO_WINDOW).spawn();
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Só lê: mostra o que sairia deste PC (`cargo test -p maxdev-launcher --lib plano_deste_pc -- --ignored --nocapture`).
    #[test]
    #[ignore = "lê o PC de verdade"]
    fn plano_deste_pc() {
        for item in plano(&Lugares::deste_pc()) {
            println!("{:<9} {:>10} {} | {}", item.tipo, item.bytes.map(|b| b / 1_048_576).map(|m| format!("{m} MB")).unwrap_or_default(), item.descricao, item.caminho);
        }
    }

    #[test]
    fn desliga_console_e_desenvolvedor_e_mantem_o_resto() {
        let antes = "uset a \"1\"\r\nuset g_developer \"1\"\r\nuset g_console \"1\"\r\nuset b \"2\"\r\n";
        let depois = desligadas(antes).unwrap();
        assert_eq!(depois, "uset a \"1\"\r\nuset g_developer \"0\"\r\nuset g_console \"0\"\r\nuset b \"2\"\r\n");
        assert_eq!(desligadas(&depois), None);
        assert_eq!(desligadas("uset a \"1\"\n"), None);
    }

    /// Um PC de mentira: tudo o que o MaxDevMod deixa, mais coisas do jogo e do jogador que têm de ficar.
    #[test]
    fn apaga_tudo_do_maxdevmod_e_nada_do_jogo() {
        let tmp = tempfile::tempdir().unwrap();
        let raiz = tmp.path();
        let escrever = |p: &Path, t: &str| {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, t).unwrap();
        };
        let jogo_dir = raiz.join("steam").join("American Truck Simulator");
        let plugins = jogo_dir.join("bin").join("win_x64").join("plugins");
        escrever(&plugins.join(plugin::FILE_NAME), "nosso plugin");
        escrever(&plugins.join("outro.dll"), "plugin de outra pessoa");
        escrever(&jogo_dir.join("base.scs"), "jogo");
        let docs = raiz.join("Documents").join("American Truck Simulator");
        escrever(&docs.join("mod").join(game_mod::OLD_FILE_NAME), "nosso mod");
        escrever(&docs.join("mod").join("mapa.scs"), "mod do jogador");
        escrever(&docs.join("config.cfg"), "uset g_developer \"1\"\nuset r_fullscreen \"1\"\n");
        let dados = raiz.join("Local").join("app.westplay");
        escrever(&dados.join("webview2-spotify").join("Cookies"), "login");
        escrever(&dados.join("maps").join("eldorado").join("mapa-vivo.txt"), "mapa");
        let docs_westplay = raiz.join("Documents").join("WestPlay");
        escrever(&docs_westplay.join("auto_launch.txt"), "C:\\x\\westplay.exe");
        let programa = raiz.join("Local").join("MaxDevMod");
        escrever(&programa.join("westplay.exe"), "app");

        let l = Lugares {
            jogos: vec![Game {
                kind: Kind::Ats,
                dir: jogo_dir.clone(),
                found_by: FoundBy::Chosen,
                version: None,
                dlcs: Vec::new(),
            }],
            documentos_jogos: vec![(Kind::Ats, docs.clone())],
            steam_userdata: None,
            pastas: vec![("dados", dados.clone()), ("documentos", docs_westplay.clone())],
            programa: Some(programa.clone()),
            launcher: None,
        };
        let tipos: Vec<&str> = plano(&l).iter().map(|i| i.tipo).collect();
        assert_eq!(tipos, ["plugin", "mod", "opcoes", "pasta", "pasta", "programa"]);

        let r = executar(&l, false);
        assert!(r.falhas.is_empty(), "{:?}", r.falhas);
        assert!(r.precisa_admin.is_empty());
        assert!(!plugins.join(plugin::FILE_NAME).exists());
        assert!(!docs.join("mod").join(game_mod::OLD_FILE_NAME).exists());
        assert!(!dados.exists() && !docs_westplay.exists() && !programa.exists());
        // O que não é do MaxDevMod fica.
        assert!(plugins.join("outro.dll").exists());
        assert!(jogo_dir.join("base.scs").exists());
        assert!(docs.join("mod").join("mapa.scs").exists());
        assert_eq!(
            std::fs::read_to_string(docs.join("config.cfg")).unwrap(),
            "uset g_developer \"0\"\nuset r_fullscreen \"1\"\n"
        );
        // Desinstalar de novo não acha mais nada.
        assert!(plano(&l).is_empty());
    }
}

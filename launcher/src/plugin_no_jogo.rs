//! O plugin dentro do jogo acompanha o Launcher: depois de uma atualização, o que ficou de uma versão anterior é trocado
//! sozinho pelo que vem com este Launcher, com o jogo fechado (dono 2026-12-27: num PC o Launcher estava na 0.5.8 e o jogo
//! ainda carregava o plugin da 0.5.6, que não conhece o personagem novo).
//!
//! Só troca o que já está lá e é outro (`State::Different`): num jogo sem o plugin, ou com ele desativado pelo jogador,
//! nada muda. Uma pasta protegida não abre o aviso do Windows sozinha: a Visão geral mostra o botão.

use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

use westplay_setup::game::{self, Game};
use westplay_setup::plugin::{self, InstallError, State};

use crate::registro;

#[derive(Debug, PartialEq, Eq)]
pub enum Resultado {
    /// Nada a trocar.
    EmDia,
    /// Trocado em pelo menos um jogo, e nenhum ficou para trás.
    Trocado,
    /// O jogo está aberto (ou ainda segura o arquivo): de novo quando ele fechar.
    JogoAberto,
    /// A pasta do jogo pede permissão de administrador.
    PrecisaPermissao,
    Falhou,
}

/// De quanto em quanto tempo [`quando_o_jogo_fechar`] olha se o jogo fechou.
const OLHAR: Duration = Duration::from_secs(5);

/// Uma troca por vez.
static TROCANDO: Mutex<()> = Mutex::new(());

/// Troca o plugin antigo de cada jogo pelo deste Launcher. Só no Launcher instalado: um executável de desenvolvimento
/// não mexe no jogo.
pub fn trocar() -> Resultado {
    if cfg!(debug_assertions) {
        return Resultado::EmDia;
    }
    let Some(nosso) = crate::deteccao::pasta_launcher().and_then(|dir| crate::deteccao::plugin_em(&dir)) else {
        return Resultado::EmDia;
    };
    let _uma = TROCANDO.lock().unwrap_or_else(|e| e.into_inner());
    if game::running_game().is_some() {
        return Resultado::JogoAberto;
    }
    trocar_em(&game::find(), &nosso)
}

fn trocar_em(jogos: &[Game], nosso: &Path) -> Resultado {
    let mut resultado = Resultado::EmDia;
    for jogo in jogos {
        if !matches!(plugin::state(jogo, nosso), Ok(State::Different)) {
            continue;
        }
        let nome = jogo.kind.name();
        let deste = match plugin::install(jogo, nosso) {
            Ok(_) => {
                registro::linha(&format!("plugin do {nome}: era de outra versão; trocado pelo deste Launcher"));
                Resultado::Trocado
            }
            Err(InstallError::InUse) => Resultado::JogoAberto,
            Err(InstallError::NeedsAdministrator | InstallError::Declined) => {
                registro::linha(&format!("plugin do {nome}: é de outra versão; trocar precisa de permissão"));
                Resultado::PrecisaPermissao
            }
            Err(InstallError::Io(e)) => {
                registro::linha(&format!("plugin do {nome}: é de outra versão e não deu para trocar: {e}"));
                Resultado::Falhou
            }
        };
        // Um jogo que ficou para trás vale mais que um trocado.
        if matches!(resultado, Resultado::EmDia | Resultado::Trocado) {
            resultado = deste;
        }
    }
    resultado
}

/// Troca agora ou, com o jogo aberto, assim que ele fechar; `ao_terminar` depois, para a tela se atualizar.
pub fn quando_o_jogo_fechar(ao_terminar: impl FnOnce() + Send + 'static) {
    let esperar = move || {
        loop {
            match trocar() {
                Resultado::JogoAberto => std::thread::sleep(OLHAR),
                Resultado::EmDia => return,
                _ => return ao_terminar(),
            }
        }
    };
    if let Err(e) = std::thread::Builder::new().name("plugin-no-jogo".into()).spawn(esperar) {
        registro::linha(&format!("plugin: não deu para conferir o do jogo: {e}"));
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::path::PathBuf;
    use westplay_setup::game::{FoundBy, Kind};

    fn pasta(nome: &str) -> PathBuf {
        let raiz = std::env::temp_dir().join(format!("maxdev-plugin-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        std::fs::create_dir_all(&raiz).unwrap();
        std::fs::write(raiz.join("nosso.dll"), b"versao nova").unwrap();
        raiz
    }

    /// Um jogo com `dentro` como plugin (ou sem nenhum).
    fn jogo(raiz: &Path, kind: Kind, dentro: Option<&[u8]>) -> Game {
        let g = Game { kind, dir: raiz.join(kind.name()), found_by: FoundBy::Chosen, version: None, dlcs: vec![] };
        std::fs::create_dir_all(g.plugins_dir()).unwrap();
        if let Some(bytes) = dentro {
            std::fs::write(g.plugins_dir().join(plugin::FILE_NAME), bytes).unwrap();
        }
        g
    }

    #[test]
    fn troca_o_plugin_de_outra_versao_e_so_ele() {
        let raiz = pasta("troca");
        let nosso = raiz.join("nosso.dll");
        let jogos = [jogo(&raiz, Kind::Ets2, Some(b"versao antiga")), jogo(&raiz, Kind::Ats, None)];
        assert_eq!(trocar_em(&jogos, &nosso), Resultado::Trocado);
        assert_eq!(std::fs::read(jogos[0].plugins_dir().join(plugin::FILE_NAME)).unwrap(), b"versao nova");
        // O jogo sem o plugin continua sem ele, e na segunda vez não há o que trocar.
        assert!(!jogos[1].plugins_dir().join(plugin::FILE_NAME).exists());
        assert_eq!(trocar_em(&jogos, &nosso), Resultado::EmDia);
        let _ = std::fs::remove_dir_all(raiz);
    }

    #[test]
    fn deixa_como_esta_o_plugin_desativado_pelo_jogador() {
        let raiz = pasta("desativado");
        let g = jogo(&raiz, Kind::Ets2, None);
        let desativado = g.plugins_dir().join(crate::deteccao::PLUGIN_DESATIVADO);
        std::fs::write(&desativado, b"versao antiga").unwrap();
        assert_eq!(trocar_em(std::slice::from_ref(&g), &raiz.join("nosso.dll")), Resultado::EmDia);
        assert!(desativado.is_file() && !g.plugins_dir().join(plugin::FILE_NAME).exists());
        let _ = std::fs::remove_dir_all(raiz);
    }

    #[test]
    fn espera_enquanto_o_jogo_segura_o_arquivo() {
        use std::os::windows::fs::OpenOptionsExt;
        let raiz = pasta("em-uso");
        let nosso = raiz.join("nosso.dll");
        let g = [jogo(&raiz, Kind::Ets2, Some(b"versao antiga"))];
        let dll = g[0].plugins_dir().join(plugin::FILE_NAME);
        // Aberto por outro, que só deixa ler.
        let preso = std::fs::OpenOptions::new().read(true).share_mode(1).open(&dll).unwrap();
        assert_eq!(trocar_em(&g, &nosso), Resultado::JogoAberto);
        assert_eq!(std::fs::read(&dll).unwrap(), b"versao antiga");
        drop(preso);
        assert_eq!(trocar_em(&g, &nosso), Resultado::Trocado);
        let _ = std::fs::remove_dir_all(raiz);
    }
}

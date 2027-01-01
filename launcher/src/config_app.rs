//! As configurações do MaxDevMod, ajustadas pelo Launcher antes de entrar no jogo: abrir e fechar junto com o jogo,
//! teclas e atalhos, Modo Personagem e os recursos que só se ligam ou desligam.
//!
//! Lidas e gravadas pelo **mesmo código do app** (`westplay_host::settings`): mesmo arquivo
//! (`%APPDATA%\app.westplay\settings.json`), mesmo formato, mesmas correções de valores fora do lugar. O Launcher
//! só muda as opções da lista [`PERMITIDAS`]: as que o app aplica sozinho ao abrir. As que mexem em arquivos do
//! jogo quando mudam (suspensão baixa, faróis, resolução e divisão da tela) ficam na janela do próprio app, que
//! sabe aplicá-las. Gravar só com o MaxDevMod fechado (aberto, ele regravaria as dele por cima).

use std::path::{Path, PathBuf};

use serde_json::Value;
use westplay_host::settings::{Settings, SettingsFile};

/// O que o Launcher pode mudar, como caminhos no JSON das configurações.
pub const PERMITIDAS: &[&str] = &[
    "/launchWithGame",
    "/look/intro",
    "/interaction/key",
    "/interaction/mode",
    "/interaction/sensitivity",
    "/keybinds/volumeUp",
    "/keybinds/volumeDown",
    "/keybinds/playPause",
    "/keybinds/phone",
    "/keybinds/character",
    "/keybinds/hints",
    "/keybinds/roughRoad",
    "/keybinds/backpack",
    "/keybinds/needs",
    "/keybinds/shop",
    "/keybinds/pump",
    "/keybinds/hotel",
    "/keybinds/quick1",
    "/keybinds/quick2",
    "/keybinds/quick3",
    "/keybinds/quick4",
    "/character/enabled",
    "/character/key",
    "/character/cameraKey",
    "/character/gestureKey",
    "/character/hints",
    "/character/outfit",
    "/character/seats",
    "/character/seatBubble",
    "/character/seatKey",
    "/character/bed",
    "/character/bedBack",
    "/character/passengerDoor",
    "/character/seatsWhileMoving",
    "/cursorSize",
    "/brakeFade",
    "/brakeSmoke",
    "/brakeHud",
    "/policeInspection",
    "/rainDropsDryS",
    "/gearHud/enabled",
    "/suspensionAuto",
    "/needs/drunk",
    "/hintsItems/getOut",
    "/hintsItems/screen",
    "/hintsItems/phone",
    "/hintsItems/character",
    "/hintsItems/backpack",
    "/hintsItems/hideBar",
    "/hintsItems/camera",
    "/hintsItems/place",
    "/hintsItems/size",
    "/cabSpeakers",
    "/voice/pushToTalk",
    "/voice/key",
    "/voice/pad",
    "/multiplayer/enabled",
    "/multiplayer/voiceVolume",
    "/multiplayer/voiceCard",
    "/multiplayer/nameTags",
    "/multiplayer/nearest",
    "/multiplayer/room",
    "/multiplayer/roomPassword",
];

/// O que só o modo administrador muda (comando `admin_sondas`, com a senha conferida no Rust): as chaves das sondas e
/// diagnósticos do plugin (`westplay_shared::probes`), todas desligadas por padrão (dono, 09/12/2026).
pub const SO_ADMIN: &[&str] = &["/probes"];

/// As configurações como JSON (o mesmo que o app grava), para a tela.
pub fn ler(dir: &Path) -> Value {
    serde_json::to_value(SettingsFile::in_dir(dir).load()).unwrap_or(Value::Null)
}

/// Aplica `mudancas` (um JSON com o mesmo formato) só nas opções [`PERMITIDAS`], passa tudo pelas correções do
/// app e grava. Devolve como ficou.
pub fn salvar(dir: &Path, mudancas: &Value) -> std::io::Result<Value> {
    salvar_em(dir, mudancas, PERMITIDAS)
}

/// [`salvar`], só nas opções de `caminhos` ([`PERMITIDAS`] ou [`SO_ADMIN`]).
pub fn salvar_em(dir: &Path, mudancas: &Value, caminhos: &[&str]) -> std::io::Result<Value> {
    let arquivo = SettingsFile::in_dir(dir);
    let config = mesclar_em(&arquivo.load(), mudancas, caminhos)?;
    arquivo.save(&config)?;
    serde_json::to_value(&config).map_err(std::io::Error::other)
}

/// `atual` com `mudancas` aplicadas só nas opções [`PERMITIDAS`], passadas pelas correções do app. Serve tanto para o
/// arquivo (MaxDevMod fechado) quanto para o motor ligado dentro do Launcher, que aplica na hora.
pub fn mesclar(atual: &Settings, mudancas: &Value) -> std::io::Result<Settings> {
    mesclar_em(atual, mudancas, PERMITIDAS)
}

/// [`mesclar`], só nas opções de `caminhos`.
pub fn mesclar_em(atual: &Settings, mudancas: &Value, caminhos: &[&str]) -> std::io::Result<Settings> {
    let mut atual = serde_json::to_value(atual).map_err(std::io::Error::other)?;
    for caminho in caminhos {
        if let Some(novo) = mudancas.pointer(caminho)
            && let Some(lugar) = atual.pointer_mut(caminho)
        {
            *lugar = novo.clone();
        }
    }
    // As mesmas regras do app: valor que não cabe volta ao padrão daquela opção, número fora da faixa é ajustado.
    serde_json::from_value(atual).map_err(std::io::Error::other)
}

/// `Documentos\MaxDevMod\auto_launch.txt`: o plugin do jogo lê este arquivo para abrir o MaxDevMod quando o jogo
/// abre (o mesmo que o app faz ao salvar). Com a opção desligada, o arquivo sai.
pub fn sincronizar_abrir_com_jogo(ligado: bool, exe_app: &Path) -> std::io::Result<()> {
    let Some(pasta) = westplay_setup::places::maxdevmod_documents() else { return Ok(()) };
    marcar_em(&pasta, ligado, exe_app)
}

fn marcar_em(dir: &Path, ligado: bool, exe_app: &Path) -> std::io::Result<()> {
    let marca = dir.join("auto_launch.txt");
    if ligado {
        std::fs::create_dir_all(dir)?;
        std::fs::write(marca, exe_app.to_string_lossy().as_bytes())
    } else {
        match std::fs::remove_file(marca) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }
}

/// A pasta das configurações do app.
pub fn pasta() -> Option<PathBuf> {
    crate::papel::pasta_config_app()
}

#[cfg(test)]
mod testes {
    use super::*;
    use serde_json::json;

    #[test]
    fn muda_so_o_permitido_e_mantem_o_resto() {
        let tmp = tempfile::tempdir().unwrap();
        let arquivo = SettingsFile::in_dir(tmp.path());
        let mut config = arquivo.load();
        config.look.wallpaper = Some("custom:Serra".into());
        arquivo.save(&config).unwrap();

        let salvo = salvar(
            tmp.path(),
            &json!({
                "launchWithGame": false,
                "interaction": { "key": 0x12, "mode": "toggle" },
                "keybinds": { "phone": { "key": 0x75, "withInteractionKey": false } },
                "character": { "key": 0x76 },
                "brakeSmoke": false,
                // Fora da lista: ignorados.
                "look": { "wallpaper": "plain" },
                "suspensionLowFront": "normal"
            }),
        )
        .unwrap();
        assert_eq!(salvo["launchWithGame"], json!(false));
        assert_eq!(salvo["interaction"]["key"], json!(0x12));
        assert_eq!(salvo["interaction"]["mode"], json!("toggle"));
        assert_eq!(salvo["keybinds"]["phone"], json!({ "key": 0x75, "withInteractionKey": false }));
        assert_eq!(salvo["character"]["key"], json!(0x76));
        assert_eq!(salvo["brakeSmoke"], json!(false));
        assert_eq!(salvo["look"]["wallpaper"], json!("custom:Serra"), "papel não muda por aqui");
        assert_eq!(salvo["suspensionLowFront"], config_padrao()["suspensionLowFront"], "suspensão não muda por aqui");
        // E o arquivo, lido pelo app, diz o mesmo.
        assert_eq!(ler(tmp.path()), salvo);
    }

    #[test]
    fn o_botao_do_volante_para_falar_e_posto_e_tirado() {
        let tmp = tempfile::tempdir().unwrap();
        let botao = json!({ "button": 0x0100_0004u32, "device": 0xc24f_046du32 });
        let salvo = salvar(tmp.path(), &json!({ "voice": { "pad": botao } })).unwrap();
        assert_eq!(salvo["voice"]["pad"], botao);
        let salvo = salvar(tmp.path(), &json!({ "voice": { "pad": null } })).unwrap();
        assert_eq!(salvo["voice"]["pad"], Value::Null);
        assert_eq!(ler(tmp.path())["voice"]["key"], json!(0x14), "a tecla fica");
    }

    #[test]
    fn as_sondas_so_mudam_pelo_modo_administrador() {
        let tmp = tempfile::tempdir().unwrap();
        // Pela tela comum (as PERMITIDAS), nada: a sonda continua desligada.
        let salvo = salvar(tmp.path(), &json!({ "probes": 0x8000_0001u32 })).unwrap();
        assert_eq!(salvo["probes"], 0);
        // Pelo comando do administrador (SO_ADMIN), vale.
        let salvo = salvar_em(tmp.path(), &json!({ "probes": 0x8000_0001u32 }), SO_ADMIN).unwrap();
        assert_eq!(salvo["probes"], 0x8000_0001u32);
        assert_eq!(ler(tmp.path())["probes"], 0x8000_0001u32);
        // E o administrador não muda outra coisa.
        let salvo = salvar_em(tmp.path(), &json!({ "launchWithGame": true }), SO_ADMIN).unwrap();
        assert_eq!(salvo["launchWithGame"], false);
    }

    #[test]
    fn o_botao_do_volante_de_um_atalho_vai_junto_e_sai_quando_tirado() {
        let tmp = tempfile::tempdir().unwrap();
        let botao = json!({ "button": 0x0100_0004, "device": 0xc24_046d });
        let salvo = salvar(
            tmp.path(),
            &json!({ "keybinds": { "phone": { "key": 0x75, "withInteractionKey": false, "pad": botao } } }),
        )
        .unwrap();
        assert_eq!(salvo["keybinds"]["phone"]["pad"], botao);
        assert_eq!(ler(tmp.path())["keybinds"]["phone"]["pad"], botao);
        // Sem o botão: tirado.
        let salvo =
            salvar(tmp.path(), &json!({ "keybinds": { "phone": { "key": 0x75, "withInteractionKey": false } } }))
                .unwrap();
        assert_eq!(salvo["keybinds"]["phone"], json!({ "key": 0x75, "withInteractionKey": false }));
    }

    #[test]
    fn valor_que_nao_cabe_e_corrigido_pelas_regras_do_app() {
        let tmp = tempfile::tempdir().unwrap();
        let salvo = salvar(tmp.path(), &json!({ "interaction": { "mode": "qualquer" }, "cursorSize": 42 })).unwrap();
        assert_eq!(salvo["interaction"]["mode"], config_padrao()["interaction"]["mode"]);
        assert_eq!(salvo["cursorSize"], config_padrao()["cursorSize"]);
    }

    #[test]
    fn o_lugar_e_o_tamanho_do_icone_das_teclas_sao_gravados() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(ler(tmp.path())["hintsItems"]["place"], "bottom");
        let salvo =
            salvar(tmp.path(), &json!({ "hintsItems": { "place": "topLeft", "size": 130, "hideBar": false } })).unwrap();
        assert_eq!(salvo["hintsItems"]["place"], "topLeft");
        assert_eq!(ler(tmp.path())["hintsItems"], salvo["hintsItems"]);
        assert_eq!((salvo["hintsItems"]["size"].clone(), salvo["hintsItems"]["phone"].clone()), (json!(130), json!(true)));
        let salvo = salvar(tmp.path(), &json!({ "hintsItems": { "place": "nenhum" } })).unwrap();
        assert_eq!(salvo["hintsItems"]["place"], "bottom");
    }

    #[test]
    fn o_tempo_das_gotas_secarem_e_gravado() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(ler(tmp.path())["rainDropsDryS"], 0, "0: o padrão, 45 s");
        let salvo = salvar(tmp.path(), &json!({ "rainDropsDryS": 300 })).unwrap();
        assert_eq!(salvo["rainDropsDryS"], 300);
        assert_eq!(ler(tmp.path())["rainDropsDryS"], 300);
    }

    #[test]
    fn as_caixas_de_som_da_cabine_sao_salvas_por_caminhao() {
        let tmp = tempfile::tempdir().unwrap();
        let caixas =
            json!({ "layouts": { "scania.s_2016": [{ "kind": "tweeter", "at": [-1.0, 1.25, -0.5], "level": -3.0 }] } });
        let salvo = salvar(tmp.path(), &json!({ "cabSpeakers": caixas })).unwrap();
        assert_eq!(salvo["cabSpeakers"], caixas);
        assert_eq!(ler(tmp.path())["cabSpeakers"], caixas);
    }

    #[test]
    fn marca_de_abrir_com_o_jogo() {
        let tmp = tempfile::tempdir().unwrap();
        let exe = Path::new(r"C:\Users\x\AppData\Local\MaxDevMod\westplay.exe");
        marcar_em(tmp.path(), true, exe).unwrap();
        assert_eq!(std::fs::read_to_string(tmp.path().join("auto_launch.txt")).unwrap(), exe.to_string_lossy());
        marcar_em(tmp.path(), false, exe).unwrap();
        assert!(!tmp.path().join("auto_launch.txt").exists());
        marcar_em(tmp.path(), false, exe).unwrap();
    }

    fn config_padrao() -> Value {
        serde_json::to_value(Settings::default()).unwrap()
    }
}

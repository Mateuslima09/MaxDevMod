//! Comandos da janela para Contas, Papel de parede e o aviso de versão nova. A lógica fica em
//! `maxdev_launcher::{contas, papel}`; aqui só o que precisa do Tauri (janelas de login, cookies, arquivos).

use std::path::PathBuf;

use maxdev_launcher::contas::{self, Conta, Servico};
use maxdev_launcher::{deteccao, papel, registro};
use serde::{Deserialize, Serialize};
use tauri::webview::PageLoadEvent;
use maxdev_motor::SettingsStore;
use tauri::{AppHandle, Emitter, Manager, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use westplay_host::AccountAction;

use crate::motor_aqui;

/// O motor ligado neste Launcher: contas, papel e configurações passam por ele e valem na hora, sem fechar nada.
fn motor(app: &AppHandle) -> Option<tauri::State<'_, SettingsStore>> {
    if motor_aqui::ligado(app) { app.try_state::<SettingsStore>() } else { None }
}

/// O pedido de conta de um serviço, para o motor (ele abre o login e conta quando terminou).
fn pedido_conta(app: &AppHandle, s: Servico, acao: AccountAction) -> Result<(), String> {
    let contas = app.try_state::<maxdev_motor::Accounts>().ok_or("motorDesligado")?;
    let pedido = match s {
        Servico::Youtube => &contas.0.youtube,
        Servico::Spotify => &contas.0.spotify,
        Servico::Tiktok => &contas.0.tiktok,
        Servico::AppleMusic => &contas.0.apple_music,
    };
    pedido.request(acao);
    Ok(())
}

/// Se a conta do serviço está entrada, pelo último relatório do motor (`None`: ele ainda não olhou).
fn entrou_pelo_motor(app: &AppHandle, s: Servico) -> Option<bool> {
    let chave = match s {
        Servico::Youtube => "youtubeSignedIn",
        Servico::Spotify => "spotifySignedIn",
        Servico::Tiktok => "tiktokSignedIn",
        Servico::AppleMusic => "appleMusicSignedIn",
    };
    motor_aqui::situacao(app)?.get(chave)?.as_bool()
}

fn rotulo(prefixo: &str, s: Servico) -> String {
    format!("{prefixo}-{}", format!("{s:?}").to_lowercase())
}

fn exige_app_fechado() -> Result<(), String> {
    if deteccao::app_aberto() { Err("appAberto".into()) } else { Ok(()) }
}

/// Uma janela escondida no perfil do serviço, para ler ou apagar os cookies dele, fechada em seguida.
fn com_perfil<T>(app: &AppHandle, s: Servico, fazer: impl FnOnce(&WebviewWindow) -> tauri::Result<T>) -> Result<T, String> {
    let perfil = contas::perfil(s).ok_or("semPasta")?;
    let rotulo = rotulo("perfil", s);
    let janela = WebviewWindowBuilder::new(app, &rotulo, WebviewUrl::External("about:blank".parse().expect("url")))
        .data_directory(perfil)
        .visible(false)
        .build()
        .map_err(|e| format!("perfilEmUso: {e}"))?;
    let resultado = fazer(&janela).map_err(|e| e.to_string());
    let _ = janela.destroy();
    resultado
}

/// Cada conta: se há sessão (pelos cookies do perfil que o jogo usa). Com o MaxDevMod aberto, não dá para
/// olhar (ele segura os perfis): `entrou` vem vazio.
#[tauri::command]
pub async fn contas(app: AppHandle) -> Vec<Conta> {
    if motor(&app).is_some() {
        return contas::TODOS
            .iter()
            .map(|&s| {
                let entrou = entrou_pelo_motor(&app, s);
                if entrou.is_none() {
                    let _ = pedido_conta(&app, s, AccountAction::Check);
                }
                Conta { servico: s, nome: s.site().nome, entrou, sem_anuncios: s == Servico::Youtube }
            })
            .collect();
    }
    let aberto = deteccao::app_aberto();
    contas::TODOS
        .iter()
        .map(|&s| {
            let existe = contas::perfil(s).is_some_and(|p| p.is_dir());
            let entrou = if aberto {
                None
            } else if !existe {
                Some(false)
            } else {
                let url: Url = s.site().cookies_de.parse().expect("url");
                com_perfil(&app, s, |j| j.cookies_for_url(url))
                    .ok()
                    .map(|c| contas::tem_sessao(s, &c.iter().map(|c| c.name().to_owned()).collect::<Vec<_>>()))
            };
            Conta { servico: s, nome: s.site().nome, entrou, sem_anuncios: s == Servico::Youtube }
        })
        .collect()
}

/// Abre a página de login do serviço numa janela, no perfil que o jogo usa. Fecha sozinha ao voltar para o
/// serviço já com a conta; fechada pelo jogador, a tela confere de novo.
#[tauri::command]
pub async fn entrar_conta(app: AppHandle, servico: Servico) -> Result<(), String> {
    if motor(&app).is_some() {
        registro::linha(&format!("contas: login de {} pelo motor", servico.site().nome));
        return pedido_conta(&app, servico, AccountAction::SignIn);
    }
    exige_app_fechado()?;
    let rotulo = rotulo("entrar", servico);
    if let Some(aberta) = app.get_webview_window(&rotulo) {
        let _ = aberta.set_focus();
        return Ok(());
    }
    let site = servico.site();
    let perfil = contas::perfil(servico).ok_or("semPasta")?;
    std::fs::create_dir_all(&perfil).map_err(|e| e.to_string())?;
    registro::linha(&format!("contas: abrindo o login de {}", site.nome));
    let avisar = app.clone();
    let janela = WebviewWindowBuilder::new(&app, &rotulo, WebviewUrl::External(site.entrar.parse().map_err(|_| "url")?))
        .title(format!("Entrar: {} — MaxDevMod", site.nome))
        .data_directory(perfil)
        .inner_size(520.0, 760.0)
        .center()
        .on_page_load(move |janela, carga| {
            if carga.event() == PageLoadEvent::Finished && contas::entrou(servico, carga.url().as_str()) {
                registro::linha(&format!("contas: login em {} concluído", servico.site().nome));
                let _ = janela.close();
            }
        })
        .build()
        .map_err(|e| format!("perfilEmUso: {e}"))?;
    janela.on_window_event(move |evento| {
        if matches!(evento, WindowEvent::Destroyed) {
            let _ = avisar.emit("contas-mudaram", servico);
        }
    });
    Ok(())
}

/// Sai da conta: apaga os cookies do perfil do serviço, como o "Sair" do MaxDevMod faz.
#[tauri::command]
pub async fn sair_conta(app: AppHandle, servico: Servico) -> Result<(), String> {
    if motor(&app).is_some() {
        registro::linha(&format!("contas: saindo de {} pelo motor", servico.site().nome));
        return pedido_conta(&app, servico, AccountAction::SignOut);
    }
    exige_app_fechado()?;
    let apagados = com_perfil(&app, servico, |j| {
        let todos = j.cookies()?;
        let n = todos.len();
        for c in todos {
            j.delete_cookie(c)?;
        }
        Ok(n)
    })?;
    registro::linha(&format!("contas: saiu de {} ({apagados} cookies apagados)", servico.site().nome));
    Ok(())
}

#[tauri::command]
pub fn papeis() -> papel::Papeis {
    papel::listar()
}

#[tauri::command]
pub async fn adicionar_papeis(janela: WebviewWindow) -> Result<Option<westplay_host::customize::Added>, String> {
    let dono = janela.hwnd().map(|h| h.0 as isize).unwrap_or(0);
    let escolhidos = westplay_setup::pick::files(
        dono,
        "Escolha imagens para o papel de parede",
        "Imagens",
        &["jpg", "jpeg", "png", "webp", "gif", "bmp", "svg"],
        true,
    );
    if escolhidos.is_empty() {
        return Ok(None);
    }
    let r = papel::adicionar(&escolhidos).map_err(|e| e.to_string())?;
    avisar_papeis(janela.app_handle());
    registro::linha(&format!("papel de parede: {} adicionado(s), {} recusado(s)", r.added.len(), r.problems.len()));
    Ok(Some(r))
}

#[tauri::command]
pub fn remover_papel(app: AppHandle, id: String) -> Result<bool, String> {
    let r = papel::remover(&id).map_err(|e| e.to_string())?;
    avisar_papeis(&app);
    // O que estava na tela, removido, dá lugar ao padrão.
    if let Some(store) = motor(&app) {
        let mut config = store.shared.get();
        if config.look.wallpaper.as_deref() == Some(id.as_str()) {
            config.look.wallpaper = None;
            maxdev_motor::aplicar(config, &store, &app)?;
        }
    }
    registro::linha(&format!("papel de parede removido: {id}"));
    Ok(r)
}

#[tauri::command]
pub fn escolher_papel(app: AppHandle, id: Option<String>) -> Result<(), String> {
    if let Some(store) = motor(&app) {
        let mut config = store.shared.get();
        config.look.wallpaper = id.clone();
        maxdev_motor::aplicar(config, &store, &app)?;
    } else {
        exige_app_fechado()?;
        papel::escolher(id.clone()).map_err(|e| e.to_string())?;
    }
    registro::linha(&format!("papel de parede escolhido: {}", id.as_deref().unwrap_or("padrão")));
    Ok(())
}

/// Avisa o motor (se ligado aqui) que a pasta de papéis mudou: a tela do caminhão relê.
fn avisar_papeis(app: &AppHandle) {
    if motor_aqui::ligado(app)
        && let Some(customize) = app.try_state::<maxdev_motor::customize::Customize>()
    {
        customize.changed();
    }
}

/// Serve os arquivos da pasta de papéis à tela do Launcher (`http://papel.localhost/<arquivo>`), só de dentro
/// dela.
pub fn servir_papel(pedido: &tauri::http::Request<Vec<u8>>) -> tauri::http::Response<Vec<u8>> {
    let nao = |codigo| tauri::http::Response::builder().status(codigo).body(Vec::new()).expect("resposta");
    let nome = pedido.uri().path().trim_start_matches('/');
    let Ok(nome) = urlencode_decode(nome) else { return nao(400) };
    // A lista de papéis dá o caminho como o app guarda (`wallpapers/<arquivo>`): só essa pasta é aceita.
    let nome = nome.strip_prefix("wallpapers/").map(str::to_owned).unwrap_or(nome);
    if nome.is_empty() || nome.contains(['/', '\\', ':']) || nome.contains("..") {
        return nao(403);
    }
    let Some(arquivo) = papel::pasta_papeis().map(|d| d.join(&nome)) else { return nao(404) };
    match std::fs::read(&arquivo) {
        Ok(bytes) => {
            let tipo = match arquivo.extension().and_then(|e| e.to_str()).map(str::to_lowercase).as_deref() {
                Some("png") => "image/png",
                Some("webp") => "image/webp",
                Some("gif") => "image/gif",
                Some("bmp") => "image/bmp",
                Some("svg") => "image/svg+xml",
                _ => "image/jpeg",
            };
            tauri::http::Response::builder()
                .header("content-type", tipo)
                .header("content-security-policy", "default-src 'none'; style-src 'unsafe-inline'")
                .body(bytes)
                .expect("resposta")
        }
        Err(_) => nao(404),
    }
}

fn urlencode_decode(texto: &str) -> Result<String, ()> {
    let mut bytes = Vec::new();
    let b = texto.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let h = std::str::from_utf8(&b[i + 1..i + 3]).map_err(|_| ())?;
            bytes.push(u8::from_str_radix(h, 16).map_err(|_| ())?);
            i += 3;
        } else {
            bytes.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(bytes).map_err(|_| ())
}

/// Preferências do próprio Launcher (`config.json` na pasta dele).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Preferencias {
    /// Procurar versão nova sozinho (ao abrir e a cada 6 horas) e avisar.
    pub avisar_versao_nova: bool,
    /// Com uma versão nova encontrada e o jogo fechado, baixar e instalar sem perguntar (vale na próxima abertura).
    pub atualizar_sozinho: bool,
}

impl Default for Preferencias {
    fn default() -> Self {
        Self { avisar_versao_nova: true, atualizar_sozinho: true }
    }
}

fn arquivo_preferencias() -> Option<PathBuf> {
    maxdev_launcher::pasta_dados().map(|d| d.join("config.json"))
}

#[tauri::command]
pub fn preferencias() -> Preferencias {
    arquivo_preferencias()
        .and_then(|a| std::fs::read(a).ok())
        .and_then(|t| serde_json::from_slice(&t).ok())
        .unwrap_or_default()
}

#[tauri::command]
pub fn salvar_preferencias(preferencias: Preferencias) -> Result<(), String> {
    let arquivo = arquivo_preferencias().ok_or("semPasta")?;
    if let Some(pai) = arquivo.parent() {
        std::fs::create_dir_all(pai).map_err(|e| e.to_string())?;
    }
    std::fs::write(arquivo, serde_json::to_vec_pretty(&preferencias).expect("json")).map_err(|e| e.to_string())
}


/// As configurações do MaxDevMod (o JSON do app) e se dá para gravar agora.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigApp {
    pub config: serde_json::Value,
    pub app_aberto: bool,
}

#[tauri::command]
pub fn config_app(app: AppHandle) -> Result<ConfigApp, String> {
    if let Some(store) = motor(&app) {
        let config = serde_json::to_value(store.shared.get()).map_err(|e| e.to_string())?;
        return Ok(ConfigApp { config, app_aberto: false });
    }
    let dir = maxdev_launcher::config_app::pasta().ok_or("semPasta")?;
    Ok(ConfigApp { config: maxdev_launcher::config_app::ler(&dir), app_aberto: deteccao::app_aberto() })
}

/// Grava as opções permitidas e o "abrir com o jogo" do plugin. Só com o MaxDevMod fechado.
#[tauri::command]
pub fn salvar_config_app(app: AppHandle, mudancas: serde_json::Value) -> Result<serde_json::Value, String> {
    gravar_config(&app, &mudancas, maxdev_launcher::config_app::PERMITIDAS)
}

/// [`salvar_config_app`] só nas opções de `caminhos`: as do Launcher, ou as do modo administrador (quem chama confere
/// a liberação). Com o motor ligado ele aplica na hora; sem ele, grava o arquivo (o app antigo fechado).
pub fn gravar_config(app: &AppHandle, mudancas: &serde_json::Value, caminhos: &[&str]) -> Result<serde_json::Value, String> {
    if let Some(store) = motor(app) {
        let nova = maxdev_launcher::config_app::mesclar_em(&store.shared.get(), mudancas, caminhos).map_err(|e| e.to_string())?;
        // O motor grava, aplica e põe o caminho do Launcher no "abrir com o jogo" do plugin.
        let salva = maxdev_motor::aplicar(nova, &store, app)?;
        registro::linha(&format!("configurações do MaxDevMod aplicadas pelo motor (abrir com o jogo: {})", salva.launch_with_game));
        return serde_json::to_value(salva).map_err(|e| e.to_string());
    }
    exige_app_fechado()?;
    let dir = maxdev_launcher::config_app::pasta().ok_or("semPasta")?;
    let salvo = maxdev_launcher::config_app::salvar_em(&dir, mudancas, caminhos).map_err(|e| e.to_string())?;
    let abrir = salvo["launchWithGame"].as_bool().unwrap_or(false);
    if let Some(exe) = deteccao::exe_do_app() {
        maxdev_launcher::config_app::sincronizar_abrir_com_jogo(abrir, &exe).map_err(|e| e.to_string())?;
    }
    registro::linha(&format!("configurações do MaxDevMod salvas (abrir com o jogo: {abrir})"));
    Ok(salvo)
}

/// Quantos jogadores um Convoy da lista do jogo pode ter (`uset g_max_convoy_size` no `config.cfg` do ETS2): a tela
/// Multijogador.
#[tauri::command]
pub fn convoy_tamanho() -> Option<u32> {
    westplay_setup::convoy_size::read()
}

/// Como está a sala do multijogador agora, para a tela: `fora`, `procurando` ou `naSala`, e quem está ligado.
#[tauri::command]
pub fn sala_situacao() -> serde_json::Value {
    let (fase, pessoas) = westplay_host::room_status();
    let pessoas: Vec<_> = pessoas
        .into_iter()
        .map(|p| serde_json::json!({ "nome": p.name, "metros": p.metres.map(f64::round), "aPe": p.on_foot }))
        .collect();
    serde_json::json!({ "fase": fase, "pessoas": pessoas, "emOutroServidor": westplay_host::room_elsewhere() })
}

/// "Procurar de novo" da tela Multijogador: a busca recomeça, com o aviso no jogo.
#[tauri::command]
pub fn sala_procurar() {
    westplay_host::search_again();
}

/// Grava o tamanho do Convoy (8 ou 128) com o jogo fechado; o tamanho que ficou.
#[tauri::command]
pub fn definir_convoy_tamanho(tamanho: u32) -> Result<Option<u32>, String> {
    let mudados = westplay_setup::convoy_size::set(tamanho).map_err(str::to_owned)?;
    registro::linha(&format!("tamanho do Convoy: {tamanho} ({} arquivo(s) mudado(s))", mudados.len()));
    Ok(westplay_setup::convoy_size::read())
}

/// O nome de uma tecla no teclado do jogador ("F8", "Alt esq."), pelo mesmo código do app.
#[tauri::command]
pub fn nome_tecla(tecla: u32) -> Option<String> {
    westplay_host::settings::KeyCode::name(tecla)
}
#[cfg(test)]
mod testes_papel {
    use super::*;

    /// A tela pede a miniatura como a lista dá o caminho (`wallpapers/<arquivo>`, com `/` codificado): tem de vir a
    /// imagem. Fora dessa pasta, nada.
    #[test]
    fn serve_a_miniatura_pelo_caminho_da_lista_e_nada_fora_da_pasta() {
        let tmp = tempfile::tempdir().unwrap();
        let papeis = tmp.path().join(westplay_host::customize::FOLDER).join("wallpapers");
        std::fs::create_dir_all(&papeis).unwrap();
        std::fs::write(papeis.join("Estrada Noturna.png"), b"png").unwrap();
        std::fs::write(tmp.path().join("segredo.txt"), b"x").unwrap();
        // SAFETY: só este teste usa essa variável.
        unsafe { std::env::set_var("MAXDEV_DADOS_APP_TESTE", tmp.path()) };
        let pedir = |caminho: &str| {
            let pedido = tauri::http::Request::builder().uri(format!("http://papel.localhost/{caminho}")).body(Vec::new()).unwrap();
            servir_papel(&pedido)
        };
        let ok = pedir("wallpapers%2FEstrada%20Noturna.png");
        assert_eq!(ok.status(), 200);
        assert_eq!(ok.body(), b"png");
        assert_eq!(pedir("Estrada%20Noturna.png").status(), 200);
        assert_eq!(pedir("wallpapers%2F..%2F..%2Fsegredo.txt").status(), 403);
        assert_eq!(pedir("outra%2FEstrada%20Noturna.png").status(), 403);
    }
}

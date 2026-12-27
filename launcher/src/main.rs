//! MaxDevMod Launcher: a porta de entrada do MaxDevMod. Encontra os jogos, o plugin e o app, abre o app e
//! atualiza o app a partir das releases oficiais assinadas, com backup e rollback (`maxdev_launcher::atualizacao`).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod boas_vindas;
mod ajustes;
mod botoes;
mod janelas;
mod motor_aqui;
mod modo_admin;
mod uma_so;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use maxdev_launcher::atualizacao::{self, Busca, Falha, FalhaParaTela, Progresso};
use maxdev_launcher::manifesto::Manifesto;
use maxdev_launcher::{dados, deteccao, desinstalar, instalador, registro};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WebviewWindow, WindowEvent};
use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError};
use windows::Win32::System::Threading::CreateMutexW;
use windows_core::w;

/// Endereços que o Launcher abre no navegador: só os do próprio MaxDevMod.
const LINKS_PERMITIDOS: &[&str] = &["https://github.com/Mateuslima09/MaxDevMod"];

/// A atualização: o manifesto conferido da última busca, se está instalando, e o pedido de cancelamento.
#[derive(Default)]
struct Atualizador {
    encontrado: Mutex<Option<Manifesto>>,
    ocupado: AtomicBool,
    cancelar: Arc<AtomicBool>,
}

/// Libera o atualizador quando a operação termina, de qualquer jeito.
struct Livre<'a>(&'a AtomicBool);
impl Drop for Livre<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

fn ocupar(a: &Atualizador) -> Result<Livre<'_>, FalhaParaTela> {
    if a.ocupado.swap(true, Ordering::SeqCst) {
        return Err(FalhaParaTela { codigo: "ocupado", detalhe: "outra operação em andamento".into() });
    }
    Ok(Livre(&a.ocupado))
}

/// A versão que a atualização substitui: a deste Launcher, quando ele está instalado (só assim ele se atualiza).
fn versao_instalada() -> Option<String> {
    deteccao::pasta_launcher().map(|_| env!("CARGO_PKG_VERSION").to_owned())
}

#[tauri::command]
async fn situacao(app: AppHandle) -> deteccao::Situacao {
    let mut s = tauri::async_runtime::spawn_blocking(deteccao::situacao).await.unwrap_or_else(|_| deteccao::situacao());
    s.motor = if motor_aqui::ligado(&app) {
        "launcher"
    } else if s.app_aberto {
        "appAntigo"
    } else {
        "desligado"
    };
    s
}

#[tauri::command]
async fn alternar_plugin_jogo(app: AppHandle, ativo: bool) -> Result<deteccao::Situacao, String> {
    tauri::async_runtime::spawn_blocking(move || deteccao::alternar_plugin_jogo(ativo))
        .await
        .map_err(|e| e.to_string())??;
    Ok(situacao(app).await)
}

#[tauri::command]
async fn procurar_atualizacao(estado: State<'_, Atualizador>) -> Result<Busca, FalhaParaTela> {
    let _livre = ocupar(&estado)?;
    let instalada = versao_instalada();
    let (manifesto, mut busca) = atualizacao::procurar(instalada.as_deref()).await?;
    if let (Busca::Disponivel(oferta), Some(pastas)) = (&mut busca, deteccao::pastas()) {
        let m = manifesto.clone();
        oferta.mudancas =
            tauri::async_runtime::spawn_blocking(move || atualizacao::mudancas(&m, &pastas.app)).await.ok();
    }
    *estado.encontrado.lock().expect("trava") = matches!(busca, Busca::Disponivel(_)).then_some(manifesto);
    Ok(busca)
}

#[tauri::command]
async fn instalar_atualizacao(app: AppHandle, estado: State<'_, Atualizador>) -> Result<(), FalhaParaTela> {
    let _livre = ocupar(&estado)?;
    let manifesto = estado.encontrado.lock().expect("trava").clone().ok_or(FalhaParaTela {
        codigo: "semOferta",
        detalhe: "procure atualizações primeiro".into(),
    })?;
    let pastas = deteccao::pastas().ok_or(Falha::AppAusente)?;
    // O jogo usa a tela e o plugin que vêm desta pasta: a troca só com ele fechado.
    if westplay_setup::game::running_game().is_some() {
        return Err(FalhaParaTela { codigo: "jogoAberto", detalhe: "feche o ETS2/ATS antes de atualizar".into() });
    }
    estado.cancelar.store(false, Ordering::SeqCst);
    // No máximo ~10 avisos por segundo (o download avisa a cada pedaço), mas sempre a troca de etapa e o fim.
    let ultimo = Mutex::new((std::time::Instant::now(), 0u8));
    let avisar: Arc<dyn Fn(Progresso) + Send + Sync> = Arc::new(move |p: Progresso| {
        let mut u = ultimo.lock().expect("trava");
        if p.etapa != u.1 || p.feitos >= p.total || u.0.elapsed() >= std::time::Duration::from_millis(100) {
            *u = (std::time::Instant::now(), p.etapa);
            let _ = app.emit("progresso", p);
        }
    });
    let versao = manifesto.versao.clone();
    atualizacao::instalar(manifesto, pastas, versao_instalada(), estado.cancelar.clone(), avisar).await?;
    *estado.encontrado.lock().expect("trava") = None;
    anotar_versao_no_windows(&versao);
    Ok(())
}

/// Depois de uma atualização, "Aplicativos instalados" do Windows passa a mostrar a versão nova (a entrada é do
/// instalador; sem ela, como numa instalação feita pelo `etapa.ps1`, nada a fazer). Uma falha aqui não importa.
fn anotar_versao_no_windows(versao: &str) {
    use std::os::windows::process::CommandExt;
    const SEM_JANELA: u32 = 0x0800_0000;
    const CHAVE: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\MaxDevMod Launcher";
    let existe = std::process::Command::new("reg").args(["query", CHAVE, "/v", "DisplayVersion"]).creation_flags(SEM_JANELA).output();
    if existe.is_ok_and(|s| s.status.success()) {
        let _ = std::process::Command::new("reg")
            .args(["add", CHAVE, "/v", "DisplayVersion", "/d", versao, "/f"])
            .creation_flags(SEM_JANELA)
            .output();
    }
}

/// Depois da atualização: abre o Launcher novo (que espera este fechar, por causa da trava de uma cópia só) e
/// fecha este. O motor para junto e liga de novo no Launcher novo.
#[tauri::command]
fn reiniciar_launcher(app: AppHandle) -> Result<(), String> {
    let exe = deteccao::pasta_launcher().ok_or("Launcher não instalado")?.join(deteccao::EXE_LAUNCHER);
    std::process::Command::new(&exe).arg(DEPOIS_DE_ATUALIZAR).spawn().map_err(|e| e.to_string())?;
    registro::linha("reiniciando no Launcher atualizado");
    app.exit(0);
    Ok(())
}

/// Argumento do Launcher aberto por [`reiniciar_launcher`]: espera o anterior fechar antes de desistir.
const DEPOIS_DE_ATUALIZAR: &str = "--depois-de-atualizar";

/// Pede o cancelamento (vale até a etapa 4; depois disso a troca termina ou é desfeita).
#[tauri::command]
fn cancelar_atualizacao(estado: State<'_, Atualizador>) {
    registro::linha("cancelamento pedido");
    estado.cancelar.store(true, Ordering::SeqCst);
}

/// Devolve a versão anterior de uma atualização interrompida.
#[tauri::command]
async fn restaurar_versao_anterior(estado: State<'_, Atualizador>) -> Result<(), FalhaParaTela> {
    let _livre = ocupar(&estado)?;
    let pastas = deteccao::pastas().ok_or(Falha::AppAusente)?;
    let resultado = tauri::async_runtime::spawn_blocking(move || instalador::restaurar(&pastas))
        .await
        .map_err(|e| e.to_string())
        .and_then(|r| r);
    match &resultado {
        Ok(()) => registro::linha("restauração concluída: versão anterior devolvida"),
        Err(e) => registro::linha(&format!("restauração incompleta (backup preservado): {e}")),
    }
    resultado.map_err(|detalhe| FalhaParaTela { codigo: "restauracaoFalhou", detalhe })
}

/// Pede a pasta do jogo ao jogador (quando não foi encontrado sozinho). `Ok(None)`: cancelou.
#[tauri::command]
async fn escolher_pasta(janela: WebviewWindow) -> Result<Option<deteccao::Jogo>, String> {
    let dono = janela.hwnd().map(|h| h.0 as isize).unwrap_or(0);
    let Some(dir) = westplay_setup::pick::folder(dono, "Escolha a pasta do Euro Truck Simulator 2 ou do American Truck Simulator") else {
        return Ok(None);
    };
    match deteccao::reconhecer(&dir) {
        Some(jogo) => {
            registro::linha(&format!("pasta escolhida reconhecida: {} {}", jogo.tipo, jogo.pasta));
            Ok(Some(jogo))
        }
        None => {
            registro::linha(&format!("pasta escolhida não é do jogo: {}", registro::sem_usuario(&dir)));
            Err("naoEhOJogo".into())
        }
    }
}

#[tauri::command]
fn abrir_maxdevmod() -> Result<(), String> {
    let exe = deteccao::exe_do_app().ok_or("appAusente")?;
    registro::linha("abrindo o MaxDevMod");
    std::process::Command::new(&exe)
        .current_dir(exe.parent().unwrap_or(&exe))
        .spawn()
        .map(|_| ())
        .map_err(|e| {
            registro::linha(&format!("falha ao abrir o MaxDevMod: {e}"));
            "falhaAoAbrir".into()
        })
}

/// Abre o jogo (`ets2` ou `ats`): pela Steam quando foi achado nela (assim a Steam cuida de atualização e nuvem),
/// senão pelo executável dele. A tela do caminhão liga sozinha pelo plugin, se "Abrir junto com o jogo" estiver ligado.
#[tauri::command]
fn jogar(jogo: String) -> Result<(), String> {
    use westplay_setup::game::{FoundBy, Kind};
    let tipo = match jogo.as_str() {
        "ets2" => Kind::Ets2,
        "ats" => Kind::Ats,
        _ => return Err("jogoDesconhecido".into()),
    };
    let achado = westplay_setup::game::find().into_iter().find(|g| g.kind == tipo);
    registro::linha(&format!("jogar: {jogo}"));
    let aberto = match achado {
        Some(g) if g.found_by != FoundBy::Steam => {
            let exe = g.dir.join(tipo.executable());
            std::process::Command::new(&exe).current_dir(exe.parent().unwrap_or(&g.dir)).spawn()
        }
        _ => std::process::Command::new("explorer.exe").arg(format!("steam://rungameid/{}", tipo.steam_app())).spawn(),
    };
    aberto.map(|_| ()).map_err(|e| {
        registro::linha(&format!("jogar: falhou: {e}"));
        "falhaAoAbrir".into()
    })
}

#[tauri::command]
fn abrir_link(url: String) -> Result<(), String> {
    if !LINKS_PERMITIDOS.iter().any(|base| url == *base || url.starts_with(&format!("{base}/"))) {
        return Err("linkNaoPermitido".into());
    }
    std::process::Command::new("explorer.exe").arg(&url).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Se a proteção do sensor de ré o desligou em algum jogo (`sensor_re.rs`).
#[tauri::command]
fn sensor_re() -> Vec<maxdev_launcher::sensor_re::Estado> {
    maxdev_launcher::sensor_re::estados()
}

/// Religa o sensor de ré: zera a proteção; ele volta ao abrir o jogo.
#[tauri::command]
fn reativar_sensor_re() -> Result<Vec<&'static str>, String> {
    let zerados = maxdev_launcher::sensor_re::reativar()?;
    registro::linha(&format!("sensor de ré reativado: {zerados:?}"));
    Ok(zerados)
}

/// Abre a pasta de registros no Explorer (para o jogador mandar ao suporte, se quiser).
#[tauri::command]
fn abrir_registros() -> Result<(), String> {
    let dir: PathBuf = registro::pasta().ok_or("semPasta")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::process::Command::new("explorer.exe").arg(&dir).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Relatório para o suporte, num arquivo só: o diagnóstico do motor (jogos, plugin, logs do plugin, do app e do
/// jogo, problemas encontrados) mais o que o Launcher vê e o registro dele. Fica em `Documentos\MaxDevMod\logs`, sem o
/// nome de usuário nos caminhos, e o Explorer abre com ele selecionado para o jogador mandar. Nada é enviado.
#[tauri::command]
async fn gerar_diagnostico() -> Result<maxdev_motor::diagnostics::DiagnosticReportResult, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let windows = {
            use std::os::windows::process::CommandExt;
            std::process::Command::new("cmd")
                .args(["/c", "ver"])
                .creation_flags(0x0800_0000)
                .output()
                .map(|s| String::from_utf8_lossy(&s.stdout).trim().to_owned())
                .unwrap_or_default()
        };
        let situacao = serde_json::to_string_pretty(&deteccao::situacao()).unwrap_or_default();
        let resumo = format!(
            "MaxDevMod Launcher {} ({})\n{windows}\n\nO que o Launcher vê:\n{situacao}",
            env!("CARGO_PKG_VERSION"),
            if deteccao::pasta_launcher().is_some() { "instalado" } else { "cópia solta" },
        );
        let ler = |p: Option<PathBuf>| {
            p.and_then(|p| std::fs::read(p).ok()).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
        };
        let ajustes = maxdev_launcher::config_app::pasta().map(|d| westplay_host::settings::SettingsFile::in_dir(&d).load());
        let mut extras = vec![(
            "MULTIJOGADOR",
            maxdev_motor::diagnostics::multiplayer(
                ajustes.as_ref().map(|a| &a.multiplayer),
                &ler(westplay_host::log::place().map(Into::into)),
                &westplay_host::log::earlier().into_iter().map(|p| ler(Some(p))).collect::<Vec<_>>(),
                &ler(westplay_setup::places::game_documents().map(|d| d.join("game.log.txt"))),
            ),
        )];
        for nome in ["launcher.1.log", "launcher.log"] {
            let Some(texto) = registro::pasta().and_then(|d| std::fs::read_to_string(d.join(nome)).ok()) else { continue };
            let linhas: Vec<&str> = texto.lines().collect();
            let ultimas = linhas[linhas.len().saturating_sub(400)..].join("\n");
            extras.push((if nome == "launcher.log" { "REGISTRO DO LAUNCHER" } else { "REGISTRO ANTERIOR DO LAUNCHER" }, ultimas));
        }
        let feito = maxdev_motor::diagnostics::generate_with(&resumo, &extras);
        match &feito {
            Ok(r) => registro::linha(&format!("diagnóstico gerado ({} problema(s))", r.issues.len())),
            Err(e) => registro::linha(&format!("diagnóstico: falhou: {e}")),
        }
        feito
    })
    .await
    .map_err(|e| e.to_string())?
}

/// As últimas operações registradas (mais recentes primeiro): `[segundos desde 1970, texto]`.
#[tauri::command]
fn historico() -> Vec<(u64, String)> {
    let Some(arquivo) = registro::pasta().map(|d| d.join("launcher.log")) else { return Vec::new() };
    let texto = std::fs::read_to_string(arquivo).unwrap_or_default();
    texto
        .lines()
        .rev()
        .take(80)
        .filter_map(|l| {
            let (hora, resto) = l.split_once(' ')?;
            Some((hora.parse().ok()?, resto.to_owned()))
        })
        .collect()
}

/// O que a tela Desinstalar mostra antes de confirmar: tudo o que vai sair (só leitura).
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct PlanoDesinstalar {
    itens: Vec<desinstalar::Item>,
    jogo_aberto: bool,
    app_aberto: bool,
}

#[tauri::command]
async fn plano_desinstalar() -> PlanoDesinstalar {
    tauri::async_runtime::spawn_blocking(|| PlanoDesinstalar {
        itens: desinstalar::plano(&desinstalar::Lugares::deste_pc()),
        jogo_aberto: westplay_setup::game::running(),
        app_aberto: deteccao::app_aberto(),
    })
    .await
    .unwrap_or(PlanoDesinstalar { itens: Vec::new(), jogo_aberto: false, app_aberto: false })
}

/// Tira o MaxDevMod do PC inteiro. Com `admin`, o Windows pede permissão para tirar o plugin de uma pasta protegida.
#[tauri::command]
async fn desinstalar_tudo(app: AppHandle, admin: bool, estado: State<'_, Atualizador>) -> Result<desinstalar::Relatorio, String> {
    let _livre = ocupar(&estado).map_err(|f| f.codigo.to_owned())?;
    if westplay_setup::game::running() {
        return Err("jogoAberto".into());
    }
    registro::linha(&format!("desinstalar: começando (admin={admin})"));
    // As configurações vão para a cópia de recuperação, que fica no PC; daqui em diante ela não é mais mexida.
    maxdev_launcher::copia_config::ultima_antes_de_desinstalar();
    // O motor deste Launcher segura as contas e os mapas: desligado antes de apagar.
    maxdev_motor::stop_host(&app);
    let relatorio = tauri::async_runtime::spawn_blocking(move || {
        if !desinstalar::fechar_app() {
            return Err("appNaoFechou".to_owned());
        }
        let relatorio = desinstalar::executar(&desinstalar::Lugares::deste_pc(), admin);
        desinstalar::esquecer_launcher();
        Ok(relatorio)
    })
    .await
    .map_err(|e| e.to_string())??;
    registro::linha(&format!(
        "desinstalar: saiu [{}] falhas [{}] precisa admin [{}]",
        relatorio.feitos.join("; "),
        relatorio.falhas.join("; "),
        relatorio.precisa_admin.join("; ")
    ));
    Ok(relatorio)
}

/// Depois de desinstalar: fecha o Launcher e apaga a pasta de dados dele em seguida.
#[tauri::command]
fn sair_apos_desinstalar(app: AppHandle) {
    desinstalar::apagar_dados_do_launcher_ao_sair();
    app.exit(0);
}

/// Mostra a janela do Launcher (voltando da bandeja).
fn mostrar(app: &AppHandle) {
    if let Some(janela) = app.get_webview_window("principal") {
        let _ = janela.unminimize();
        let _ = janela.show();
        let _ = janela.set_focus();
    }
}

/// O ícone perto do relógio: clique abre o Launcher; botão direito, "Abrir" e "Sair". Com o motor ligado, fechar a
/// janela só a esconde (a tela do caminhão continua): é por aqui que se sai de vez.
fn bandeja(app: &tauri::App) {
    let (Ok(abrir), Ok(sair)) = (
        MenuItem::with_id(app, "abrir", "Abrir MaxDevMod Launcher", true, None::<&str>),
        MenuItem::with_id(app, "sair", "Sair", true, None::<&str>),
    ) else {
        return;
    };
    let Ok(menu) = Menu::with_items(app, &[&abrir, &sair]) else { return };
    let mut construtor = TrayIconBuilder::with_id("maxdevmod-launcher")
        .tooltip("MaxDevMod")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, evento| match evento.id.as_ref() {
            "abrir" => mostrar(app),
            "sair" => {
                registro::linha("saindo pela bandeja");
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|icone, evento| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = evento {
                mostrar(icone.app_handle());
            }
        });
    if let Some(icone) = app.default_window_icon().cloned() {
        construtor = construtor.icon(icone);
    }
    if let Err(e) = construtor.build(app) {
        registro::linha(&format!("bandeja: não deu para criar o ícone: {e}"));
    }
}

/// Como está a mudança das pastas de dados para o nome novo (Etapa 6), para o cartão "Trazendo seus dados".
#[tauri::command]
fn estado_dados() -> dados::Estado {
    dados::estado()
}

/// Etapas 6 e 7: na primeira abertura, copia as pastas de dados antigas (`app.westplay`) e `Documentos\WestPlay`
/// para as de nome novo, antes do motor ligar (ele passa a usar as novas). Com o app antigo aberto (usando as
/// antigas agora), fica para a próxima.
/// Uma falha não muda nada: tudo continua nas antigas.
fn mudar_pastas_de_dados() {
    if !dados::falta_neste_pc() {
        return;
    }
    if deteccao::app_aberto() {
        dados::adiar();
        registro::linha("dados: o MaxDevMod antigo está aberto; a mudança das pastas fica para a próxima vez");
        return;
    }
    registro::linha("dados: copiando app.westplay e Documentos\\WestPlay para as pastas de nome novo (MaxDevMod)");
    match dados::migrar_deste_pc() {
        Ok(feito) => registro::linha(&format!("dados: pastas novas em uso ({feito:?})")),
        Err(e) => registro::linha(&format!("dados: a cópia falhou, seguem as pastas antigas: {e}")),
    }
}

/// Só um Launcher por vez (duas instalações ao mesmo tempo disputariam os mesmos arquivos). Com `esperar` (o
/// Launcher novo, logo depois de uma atualização), tenta por até 20 s, enquanto o anterior termina de fechar.
fn ja_esta_aberto(esperar: bool) -> bool {
    let limite = std::time::Instant::now() + std::time::Duration::from_secs(if esperar { 20 } else { 0 });
    loop {
        // SAFETY: cria (ou abre) um mutex com nome fixo. Se este processo é o dono, o handle fica aberto até ele
        // terminar, de propósito; se outro já tinha, o handle é fechado logo abaixo, para não segurar a trava dele.
        let aberto = unsafe {
            match CreateMutexW(None, false, w!("Local\\MaxDevModLauncher")) {
                Ok(h) if GetLastError() == ERROR_ALREADY_EXISTS => {
                    let _ = CloseHandle(h);
                    true
                }
                _ => false,
            }
        };
        if !aberto || std::time::Instant::now() >= limite {
            return aberto;
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
}

fn main() {
    // Chamado de novo com permissão de administrador só para tirar (ou pôr) o plugin de uma pasta protegida: faz
    // isso e sai, antes da trava de uma cópia só (senão esta cópia sairia achando que já está aberto).
    let args: Vec<String> = std::env::args().collect();
    if let Some(codigo) = westplay_setup::plugin::run_as_administrator_copy(&args) {
        std::process::exit(codigo);
    }
    // Aberto pelo plugin, junto com o jogo: fica na bandeja, sem roubar o foco do jogo.
    let do_jogo = args.iter().any(|a| a == "--from-game");
    if ja_esta_aberto(args.iter().any(|a| a == DEPOIS_DE_ATUALIZAR)) {
        // Clicado pela pessoa: a janela do que já está aberto. Pelo jogo, nada (ele está com o jogo na frente).
        if !do_jogo {
            uma_so::mostrar_o_aberto();
        }
        return;
    }
    let pedidos = uma_so::Pedidos::criar();
    // Antes da primeira linha do registro: é ele que diz se o Launcher já foi aberto antes desta versão.
    boas_vindas::decidir();
    registro::linha(&format!("launcher {} iniciado{}", env!("CARGO_PKG_VERSION"), if do_jogo { " pelo jogo" } else { "" }));
    // O executável da versão anterior, posto de lado na última atualização, já pode sair.
    if let Some(pasta) = deteccao::pasta_launcher() {
        instalador::limpar_velhos(&pasta);
    }
    let app = tauri::Builder::default()
        .manage(Atualizador::default())
        .manage(motor_aqui::Situacao::default())
        .manage(modo_admin::Admin::default())
        .setup(move |app| {
            // Só em build de desenvolvimento: lê as contas dos perfis reais (só leitura), imprime e sai. Serve para
            // conferir a leitura sem clicar na janela.
            #[cfg(debug_assertions)]
            if std::env::args().any(|a| a == "--testar-contas") {
                use tauri::Manager;
                let app = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    let contas = janelas::contas(app.clone()).await;
                    for c in &contas {
                        println!("{:<26} entrou={:?} semAnuncios={}", c.nome, c.entrou, c.sem_anuncios);
                    }
                    if let Ok(cfg) = janelas::config_app(app.clone()) {
                        let c = &cfg.config;
                        println!(
                            "config: abrirComJogo={} teclaTela={} ({:?}) modo={} celular={} personagem={} appAberto={}",
                            c["launchWithGame"],
                            c["interaction"]["key"],
                            janelas::nome_tecla(c["interaction"]["key"].as_u64().unwrap_or(0) as u32),
                            c["interaction"]["mode"],
                            c["keybinds"]["phone"],
                            janelas::nome_tecla(c["character"]["key"].as_u64().unwrap_or(0) as u32).unwrap_or_default(),
                            cfg.app_aberto
                        );
                    }
                    if let Some(j) = app.get_webview_window("principal") {
                        let _ = j.destroy();
                    }
                    app.exit(0);
                });
            }
            bandeja(app);
            if let Some(pedidos) = pedidos {
                let handle = app.handle().clone();
                pedidos.ouvir(move || {
                    registro::linha("aberto de novo pelo ícone: janela mostrada");
                    let mostrada = handle.clone();
                    let _ = handle.run_on_main_thread(move || mostrar(&mostrada));
                });
            }
            motor_aqui::ouvir(app.handle());
            // O motor liga depois da mudança das pastas (na primeira vez ela copia os dados; nas outras, nada).
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                mudar_pastas_de_dados();
                let ligar = handle.clone();
                let _ = handle.run_on_main_thread(move || {
                    if let Err(e) = motor_aqui::ligar(&ligar, do_jogo) {
                        registro::linha(&format!("motor: falhou ao ligar: {e}"));
                    }
                });
                maxdev_launcher::copia_config::manter_em_dia();
            });
            if !do_jogo {
                mostrar(app.handle());
            }
            // Fechar a janela com o motor ligado: ela só se esconde (a tela do caminhão continua; "Sair" na bandeja).
            if let Some(janela) = app.get_webview_window("principal") {
                let handle = app.handle().clone();
                let esconder = janela.clone();
                janela.on_window_event(move |evento| {
                    if let WindowEvent::CloseRequested { api, .. } = evento
                        && motor_aqui::ligado(&handle)
                    {
                        api.prevent_close();
                        let _ = esconder.hide();
                        registro::linha("janela escondida; o motor continua (ícone perto do relógio)");
                    }
                });
            }
            Ok(())
        })
        .register_uri_scheme_protocol("papel", |_contexto, pedido| janelas::servir_papel(&pedido))
        .register_asynchronous_uri_scheme_protocol(maxdev_motor::maps::SCHEME, maxdev_motor::maps::serve)
        .register_asynchronous_uri_scheme_protocol(maxdev_motor::maps::CUSTOMIZE_SCHEME, maxdev_motor::maps::serve_customize)
        .invoke_handler(tauri::generate_handler![
            situacao,
            alternar_plugin_jogo,
            estado_dados,
            procurar_atualizacao,
            instalar_atualizacao,
            cancelar_atualizacao,
            restaurar_versao_anterior,
            reiniciar_launcher,
            escolher_pasta,
            abrir_maxdevmod,
            jogar,
            abrir_link,
            abrir_registros,
            sensor_re,
            reativar_sensor_re,
            gerar_diagnostico,
            historico,
            plano_desinstalar,
            desinstalar_tudo,
            sair_apos_desinstalar,
            janelas::contas,
            janelas::entrar_conta,
            janelas::sair_conta,
            janelas::papeis,
            janelas::adicionar_papeis,
            janelas::remover_papel,
            janelas::escolher_papel,
            janelas::preferencias,
            ajustes::ajustes_situacao,
            ajustes::ajustes_salvar,
            ajustes::ajustes_trazer,
            ajustes::ajustes_recuperar,
            ajustes::ajustes_ignorar,
            ajustes::ajustes_abrir_pasta,
            boas_vindas::boas_vindas,
            boas_vindas::boas_vindas_vista,
            janelas::salvar_preferencias,
            janelas::config_app,
            janelas::salvar_config_app,
            janelas::nome_tecla,
            janelas::convoy_tamanho,
            janelas::sala_situacao,
            janelas::sala_procurar,
            janelas::definir_convoy_tamanho,
            botoes::escutar_botao,
            botoes::parar_escuta_botao,
            botoes::nome_botao,
            modo_admin::admin_estado,
            modo_admin::admin_entrar,
            modo_admin::admin_sair,
            modo_admin::admin_senha_situacao,
            modo_admin::admin_pedir_senha,
            modo_admin::admin_redefinir_senha,
            modo_admin::admin_voltar_senha_original,
            modo_admin::admin_perfis,
            modo_admin::admin_resumo,
            modo_admin::admin_aplicar,
            modo_admin::admin_sondas,
            motor_aqui::ligar_motor,
            motor_aqui::situacao_motor,
            motor_aqui::qr_pontos,
            maxdev_launcher::mapas::mapas_info,
            maxdev_launcher::mapas::escolher_fonte_mapa,
            maxdev_launcher::mapas::mapa_previa,
            maxdev_motor::comandos::set_westplay_open,
            maxdev_motor::comandos::get_settings,
            maxdev_motor::comandos::update_settings,
            maxdev_motor::comandos::key_name,
            maxdev_motor::comandos::app_log_place,
            maxdev_motor::comandos::generate_diagnostic_report,
            maxdev_motor::setup::setup_state,
            maxdev_motor::setup::game_running,
            maxdev_motor::setup::prepare_maps_again,
            maxdev_motor::setup::choose_game_folder,
            maxdev_motor::setup::check_game,
            maxdev_motor::setup::install_into_game,
            maxdev_motor::setup::finish_setup
        ])
        .build(tauri::generate_context!())
        .expect("abrindo o MaxDevMod Launcher");
    app.run(|app, evento| {
        if let RunEvent::Exit = evento {
            maxdev_motor::stop_host(app);
        }
    });
}

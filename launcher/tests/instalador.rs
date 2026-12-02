//! Cenários da matriz de testes do plano (seção 10) para a troca de arquivos: cada teste monta uma "pasta do
//! app" falsa numa pasta temporária, uma release com a ferramenta de publicação real, e confere que a instalação
//! ativa ou fica intacta, ou fica exatamente na versão nova. Nada aqui toca a instalação real.

use std::fs;
use std::io::{self, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use maxdev_launcher::instalador::{self, ErroInstalacao, Pastas};
use maxdev_launcher::manifesto::Manifesto;
use maxdev_launcher::publicacao::{self, Dados};

const ORIGEM: &str = "https://github.com/Mateuslima09/MaxDevMod/releases/download/";

struct Cenario {
    _tmp: tempfile::TempDir,
    pastas: Pastas,
    release: PathBuf,
    manifesto: Manifesto,
    zip: PathBuf,
}

fn escrever(pasta: &Path, arquivos: &[(&str, &str)]) {
    for (caminho, conteudo) in arquivos {
        let p = instalador::juntar(pasta, caminho);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, conteudo).unwrap();
    }
}

/// Tudo da pasta, como `caminho → conteúdo`, para comparar antes e depois.
fn foto(pasta: &Path) -> Vec<(String, String)> {
    fn andar(raiz: &Path, p: &Path, out: &mut Vec<(String, String)>) {
        for e in fs::read_dir(p).unwrap().flatten() {
            let path = e.path();
            if path.is_dir() {
                andar(raiz, &path, out);
            } else {
                let rel = path.strip_prefix(raiz).unwrap().to_string_lossy().replace('\\', "/");
                out.push((rel, fs::read_to_string(&path).unwrap_or_else(|_| "<binário>".into())));
            }
        }
    }
    let mut out = Vec::new();
    andar(pasta, pasta, &mut out);
    out.sort();
    out
}

const ANTIGO: &[(&str, &str)] = &[
    ("westplay.exe", "exe 2.5.3"),
    ("westplay.dll", "dll 2.5.3"),
    ("ui/index.html", "index antigo"),
    ("ui/assets/velho.js", "js antigo"),
    ("uninstall.exe", "desinstalador do Windows"),
];
const NOVO: &[(&str, &str)] = &[
    ("westplay.exe", "exe 2.5.4"),
    ("westplay.dll", "dll 2.5.4"),
    ("ui/index.html", "index novo"),
    ("ui/assets/novo.js", "js novo"),
];

fn cenario() -> Cenario {
    let tmp = tempfile::tempdir().unwrap();
    let app = tmp.path().join("MaxDevMod");
    let dados = tmp.path().join("Launcher");
    let fonte = tmp.path().join("fonte");
    let release = tmp.path().join("release");
    escrever(&app, ANTIGO);
    escrever(&fonte, NOVO);
    let dados_release = Dados {
        versao: "2.5.4".into(),
        canal: "estavel".into(),
        data: "2026-12-01".into(),
        notas: "- teste".into(),
        launcher_minimo: "0.2.0".into(),
        jogos_testados: "1.62.*".into(),
        tag: "v2.5.4".into(),
    };
    let manifesto = publicacao::montar(&fonte, &release, &dados_release, ORIGEM).unwrap();
    let zip = release.join("maxdevmod-2.5.4.zip");
    Cenario { pastas: Pastas { app, dados }, release, manifesto, zip, _tmp: tmp }
}

fn preparar(c: &Cenario) -> PathBuf {
    let preparado = c.pastas.preparo().join("2.5.4").join("arquivos");
    instalador::extrair_e_conferir(&c.zip, &c.manifesto, &preparado).unwrap();
    preparado
}

fn sem_progresso() -> impl FnMut(instalador::Etapa, u64, u64) {
    |_, _, _| {}
}

#[test]
fn atualizacao_completa_troca_so_o_que_esta_no_manifesto() {
    let c = cenario();
    let preparado = preparar(&c);
    instalador::aplicar(&c.pastas, &c.manifesto, &preparado, Some("2.5.3"), &mut sem_progresso()).unwrap();
    let depois = foto(&c.pastas.app);
    for (caminho, conteudo) in NOVO {
        assert!(depois.contains(&(caminho.to_string(), conteudo.to_string())), "{caminho}");
    }
    // O desinstalador e os arquivos antigos que a versão nova não usa ficam como estavam.
    assert!(depois.contains(&("uninstall.exe".into(), "desinstalador do Windows".into())));
    assert!(depois.contains(&("ui/assets/velho.js".into(), "js antigo".into())));
    assert!(instalador::transacao_pendente(&c.pastas).is_none());
    // O backup guarda a versão anterior.
    let backups: Vec<_> = fs::read_dir(c.pastas.backups()).unwrap().flatten().collect();
    assert_eq!(backups.len(), 1);
    assert_eq!(fs::read_to_string(backups[0].path().join("westplay.exe")).unwrap(), "exe 2.5.3");
}

#[test]
fn falha_no_meio_da_troca_devolve_tudo() {
    let c = cenario();
    let antes = foto(&c.pastas.app);
    let preparado = preparar(&c);
    let mut trocados = 0;
    let erro = instalador::aplicar_com(&c.pastas, &c.manifesto, &preparado, Some("2.5.3"), &mut sem_progresso(), &mut |_| {
        trocados += 1;
        if trocados == 3 { Err(io::Error::other("disco cheio simulado")) } else { Ok(()) }
    })
    .unwrap_err();
    assert!(matches!(erro, ErroInstalacao::FalhaAoAplicar { restaurado: true, .. }), "{erro}");
    assert_eq!(foto(&c.pastas.app), antes, "a pasta do app tem de voltar exatamente como era");
    assert!(instalador::transacao_pendente(&c.pastas).is_none());
}

#[test]
fn queda_no_meio_da_troca_e_restaurada_na_proxima_abertura() {
    let c = cenario();
    let antes = foto(&c.pastas.app);
    let preparado = preparar(&c);
    // Simula o Launcher morrendo depois de trocar dois arquivos: o gancho entra em pânico, como uma queda.
    let mut trocados = 0;
    let resultado = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = instalador::aplicar_com(&c.pastas, &c.manifesto, &preparado, Some("2.5.3"), &mut sem_progresso(), &mut |_| {
            trocados += 1;
            if trocados == 3 {
                panic!("queda simulada");
            }
            Ok(())
        });
    }));
    assert!(resultado.is_err());
    assert_ne!(foto(&c.pastas.app), antes, "a queda deixou a pasta pela metade");
    let pendente = instalador::transacao_pendente(&c.pastas).expect("a transação ficou em disco");
    assert_eq!(pendente.versao_anterior.as_deref(), Some("2.5.3"));
    // Outra atualização é recusada até restaurar.
    let erro = instalador::aplicar(&c.pastas, &c.manifesto, &preparado, Some("2.5.3"), &mut sem_progresso()).unwrap_err();
    assert!(matches!(erro, ErroInstalacao::TransacaoPendente));
    instalador::restaurar(&c.pastas).unwrap();
    assert_eq!(foto(&c.pastas.app), antes);
    assert!(instalador::transacao_pendente(&c.pastas).is_none());
}

#[test]
fn hash_incorreto_recusa_o_pacote_sem_tocar_no_app() {
    let mut c = cenario();
    let antes = foto(&c.pastas.app);
    c.manifesto.arquivos[0].sha256 = "0".repeat(64);
    let erro = instalador::extrair_e_conferir(&c.zip, &c.manifesto, &c.pastas.preparo().join("x")).unwrap_err();
    assert!(matches!(erro, ErroInstalacao::HashIncorreto(_)), "{erro}");
    assert_eq!(foto(&c.pastas.app), antes);
}

#[test]
fn arquivo_fora_do_manifesto_ou_faltando_recusa_o_pacote() {
    let mut c = cenario();
    let removido = c.manifesto.arquivos.pop().unwrap();
    let erro = instalador::extrair_e_conferir(&c.zip, &c.manifesto, &c.pastas.preparo().join("x")).unwrap_err();
    assert!(matches!(erro, ErroInstalacao::ArquivoInesperado(_)), "{erro}");

    let mut c = cenario();
    c.manifesto.arquivos.push(removido.clone());
    c.manifesto.arquivos.last_mut().unwrap().caminho = "ui/sumiu.js".into();
    let erro = instalador::extrair_e_conferir(&c.zip, &c.manifesto, &c.pastas.preparo().join("x")).unwrap_err();
    assert!(matches!(erro, ErroInstalacao::ArquivoFaltando(_)), "{erro}");
}

#[test]
fn zip_com_caminho_para_fora_da_pasta_e_recusado() {
    let c = cenario();
    // Um pacote adulterado tentando escrever fora da pasta do app.
    let zip = c.release.join("malicioso.zip");
    let mut z = zip::ZipWriter::new(fs::File::create(&zip).unwrap());
    z.start_file("../../fora.dll", zip::write::SimpleFileOptions::default()).unwrap();
    z.write_all(b"x").unwrap();
    z.finish().unwrap();
    let mut m = c.manifesto.clone();
    m.arquivos[0].caminho = "../../fora.dll".into();
    let destino = c.pastas.preparo().join("x");
    assert!(instalador::extrair_e_conferir(&zip, &m, &destino).is_err());
    assert!(!c.pastas.preparo().parent().unwrap().join("fora.dll").exists());
    assert!(!destino.parent().unwrap().parent().unwrap().join("fora.dll").exists());
}

#[test]
fn arquivo_em_uso_cancela_antes_de_mexer() {
    let c = cenario();
    let antes = foto(&c.pastas.app);
    let preparado = preparar(&c);
    // O MaxDevMod aberto segura o executável dele (aqui: aberto sem compartilhar).
    let _aberto = fs::OpenOptions::new().read(true).share_mode(0).open(c.pastas.app.join("westplay.exe")).unwrap();
    let erro = instalador::aplicar(&c.pastas, &c.manifesto, &preparado, Some("2.5.3"), &mut sem_progresso()).unwrap_err();
    assert!(matches!(&erro, ErroInstalacao::ArquivoEmUso(c) if c == "westplay.exe"), "{erro}");
    drop(_aberto);
    assert_eq!(foto(&c.pastas.app), antes);
    assert!(instalador::transacao_pendente(&c.pastas).is_none());
}

#[test]
fn backup_adulterado_nao_e_usado_e_a_transacao_fica() {
    let c = cenario();
    let preparado = preparar(&c);
    let mut trocados = 0;
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = instalador::aplicar_com(&c.pastas, &c.manifesto, &preparado, Some("2.5.3"), &mut sem_progresso(), &mut |_| {
            trocados += 1;
            if trocados == 2 {
                panic!("queda simulada");
            }
            Ok(())
        });
    }));
    let pendente = instalador::transacao_pendente(&c.pastas).unwrap();
    fs::write(pendente.backup.join("westplay.exe"), "adulterado").unwrap();
    assert!(instalador::restaurar(&c.pastas).is_err());
    // A transação e o backup ficam para outra tentativa ou ajuda manual; nada é reinstalado sozinho.
    assert!(instalador::transacao_pendente(&c.pastas).is_some());
    assert!(pendente.backup.exists());
}


/// O Launcher troca a si mesmo: o `MaxDevMod.exe` rodando não pode ser sobrescrito, mas é posto de lado
/// (`.maxdev-velho`) e o novo entra no lugar. O processo continua rodando até reiniciar, e a próxima abertura
/// apaga o velho.
#[test]
fn troca_o_executavel_do_launcher_em_uso() {
    let tmp = tempfile::tempdir().unwrap();
    let app = tmp.path().join("Programs").join("MaxDevMod");
    let dados = tmp.path().join("Launcher");
    let fonte = tmp.path().join("fonte");
    let release = tmp.path().join("release");
    // Um executável de verdade, para o Windows segurar a imagem dele enquanto roda.
    let ping = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join(r"System32\PING.EXE");
    fs::create_dir_all(&app).unwrap();
    fs::copy(&ping, app.join("MaxDevMod.exe")).unwrap();
    escrever(&app, &[("ui/cabin.html", "cabine 0.4.1")]);
    escrever(&fonte, &[("MaxDevMod.exe", "launcher 0.4.2"), ("ui/cabin.html", "cabine 0.4.2")]);
    let dados_release = Dados {
        versao: "0.4.2".into(),
        canal: "estavel".into(),
        data: "2026-12-02".into(),
        notas: "- teste".into(),
        launcher_minimo: "0.4.1".into(),
        jogos_testados: "1.62.*".into(),
        tag: "launcher-v0.4.2".into(),
    };
    let manifesto = publicacao::montar(&fonte, &release, &dados_release, ORIGEM).unwrap();
    let pastas = Pastas { app: app.clone(), dados };
    let preparado = pastas.preparo().join("0.4.2").join("arquivos");
    instalador::extrair_e_conferir(&release.join("maxdevmod-0.4.2.zip"), &manifesto, &preparado).unwrap();

    let mut rodando = std::process::Command::new(app.join("MaxDevMod.exe"))
        .args(["-n", "30", "127.0.0.1"])
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(300));
    // Sobrescrever direto falha (é isso que a troca por renomeação resolve).
    assert!(fs::OpenOptions::new().write(true).open(app.join("MaxDevMod.exe")).is_err(), "o exe devia estar em uso");

    let resultado = instalador::aplicar(&pastas, &manifesto, &preparado, Some("0.4.1"), &mut sem_progresso());
    let ainda_rodando = rodando.try_wait().unwrap().is_none();
    let _ = rodando.kill();
    let _ = rodando.wait();
    resultado.unwrap();
    assert!(ainda_rodando, "o Launcher em uso continua rodando até reiniciar");
    assert_eq!(fs::read_to_string(app.join("MaxDevMod.exe")).unwrap(), "launcher 0.4.2");
    assert_eq!(fs::read_to_string(app.join("ui/cabin.html")).unwrap(), "cabine 0.4.2");
    assert!(app.join("MaxDevMod.exe.maxdev-velho").is_file(), "o velho fica de lado até a próxima abertura");
    assert!(instalador::transacao_pendente(&pastas).is_none());

    instalador::limpar_velhos(&app);
    assert!(!app.join("MaxDevMod.exe.maxdev-velho").exists());
}

/// Trancado por outro programa (sem deixar renomear), o executável do Launcher é recusado antes de qualquer troca.
#[test]
fn executavel_do_launcher_trancado_recusa_antes_de_mexer() {
    let tmp = tempfile::tempdir().unwrap();
    let app = tmp.path().join("MaxDevMod");
    let fonte = tmp.path().join("fonte");
    let release = tmp.path().join("release");
    escrever(&app, &[("MaxDevMod.exe", "launcher 0.4.1")]);
    escrever(&fonte, &[("MaxDevMod.exe", "launcher 0.4.2")]);
    let dados_release = Dados {
        versao: "0.4.2".into(),
        canal: "estavel".into(),
        data: "2026-12-02".into(),
        notas: String::new(),
        launcher_minimo: "0.4.1".into(),
        jogos_testados: "1.62.*".into(),
        tag: "launcher-v0.4.2".into(),
    };
    let manifesto = publicacao::montar(&fonte, &release, &dados_release, ORIGEM).unwrap();
    let pastas = Pastas { app: app.clone(), dados: tmp.path().join("Launcher") };
    let _trava = fs::OpenOptions::new().read(true).share_mode(0).open(app.join("MaxDevMod.exe")).unwrap();
    let erro = instalador::conferir_em_uso(&pastas, &manifesto).unwrap_err();
    assert!(matches!(erro, ErroInstalacao::ArquivoEmUso(_)), "{erro:?}");
}
#[test]
fn mudancas_dizem_o_que_a_release_troca_nesta_pasta() {
    let tmp = tempfile::tempdir().unwrap();
    let (app, fonte, release) = (tmp.path().join("app"), tmp.path().join("fonte"), tmp.path().join("release"));
    let comum = [("MaxDevMod.exe", "launcher 0.4.2"), ("ui/index.html", "index"), ("LICENSE.txt", "licença")];
    escrever(&fonte, &comum);
    escrever(&fonte, &[("maxdevmod.dll", "plugin novo"), ("ui/assets/novo.js", "js novo")]);
    escrever(&app, &comum);
    escrever(&app, &[("maxdevmod.dll", "plugin velho")]);
    let dados = Dados {
        versao: "0.4.2".into(),
        canal: "estavel".into(),
        data: "2026-12-02".into(),
        notas: String::new(),
        launcher_minimo: "0.4.1".into(),
        jogos_testados: "1.62.*".into(),
        tag: "launcher-v0.4.2".into(),
    };
    let manifesto = publicacao::montar(&fonte, &release, &dados, ORIGEM).unwrap();
    let m = maxdev_launcher::atualizacao::mudancas(&manifesto, &app);
    // O Launcher e a licença são iguais; o plugin mudou; uma tela é nova.
    assert!(!m.launcher);
    assert!(m.plugin);
    assert_eq!((m.telas, m.outros), (1, 0));
    // Numa pasta vazia, tudo muda.
    let vazia = maxdev_launcher::atualizacao::mudancas(&manifesto, &tmp.path().join("nada"));
    assert!(vazia.launcher && vazia.plugin);
    assert_eq!((vazia.telas, vazia.outros), (2, 1));
}
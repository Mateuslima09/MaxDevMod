//! `maxdev-publicar`: monta o pacote e o manifesto de uma release do MaxDevMod.
//!
//! ```text
//! maxdev-publicar --app <pasta com os arquivos do app> --versao 2.5.4 --notas notas.md --saida <pasta>
//!                 [--canal estavel] [--data AAAA-MM-DD] [--tag v2.5.4] [--launcher-minimo 0.2.0]
//!                 [--jogos 1.62.*] [--origem <url base, só para testes>]
//! ```
//!
//! Depois, assine o manifesto com a sua chave (a senha é pedida pelo `tauri signer`):
//! `npx.cmd @tauri-apps/cli signer sign -f "$HOME\.tauri\maxdevmod.key" <saida>\maxdevmod-manifesto.json`
//! e suba os três arquivos na release (pacote .zip, manifesto .json, assinatura .json.sig).

use std::path::PathBuf;
use std::process::ExitCode;

use maxdev_launcher::manifesto::ORIGEM_PACOTES;
use maxdev_launcher::publicacao::{Dados, montar, nome_pacote};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let valor = |nome: &str| args.iter().position(|a| a == nome).and_then(|i| args.get(i + 1)).cloned();
    let (Some(app), Some(versao), Some(saida)) = (valor("--app"), valor("--versao"), valor("--saida")) else {
        eprintln!("uso: maxdev-publicar --app <pasta> --versao <x.y.z> --saida <pasta> [--notas arquivo.md] [--canal estavel|beta] [--data AAAA-MM-DD] [--tag vX] [--launcher-minimo x.y.z] [--jogos 1.62.*]");
        return ExitCode::from(2);
    };
    let notas = match valor("--notas") {
        Some(arquivo) => match std::fs::read_to_string(&arquivo) {
            Ok(t) => t.trim().to_owned(),
            Err(e) => {
                eprintln!("não deu para ler {arquivo}: {e}");
                return ExitCode::FAILURE;
            }
        },
        None => String::new(),
    };
    let dados = Dados {
        tag: valor("--tag").unwrap_or_else(|| format!("v{versao}")),
        versao,
        canal: valor("--canal").unwrap_or_else(|| "estavel".into()),
        data: valor("--data").unwrap_or_default(),
        notas,
        launcher_minimo: valor("--launcher-minimo").unwrap_or_else(|| env!("CARGO_PKG_VERSION").into()),
        jogos_testados: valor("--jogos").unwrap_or_else(|| westplay_setup::game::TESTED_VERSIONS.into()),
    };
    if dados.data.len() != 10 {
        eprintln!("informe --data AAAA-MM-DD");
        return ExitCode::from(2);
    }
    let origem = valor("--origem").unwrap_or_else(|| ORIGEM_PACOTES.into());
    let saida = PathBuf::from(saida);
    let manifesto = match montar(&PathBuf::from(app), &saida, &dados, &origem) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("falhou: {e}");
            return ExitCode::FAILURE;
        }
    };
    let caminho = saida.join("maxdevmod-manifesto.json");
    if let Err(e) = std::fs::write(&caminho, serde_json::to_vec_pretty(&manifesto).expect("serializável")) {
        eprintln!("não deu para gravar o manifesto: {e}");
        return ExitCode::FAILURE;
    }
    println!("Pacote:    {} ({} arquivos, {} bytes)", saida.join(nome_pacote(&manifesto.versao)).display(), manifesto.arquivos.len(), manifesto.pacote.tamanho);
    println!("Manifesto: {}", caminho.display());
    println!("SHA-256:   {}", manifesto.pacote.sha256);
    println!();
    println!("Agora assine o manifesto com a sua chave:");
    println!("  npx.cmd @tauri-apps/cli signer sign -f \"$HOME\\.tauri\\maxdevmod.key\" \"{}\"", caminho.display());
    println!("e suba na release {}: o .zip, o maxdevmod-manifesto.json e o maxdevmod-manifesto.json.sig.", dados.tag);
    ExitCode::SUCCESS
}

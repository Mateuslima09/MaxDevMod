//! Montar uma release: o pacote `.zip` com os arquivos da pasta do app e o manifesto que descreve cada um.
//! Usado pela ferramenta `maxdev-publicar` e pelos testes (para criar releases de teste iguais às reais).

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use zip::write::SimpleFileOptions;

use crate::manifesto::{Arquivo, FORMATO, Manifesto, PRODUTO, PROTEGIDOS, Pacote, caminho_seguro};

/// O que a release diz de si (o resto vem dos arquivos).
pub struct Dados {
    pub versao: String,
    pub canal: String,
    pub data: String,
    pub notas: String,
    pub launcher_minimo: String,
    pub jogos_testados: String,
    /// Tag da release no GitHub: `v2.5.4`.
    pub tag: String,
}

/// Nome do pacote de uma versão.
pub fn nome_pacote(versao: &str) -> String {
    format!("maxdevmod-{versao}.zip")
}

/// Coisas que nunca podem ir num pacote: dados de navegador (logins, cookies) e arquivos pessoais do app
/// (configurações, carteira, chave do celular). Achou uma: a publicação para, em vez de espalhar dados de alguém.
const PESSOAIS: &[&str] = &[
    "ebwebview", "cookies", "cookies-journal", "login data", "local state", "web data", "network", "local storage",
    "session storage", "indexeddb", "settings.json", "setup.json", "phone_key.txt", "app.westplay",
];
/// Começos de nome que também são pessoais (os perfis de cada serviço, as carteiras do jogo).
const PESSOAIS_INICIO: &[&str] = &["webview2", "wallet"];

/// Se o caminho (relativo, com `/`) parece dado pessoal: alguma parte dele é um nome de [`PESSOAIS`], começa por
/// [`PESSOAIS_INICIO`], ou é um banco do navegador (`.ldb`).
pub fn pessoal(caminho: &str) -> bool {
    caminho.split('/').any(|parte| {
        let parte = parte.to_lowercase();
        PESSOAIS.contains(&parte.as_str())
            || PESSOAIS_INICIO.iter().any(|p| parte.starts_with(p))
            || parte.ends_with(".ldb")
    })
}

fn listar(raiz: &Path, pasta: &Path, saida: &mut Vec<(String, PathBuf)>) -> io::Result<()> {
    for entrada in fs::read_dir(pasta)? {
        let path = entrada?.path();
        let relativo = path.strip_prefix(raiz).expect("dentro da raiz").to_string_lossy().replace('\\', "/");
        if pessoal(&relativo) {
            return Err(io::Error::other(format!(
                "\"{relativo}\" parece dado pessoal (login, cookies ou configurações): pasta errada? Nada foi empacotado."
            )));
        }
        if path.is_dir() {
            listar(raiz, &path, saida)?;
            continue;
        }
        let relativo = path.strip_prefix(raiz).expect("dentro da raiz").to_string_lossy().replace('\\', "/");
        let do_instalador = PROTEGIDOS.iter().any(|p| p.eq_ignore_ascii_case(&relativo));
        let sobra = relativo.contains(".maxdev-") || relativo.ends_with(".tmp");
        if !do_instalador && !sobra {
            if !caminho_seguro(&relativo) {
                return Err(io::Error::other(format!("nome de arquivo não permitido: {relativo}")));
            }
            saida.push((relativo, path));
        }
    }
    Ok(())
}

fn sha256(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

/// Compacta `pasta_app` em `pasta_saida/maxdevmod-<versao>.zip` e devolve o manifesto da release (ainda sem
/// assinatura). `origem` é de onde o pacote será baixado (as releases oficiais, ou um servidor de teste).
pub fn montar(pasta_app: &Path, pasta_saida: &Path, dados: &Dados, origem: &str) -> io::Result<Manifesto> {
    let mut lista = Vec::new();
    listar(pasta_app, pasta_app, &mut lista)?;
    lista.sort_by(|a, b| a.0.cmp(&b.0));
    if lista.is_empty() {
        return Err(io::Error::other("pasta do app vazia"));
    }
    fs::create_dir_all(pasta_saida)?;
    let caminho_zip = pasta_saida.join(nome_pacote(&dados.versao));
    let mut zip = zip::ZipWriter::new(File::create(&caminho_zip)?);
    let opcoes = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut arquivos = Vec::new();
    for (relativo, path) in &lista {
        let mut conteudo = Vec::new();
        File::open(path)?.read_to_end(&mut conteudo)?;
        zip.start_file(relativo.as_str(), opcoes).map_err(io::Error::other)?;
        zip.write_all(&conteudo)?;
        arquivos.push(Arquivo { caminho: relativo.clone(), tamanho: conteudo.len() as u64, sha256: sha256(&conteudo) });
    }
    zip.finish().map_err(io::Error::other)?;
    let bytes_zip = fs::read(&caminho_zip)?;
    let manifesto = Manifesto {
        formato: FORMATO,
        produto: PRODUTO.into(),
        versao: dados.versao.clone(),
        canal: dados.canal.clone(),
        data: dados.data.clone(),
        notas: dados.notas.clone(),
        launcher_minimo: dados.launcher_minimo.clone(),
        jogos_testados: dados.jogos_testados.clone(),
        pacote: Pacote {
            url: format!("{origem}{}/{}", dados.tag, nome_pacote(&dados.versao)),
            tamanho: bytes_zip.len() as u64,
            sha256: sha256(&bytes_zip),
        },
        arquivos,
    };
    manifesto.validar(origem).map_err(|e| io::Error::other(e.to_string()))?;
    Ok(manifesto)
}


#[cfg(test)]
mod testes {
    use super::*;

    fn dados() -> Dados {
        Dados {
            versao: "2.5.4".into(),
            canal: "estavel".into(),
            data: "2026-12-01".into(),
            notas: String::new(),
            launcher_minimo: "0.2.0".into(),
            jogos_testados: "1.62.*".into(),
            tag: "v2.5.4".into(),
        }
    }

    #[test]
    fn reconhece_dados_pessoais() {
        for p in ["webview2/Default/Cookies", "EBWebView/Local State", "webview2-spotify/x", "settings.json", "wallet_ets2.json", "a/b/000003.ldb"] {
            assert!(pessoal(p), "{p}");
        }
        for p in ["westplay.exe", "westplay.dll", "ui/index.html", "ui/assets/network-icon.svg", "LICENSE.txt"] {
            assert!(!pessoal(p), "{p}");
        }
    }

    #[test]
    fn recusa_empacotar_uma_pasta_com_logins() {
        let tmp = tempfile::tempdir().unwrap();
        let app = tmp.path().join("app");
        std::fs::create_dir_all(app.join("webview2").join("Default")).unwrap();
        std::fs::write(app.join("westplay.exe"), "exe").unwrap();
        std::fs::write(app.join("webview2").join("Default").join("Cookies"), "segredo").unwrap();
        let saida = tmp.path().join("release");
        let erro = montar(&app, &saida, &dados(), crate::manifesto::ORIGEM_PACOTES).unwrap_err();
        assert!(erro.to_string().contains("dado pessoal"), "{erro}");
        assert!(!saida.join("maxdevmod-2.5.4.zip").exists(), "nada pode ter sido empacotado");
    }
}

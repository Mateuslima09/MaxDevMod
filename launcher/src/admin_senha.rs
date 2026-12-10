//! Escolhas do dono sobre a senha do modo administrador: **desligar a senha** (o Launcher entra direto) e
//! **redefinir a senha** (uma senha nova, escolhida por ele). Tudo em `admin.json`, na pasta do Launcher.
//!
//! Nenhuma das duas deixa um arquivo forjado abrir o modo administrador, porque as duas guardam a senha original
//! (a do `HASH` em [`crate::admin`]), que é conferida de novo a cada entrada. Quem não sabe a senha original não
//! consegue montar um `admin.json` que passe.
//!
//! - **Senha desligada**: a senha original, protegida pelo Windows (DPAPI): só a mesma conta do Windows, neste PC,
//!   consegue abrir. Ao abrir o Launcher, ela é aberta e conferida; se confere, o modo administrador libera sozinho.
//! - **Senha redefinida**: sal + conferência da senha nova (PBKDF2, as mesmas 600 mil iterações) e a senha original
//!   cifrada com a chave tirada da senha nova. Entrar com a nova abre a original, que é conferida.
//! - A senha original **sempre** funciona também: é o jeito de entrar se o dono esquecer a nova (apagar o
//!   `admin.json` também volta tudo ao normal).

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::admin::{self, pbkdf2_sha256};

const NOME: &str = "admin.json";
/// Senhas novas mais curtas que isso são recusadas.
pub const MINIMO: usize = 4;
const MAXIMO: usize = 128;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Guardado {
    /// Senha desligada: a senha original protegida pelo Windows (hex).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sem_senha: Option<String>,
    /// Senha redefinida.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    propria: Option<Propria>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
struct Propria {
    /// Sal da senha nova (hex, 16 bytes).
    sal: String,
    /// SHA-256 da chave da senha nova com "confere" (hex): diz se a senha nova está certa.
    confere: String,
    /// A senha original cifrada com a chave da senha nova (hex).
    original: String,
}

/// O que a tela mostra.
#[derive(Clone, Copy, Debug, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Situacao {
    /// A senha está sendo pedida (falso: senha desligada).
    pub pede_senha: bool,
    /// Há uma senha nova no lugar da original.
    pub senha_propria: bool,
}

/// O `admin.json` de uma pasta, com a conferência da senha original e o número de iterações (os testes usam outros).
pub struct Arquivo {
    caminho: PathBuf,
    confere: fn(&str) -> bool,
    iteracoes: u32,
}

impl Arquivo {
    /// O arquivo do Launcher (`%LOCALAPPDATA%\MaxDevMod Launcher\admin.json`).
    pub fn deste_pc() -> Option<Self> {
        crate::pasta_dados().map(|dir| Self::em(&dir, admin::senha_confere, admin::ITERACOES))
    }

    pub fn em(dir: &Path, confere: fn(&str) -> bool, iteracoes: u32) -> Self {
        Self { caminho: dir.join(NOME), confere, iteracoes }
    }

    fn ler(&self) -> Guardado {
        std::fs::read(&self.caminho).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    fn gravar(&self, g: &Guardado) -> std::io::Result<()> {
        if *g == Guardado::default() {
            return match std::fs::remove_file(&self.caminho) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            };
        }
        if let Some(dir) = self.caminho.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let temp = self.caminho.with_extension("json.novo");
        std::fs::write(&temp, serde_json::to_vec_pretty(g).map_err(std::io::Error::other)?)?;
        std::fs::rename(&temp, &self.caminho)
    }

    pub fn situacao(&self) -> Situacao {
        let g = self.ler();
        Situacao { pede_senha: g.sem_senha.is_none(), senha_propria: g.propria.is_some() }
    }

    /// Confere `senha` (a original ou a redefinida). Certa, devolve a senha original.
    pub fn entrar(&self, senha: &str) -> Option<String> {
        if (self.confere)(senha) {
            return Some(senha.to_owned());
        }
        let p = self.ler().propria?;
        let sal = hex::decode(&p.sal).ok()?;
        let chave = pbkdf2_sha256(senha.as_bytes(), &sal, self.iteracoes);
        if !igual(&conferencia(&chave), &hex::decode(&p.confere).ok()?) {
            return None;
        }
        let original = String::from_utf8(cifrar(&chave, &hex::decode(&p.original).ok()?)).ok()?;
        (self.confere)(&original).then_some(original)
    }

    /// Com a senha desligada (e a original guardada conferindo), devolve a senha original.
    pub fn entrar_sem_senha(&self) -> Option<String> {
        let guardada = hex::decode(self.ler().sem_senha?).ok()?;
        let original = String::from_utf8(protecao::abrir(&guardada)?).ok()?;
        (self.confere)(&original).then_some(original)
    }

    /// Liga (`true`) ou desliga a senha. `original` precisa ser a senha original (vem de [`Self::entrar`]).
    pub fn pedir_senha(&self, pedir: bool, original: &str) -> Result<Situacao, String> {
        let mut g = self.ler();
        if pedir {
            g.sem_senha = None;
        } else {
            if !(self.confere)(original) {
                return Err("bloqueado".into());
            }
            let guardada = protecao::fechar(original.as_bytes()).ok_or("O Windows não protegeu a senha.")?;
            g.sem_senha = Some(hex::encode(guardada));
        }
        self.gravar(&g).map_err(|e| e.to_string())?;
        Ok(self.situacao())
    }

    /// Troca a senha por `nova`. `original` precisa ser a senha original (vem de [`Self::entrar`]).
    pub fn redefinir(&self, original: &str, nova: &str) -> Result<Situacao, String> {
        let n = nova.chars().count();
        if n < MINIMO {
            return Err(format!("invalido: A senha nova precisa de pelo menos {MINIMO} caracteres."));
        }
        if n > MAXIMO {
            return Err(format!("invalido: A senha nova pode ter no máximo {MAXIMO} caracteres."));
        }
        if !(self.confere)(original) {
            return Err("bloqueado".into());
        }
        let mut g = self.ler();
        if nova == original {
            g.propria = None;
        } else {
            let sal = sal_novo();
            let chave = pbkdf2_sha256(nova.as_bytes(), &sal, self.iteracoes);
            g.propria = Some(Propria {
                sal: hex::encode(sal),
                confere: hex::encode(conferencia(&chave)),
                original: hex::encode(cifrar(&chave, original.as_bytes())),
            });
        }
        self.gravar(&g).map_err(|e| e.to_string())?;
        Ok(self.situacao())
    }

    /// Volta a usar só a senha original.
    pub fn voltar_a_original(&self) -> Result<Situacao, String> {
        let mut g = self.ler();
        g.propria = None;
        self.gravar(&g).map_err(|e| e.to_string())?;
        Ok(self.situacao())
    }
}

fn conferencia(chave: &[u8; 32]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(chave);
    h.update(b"maxdevmod-admin-confere");
    h.finalize().into()
}

/// Cifra (e decifra: é a mesma conta) com um fluxo SHA-256(chave, "cifra", bloco).
fn cifrar(chave: &[u8; 32], dados: &[u8]) -> Vec<u8> {
    dados
        .chunks(32)
        .enumerate()
        .flat_map(|(i, pedaco)| {
            let mut h = Sha256::new();
            h.update(chave);
            h.update(b"maxdevmod-admin-cifra");
            h.update((i as u32).to_be_bytes());
            let fluxo: [u8; 32] = h.finalize().into();
            pedaco.iter().zip(fluxo).map(|(a, b)| a ^ b).collect::<Vec<_>>()
        })
        .collect()
}

fn igual(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |dif, (x, y)| dif | (x ^ y)) == 0
}

/// Sal novo: não precisa ser secreto, só diferente a cada vez.
fn sal_novo() -> [u8; 16] {
    let mut h = Sha256::new();
    let agora = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    h.update(agora.to_le_bytes());
    h.update(std::process::id().to_le_bytes());
    let local = 0u8;
    h.update((&local as *const u8 as usize).to_le_bytes());
    if let Some(guardada) = protecao::fechar(&agora.to_le_bytes()) {
        h.update(guardada); // a proteção do Windows mistura bytes aleatórios
    }
    let tudo: [u8; 32] = h.finalize().into();
    let mut sal = [0u8; 16];
    sal.copy_from_slice(&tudo[..16]);
    sal
}

/// A proteção de dados do Windows (DPAPI), presa à conta do Windows deste PC.
#[cfg(windows)]
mod protecao {
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    };
    use windows::core::PCWSTR;

    const ENTROPIA: &[u8] = b"MaxDevMod Launcher admin";

    fn blob(dados: &[u8]) -> CRYPT_INTEGER_BLOB {
        CRYPT_INTEGER_BLOB { cbData: dados.len() as u32, pbData: dados.as_ptr() as *mut u8 }
    }

    fn tirar(saida: CRYPT_INTEGER_BLOB) -> Vec<u8> {
        // SAFETY: o Windows devolveu `cbData` bytes em `pbData`, alocados com LocalAlloc; copiamos e liberamos.
        unsafe {
            let v = std::slice::from_raw_parts(saida.pbData, saida.cbData as usize).to_vec();
            let _ = LocalFree(Some(HLOCAL(saida.pbData.cast())));
            v
        }
    }

    pub fn fechar(dados: &[u8]) -> Option<Vec<u8>> {
        let (entrada, entropia) = (blob(dados), blob(ENTROPIA));
        let mut saida = CRYPT_INTEGER_BLOB::default();
        // SAFETY: as entradas apontam para fatias vivas durante a chamada; a saída é liberada em `tirar`.
        unsafe {
            CryptProtectData(
                &entrada,
                PCWSTR::null(),
                Some(&entropia),
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut saida,
            )
            .ok()?;
        }
        Some(tirar(saida))
    }

    pub fn abrir(dados: &[u8]) -> Option<Vec<u8>> {
        let (entrada, entropia) = (blob(dados), blob(ENTROPIA));
        let mut saida = CRYPT_INTEGER_BLOB::default();
        // SAFETY: como em `fechar`.
        unsafe {
            CryptUnprotectData(&entrada, None, Some(&entropia), None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut saida)
                .ok()?;
        }
        Some(tirar(saida))
    }
}

/// Fora do Windows (só nos testes): sem proteção, só uma marca para não aceitar qualquer coisa.
#[cfg(not(windows))]
mod protecao {
    const MARCA: &[u8] = b"teste:";

    pub fn fechar(dados: &[u8]) -> Option<Vec<u8>> {
        Some([MARCA, dados].concat())
    }

    pub fn abrir(dados: &[u8]) -> Option<Vec<u8>> {
        dados.strip_prefix(MARCA).map(<[u8]>::to_vec)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    const ORIGINAL: &str = "original-de-teste";

    fn confere(s: &str) -> bool {
        s == ORIGINAL
    }

    fn arquivo(dir: &Path) -> Arquivo {
        Arquivo::em(dir, confere, 2)
    }

    #[test]
    fn sem_arquivo_pede_a_senha_original() {
        let dir = tempfile::tempdir().unwrap();
        let a = arquivo(dir.path());
        assert_eq!(a.situacao(), Situacao { pede_senha: true, senha_propria: false });
        assert_eq!(a.entrar(ORIGINAL).as_deref(), Some(ORIGINAL));
        assert_eq!(a.entrar("outra"), None);
        assert_eq!(a.entrar_sem_senha(), None);
    }

    #[test]
    fn desligar_e_ligar_a_senha() {
        let dir = tempfile::tempdir().unwrap();
        let a = arquivo(dir.path());
        assert_eq!(a.pedir_senha(false, "errada"), Err("bloqueado".into()));
        assert!(!a.pedir_senha(false, ORIGINAL).unwrap().pede_senha);
        assert_eq!(a.entrar_sem_senha().as_deref(), Some(ORIGINAL));
        assert!(a.pedir_senha(true, ORIGINAL).unwrap().pede_senha);
        assert_eq!(a.entrar_sem_senha(), None);
        assert!(!dir.path().join(NOME).exists(), "sem nada guardado, o arquivo sai");
    }

    #[test]
    fn arquivo_forjado_nao_entra() {
        let dir = tempfile::tempdir().unwrap();
        let a = arquivo(dir.path());
        let falsa = hex::encode(protecao::fechar(b"chute").unwrap());
        std::fs::write(dir.path().join(NOME), format!(r#"{{"semSenha":"{falsa}"}}"#)).unwrap();
        assert!(!a.situacao().pede_senha);
        assert_eq!(a.entrar_sem_senha(), None);

        // Uma "senha própria" montada sem saber a original também não passa.
        let sal = [7u8; 16];
        let chave = pbkdf2_sha256(b"minha", &sal, 2);
        let g = Guardado {
            sem_senha: None,
            propria: Some(Propria {
                sal: hex::encode(sal),
                confere: hex::encode(conferencia(&chave)),
                original: hex::encode(cifrar(&chave, b"chute")),
            }),
        };
        a.gravar(&g).unwrap();
        assert_eq!(a.entrar("minha"), None);
    }

    #[test]
    fn redefinir_a_senha() {
        let dir = tempfile::tempdir().unwrap();
        let a = arquivo(dir.path());
        assert!(a.redefinir(ORIGINAL, "abc").unwrap_err().starts_with("invalido:"));
        assert_eq!(a.redefinir("errada", "nova-senha"), Err("bloqueado".into()));
        assert!(a.redefinir(ORIGINAL, "nova-senha").unwrap().senha_propria);
        assert_eq!(a.entrar("nova-senha").as_deref(), Some(ORIGINAL));
        assert_eq!(a.entrar("nova-senh"), None);
        assert_eq!(a.entrar(ORIGINAL).as_deref(), Some(ORIGINAL), "a original continua valendo");
        // Uma senha nova longa (mais de um bloco do fluxo).
        let longa = "uma senha bem comprida, com mais de trinta e dois caracteres";
        a.redefinir(ORIGINAL, longa).unwrap();
        assert_eq!(a.entrar(longa).as_deref(), Some(ORIGINAL));
        assert_eq!(a.entrar("nova-senha"), None);
        assert!(!a.voltar_a_original().unwrap().senha_propria);
        assert_eq!(a.entrar(longa), None);
    }

    #[test]
    fn redefinir_mantem_a_senha_desligada() {
        let dir = tempfile::tempdir().unwrap();
        let a = arquivo(dir.path());
        a.pedir_senha(false, ORIGINAL).unwrap();
        let s = a.redefinir(ORIGINAL, "nova-senha").unwrap();
        assert_eq!(s, Situacao { pede_senha: false, senha_propria: true });
        assert_eq!(a.entrar_sem_senha().as_deref(), Some(ORIGINAL));
    }

    #[test]
    fn cifrar_duas_vezes_volta_ao_original() {
        let chave = [3u8; 32];
        let texto = b"qualquer coisa com mais de trinta e dois bytes aqui";
        assert_ne!(cifrar(&chave, texto), texto.to_vec());
        assert_eq!(cifrar(&chave, &cifrar(&chave, texto)), texto.to_vec());
    }
}

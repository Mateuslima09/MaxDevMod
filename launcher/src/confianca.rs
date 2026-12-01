//! Quem publicou: o manifesto de cada release é assinado com a chave privada do MaxDevMod (minisign, a mesma do
//! `tauri signer`), e o Launcher só aceita o que a chave pública dele confirma. O SHA-256 diz que o arquivo é o
//! publicado; a assinatura diz quem publicou. A chave privada nunca entra no código nem no repositório.
//!
//! A chave pública fica em `launcher/chave.pub` (o conteúdo do `.pub` gerado pelo `tauri signer generate`). Vazia,
//! o Launcher recusa qualquer atualização.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use minisign_verify::{PublicKey, Signature};

const CHAVE_EMBUTIDA: &str = include_str!("../chave.pub");

/// A chave pública do MaxDevMod (base64, como o `tauri signer` a escreve), se este Launcher tiver uma.
pub fn chave_publica() -> Option<String> {
    // Só em builds de desenvolvimento: uma chave de teste, para os testes de ponta a ponta. Um Launcher de
    // release nunca lê isto.
    #[cfg(debug_assertions)]
    if let Ok(chave) = std::env::var("MAXDEV_CHAVE_TESTE") {
        return Some(chave.trim().to_owned());
    }
    let chave = CHAVE_EMBUTIDA.trim();
    (!chave.is_empty()).then(|| chave.to_owned())
}

fn texto_base64(b64: &str) -> Result<String, String> {
    let bytes = STANDARD.decode(b64.trim()).map_err(|_| "base64 inválido".to_owned())?;
    String::from_utf8(bytes).map_err(|_| "texto inválido".to_owned())
}

/// Confere `dados` contra a `assinatura` (o `.sig`, base64) com a `chave` pública (base64).
pub fn conferir(dados: &[u8], assinatura: &str, chave: &str) -> Result<(), String> {
    let chave = PublicKey::decode(&texto_base64(chave)?).map_err(|e| format!("chave: {e}"))?;
    let assinatura = Signature::decode(&texto_base64(assinatura)?).map_err(|e| format!("assinatura: {e}"))?;
    chave.verify(dados, &assinatura, false).map_err(|e| format!("não confere: {e}"))
}

#[cfg(test)]
mod testes {
    use super::*;

    // Chave e assinatura de TESTE, geradas com `tauri signer` (a chave privada foi descartada). Assinam `ola`.
    const CHAVE: &str = include_str!("../tests/fixtures/teste.key.pub");
    const ASSINATURA: &str = include_str!("../tests/fixtures/ola.txt.sig");

    #[test]
    fn aceita_o_que_a_chave_assinou() {
        assert_eq!(conferir(b"ola", ASSINATURA, CHAVE), Ok(()));
    }

    #[test]
    fn a_chave_embutida_do_maxdevmod_e_uma_chave_valida() {
        let chave = CHAVE_EMBUTIDA.trim();
        assert!(!chave.is_empty(), "launcher/chave.pub vazio: atualizações desligadas");
        let texto = texto_base64(chave).expect("base64");
        assert!(PublicKey::decode(&texto).is_ok(), "não é uma chave pública minisign");
        // E não aceita o que a chave de teste assinou.
        assert!(conferir(b"ola", ASSINATURA, chave).is_err());
    }

    #[test]
    fn recusa_dados_alterados_e_lixo() {
        assert!(conferir(b"olA", ASSINATURA, CHAVE).is_err());
        assert!(conferir(b"ola", "nada", CHAVE).is_err());
        assert!(conferir(b"ola", ASSINATURA, "nada").is_err());
    }
}

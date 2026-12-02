//! Teste de ponta a ponta do fluxo real (rede, assinatura, download, SHA-256, backup, troca, verificação), contra
//! uma release de teste servida localmente e assinada com uma chave de teste. Não roda no `cargo test` comum:
//! precisa do roteiro `launcher/tools/testar-atualizacao.ps1`, que monta tudo numa pasta temporária e define:
//! `MAXDEV_CHAVE_TESTE`, `MAXDEV_MANIFESTO_TESTE`, `MAXDEV_ORIGEM_TESTE`, `MAXDEV_PASTA_APP_TESTE`,
//! `MAXDEV_DADOS_TESTE` e `MAXDEV_ESPERADO` (`sucesso` ou o código de falha esperado).

use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;

use maxdev_launcher::atualizacao::{self, Busca, Progresso};
use maxdev_launcher::deteccao;

#[test]
#[ignore = "precisa do roteiro tools/testar-atualizacao.ps1"]
fn atualizacao_de_ponta_a_ponta() {
    let esperado = std::env::var("MAXDEV_ESPERADO").expect("rode pelo roteiro");
    let pastas = deteccao::pastas().expect("pastas de teste");
    let etapas = Arc::new(Mutex::new(Vec::<u8>::new()));
    let resultado = tauri::async_runtime::block_on(async {
        let (manifesto, busca) = atualizacao::procurar(Some("0.4.1")).await?;
        assert!(matches!(busca, Busca::Disponivel(_)), "devia oferecer a versão nova");
        let e = etapas.clone();
        let avisar: Arc<dyn Fn(Progresso) + Send + Sync> = Arc::new(move |p| {
            let mut e = e.lock().unwrap();
            if e.last() != Some(&p.etapa) {
                e.push(p.etapa);
            }
        });
        atualizacao::instalar(manifesto, pastas.clone(), Some("0.4.1".into()), Arc::new(AtomicBool::new(false)), avisar).await
    });
    let etapas = etapas.lock().unwrap().clone();
    println!("etapas percorridas: {etapas:?}");
    match resultado {
        Ok(()) => {
            assert_eq!(esperado, "sucesso", "devia falhar com {esperado}");
            assert_eq!(etapas, vec![3, 4, 5, 6, 7, 8]);
        }
        Err(falha) => {
            println!("falha: {} ({})", falha.codigo(), falha.detalhe());
            assert_eq!(falha.codigo(), esperado);
        }
    }
}

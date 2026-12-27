//! Um Launcher por vez, e o segundo clique no ícone **mostra a janela** do que já está aberto (dono, 2026-12-23: a
//! pessoa achava que não abria, mas ele estava perto do relógio). O primeiro cria um evento com nome; o segundo o
//! aciona e sai. Se quem está aberto é de uma versão antiga, sem o evento, o segundo diz onde ele está.

use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{
    CreateEventW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, SetEvent, WaitForSingleObject,
};
use windows::Win32::UI::WindowsAndMessaging::{
    ASFW_ANY, AllowSetForegroundWindow, MB_ICONINFORMATION, MB_OK, MB_SETFOREGROUND, MessageBoxW,
};
use windows_core::{PCWSTR, w};

const EVENTO: PCWSTR = w!("Local\\MaxDevModLauncher.Mostrar");

/// O pedido de mostrar a janela, do lado de quem já está aberto. Criado logo que o Launcher abre: um pedido que chega
/// antes de a janela existir fica guardado até alguém ouvir.
pub struct Pedidos(HANDLE);

// SAFETY: um handle de evento pode ser usado de qualquer thread.
unsafe impl Send for Pedidos {}

impl Pedidos {
    pub fn criar() -> Option<Self> {
        Self::com_nome(EVENTO)
    }

    fn com_nome(nome: PCWSTR) -> Option<Self> {
        // SAFETY: cria um evento de volta automática, com nome fixo; o handle é desta struct.
        unsafe { CreateEventW(None, false, false, nome) }.ok().map(Self)
    }

    /// Espera até `ms` por um pedido.
    fn esperar(&self, ms: u32) -> bool {
        // SAFETY: o handle vale enquanto a struct existir.
        unsafe { WaitForSingleObject(self.0, ms) == WAIT_OBJECT_0 }
    }

    /// Chama `mostrar` a cada pedido, numa thread própria, enquanto o Launcher estiver aberto.
    pub fn ouvir(self, mostrar: impl Fn() + Send + 'static) {
        std::thread::spawn(move || {
            while self.esperar(INFINITE) {
                mostrar();
            }
        });
    }
}

impl Drop for Pedidos {
    fn drop(&mut self) {
        // SAFETY: o handle é desta struct e não é mais usado.
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

fn pedir(nome: PCWSTR) -> bool {
    // SAFETY: abre o evento de nome fixo, aciona e fecha o handle.
    unsafe {
        let Ok(evento) = OpenEventW(EVENT_MODIFY_STATE, false, nome) else { return false };
        // Quem foi clicado agora é este: ele deixa o outro vir para a frente.
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        let feito = SetEvent(evento).is_ok();
        let _ = CloseHandle(evento);
        feito
    }
}

/// O segundo Launcher, antes de sair: pede ao primeiro que mostre a janela, ou diz onde ele está.
pub fn mostrar_o_aberto() {
    if pedir(EVENTO) {
        return;
    }
    // SAFETY: textos fixos terminados em zero.
    unsafe {
        MessageBoxW(
            None,
            w!(
                "O MaxDevMod já está aberto.\n\nEle está perto do relógio do Windows: clique na setinha ^ e depois no ícone do MaxDevMod.\n\nSe você acabou de instalar uma versão nova, clique nele com o botão direito, escolha Sair e abra de novo."
            ),
            w!("MaxDevMod Launcher"),
            MB_OK | MB_ICONINFORMATION | MB_SETFOREGROUND,
        );
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn o_segundo_clique_chega_ao_primeiro() {
        let nome = w!("Local\\MaxDevModLauncher.Teste.Mostrar");
        assert!(!pedir(nome), "ninguém aberto, ou uma versão antiga: cai no aviso");
        let pedidos = Pedidos::com_nome(nome).unwrap();
        assert!(!pedidos.esperar(0), "sem clique, nada");
        assert!(pedir(nome), "antes de ouvir: fica guardado");
        let (tx, rx) = mpsc::channel();
        pedidos.ouvir(move || {
            let _ = tx.send(());
        });
        rx.recv_timeout(Duration::from_secs(5)).expect("o guardado");
        assert!(pedir(nome));
        rx.recv_timeout(Duration::from_secs(5)).expect("e o seguinte");
        assert!(rx.recv_timeout(Duration::from_millis(200)).is_err(), "um pedido, uma vez");
    }
}

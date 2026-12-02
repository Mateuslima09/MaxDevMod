// MaxDevMod Launcher — Aviso de versão nova.
// Parte de ui/js, carregada em ordem pelo index.html (escopo global comum com as outras partes).

"use strict";

// ---------------- aviso de versão nova ----------------

estado.preferencias = { avisarVersaoNova: true, atualizarSozinho: true };
let relogioAviso = 0;

async function procurarEmSilencio() {
  const s = estado.situacao;
  if (!estado.preferencias.avisarVersaoNova || !s?.temChave || !s?.launcherInstalado || estado.atu.fase === "instalando") return;
  try {
    const r = await chamar("procurar_atualizacao");
    if (r.tipo === "disponivel" && estado.atu.fase !== "instalando") {
      const nova = estado.atu.oferta?.versao !== r.versao;
      Object.assign(estado.atu, { fase: "disponivel", oferta: r, falha: null });
      // "Instalar sozinho": só com o jogo fechado (com ele aberto, fica a oferta e tenta de novo na próxima busca).
      if (estado.preferencias.atualizarSozinho && !s.jogoAberto && !s.transacaoPendente) {
        instalar(true);
        return;
      }
      marcarNovidade();
      if (nova && !previa) tauri.window.getCurrentWindow().requestUserAttention(2).catch(() => {});
      desenhar();
    }
  } catch {
    // Sem internet ou sem release: tenta de novo na próxima vez, sem incomodar.
  }
}

function agendarAviso() {
  clearInterval(relogioAviso);
  if (!estado.preferencias.avisarVersaoNova) return;
  setTimeout(procurarEmSilencio, previa ? 1500 : 8000);
  relogioAviso = setInterval(procurarEmSilencio, 6 * 60 * 60 * 1000);
}


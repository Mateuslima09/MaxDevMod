// Etapa 6 (docs/launcher/MIGRACAO.md): na primeira abertura, o Launcher copia as pastas de dados antigas
// (app.westplay) para as de nome novo (MaxDevMod) antes de ligar o motor. Enquanto copia, um cartão no canto mostra
// "Trazendo seus dados"; se falhar, avisa que tudo continua nas pastas antigas. Some sozinho quando termina.

"use strict";

(function () {
  if (previa) return;
  let cartao = null;

  function mostrar(html) {
    if (!cartao) {
      cartao = document.createElement("div");
      cartao.setAttribute("role", "status");
      // Estilo pelo DOM (a política de segurança da janela não deixa `style` escrito no HTML).
      Object.assign(cartao.style, { position: "fixed", right: "20px", bottom: "20px", zIndex: "50", maxWidth: "380px" });
      document.body.appendChild(cartao);
    }
    cartao.innerHTML = html;
  }

  function tirar() {
    cartao?.remove();
    cartao = null;
  }

  async function olhar() {
    let e;
    try {
      e = await chamar("estado_dados");
    } catch {
      return; // Launcher sem este comando: nada a mostrar.
    }
    if (e.fase === "copiando") {
      const pct = e.total ? Math.floor((e.copiados / e.total) * 100) : 0;
      const mb = (b) => (b / 1048576).toLocaleString("pt-BR", { maximumFractionDigits: 0 });
      mostrar(nota("info", "Trazendo seus dados", `Copiando mapas, contas e configurações para as pastas novas do MaxDevMod: ${pct}% (${mb(e.copiados)} de ${mb(e.total)} MB). Só desta vez; a tela do caminhão liga quando terminar.`));
    } else if (e.fase === "falhou") {
      mostrar(nota("aviso", "Seus dados ficaram onde estavam", `Não deu para copiar para as pastas novas (${esc(e.erro ?? "")}). Nada se perdeu: o MaxDevMod continua usando as pastas de antes e tenta de novo na próxima vez.`));
      return;
    } else {
      tirar();
      if (e.fase !== "naoComecou") return;
    }
    setTimeout(olhar, 500);
  }

  olhar();
})();

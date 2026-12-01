// MaxDevMod Launcher — Contas (YouTube, Spotify, TikTok, Apple Music).
// Parte de ui/js, carregada em ordem pelo index.html (escopo global comum com as outras partes).

"use strict";

// ---------------- Contas ----------------

const LOGO_SERVICO = {
  youtube: '<svg viewBox="0 0 24 24"><rect x="2.5" y="5.5" width="19" height="13" rx="4" fill="#ff0033"/><path d="M10 9v6l5-3z" fill="#fff"/></svg>',
  spotify: '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="10" fill="#1ed760"/><path d="M7 9.5c3.5-1 7.5-.6 10.5 1M7.5 12.5c3-.8 6-.4 8.5 1M8 15.3c2.4-.6 4.6-.3 6.5.8" stroke="#000" stroke-width="1.6" fill="none" stroke-linecap="round"/></svg>',
  tiktok: '<svg viewBox="0 0 24 24"><rect x="2" y="2" width="20" height="20" rx="6" fill="#111"/><path d="M13.5 6v8.2a2.7 2.7 0 1 1-2.2-2.6M13.5 6c.4 1.8 1.7 3 3.5 3.1" stroke="#25f4ee" stroke-width="1.8" fill="none" stroke-linecap="round"/><path d="M14.2 6.6v8.2a2.7 2.7 0 1 1-2.2-2.6M14.2 6.6c.4 1.8 1.7 3 3.5 3.1" stroke="#fe2c55" stroke-width="1.2" fill="none" stroke-linecap="round" opacity=".8"/></svg>',
  appleMusic: '<svg viewBox="0 0 24 24"><rect x="2" y="2" width="20" height="20" rx="6" fill="#fa2d48"/><path d="M15.5 6.5v8a2 2 0 1 1-1.5-1.9V8.6l-4 1v6a2 2 0 1 1-1.5-1.9V8.4z" fill="#fff"/></svg>',
};

estado.contas = null;
estado.contaSair = null;
estado.contaErro = null;

// Carregado fora do desenho (nunca de dentro de uma tela): recarregar mantém o que já está na tela até chegar o novo.
let pedidoContas = 0;
async function carregarContas() {
  const meu = ++pedidoContas;
  const contas = await chamar("contas").catch(() => []);
  if (meu !== pedidoContas) return;
  estado.contas = contas;
  if (estado.tela === "contas") desenhar();
}
function aoContasMudarem() {
  if (estado.tela === "contas") carregarContas();
}
if (!previa) tauri.event.listen("contas-mudaram", aoContasMudarem);

function telaContas() {
  const s = estado.situacao;
  if (estado.contas === null) {
    return `<section class="tela"><div class="titulo-tela"><h1>Contas</h1></div><div class="carregando"><svg class="velocimetro" viewBox="0 0 64 64"><circle class="trilho" cx="32" cy="32" r="26"/><circle class="agulha" cx="32" cy="32" r="26"/></svg>Conferindo suas contas…</div></section>`;
  }
  const aqui = s?.motor === "launcher";
  const aberto = !aqui && (s?.appAberto || estado.contas.some((c) => c.entrou === null));
  const cartoes = estado.contas.map((c) => {
    const status = c.entrou === null ? etiqueta("", aqui ? "Conferindo…" : "Feche o MaxDevMod para ver") : c.entrou ? etiqueta("ok", "Conectada") : etiqueta("", "Sem conta");
    let acoes;
    if (estado.contaSair === c.servico) {
      acoes = `<p class="suave">Sair de ${esc(c.nome)}? No jogo, ${esc(c.nome)} volta a pedir login.</p>
        <div class="linha-botoes"><button type="button" class="botao principal" data-acao="confirmarSair" data-servico="${c.servico}">Sair</button>
        <button type="button" class="botao" data-acao="naoSair">Cancelar</button></div>`;
    } else if (c.entrou) {
      acoes = `<div class="linha-botoes"><button type="button" class="botao" data-acao="sair" data-servico="${c.servico}" ${aberto ? "disabled" : ""}>Sair</button></div>`;
    } else {
      acoes = `<div class="linha-botoes"><button type="button" class="botao principal" data-acao="entrar" data-servico="${c.servico}" ${aberto ? "disabled" : ""}>Entrar</button></div>`;
    }
    const anuncios = c.semAnuncios ? `<p class="miudo">Sem anúncios no MaxDevMod, com ou sem conta.</p>` : "";
    return `<article class="cartao conta">
      <div class="cartao-topo"><div class="titulo-com-logo"><span class="logo-servico">${LOGO_SERVICO[c.servico] ?? ""}</span><h3>${esc(c.nome)}</h3></div>${status}</div>
      ${anuncios}${acoes}
    </article>`;
  }).join("");
  const erro = estado.contaErro === "appAberto"
    ? nota("aviso", "Feche o MaxDevMod primeiro", "Com ele aberto, as contas ficam presas a ele. Feche (veja também o ícone perto do relógio) e tente de novo.")
    : estado.contaErro ? nota("erro", "Não deu para abrir o login", `Nada foi alterado. <span class="miudo">Detalhe: ${esc(estado.contaErro)}</span>`) : "";
  return `<section class="tela">
    <div class="titulo-tela"><h1>Contas</h1><p>Entre aqui, com teclado de verdade, e a conta já vale dentro do jogo.</p></div>
    ${aberto ? nota("aviso", "O MaxDevMod está aberto", "Feche o MaxDevMod para entrar ou sair das contas. Elas são as mesmas que ele usa no jogo.") : ""}
    ${erro}
    <div class="grade">${cartoes}</div>
    <p class="miudo">A senha vai direto para a página do próprio serviço; o Launcher não vê nem guarda nada da sua conta. Tudo funciona sem conta também, com o que cada serviço permite sem login.</p>
    <div><button type="button" class="botao" data-acao="recarregarContas">${ICONES.girar}Conferir de novo</button></div>
  </section>`;
}


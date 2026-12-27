// MaxDevMod Launcher — Minhas configurações (dono, 2026-12-25): salvar as configurações do MaxDevMod inteiro num arquivo
// e recuperar depois de desinstalar ou em outro PC. A pasta fica fora do que o Desinstalar apaga; um arquivo novo nela é
// oferecido sozinho. A lógica está em `copia_config.rs`.
// Parte de ui/js, carregada em ordem pelo index.html (escopo global comum com as outras partes).

"use strict";

estado.ajustes = { situacao: null, erro: null, salvo: null, confirmar: null, fase: "parado" };

const ERROS_AJUSTES = {
  jogoAberto: "Feche o jogo primeiro: aberto, ele regravaria os ajustes dele por cima.",
  appAberto: "Feche o MaxDevMod antigo primeiro.",
  naoECopia: "Esse arquivo não é uma cópia das configurações do MaxDevMod.",
  versaoMaisNova: "Esse arquivo é de um MaxDevMod mais novo. Atualize o Launcher e tente de novo.",
  semConfiguracoes: "Ainda não há configurações para salvar. Abra o jogo uma vez com o MaxDevMod.",
  semPasta: "Não achei a pasta Documentos deste PC.",
};
const erroAjustes = (e) => ERROS_AJUSTES[String(e)] ?? `Não deu certo: ${String(e)}`;
const dataAjuste = (s) => new Date(s * 1000).toLocaleString("pt-BR", { dateStyle: "short", timeStyle: "short" });

async function telaAjustes() {
  const a = estado.ajustes;
  const titulo = `<div class="titulo-tela"><h1>Minhas configurações</h1><p>Guarde tudo o que você ajustou no MaxDevMod e recupere se desinstalar, formatar ou trocar de PC.</p></div>`;
  if (a.fase === "recuperando" || a.fase === "reiniciando") {
    return `<section class="tela">${titulo}<div class="carregando">${GIRANDO}${a.fase === "recuperando" ? "Recuperando suas configurações…" : "Pronto. Abrindo o Launcher de novo…"}</div></section>`;
  }
  try {
    a.situacao = await chamar("ajustes_situacao");
  } catch (e) {
    return `<section class="tela">${titulo}${nota("erro", "Não deu para ler as configurações", esc(erroAjustes(e)))}</section>`;
  }
  const { arquivos, pasta, jogoAberto } = a.situacao;
  const automatico = arquivos.find((x) => x.automatico && !x.novo);
  const linha = (x) => {
    if (a.confirmar === x.nome) {
      return `<div class="ajuste"><div><b>Usar as configurações de ${dataAjuste(x.quando)}?</b><small>As de agora são guardadas antes em outro arquivo desta pasta. O Launcher fecha e abre de novo.</small></div>
        <div class="lado"><button type="button" class="botao principal pequeno" data-ajuste="recuperar" data-nome="${esc(x.nome)}" ${jogoAberto ? "disabled" : ""}>Sim, recuperar</button>
        <button type="button" class="botao pequeno" data-ajuste="cancelar">Cancelar</button></div></div>`;
    }
    return `<div class="ajuste"><div><b>${x.automatico ? "Cópia automática" : esc(x.nome.replace(/\.json$/i, ""))}</b><small>${dataAjuste(x.quando)}, MaxDevMod ${esc(x.launcher)}</small></div>
      <div class="lado">${x.novo ? etiqueta("marca", "Encontrada") : ""}<button type="button" class="botao pequeno" data-ajuste="confirmar" data-nome="${esc(x.nome)}">Recuperar</button></div></div>`;
  };
  return `<section class="tela">${titulo}
    ${a.erro ? nota("erro", "Não deu certo", esc(a.erro)) : ""}
    ${a.salvo ? nota("info", "Configurações salvas", `O arquivo <b>${esc(a.salvo)}</b> está na pasta que abriu. Guarde uma cópia no pen drive ou na nuvem se for formatar o PC.`) : ""}
    ${jogoAberto ? nota("aviso", "O jogo está aberto", "Dá para salvar agora. Para recuperar, feche o jogo primeiro.") : ""}
    <article class="cartao">
      <div class="cartao-topo"><h3>Salvar</h3></div>
      <p class="suave">${automatico ? `O Launcher já guarda uma cópia sozinho quando algo muda. A última é de <b>${dataAjuste(automatico.quando)}</b>.` : "O Launcher guarda uma cópia sozinho enquanto está aberto. Ela aparece aqui em cerca de um minuto."} O Desinstalar não apaga essa pasta.</p>
      <div class="linha-botoes">
        <button type="button" class="botao principal" data-ajuste="salvar">Salvar minhas configurações</button>
        <button type="button" class="botao" data-ajuste="pasta">${ICONES.pasta}Abrir a pasta</button>
      </div>
    </article>
    <article class="cartao">
      <div class="cartao-topo"><h3>Recuperar</h3></div>
      <p class="suave">Coloque o arquivo na pasta <b>Documentos › ${esc(pasta.split("\\").pop())}</b> e ele aparece aqui. Ou escolha de outro lugar.</p>
      ${arquivos.length ? arquivos.map(linha).join("") : '<p class="suave">Nenhum arquivo encontrado ainda.</p>'}
      <div class="linha-botoes"><button type="button" class="botao" data-ajuste="trazer">Escolher um arquivo</button></div>
    </article>
    <article class="cartao">
      <div class="cartao-topo"><h3>O que vai no arquivo</h3></div>
      <ul class="notas">
        <li>Lugar e tamanho dos HUDs, teclas e botões do volante, sons, personagem, faróis, suspensão, sujeira e gotas.</li>
        <li>Rádio PX, tela flutuante, luz da cabine, mangueira de ar e câmera de ré.</li>
        <li>Ajustes da tela do caminhão e do celular do jogo: tema, ícones, radar, mapa, contatos e mochila.</li>
      </ul>
      <p class="suave">Ficam de fora: contas (você entra de novo), a sala privada e a senha dela, CNH, assinatura, cartão Nupay, os ajustes do rastreador, papéis de parede seus e os mapas, que o Launcher monta outra vez.</p>
    </article>
  </section>`;
}
TELAS.ajustes = telaAjustes;

async function acaoAjuste(acao, nome) {
  const a = estado.ajustes;
  if (a.fase !== "parado") return;
  Object.assign(a, { erro: null, salvo: null });
  try {
    if (acao === "salvar") a.salvo = await chamar("ajustes_salvar");
    else if (acao === "pasta") await chamar("ajustes_abrir_pasta");
    else if (acao === "confirmar") a.confirmar = nome;
    else if (acao === "cancelar") a.confirmar = null;
    else if (acao === "trazer") a.confirmar = (await chamar("ajustes_trazer")) ?? a.confirmar;
    else if (acao === "recuperar") {
      a.fase = "recuperando";
      desenhar();
      await chamar("ajustes_recuperar", { nome });
      // A abertura do Launcher mora nele e manda na da tela do caminhão: segue a recuperada.
      const intro = (await chamar("config_app").catch(() => null))?.config?.look?.intro;
      if (intro && !previa) localStorage.setItem("maxdev.abertura", intro);
      a.confirmar = null;
      a.fase = "reiniciando";
      desenhar();
      if (previa) setTimeout(() => { a.fase = "parado"; desenhar(); }, 1500);
      else {
        await chamar("reiniciar_launcher").catch(() => {
          a.fase = "parado";
          a.erro = "As configurações foram recuperadas, mas o Launcher não abriu de novo sozinho. Feche pelo ícone perto do relógio (Sair) e abra outra vez.";
        });
      }
    }
  } catch (e) {
    a.fase = "parado";
    a.erro = erroAjustes(e);
  }
  desenhar();
}

// O arquivo que apareceu na pasta (o de antes de desinstalar, ou um trazido de outro PC) é oferecido ao abrir.
let cartaoAjustes = null;
function tirarCartaoAjustes() {
  cartaoAjustes?.remove();
  cartaoAjustes = null;
}
async function oferecerAjustes() {
  const s = await chamar("ajustes_situacao").catch(() => null);
  const novo = s?.arquivos.find((x) => x.novo);
  if (!novo || estado.tela === "ajustes" || cartaoAjustes) return;
  cartaoAjustes = document.createElement("div");
  cartaoAjustes.setAttribute("role", "status");
  // Estilo pelo DOM (a política de segurança da janela não deixa `style` escrito no HTML).
  Object.assign(cartaoAjustes.style, { position: "fixed", right: "20px", bottom: "20px", zIndex: "40", maxWidth: "400px" });
  cartaoAjustes.innerHTML = `<article class="cartao"><div class="cartao-topo"><h3>Encontrei suas configurações</h3></div>
    <p class="suave">São de ${dataAjuste(novo.quando)}. Quer recuperar?</p>
    <div class="linha-botoes"><button type="button" class="botao principal" data-tela="ajustes">Ver e recuperar</button>
    <button type="button" class="botao" data-ajuste="ignorar">Agora não</button></div></article>`;
  document.body.appendChild(cartaoAjustes);
}

document.addEventListener("click", (ev) => {
  const botao = ev.target.closest("button");
  if (!botao || botao.disabled) return;
  if (botao.dataset.tela === "ajustes") {
    tirarCartaoAjustes();
    if (estado.ajustes.fase === "parado") Object.assign(estado.ajustes, { erro: null, salvo: null, confirmar: null });
  } else if (botao.dataset.ajuste === "ignorar") {
    tirarCartaoAjustes();
    chamar("ajustes_ignorar").catch(() => {});
  } else if (botao.dataset.ajuste) {
    acaoAjuste(botao.dataset.ajuste, botao.dataset.nome);
  }
});

if (!previa || CAPTURA.has("oferta")) setTimeout(oferecerAjustes, 2500);

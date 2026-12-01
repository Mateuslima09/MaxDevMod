// MaxDevMod Launcher — Desinstalar: tira o MaxDevMod do PC inteiro.
// Parte de ui/js, carregada em ordem pelo index.html (escopo global comum com as outras partes).

"use strict";

// ---------------- Desinstalar ----------------

// fase: carregando | lista | confirmar | apagando | admin | fim
estado.des = { fase: "carregando", plano: null, relatorio: null, erro: null };

async function carregarPlanoDesinstalar() {
  estado.des = { fase: "carregando", plano: null, relatorio: null, erro: null };
  desenhar();
  try {
    estado.des.plano = await chamar("plano_desinstalar");
  } catch (e) {
    estado.des.plano = { itens: [], jogoAberto: false, appAberto: false };
    estado.des.erro = String(e);
  }
  estado.des.fase = "lista";
  if (estado.tela === "desinstalar") desenhar();
}

const TIPO_ITEM = { plugin: "Plugin", mod: "Mod", perfis: "Perfis", opcoes: "Opções do jogo", pasta: "Pasta", programa: "Programa" };

async function desinstalarTudo(admin) {
  estado.des.fase = "apagando";
  estado.des.erro = null;
  desenhar();
  try {
    const r = await chamar("desinstalar_tudo", { admin });
    // Junta o que já saiu na primeira volta (sem administrador).
    const antes = estado.des.relatorio;
    estado.des.relatorio = antes
      ? { feitos: [...antes.feitos, ...r.feitos], falhas: r.falhas, precisaAdmin: r.precisaAdmin }
      : r;
    estado.des.fase = r.precisaAdmin.length && !admin ? "admin" : "fim";
  } catch (e) {
    estado.des.erro = String(e);
    estado.des.fase = "lista";
    try { estado.des.plano = await chamar("plano_desinstalar"); } catch {}
  }
  desenhar();
}

const GIRANDO = '<svg class="velocimetro" viewBox="0 0 64 64"><circle class="trilho" cx="32" cy="32" r="26"/><circle class="agulha" cx="32" cy="32" r="26"/></svg>';

function telaDesinstalar() {
  const d = estado.des;
  const titulo = `<div class="titulo-tela"><h1>Desinstalar</h1><p>Tira o MaxDevMod do PC inteiro e deixa os jogos como eram antes dele.</p></div>`;
  if (d.fase === "carregando") {
    return `<section class="tela">${titulo}<div class="carregando">${GIRANDO}Procurando tudo o que o MaxDevMod deixou no PC…</div></section>`;
  }
  if (d.fase === "apagando") {
    return `<section class="tela">${titulo}<div class="carregando">${GIRANDO}Apagando… pode levar um minuto. Não feche o Launcher.</div></section>`;
  }
  if (d.fase === "admin") {
    return `<section class="tela">${titulo}
      ${nota("aviso", "Falta o plugin", "O plugin está numa pasta protegida do Windows (Arquivos de Programas). Clique em <b>Permitir</b> e responda <b>Sim</b> na janela do Windows. O resto já foi apagado.")}
      <div class="linha-botoes"><button type="button" class="botao principal" data-acao="desAdmin">Permitir e tirar o plugin</button>
      <button type="button" class="botao" data-acao="desFim">Pular</button></div>
    </section>`;
  }
  if (d.fase === "fim") {
    const r = d.relatorio ?? { feitos: [], falhas: [], precisaAdmin: [] };
    const sobrou = [...r.falhas, ...r.precisaAdmin.map((p) => `${p}: precisa de permissão de administrador`)];
    const resultado = sobrou.length
      ? nota("erro", "Quase tudo saiu", `Ficaram para trás:<ul class="notas">${sobrou.map((f) => `<li>${esc(f)}</li>`).join("")}</ul>Feche o jogo e o MaxDevMod e tente de novo.`)
      : nota("info", "Pronto: o MaxDevMod saiu do PC", "Plugin, mods, contas, mapas, configurações e o programa foram apagados. Os jogos voltaram ao normal.");
    return `<section class="tela">${titulo}${resultado}
      <article class="cartao"><div class="cartao-topo"><h3>O que saiu</h3></div>
        <ul class="notas">${r.feitos.map((f) => `<li>${esc(f)}</li>`).join("") || "<li>nada</li>"}</ul></article>
      <p class="miudo">Ao fechar, o Launcher apaga também os registros dele e, se estiver instalado, ele mesmo e os atalhos.</p>
      <div class="linha-botoes">
        <button type="button" class="botao principal" data-acao="desSair">Fechar o Launcher</button>
        ${sobrou.length ? `<button type="button" class="botao" data-acao="desRecomecar">${ICONES.girar}Tentar de novo</button>` : ""}
      </div>
    </section>`;
  }
  const p = d.plano;
  const total = p.itens.reduce((t, i) => t + (i.bytes ?? 0), 0);
  const linhas = p.itens.map((i) => `<div><dt>${esc(TIPO_ITEM[i.tipo] ?? i.tipo)}</dt><dd>${esc(i.descricao)}${i.bytes ? ` · <b>${mb(i.bytes)}</b>` : ""}<br><span class="miudo">${esc(i.caminho)}</span></dd></div>`).join("");
  const erro = d.erro === "jogoAberto"
    ? nota("aviso", "Feche o jogo primeiro", "Com o jogo aberto o plugin fica preso. Nada foi apagado.")
    : d.erro === "appNaoFechou"
      ? nota("erro", "O MaxDevMod não fechou", "Feche ele pelo ícone perto do relógio (Sair) e tente de novo. Nada foi apagado.")
      : d.erro ? nota("erro", "Não deu para desinstalar", `<span class="miudo">Detalhe: ${esc(d.erro)}</span>`) : "";
  if (!p.itens.length) {
    return `<section class="tela">${titulo}${erro}${nota("info", "Nada para apagar", "O MaxDevMod não está neste PC.")}
      <div><button type="button" class="botao" data-acao="desRecomecar">${ICONES.girar}Procurar de novo</button></div></section>`;
  }
  const avisos = (p.jogoAberto ? nota("aviso", "O jogo está aberto", "Feche o ETS2/ATS antes de desinstalar.") : "")
    + (p.appAberto ? nota("info", "O MaxDevMod está aberto", "Ele será fechado sozinho antes de apagar.") : "");
  const botoes = d.fase === "confirmar"
    ? `<p class="suave"><b>Tem certeza?</b> Não dá para desfazer: suas contas saem, e os mapas (inclusive o Mapa Vivo) e as configurações são apagados.</p>
       <div class="linha-botoes"><button type="button" class="botao principal" data-acao="desApagar" ${p.jogoAberto ? "disabled" : ""}>Sim, apagar tudo</button>
       <button type="button" class="botao" data-acao="desCancelar">Cancelar</button></div>`
    : `<div class="linha-botoes"><button type="button" class="botao principal" data-acao="desConfirmar" ${p.jogoAberto ? "disabled" : ""}>Desinstalar tudo</button>
       <button type="button" class="botao" data-acao="desRecomecar">${ICONES.girar}Procurar de novo</button></div>`;
  return `<section class="tela">${titulo}${erro}${avisos}
    <article class="cartao">
      <div class="cartao-topo"><h3>Vai ser apagado</h3>${etiqueta("aviso", mb(total))}</div>
      <dl class="dados">${linhas}</dl>
    </article>
    ${nota("info", "O que fica", "O jogo, seus saves e perfis, e mods de outras pessoas. Nos perfis, só a linha do MaxDevMod sai da lista de mods.")}
    ${botoes}
  </section>`;
}


// MaxDevMod Launcher — Multimídia: papel de parede.
// Parte de ui/js, carregada em ordem pelo index.html (escopo global comum com as outras partes).

"use strict";

// ---------------- Multimídia (papel de parede) ----------------

estado.papeis = null;
estado.papelAviso = null;
estado.papelRemover = null;

async function carregarPapeis() {
  estado.papeis = await chamar("papeis").catch(() => ({ papeis: [], escolhido: null }));
  if (estado.tela === "multimidia") desenhar();
}

const PROBLEMAS = { notAnImage: "não é imagem", tooLarge: "grande demais", unreadable: "ilegível", twice: "repetida", unknownName: "nome não reconhecido" };

function miniatura(p) {
  const arquivo = p.light ?? p.dark;
  return arquivo && !previa
    ? `<img src="http://papel.localhost/${encodeURIComponent(arquivo)}" alt="" loading="lazy" />`
    : `<span class="miniatura-vazia"></span>`;
}

function telaMultimidia() {
  if (estado.papeis === null) {
    return `<section class="tela"><div class="titulo-tela"><h1>Multimídia</h1></div><p class="suave">Carregando…</p></section>`;
  }
  const s = estado.situacao;
  const { papeis, escolhido } = estado.papeis;
  const bloq = s?.appAberto ? "disabled" : "";
  const padrao = `<figure class="papel ${escolhido == null ? "escolhido" : ""}">
      <div class="papel-imagem padrao"><span>MAXDEV<b>MOD</b></span></div>
      <figcaption><span>Padrão do MaxDevMod</span>
        ${escolhido == null ? etiqueta("ok", "Em uso") : `<button type="button" class="botao pequeno" data-acao="usarPapel" data-id="" ${bloq}>Usar</button>`}
      </figcaption></figure>`;
  const lista = papeis.map((p) => {
    const emUso = escolhido === p.id;
    const remover = estado.papelRemover === p.id
      ? `<button type="button" class="botao pequeno principal" data-acao="confirmarRemover" data-id="${esc(p.id)}">Remover</button><button type="button" class="botao pequeno" data-acao="naoRemover">Não</button>`
      : `<button type="button" class="botao pequeno" data-acao="removerPapel" data-id="${esc(p.id)}" title="Remover">✕</button>`;
    return `<figure class="papel ${emUso ? "escolhido" : ""}">
      <div class="papel-imagem">${miniatura(p)}</div>
      <figcaption><span>${esc(p.name)}</span>
        <span class="linha-botoes">${emUso ? etiqueta("ok", "Em uso") : `<button type="button" class="botao pequeno" data-acao="usarPapel" data-id="${esc(p.id)}" ${bloq}>Usar</button>${remover}`}</span>
      </figcaption></figure>`;
  }).join("");
  const aviso = estado.papelAviso;
  const resultado = aviso?.erro === "appAberto"
    ? nota("aviso", "Feche o MaxDevMod para trocar o papel", "Com ele aberto, ele regravaria as configurações dele por cima.")
    : aviso?.erro ? nota("erro", "Não deu certo", esc(aviso.erro))
    : aviso?.added ? nota(aviso.problems.length ? "aviso" : "info",
        `${aviso.added.length} imagem(ns) adicionada(s)`,
        aviso.problems.length ? `Ficaram de fora: ${aviso.problems.map((p) => `${esc(p.file)} (${PROBLEMAS[p.reason] ?? p.reason})`).join(", ")}.` : "Já aparecem na tela do caminhão.")
    : "";
  return `<section class="tela">
    <div class="titulo-tela"><h1>Multimídia</h1><p>O visual da tela do caminhão.</p></div>
    <article class="cartao">
      <div class="cartao-topo"><h3>Papel de parede</h3>
        <button type="button" class="botao" data-acao="adicionarPapel">${ICONES.pasta}Adicionar imagens</button></div>
      ${s?.appAberto ? nota("info", "O MaxDevMod está aberto", "Dá para adicionar imagens agora; para escolher qual usar, feche o MaxDevMod.") : ""}
      ${resultado}
      <div class="papeis">${padrao}${lista}</div>
      <p class="miudo">JPG, PNG, WEBP, GIF, BMP ou SVG. Uma imagem com ".dark" no nome (ex.: serra.dark.jpg) vira a versão do modo escuro.</p>
    </article>
  </section>`;
}


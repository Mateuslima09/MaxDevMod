// Gera site/manual.html a partir de docs/MANUAL.md:  node tools/manual-site.mjs
// O texto mora só no .md; a página nunca é editada à mão. Entende só o que o manual usa: títulos ## e ###,
// parágrafos, listas, tabelas, citações, **negrito** e [links](url).
import { readFileSync, writeFileSync } from "node:fs";

const raiz = new URL("../", import.meta.url);
const md = readFileSync(new URL("docs/MANUAL.md", raiz), "utf8").replace(/\r\n/g, "\n");

const esc = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
const link = (_, texto, url) => {
  const interno = url.replace("https://maxdevmod.com.br", "");
  return interno !== url || url.startsWith("#") ? `<a href="${interno || "/"}">${texto}</a>` : `<a href="${url}" target="_blank" rel="noopener">${texto}</a>`;
};
const linha = (s) => esc(s).replace(/\[([^\]]+)\]\(([^)]+)\)/g, link).replace(/\*\*([^*]+)\*\*/g, "<b>$1</b>");
const id = (s) => s.toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, "").replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");

const partes = [];
let abertura = "";
let atual = null;
for (const bloco of md.split(/\n{2,}/).map((b) => b.trim()).filter(Boolean)) {
  if (bloco.startsWith("# ")) continue;
  let html;
  if (bloco.startsWith("## ")) {
    const [, n, titulo] = bloco.match(/^## (\d+)\. (.+)$/);
    atual = { n: n.padStart(2, "0"), titulo, id: id(titulo), html: "" };
    if (partes.some((p) => p.id === atual.id)) throw new Error(`título repetido: ${titulo}`);
    partes.push(atual);
    continue;
  } else if (bloco.startsWith("### ")) html = `<h3>${linha(bloco.slice(4))}</h3>`;
  else if (bloco.startsWith("> ")) html = `<p class="dica">${linha(bloco.replace(/^> ?/gm, ""))}</p>`;
  else if (bloco.startsWith("|")) {
    const [topo, , ...linhas] = bloco.split("\n").map((l) => l.split("|").slice(1, -1).map((c) => linha(c.trim())));
    html = `<div class="tabela"><table><thead><tr>${topo.map((c) => `<th scope="col">${c}</th>`).join("")}</tr></thead><tbody>${linhas.map((l) => `<tr>${l.map((c) => `<td>${c}</td>`).join("")}</tr>`).join("")}</tbody></table></div>`;
  } else if (/^(- |1\. )/.test(bloco)) {
    const tag = bloco.startsWith("- ") ? "ul" : "ol";
    html = `<${tag}>${bloco.split("\n").map((l) => `<li>${linha(l.replace(/^(- |\d+\. )/, ""))}</li>`).join("")}</${tag}>`;
  } else html = `<p>${linha(bloco.replace(/\n/g, " "))}</p>`;
  if (atual) atual.html += `          ${html}\n`;
  else abertura += `        ${html}\n`;
}

const indice = partes.map((p) => `<li><a href="#${p.id}"><span>${p.n}</span>${esc(p.titulo)}</a></li>`).join("\n            ");
const corpo = partes.map((p) => `        <section id="${p.id}">\n          <p class="numero">${p.n}</p>\n          <h2>${esc(p.titulo)}</h2>\n${p.html}        </section>`).join("\n");

// O topo e o rodapé são os da página inicial, com os links das seções voltando para ela.
const inicio = readFileSync(new URL("site/index.html", raiz), "utf8").replace(/\r\n/g, "\n");
const pedaco = (de, ate) => inicio.slice(inicio.indexOf(de), inicio.indexOf(ate) + ate.length).replace(/href="#(\w+)"/g, 'href="/#$1"');
const topo = pedaco('<header class="topo">', "</header>");
const rodape = pedaco('<footer class="rodape">', "</footer>");

writeFileSync(new URL("site/manual.html", raiz), `<!doctype html>
<!-- Gerado por tools/manual-site.mjs a partir de docs/MANUAL.md. Não edite aqui. -->
<html lang="pt-BR">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <title>Manual do MaxDevMod</title>
    <meta name="description" content="Como instalar e usar o MaxDevMod no Euro Truck Simulator 2 e no American Truck Simulator: Launcher, tela da cabine, celular, Modo Personagem, rádio, multijogador e teclas." />
    <meta name="theme-color" content="#0d0e11" />
    <meta property="og:title" content="Manual do MaxDevMod" />
    <meta property="og:description" content="Tudo o que o mod faz e como usar, passo a passo." />
    <meta property="og:image" content="https://maxdevmod.com.br/img/launcher-visao.jpg" />
    <meta property="og:url" content="https://maxdevmod.com.br/manual" />
    <link rel="canonical" href="https://maxdevmod.com.br/manual" />
    <link rel="icon" type="image/png" sizes="32x32" href="/marca/favicon-32.png" />
    <link rel="preload" href="/fonte/figtree.woff2" as="font" type="font/woff2" crossorigin />
    <link rel="stylesheet" href="/estilo.css" />
    <link rel="stylesheet" href="/manual.css" />
  </head>
  <body>
    <a class="pular" href="#manual">Pular para o manual</a>
    ${topo}
    <main id="inicio" class="limite manual">
      <header class="manual-topo">
        <h1>Manual do MaxDevMod</h1>
${abertura}      </header>
      <div class="manual-grade">
        <nav class="indice" aria-label="Partes do manual">
          <ol>
            ${indice}
          </ol>
        </nav>
        <div id="manual" class="manual-texto">
${corpo}
        </div>
      </div>
    </main>
    ${rodape}
  </body>
</html>
`);
console.log(`site/manual.html: ${partes.length} partes`);

// MaxDevMod Launcher — Telas do motor: Tela do caminhão, Celular e volante, Mapas, Personagem, No jogo.
// Parte de ui/js, carregada em ordem pelo index.html (escopo global comum com as outras partes).

"use strict";

// ---------------- Motor: Tela do caminhão, Mapas, Personagem, No jogo (Etapas 3 e 4) ----------------
// O motor do MaxDevMod roda dentro do Launcher. Ele conta o que está acontecendo pelo evento "host-status" (jogo
// conectado, tela desenhando, contas, mapas, QR codes) e as configurações completas vêm dele (get_settings), aplicadas
// na hora (update_settings).

estado.motor = null;
estado.cfgMotor = null;
estado.motorAviso = null;
estado.setup = null;
estado.noJogo = { fase: "parado", relatorio: null, erro: null, conferido: null };

const motorAqui = () => estado.situacao?.motor === "launcher";

async function carregarMotor() {
  if (!motorAqui()) return;
  const [st, cfg] = await Promise.all([
    chamar("situacao_motor").catch(() => null),
    chamar("get_settings").catch(() => null),
  ]);
  if (st) estado.motor = st;
  estado.cfgMotor = cfg;
  if (["tela", "mapas", "personagem", "celular"].includes(estado.tela)) desenhar();
}

// O motor manda um relatório por segundo ou mais: a tela redesenha no máximo uma vez por segundo, sem piscar.
let ultimoDesenhoMotor = 0;
let desenhoMotorMarcado = false;
/// Lê o PC de novo sem a tela de "carregando" (o jogo abriu ou fechou): a Visão geral e a Instalação acompanham.
let relendo = false;
async function atualizarSituacao() {
  if (relendo || estado.carregando) return;
  relendo = true;
  try {
    estado.situacao = await chamar("situacao");
    if (["visao", "instalacao", "reparar"].includes(estado.tela)) desenhar();
  } catch {}
  relendo = false;
}

// O motor sabe na hora que o jogo conectou ou desconectou: a situação é lida de novo nesse momento, e mais uma vez
// alguns segundos depois (o processo do jogo leva um pouco para terminar de fechar).
let jogoConectado = null;
function aoRelatorioMotor(st) {
  estado.motor = st;
  const conectado = !!st?.gameConnected;
  if (jogoConectado !== null && conectado !== jogoConectado) {
    atualizarSituacao();
    setTimeout(atualizarSituacao, 4000);
    setTimeout(atualizarSituacao, 12000);
  }
  jogoConectado = conectado;
  if (!["tela", "mapas", "celular"].includes(estado.tela) || desenhoMotorMarcado) return;
  const espera = Math.max(0, 1000 - (Date.now() - ultimoDesenhoMotor));
  desenhoMotorMarcado = true;
  setTimeout(() => {
    desenhoMotorMarcado = false;
    ultimoDesenhoMotor = Date.now();
    if (["tela", "mapas", "celular"].includes(estado.tela) && !document.activeElement?.matches?.("select, input")) desenhar();
  }, espera);
}
if (!previa) tauri.event.listen("host-status", (e) => aoRelatorioMotor(e.payload));
// O plugin antigo do jogo foi trocado (ou não deu): a Visão geral mostra como ficou.
if (!previa) tauri.event.listen("plugin-conferido", async () => {
  try { estado.situacao = await chamar("situacao"); } catch { return; }
  desenhar();
});
if (!previa) tauri.event.listen("settings-changed", (e) => { estado.cfgMotor = e.payload; });
// Sem o motor aqui (o app antigo cuida da tela), ninguém avisa: a Visão geral confere a cada 10 s enquanto está à vista.
setInterval(() => {
  if (estado.tela === "visao" && !motorAqui() && !document.hidden) atualizarSituacao();
}, 10000);

/// Muda as configurações pelo motor (gravadas e aplicadas na hora).
async function mudarCfg(mudar) {
  if (!estado.cfgMotor) return;
  const nova = copia(estado.cfgMotor);
  mudar(nova);
  try {
    estado.cfgMotor = await chamar("update_settings", { settings: nova });
    estado.motorAviso = null;
  } catch (e) {
    estado.motorAviso = String(e);
  }
  desenhar();
}

/// O aviso de quando o motor não está neste Launcher.
function semMotor(titulo) {
  const s = estado.situacao;
  const texto = s?.motor === "appAntigo"
    ? "O MaxDevMod antigo está aberto e cuida da tela do caminhão. Feche ele (ícone perto do relógio → Sair) e clique em <b>Ligar aqui</b>."
    : "O motor do MaxDevMod está desligado. Ligue para usar esta tela.";
  return `<section class="tela">
    <div class="titulo-tela"><h1>${titulo}</h1></div>
    ${nota("aviso", "Motor desligado", texto)}
    ${estado.motorAviso ? nota("erro", "Não deu para ligar", estado.motorAviso === "appAntigoAberto" ? "O MaxDevMod antigo ainda está aberto." : esc(estado.motorAviso)) : ""}
    <div><button type="button" class="botao principal" data-acao="ligarMotor">${ICONES.play}Ligar aqui</button></div>
  </section>`;
}

function linhaEstado(titulo, valor, tom) {
  return `<div><dt>${titulo}</dt><dd>${etiqueta(tom, valor)}</dd></div>`;
}

function segmento(acao, atual, opcoes) {
  return `<div class="segmento">${opcoes.map(([v, n]) => `<button type="button" data-acao="${acao}" data-valor="${v}" class="${atual === v ? "ativo" : ""}">${n}</button>`).join("")}</div>`;
}

function chaveMotor(caminho, ligado, desligado = false) {
  return `<label class="chave"><input type="checkbox" data-cfg-motor="${caminho}" ${ligado ? "checked" : ""} ${desligado ? "disabled" : ""} /></label>`;
}

// Os códigos QR no estilo do MaxDevMod: pontos redondos em grafite, os três "olhos" com o centro vermelho e o logo
// numa placa escura no meio. A grade vem do Launcher (qr_pontos, correção de erro H); a placa cobre uns 7% dela.
const QR_CACHE = new Map();
function pontosDoQr(url) {
  if (QR_CACHE.has(url)) return QR_CACHE.get(url);
  QR_CACHE.set(url, null);
  chamar("qr_pontos", { texto: url })
    .then((q) => { QR_CACHE.set(url, q); if (estado.tela === "celular") desenhar(); })
    .catch(() => QR_CACHE.delete(url));
  return null;
}

function desenharQr(q, legenda) {
  const n = q.tamanho;
  const borda = 3;
  const total = n + borda * 2;
  const olho = (x, y) => x < 7 && y < 7 || x >= n - 7 && y < 7 || x < 7 && y >= n - 7;
  // A placa do logo, no centro: larga e baixa, como o logo.
  const pw = Math.max(9, Math.round(n * 0.42)) | 1;
  const ph = Math.max(5, Math.round(n * 0.15)) | 1;
  const px = (n - pw) / 2;
  const py = (n - ph) / 2;
  const naPlaca = (x, y) => x >= px - 0.5 && x < px + pw + 0.5 && y >= py - 0.5 && y < py + ph + 0.5;
  let pontos = "";
  for (let y = 0; y < n; y++) {
    for (let x = 0; x < n; x++) {
      if (!q.pontos[y * n + x] || olho(x, y) || naPlaca(x, y)) continue;
      pontos += `M${x + borda + 0.5} ${y + borda + 0.08}a.42 .42 0 1 1 0 .84a.42 .42 0 1 1 0-.84`;
    }
  }
  const olhos = [[0, 0], [n - 7, 0], [0, n - 7]].map(([x, y]) => {
    const ox = x + borda;
    const oy = y + borda;
    return `<rect x="${ox + 0.5}" y="${oy + 0.5}" width="6" height="6" rx="1.8" fill="none" stroke="#14161b" stroke-width="1" />
      <rect x="${ox + 2}" y="${oy + 2}" width="3" height="3" rx="0.9" fill="#c4161c" />`;
  }).join("");
  const lx = px + borda;
  const ly = py + borda;
  return `<svg class="qr-svg" viewBox="0 0 ${total} ${total}" role="img" aria-label="Código QR: ${esc(legenda)}">
    <rect width="${total}" height="${total}" rx="2.2" fill="#ffffff" />
    <path d="${pontos}" fill="#14161b" />
    ${olhos}
    <rect x="${lx}" y="${ly}" width="${pw}" height="${ph}" rx="1.2" fill="#0d0e11" />
    <rect x="${lx}" y="${ly + ph - 0.35}" width="${pw * 0.55}" height="0.35" fill="#e2242b" />
    <image href="marca/maxdevmod-logo.png" x="${lx + 0.6}" y="${ly + 0.5}" width="${pw - 1.2}" height="${ph - 1}" preserveAspectRatio="xMidYMid meet" />
  </svg>`;
}

function qr(svg, url, legenda, texto) {
  if (!svg || !url) return "";
  const q = pontosDoQr(url);
  const desenho = q ? desenharQr(q, legenda) : `<div class="qr-carregando">${GIRANDO}</div>`;
  return `<figure class="qr"><div class="qr-imagem">${desenho}</div>
    <figcaption><b>${legenda}</b>${texto ? `<span>${texto}</span>` : ""}<span class="miudo">${esc(url)}</span></figcaption></figure>`;
}

function telaCelular() {
  if (!motorAqui()) return semMotor("Celular e volante");
  const st = estado.motor;
  const codigos = st ? [
    qr(st.phoneQr, st.phoneUrl, "Painel do caminhão", "A tela da cabine (CarPlay) no seu celular."),
    qr(st.handsetQr, st.handsetUrl, "Celular do jogo", "O celular do jogo (Alt+4) no seu celular."),
    qr(st.wheelQr, st.wheelUrl, "Volante", "Seu celular vira o volante, pelo giroscópio."),
  ].join("") : "";
  const corpo = codigos
    ? `<div class="qrs grandes">${codigos}</div>`
    : `<div class="carregando">${GIRANDO}O motor está preparando os códigos…</div>`;
  return `<section class="tela">
    <div class="titulo-tela"><h1>Celular e volante</h1><p>Use o seu celular junto com o jogo: como painel, como o celular do jogo ou como volante.</p></div>
    <article class="cartao">${corpo}</article>
    ${nota("info", "Como usar", "Aponte a câmera do celular para um dos códigos. O celular precisa estar na <b>mesma rede Wi-Fi</b> deste PC. Os dois primeiros funcionam junto com a tela do jogo.")}
    ${st?.wheelUrl ? nota("info", "Volante", "Acelerador e freio ficam na tela do celular. Ele abre em HTTPS: na primeira vez o navegador do celular avisa sobre o certificado; toque em <b>Avançado</b> e continue (é o certificado deste PC).") : ""}
  </section>`;
}

function telaTela() {
  if (!motorAqui()) return semMotor("Tela do caminhão");
  const st = estado.motor;
  const cfg = estado.cfgMotor;
  if (!st || !cfg) {
    return `<section class="tela"><div class="titulo-tela"><h1>Tela do caminhão</h1></div><div class="carregando">${GIRANDO}Esperando o motor…</div></section>`;
  }
  const jogo = st.gameConnected ? linhaEstado("Jogo", `${SIGLA[st.game] ?? st.game} conectado`, "ok") : linhaEstado("Jogo", "Esperando o jogo abrir", "");
  const tela = st.screenDrawing
    ? linhaEstado("Tela", `Desenhando (${st.framesPerSecond ?? 0} quadros/s)`, "ok")
    : st.truckSupported === false
      ? linhaEstado("Tela", "Este caminhão não tem tela compatível", "aviso")
      : linhaEstado("Tela", "Ainda não está desenhando", "");
  const motor = st.error ? linhaEstado("Motor", "Parou", "erro") : linhaEstado("Motor", "Ligado no Launcher", "ok");
  const aberto = st.westplayOpen;
  const tc = cfg.screen ?? {};
  const placas = st.adapters ?? [];
  const placa = placas.length > 1
    ? `<div class="ajuste"><div><b>Placa de vídeo da tela</b><small>Qual placa desenha a tela do caminhão.</small></div>
        <select data-acao-select="gpu"><option value="">Automática</option>${placas.map((a) => `<option value="${esc(a.id)}" ${cfg.graphics?.gpu === a.id ? "selected" : ""}>${esc(a.name)}</option>`).join("")}</select></div>`
    : "";

  return `<section class="tela">
    <div class="titulo-tela"><h1>Tela do caminhão</h1><p>O MaxDevMod na tela da cabine, ao vivo.</p></div>
    ${st.error ? nota("erro", "O motor parou", esc(st.error)) : ""}
    ${estado.motorAviso ? nota("erro", "Não deu para mudar", esc(estado.motorAviso)) : ""}
    <article class="cartao">
      <div class="cartao-topo"><h3>Agora</h3></div>
      <dl class="dados">${motor}${jogo}${tela}</dl>
      <div class="ajuste"><div><b>MaxDevMod na tela do caminhão</b><small>Desligado, a tela mostra o painel original do caminhão.</small></div>
        <label class="chave"><input type="checkbox" id="westplay-aberto" ${aberto ? "checked" : ""} ${aberto === null || aberto === undefined || !st.screenDrawing ? "disabled" : ""} /></label></div>
    </article>
    <article class="cartao">
      <div class="cartao-topo"><h3>Opções da tela</h3></div>
      <div class="ajuste"><div><b>Dividir com o mapa do jogo</b><small>Vale da próxima vez que o jogo abrir.</small></div>
        ${segmento("split", tc.split, [["off", "Tela inteira"], ["mapLeft", "Mapa à esquerda"], ["mapRight", "Mapa à direita"]])}</div>
      <div class="ajuste"><div><b>Resolução da tela</b><small>Mais alta fica mais nítida e pesa mais. Vale da próxima vez que o jogo abrir.</small></div>
        ${segmento("resolucao", tc.resolution, [["gameDefault", "Do jogo"], ["standard", "Padrão"], ["high", "Alta"], ["ultra", "Ultra"]])}</div>
      <div class="ajuste"><div><b>Faixa do caminhão</b><small>A barra de status que alguns caminhões têm ao lado da tela.</small></div>
        ${segmento("faixa", tc.truckStrip, [["auto", "Manter"], ["off", "Tela inteira"]])}</div>
      <div class="ajuste"><div><b>Tela sempre ligada</b><small>Fica acesa mesmo com o motor do caminhão desligado.</small></div>${chaveMotor("/screen/keepScreenOn", tc.keepScreenOn)}</div>
      ${placa}
    </article>
    <article class="cartao"><div class="ajuste"><div><b>Celular e volante</b><small>Os códigos para usar o celular como painel, como o celular do jogo ou como volante.</small></div>
      <button type="button" class="botao" data-tela="celular">Ver os códigos</button></div></article>
  </section>`;
}

const ESTADO_MAPA = {
  ready: ["ok", "Pronto"],
  building: ["marca", "Montando"],
  waitingForGame: ["", "Monta quando o jogo fechar"],
  waitingForMemory: ["aviso", "Falta memória livre"],
  notAllowed: ["aviso", "Bloqueado (TruckersMP)"],
  failed: ["erro", "Falhou"],
  noGame: ["", "Sem jogo"],
  unknown: ["", "—"],
};
const ETAPA_MAPA = { reading: "lendo o jogo", drawing: "desenhando", tiles: "fazendo os pedaços", saving: "guardando" };

function selosMapa(m) {
  const [tom, texto] = ESTADO_MAPA[m?.state] ?? ["", m?.state ?? "—"];
  const extra = m?.state === "building" ? ` ${Math.round((m.done ?? 0) * 100)}% · ${ETAPA_MAPA[m.stage] ?? ""}` : "";
  return etiqueta(tom, texto + extra);
}

function telaMapas() {
  if (!motorAqui()) return semMotor("Mapas");
  const st = estado.motor;
  if (!st) return `<section class="tela"><div class="titulo-tela"><h1>Mapas</h1></div><div class="carregando">${GIRANDO}Esperando o motor…</div></section>`;
  const perfis = st.profileMaps ?? [];
  const linhas = perfis.map((p) => {
    const nome = String(p.dir ?? "").split(/[\\/]/).filter(Boolean).pop() ?? p.dir;
    const fora = p.leftOut?.length ? `<br><span class="miudo">Ficaram de fora: ${p.leftOut.map(esc).join(", ")}</span>` : "";
    const falha = p.status?.state === "failed" && p.status.error ? `<br><span class="miudo">${esc(p.status.error)}</span>` : "";
    return `<li><b>${esc(nome)}</b>${p.truckersmp ? ` ${etiqueta("", "TruckersMP")}` : ""}<span class="fim">${selosMapa(p.status)}</span>${fora}${falha}</li>`;
  }).join("");
  const construido = st.mapBuilt ? new Date(st.mapBuilt * 1000).toLocaleString("pt-BR", { dateStyle: "short", timeStyle: "short" }) : null;
  return `<section class="tela">
    <div class="titulo-tela"><h1>Mapas</h1><p>O mapa do GPS do MaxDevMod, montado a partir do seu jogo (e do Mapa Vivo nos mapas protegidos).</p></div>
    <article class="cartao">
      <div class="cartao-topo"><h3>Perfil que você joga</h3>${selosMapa(st.map)}</div>
      <dl class="dados">
        <div><dt>Mapa</dt><dd>${esc(st.mapFolder ?? "—")}</dd></div>
        <div><dt>Montado em</dt><dd>${esc(construido ?? "—")}</dd></div>
      </dl>
    </article>
    <article class="cartao">
      <div class="cartao-topo"><h3>Todos os perfis</h3></div>
      ${linhas ? `<ul class="jogos-lista mapas-lista">${linhas}</ul>` : '<p class="suave">Nenhum perfil encontrado ainda.</p>'}
    </article>
    ${nota("info", "Quando o mapa é montado", "Só com o jogo fechado (ele precisa ler os arquivos do jogo). Se você instalar ou trocar um mapa, mande montar de novo.")}
    <div><button type="button" class="botao" data-acao="mapasDeNovo" ${st.gameConnected ? "disabled" : ""}>${ICONES.girar}Montar os mapas de novo</button></div>
  </section>`;
}

const PESSOAS = [
  ["wt", "Tatuado"], ["wm", "Madame"], ["wc", "Fazendeiro"], ["wh", "Pistoleiro"], null, ["wo", "Engenheira"], ["wx", "MaxDevMod"], ["wb", "Novo (teste)"],
];
// O personagem que dá para vestir (`CHARACTER_DRESSED`) e as peças dele, por categoria (`CharacterOutfit` do motor).
const VESTE = 7;
const ROUPA_PADRAO = { hair: 2, hat: 0, beard: 1, glasses: 1, shirt: 1, trousers: 1, shoes: 1, watch: 0, chain: 0, skin: 0, shirtColor: 0, trousersColor: 0, hatColor: 0, glassesColor: 0, slidesColor: 0, trainersColor: 0, tattoo: 0, hoodieColor: 0, hairColor: 0 };
const PECAS = [
  ["hair", "Cabelo", ["Careca", "Máquina 1", "Cabelo"]],
  ["hat", "Chapéu e boné", ["Sem chapéu", "Chapéu", "Chapéu de palha", "Boné caminhoneiro", "Boné", "Aba larga #NO12"]],
  ["beard", "Barba", ["Sem barba", "Barba rala", "Barba curta", "Barba cheia", "Cavanhaque", "Bigode"]],
  ["glasses", "Óculos", ["Sem óculos", "Juliet", "Metal", "Quadrado"]],
  ["shirt", "Camisa", ["Sem camisa", "Manga longa", "Brasil", "Florida", "Moletom", "Moletom com capuz"]],
  ["trousers", "Calça e calção", ["Só a cueca", "Jeans", "Calção"]],
  ["shoes", "Calçado", ["Descalço", "Tênis", "Botina marrom", "Botina caramelo", "Chinelo"]],
  ["watch", "Relógio", ["Sem relógio", "Relógio", "Relógio de aço"]],
  ["chain", "Corrente", ["Sem corrente", "Grossa", "Fina com cruz"]],
  ["tattoo", "Tatuagem", ["Sem tatuagem", "Estradeiro"]],
];
const PELES = [["Clara", "#c99a7c"], ["Morena", "#8f6146"], ["Escura", "#4d3226"]];
const PELOS = [["Castanho", "#4a3222"], ["Preto", "#19181a"], ["Loiro", "#b08c58"], ["Ruivo", "#7a3a1e"], ["Grisalho", "#8f8d8b"]];
const XADREZ = (a, b) => `repeating-linear-gradient(0deg, ${a}99 0 6px, transparent 6px 12px), repeating-linear-gradient(90deg, ${a}99 0 6px, ${b} 6px 12px)`;
/// As cores de uma peça, para a que está vestida: a chave dela e [nome, cor]. Sem cores: nada.
function coresDaPeca(k, roupa) {
  if (k === "hat") return ["hatColor", [[], [["Original", "#5a3f2b"], ["Preto", "#1c1c1e"], ["Areia", "#b99a6b"]], [["Natural", "#d9bd84"], ["Branco", "#eee9dc"], ["Marrom", "#7a5230"]], [["Caramelo", "#a9713f"], ["Preto", "#1c1c20"], ["Vermelho", "#9c2323"]], [["Bege", "#c7a67e"], ["Preto", "#1c1c1e"], ["Azul-marinho", "#1f2c4a"]], [["Preto", "#1e1e20"], ["Marrom", "#4a3224"], ["Cinza", "#54565a"]]][roupa.hat] ?? []];
  // O cabelo e a barba têm a mesma cor (com chapéu ainda aparece o cabelo dos lados).
  if ((k === "hair" && (roupa.hair || roupa.hat)) || (k === "beard" && roupa.beard)) return ["hairColor", PELOS];
  if (k === "glasses" && roupa.glasses === 1) return ["glassesColor", [["Original", "#d9a520"], ["Toda preta", "#1b1b1e"], ["Lente vermelha", "linear-gradient(135deg, #a9a49a 50%, #c41a14 50%)"], ["Preta, lente vermelha", "linear-gradient(135deg, #1b1b1e 50%, #c41a14 50%)"], ["Preta, lente dourada", "linear-gradient(135deg, #1b1b1e 50%, #d9a520 50%)"], ["Lente azul", "linear-gradient(135deg, #a9a49a 50%, #1856c4 50%)"], ["Armação dourada", "#c49842"]]];
  if (k === "shoes" && roupa.shoes === 1) return ["trainersColor", [["Branco", "#ecebe8"], ["Preto", "#232325"], ["Vermelho", "#b01c1e"]]];
  if (k === "shoes" && roupa.shoes === 4) return ["slidesColor", [["Preto", "#1b1b1d"], ["Branco", "#e4e3df"], ["Azul-marinho", "#1b2a54"]]];
  if (k === "shirt" && roupa.shirt === 1) return ["shirtColor", [["Branca", "#eeeeec"], ["Azul", "#2c4f8f"], ["Azul-clara", "#9fc0e2"], ["Xadrez vermelha", XADREZ("#151515", "#b02a2a")], ["Xadrez azul", XADREZ("#28509a", "#e8ecf2")]]];
  if (k === "shirt" && roupa.shirt >= 4) return ["hoodieColor", [["Preto e vermelho", "linear-gradient(135deg, #1e1e20 60%, #bc141c 60%)"], ["Cinza", "linear-gradient(135deg, #8e9094 60%, #262628 60%)"], ["Azul-marinho", "linear-gradient(135deg, #1a2642 60%, #ced0d4 60%)"], ["Verde e laranja", "linear-gradient(135deg, #4a5236 60%, #ce681a 60%)"]]];
  if (k === "trousers" && roupa.trousers) return ["trousersColor", [roupa.trousers === 1 ? ["Jeans", "#3f5878"] : ["Azul-marinho", "#1f2c4a"], ["Preta", "#1b1b1d"], ["Branca", "#ebe9e4"], ...(roupa.trousers === 2 ? [["Jeans claro", "#8fb2d8"], ["Jeans azul rasgado", "#2e5496"], ["Jeans preto rasgado", "#43454b"], ["Jeans escuro", "#1e2b4e"]] : [])]];
  return [null, []];
}
// A cor vai em `data-cor` (`desenhar` a aplica): a CSP do Launcher não aceita `style="…"` no HTML.
const amostras = (chave, cores, atual, parada) => cores.length ? `<div class="cores-peca">${cores.map(([nome, cor], i) => `<button type="button" class="cor-peca ${atual === i ? "ativo" : ""}" data-acao="peca" data-peca="${chave}" data-valor="${i}" aria-pressed="${atual === i}" ${parada ? "disabled" : ""}><i data-cor="${cor}"></i>${nome}</button>`).join("")}</div>` : "";

/// Personalizar: só com esse personagem escolhido. Cada peça muda na hora no jogo.
function cartaoPersonalizar(p) {
  if (p.person !== VESTE) return "";
  const roupa = { ...ROUPA_PADRAO, ...(p.outfit ?? {}) };
  const moletom = roupa.shirt >= 4, capuz = roupa.shirt === 5, longa = roupa.shirt === 1 || moletom;
  const aviso = { hair: roupa.hat && !capuz ? "O chapéu esconde o cabelo." : "", hat: capuz ? "O capuz fica no lugar do chapéu." : "", beard: roupa.beard ? "A cor vale também para o cabelo." : "", trousers: moletom && !roupa.trousers ? "Com o moletom ele usa a calça." : "", chain: moletom ? "O moletom cobre a corrente." : "", shoes: roupa.trousers || moletom ? "" : "A botina aparece só com calça ou calção.", tattoo: "Peito, braços, mãos e pernas: a roupa cobre as que ficam por baixo.", watch: longa ? "A manga longa cobre o relógio: troque a camisa para usar." : "" };
  const categorias = PECAS.map(([k, nome, opcoes]) => {
    const coberta = (k === "watch" && longa) || (k === "chain" && moletom) || (k === "hat" && capuz);
    const parada = !p.enabled || coberta;
    const atual = coberta ? 0 : k === "trousers" && moletom ? Math.max(1, roupa[k]) : roupa[k];
    const [chave, cores] = coberta ? [null, []] : coresDaPeca(k, k === "trousers" && moletom ? { ...roupa, trousers: atual } : roupa);
    return `<div class="peca-grupo"><div class="peca-topo"><b>${nome}</b>${aviso[k] ? `<small>${aviso[k]}</small>` : ""}</div>
      <div class="peca-opcoes">${opcoes.map((o, i) => `<button type="button" class="pessoa ${atual === i ? "ativo" : ""}" data-acao="peca" data-peca="${k}" data-valor="${i}" aria-pressed="${atual === i}" ${parada ? "disabled" : ""}>
        <img src="personagens/pecas/${k}_${i}.jpg" alt="" /><span>${o}</span></button>`).join("")}</div>${amostras(chave, cores, roupa[chave], parada)}</div>`;
  }).join("");
  return `<article class="cartao">
      <div class="cartao-topo"><h3>Personalizar</h3><button type="button" class="botao" data-acao="roupaPadrao" ${p.enabled ? "" : "disabled"}>Voltar ao padrão</button></div>
      <div class="peca-grupo"><div class="peca-topo"><b>Pele</b></div>${amostras("skin", PELES, roupa.skin, !p.enabled)}</div>
      ${categorias}
      <p class="miudo">Com o jogo aberto, a troca aparece na hora em quem está a pé.</p>
    </article>`;
}

const RECURSOS_PERSONAGEM = [
  ["papers", "Nota fiscal do frete", "Pegar e entregar a nota com o conferente."],
  ["coupling", "Engate manual", "Engatar a carreta a pé: quinta roda e pés de apoio."],
  ["refuel", "Abastecimento manual", "Abastecer com a bomba, a pé."],
  ["payAttendant", "Pagar o frentista", "Pagar o combustível ao frentista."],
];

function telaPersonagem() {
  if (!motorAqui()) return semMotor("Personagem");
  const cfg = estado.cfgMotor;
  if (!cfg) return `<section class="tela"><div class="titulo-tela"><h1>Personagem</h1></div><div class="carregando">${GIRANDO}Esperando o motor…</div></section>`;
  const p = cfg.character ?? {};
  const pessoas = PESSOAS.map((x, i) => x === null ? "" : `<button type="button" class="pessoa ${p.person === i ? "ativo" : ""}" data-acao="pessoa" data-valor="${i}" ${p.enabled ? "" : "disabled"}>
      <img src="personagens/${x[0]}.png" alt="" /><span>${x[1]}</span></button>`).join("");
  const recursos = RECURSOS_PERSONAGEM.map(([k, n, d]) => `<div class="ajuste"><div><b>${n}</b><small>${d}</small></div>${chaveMotor(`/character/${k}`, p[k], !p.enabled)}</div>`).join("");
  return `<section class="tela">
    <div class="titulo-tela"><h1>Personagem</h1><p>Descer do caminhão e andar a pé (Modo Personagem). A tecla fica em <button type="button" class="link" data-tela="controles">Controles</button>.</p></div>
    ${estado.motorAviso ? nota("erro", "Não deu para mudar", esc(estado.motorAviso)) : ""}
    <article class="cartao">
      <div class="ajuste"><div><b>Modo Personagem</b><small>Desligado no TruckersMP de qualquer jeito.</small></div>${chaveMotor("/character/enabled", p.enabled)}</div>
      <div class="ajuste"><div><b>Dicas de teclas na tela</b><small>A barra que mostra as teclas enquanto você anda.</small></div>${chaveMotor("/character/hints", p.hints, !p.enabled)}</div>
      <div class="ajuste"><div><b>Velocidade do mouse a pé</b><small>Também muda no jogo, com - e =.</small></div>
        <div class="lado"><input type="range" id="sensibilidade" min="10" max="200" step="10" value="${p.sensitivity ?? 20}" ${p.enabled ? "" : "disabled"} /><b id="sensibilidade-valor">${p.sensitivity ?? 20}</b></div></div>
    </article>
    <article class="cartao">
      <div class="cartao-topo"><h3>Quem desce do caminhão</h3></div>
      <div class="pessoas">${pessoas}</div>
      <p class="miudo">Trocar a pessoa com o jogo aberto vale da próxima vez que o jogo abrir.</p>
    </article>
    ${cartaoPersonalizar(p)}
    <article class="cartao">
      <div class="cartao-topo"><h3>O que fazer a pé</h3></div>
      ${recursos}
    </article>
    ${cartaoAssentos(p)}
  </section>`;
}

// Trocar de assento na cabine: motorista, passageiro e cama (olhar para o banco e apertar a tecla), o balão sobre
// o banco, a cama e a distância dela, e entrar pela porta do passageiro (essa, só com o Modo Personagem).
function cartaoAssentos(p) {
  const ligado = p.seats !== false;
  const cama = p.bedBack ?? 55;
  return `<article class="cartao">
      <div class="cartao-topo"><h3>Assentos na cabine</h3></div>
      <p class="miudo">Na câmera de dentro da cabine (1), olhe para outro banco ou para a cama: aparece um balão com a tecla <b>${esc(nomeTecla(p.seatKey ?? 0x45))}</b> para ir até lá. A tecla muda em <button type="button" class="link" data-tela="controles">Controles</button>. Com o caminhão andando, só se "Dirigir de qualquer assento" estiver ligado.</p>
      <div class="ajuste"><div><b>Trocar de assento</b><small>Banco do motorista, do passageiro e cama.</small></div>${chaveMotor("/character/seats", ligado)}</div>
      <div class="ajuste"><div><b>Balão sobre o banco</b><small>O aviso "Aperte ${esc(nomeTecla(p.seatKey ?? 0x45))} para ir…". Desligado, a tecla continua valendo (e aparece ao lado do ícone das teclas).</small></div>${chaveMotor("/character/seatBubble", p.seatBubble !== false, !ligado)}</div>
      <div class="ajuste"><div><b>Ir para a cama</b><small>Desligue em caminhão sem cama (cabine curta).</small></div>${chaveMotor("/character/bed", p.bed !== false, !ligado)}</div>
      <div class="ajuste"><div><b>Distância da cama</b><small>Quanto atrás do banco do motorista você senta na cama. Ajuste se a câmera ficar fora do lugar.</small></div>
        <div class="lado"><input type="range" id="distancia-cama" min="20" max="100" step="5" value="${cama}" ${ligado && p.bed !== false ? "" : "disabled"} /><b id="distancia-cama-valor">${cama} cm</b></div></div>
      <div class="ajuste"><div><b>Dirigir de qualquer assento</b><small>Ligado, dá para trocar de lugar e continuar dirigindo do banco do passageiro ou da cama, com o caminhão andando. Desligado, ao andar você volta para o banco do motorista.</small></div>${chaveMotor("/character/seatsWhileMoving", !!p.seatsWhileMoving, !ligado)}</div>
      <div class="ajuste"><div><b>Entrar pela porta do passageiro</b><small>A pé (Modo Personagem): entrando por ela, você senta no banco do passageiro.</small></div>${chaveMotor("/character/passengerDoor", p.passengerDoor !== false, !ligado || !p.enabled)}</div>
    </article>`;
}

// ---- No jogo (dentro de Instalação): instalar o plugin e o mod no jogo, com o código do app ----

async function carregarSetup() {
  if (!motorAqui()) { estado.setup = null; return; }
  estado.setup = await chamar("setup_state").catch(() => null);
  if (estado.tela === "instalacao") desenhar();
}

const RESULTADO_PLUGIN = {
  installed: null,
  inUse: ["aviso", "Feche o jogo", "O jogo está usando o plugin. Feche o jogo e tente de novo."],
  needsAdministrator: ["aviso", "Precisa de permissão", "A pasta do jogo é protegida. Clique em <b>Instalar com permissão</b> e diga Sim no Windows."],
  declined: ["aviso", "Permissão negada", "O Windows não deixou. Tente de novo e diga Sim."],
  failed: ["erro", "O plugin não foi instalado", ""],
};

async function instalarNoJogo(dir, administrador) {
  estado.noJogo = { ...estado.noJogo, fase: "instalando", erro: null };
  desenhar();
  try {
    const r = await chamar("install_into_game", { dir, administrator: !!administrador });
    estado.noJogo.relatorio = r;
    if (r.done) await chamar("finish_setup").catch(() => {});
  } catch (e) {
    estado.noJogo.erro = String(e);
  }
  estado.noJogo.fase = "parado";
  await carregarSetup();
  try { estado.situacao = await chamar("situacao"); } catch {}
  desenhar();
}

function cartaoNoJogo() {
  if (!motorAqui()) {
    return `<article class="cartao"><div class="cartao-topo"><h3>No jogo</h3></div>
      <p class="suave">Para instalar ou reinstalar o MaxDevMod no jogo, o motor precisa estar ligado no Launcher.</p>
      <div><button type="button" class="botao" data-acao="ligarMotor">${ICONES.play}Ligar o motor</button></div></article>`;
  }
  const st = estado.setup;
  if (!st) return `<article class="cartao"><div class="cartao-topo"><h3>No jogo</h3></div><p class="suave">Conferindo…</p></article>`;
  const nj = estado.noJogo;
  const ocupado = nj.fase === "instalando";
  const r = nj.relatorio;
  let resultado = "";
  if (nj.erro) {
    const msg = { gameGone: "A pasta do jogo não foi encontrada.", notTheGame: "Essa pasta não é do jogo." }[nj.erro] ?? esc(nj.erro);
    resultado = nota("erro", "Não deu para instalar", msg);
  } else if (r) {
    const p = RESULTADO_PLUGIN[r.plugin?.state];
    resultado = r.done
      ? nota("info", "Instalado no jogo", "Plugin e mod de telas no lugar. Abra o jogo para usar.")
      : p
        ? nota(p[0], p[1], p[2] || esc(r.plugin?.error ?? ""))
        : r.modError ? nota("aviso", "O mod de telas não foi feito", esc(r.modError)) : "";
  }
  const jogo = st.game;
  const precisaAdmin = r?.plugin?.state === "needsAdministrator" || r?.plugin?.state === "declined";
  const corpo = jogo
    ? `<dl class="dados">
        <div><dt>Jogo</dt><dd>${esc(jogo.name)} ${jogo.version ? esc(jogo.version) : ""}</dd></div>
        <div><dt>Pasta</dt><dd class="caminho">${esc(jogo.dir)}</dd></div>
        <div><dt>Situação</dt><dd>${st.finished ? etiqueta("ok", "Instalado") : etiqueta("aviso", "Falta terminar")}</dd></div>
      </dl>
      <div class="linha-botoes">
        <button type="button" class="botao principal" data-acao="instalarJogo" data-dir="${esc(jogo.dir)}" ${ocupado || st.gameRunning ? "disabled" : ""}>${ocupado ? "Instalando…" : st.finished ? "Reinstalar no jogo" : "Instalar no jogo"}</button>
        ${precisaAdmin ? `<button type="button" class="botao" data-acao="instalarJogoAdmin" data-dir="${esc(jogo.dir)}" ${ocupado ? "disabled" : ""}>Instalar com permissão</button>` : ""}
      </div>`
    : `<p class="suave">Escolha em qual jogo instalar:</p>
      <ul class="jogos-lista">${(st.found ?? []).map((g) => `<li><span class="sigla">${SIGLA[g.kind] ?? ""}</span><b>${esc(g.name)}</b><span class="suave">${esc(g.version ?? "")}</span><span class="fim"><button type="button" class="botao pequeno principal" data-acao="instalarJogo" data-dir="${esc(g.dir)}" ${ocupado || st.gameRunning ? "disabled" : ""}>Instalar</button></span></li>`).join("") || "<li>Nenhum jogo encontrado.</li>"}</ul>`;
  const outros = (st.others ?? []).length
    ? `<p class="miudo">Também instalado em: ${st.others.map((g) => esc(g.name)).join(", ")}. O MaxDevMod segue o jogo que você abrir.</p>`
    : "";
  return `<article class="cartao">
    <div class="cartao-topo"><h3>No jogo</h3>${st.gameRunning ? etiqueta("aviso", "Feche o jogo para instalar") : ""}</div>
    ${resultado}${corpo}${outros}
  </article>`;
}


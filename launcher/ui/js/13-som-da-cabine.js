// MaxDevMod Launcher — Som da cabine: onde ficam as caixas de som de cada caminhão (dono 2026-12-10: "colocar o
// alto-falante onde eu quiser na cabine e adicionar mais: grave bolinha azul, médio verde, agudo/tweeter vermelho").
// Parte de ui/js, carregada em ordem pelo index.html (escopo global comum com as outras partes).
//
// O motor conta qual caminhão está no jogo (`estado.motor.cab`: o modelo, onde fica a cabeça do motorista e as caixas
// que o caminhão tem de fábrica) e as caixas do jogador ficam nas configurações (`cabSpeakers.layouts`, uma lista por
// modelo). Tudo em metros no espaço da cabine do jogo: x para a direita, y para cima, z para trás (a frente é z
// negativo), x = 0 o meio da cabine. A tela mostra três vistas (de cima, de lado e como o motorista vê) e as bolinhas
// são arrastadas em qualquer uma. O "Ouvir" toca um som de teste com o mesmo corte de frequências do jogo, em 3D
// (HRTF), com a cabeça no lugar do motorista.

"use strict";

const SOM_TIPOS = {
  bass: { nome: "Grave", cor: "#3b82f6", explica: "abaixo de 80 Hz, os dois lados juntos (como um subwoofer)" },
  mid: { nome: "Médio", cor: "#22c55e", explica: "de 80 Hz a 3 kHz (voz e corpo do som), o lado em que está" },
  tweeter: { nome: "Agudo", cor: "#ef4444", explica: "acima de 3 kHz (tweeter), o lado em que está" },
};
const SOM_MAX = 16;
const SOM_NIVEL = 12;
// Os mesmos cortes do motor (crates/host/src/cab_layout.rs).
const SOM_GRAVE_ATE = 80;
const SOM_MEDIO_ATE = 3000;
const SOM_MEIO = 0.15;

estado.somCab = { caminhao: null, lista: null, base: "", sel: null, arrastando: null, aviso: null, tocando: null };

const somChave = (id) => String(id ?? "").replace(/^vehicle\./, "");

/// As caixas salvas para este caminhão, as que o jogador pôs (ou null: as de fábrica).
function somSalvas(cab) {
  const l = estado.cfgMotor?.cabSpeakers?.layouts?.[somChave(cab.truckId)];
  return Array.isArray(l) ? l : null;
}

/// De onde a lista da tela vem: as salvas ou as de fábrica.
function somFonte(cab) {
  return somSalvas(cab) ?? cab.placed ?? cab.own ?? [];
}

/// Mantém a cópia de trabalho em dia com o motor (outro caminhão, ou mudou dentro da cabine), menos no meio de um
/// arrasto.
function somSincronizar() {
  const cab = estado.motor?.cab;
  const s = estado.somCab;
  if (!cab) { s.caminhao = null; s.lista = null; return; }
  if (s.arrastando) return;
  const base = JSON.stringify(somFonte(cab));
  if (s.caminhao !== cab.truckId || s.base !== base) {
    if (s.caminhao !== cab.truckId) s.sel = null;
    s.caminhao = cab.truckId;
    s.base = base;
    s.lista = JSON.parse(base);
    if (s.sel !== null && s.sel >= s.lista.length) s.sel = null;
  }
}

function somSalvar(lista) {
  const cab = estado.motor?.cab;
  if (!cab) return;
  const chave = somChave(cab.truckId);
  estado.somCab.base = JSON.stringify(lista);
  const mudar = (c) => {
    c.cabSpeakers = c.cabSpeakers ?? { layouts: {} };
    c.cabSpeakers.layouts = c.cabSpeakers.layouts ?? {};
    if (lista === null) delete c.cabSpeakers.layouts[chave];
    else c.cabSpeakers.layouts[chave] = copia(lista);
  };
  // Já na cópia da tela, para um redesenho antes da resposta do motor não trazer a lista de antes de volta.
  if (estado.cfgMotor) mudar(estado.cfgMotor);
  mudarCfg(mudar);
}

// ---- as vistas ----

// Cada vista: o que vai na horizontal e na vertical (em cm), a partir de um ponto [x, y, z] em metros.
const SOM_VISTAS = [
  { id: "cima", nome: "De cima", dica: "frente para cima", h: (p) => p[0] * 100, v: (p) => p[2] * 100, eixos: [0, 2] },
  { id: "lado", nome: "De lado", dica: "frente para a esquerda", h: (p) => p[2] * 100, v: (p) => -p[1] * 100, eixos: [2, 1] },
  { id: "frente", nome: "De frente", dica: "como o motorista vê", h: (p) => p[0] * 100, v: (p) => -p[1] * 100, eixos: [0, 1] },
];

/// A cabine aproximada em volta da cabeça do motorista (metros): só para se localizar, não é a do modelo.
function somCabine(head) {
  const [, y, z] = head;
  return { x: [-1.2, 1.2], y: [y - 1.45, y + 1.0], z: [z - 1.3, z + 1.05] };
}

/// A cabine e as caixas que estão fora dela (uma no teto alto, por exemplo): a vista mostra tudo.
function somCabineCom(head, lista) {
  const c = somCabine(head);
  const junta = (f, e) => [Math.min(f[0], ...lista.map((s) => s.at[e] - 0.12)), Math.max(f[1], ...lista.map((s) => s.at[e] + 0.12))];
  return { x: junta(c.x, 0), y: junta(c.y, 1), z: junta(c.z, 2) };
}

function somCaixaVista(vista, c) {
  const [a, b] = vista.eixos;
  const faixa = (e) => (e === 0 ? c.x : e === 1 ? c.y : c.z);
  const fa = faixa(a).map((v) => v * 100);
  const fb = faixa(b).map((v) => (b === 1 ? -v : v) * 100).sort((m, n) => m - n);
  return { x0: Math.min(...fa), x1: Math.max(...fa), y0: fb[0], y1: fb[1] };
}

/// O desenho da cabine numa vista (dono 2026-12-11: "adicione um desenho de uma cabine para facilitar o
/// entendimento"): carroceria, para-brisa, painel, portas, bancos, cama e volante, em volta da cabeça do motorista.
/// Peças como caixas 3D (cantos em metros), cada vista mostra a sombra delas; as de trás primeiro.
function somDesenho(vista, head) {
  const [hx, hy, hz] = head;
  const c = somCabine(head);
  const [x0, x1] = c.x, [chao, teto] = c.y, [frente, fundo] = c.z;
  const pt = (x, y, z) => `${vista.h([x, y, z])},${vista.v([x, y, z])}`;
  const caixa = (cls, a, b, rx = 4) => {
    const h = [vista.h(a), vista.h(b)].sort((m, n) => m - n);
    const v = [vista.v(a), vista.v(b)].sort((m, n) => m - n);
    return `<rect class="${cls}" x="${h[0]}" y="${v[0]}" width="${h[1] - h[0]}" height="${v[1] - v[0]}" rx="${rx}" />`;
  };
  const poli = (cls, pontos) => `<polygon class="${cls}" points="${pontos.map((p) => pt(...p)).join(" ")}" />`;
  const nome = (texto, p) => `<text class="som-c-nome" x="${vista.h(p)}" y="${vista.v(p) + 3.5}">${texto}</text>`;
  const linha = (cls, a, b) => `<line class="${cls}" x1="${vista.h(a)}" y1="${vista.v(a)}" x2="${vista.h(b)}" y2="${vista.v(b)}" />`;
  // As medidas de uma cabine de cavalo-mecânico, a partir da cabeça do motorista.
  const painelAlto = hy - 0.42, painelFundo = hz - 0.92;
  const vidroBaixo = [frente + 0.06, painelAlto], vidroAlto = [frente + 0.24, teto - 0.12];
  const banco = (x) => [
    caixa("som-c-banco", [x - 0.27, chao + 0.42, hz - 0.12], [x + 0.27, hy - 0.78, hz + 0.38], 6), // assento
    caixa("som-c-banco", [x - 0.25, hy - 0.8, hz + 0.3], [x + 0.25, hy + 0.12, hz + 0.44], 8), // encosto
  ];
  const bancos = [...banco(hx), ...banco(-hx)];
  const cama = caixa("som-c-cama", [x0 + 0.06, chao + 0.4, hz + 0.56], [x1 - 0.06, chao + 0.62, fundo - 0.04], 6);
  const painel = poli("som-c-painel", [[x0 + 0.04, chao + 0.35, frente + 0.04], [x0 + 0.04, painelAlto, frente + 0.04], [x0 + 0.04, painelAlto, painelFundo], [x0 + 0.04, chao + 0.35, painelFundo + 0.1]]);
  if (vista.id === "cima") {
    return `
      ${caixa("som-c-corpo", [x0, 0, frente], [x1, 0, fundo], 16)}
      ${caixa("som-c-painel", [x0 + 0.05, 0, frente + 0.05], [x1 - 0.05, 0, painelFundo], 8)}
      ${linha("som-c-vidro-borda", [x0 + 0.1, 0, frente + 0.03], [x1 - 0.1, 0, frente + 0.03])}
      ${cama}
      ${bancos.join("")}
      ${linha("som-c-porta", [x0, 0, frente + 0.25], [x0, 0, hz + 0.35])}
      ${linha("som-c-porta", [x1, 0, frente + 0.25], [x1, 0, hz + 0.35])}
      ${nome("PAINEL", [0, 0, (frente + painelFundo) / 2])}
      ${nome("CAMA", [0, 0, (hz + 0.56 + fundo) / 2])}
      ${nome("PORTA", [x0 + 0.16, 0, hz - 0.45])}
      ${nome("PORTA", [x1 - 0.16, 0, hz - 0.45])}`;
  }
  if (vista.id === "lado") {
    // De lado, olhando pela porta do lado esquerdo: o perfil da cabine, com a porta e a janela dela.
    const perfil = [[0, chao, frente], [0, painelAlto, frente], [0, vidroAlto[1], vidroAlto[0]], [0, teto, frente + 0.5], [0, teto, fundo - 0.15], [0, teto - 0.12, fundo], [0, chao, fundo]];
    return `
      ${poli("som-c-corpo", perfil)}
      ${poli("som-c-vidro", [[0, vidroBaixo[1], vidroBaixo[0]], [0, vidroAlto[1], vidroAlto[0]], [0, vidroAlto[1], vidroAlto[0] + 0.08], [0, vidroBaixo[1], vidroBaixo[0] + 0.08]])}
      ${caixa("som-c-porta", [0, chao + 0.05, frente + 0.3], [0, hy + 0.32, hz + 0.38], 6)}
      ${caixa("som-c-janela", [0, hy - 0.42, frente + 0.4], [0, hy + 0.26, hz + 0.3], 6)}
      ${cama}
      ${painel}
      ${bancos.join("")}
      ${nome("CAMA", [0, chao + 0.51, (hz + 0.56 + fundo) / 2])}
      ${nome("PAINEL", [0, (chao + painelAlto) / 2, (frente + painelFundo) / 2])}
      ${nome("PORTA", [0, chao + 0.22, frente + 0.62])}`;
  }
  // De frente, como o motorista vê: o para-brisa, o painel, as janelas das portas; os bancos estão atrás dele.
  return `
    ${caixa("som-c-corpo", [x0, chao, 0], [x1, teto, 0], 16)}
    ${caixa("som-c-vidro", [x0 + 0.12, vidroBaixo[1], 0], [x1 - 0.12, vidroAlto[1], 0], 10)}
    ${caixa("som-c-janela", [x0 + 0.02, hy - 0.42, 0], [x0 + 0.1, hy + 0.26, 0], 3)}
    ${caixa("som-c-janela", [x1 - 0.1, hy - 0.42, 0], [x1 - 0.02, hy + 0.26, 0], 3)}
    ${caixa("som-c-painel", [x0 + 0.05, chao + 0.35, 0], [x1 - 0.05, painelAlto, 0], 8)}
    ${caixa("som-c-banco-tras", [-hx - 0.25, hy - 0.8, 0], [-hx + 0.25, hy + 0.12, 0], 8)}
    ${nome("PARA-BRISA", [0, teto - 0.24, 0])}
    ${nome("PAINEL", [0, chao + 0.55, 0])}
    ${nome("BANCO", [-hx, hy - 0.62, 0])}`;
}

function somVista(vista, cab, lista, sel) {
  const head = cab.head;
  const k = somCaixaVista(vista, somCabineCom(head, lista));
  const folga = 22;
  const vb = `${k.x0 - folga} ${k.y0 - folga} ${k.x1 - k.x0 + folga * 2} ${k.y1 - k.y0 + folga * 2}`;
  const ponto = (p) => [vista.h(p), vista.v(p)];
  const [hx, hy] = ponto(head);
  // O volante: na frente da cabeça e um pouco abaixo.
  const [vx, vy] = ponto([head[0], head[1] - 0.38, head[2] - 0.5]);
  const volante = vista.id === "frente"
    ? `<circle class="som-volante" cx="${vx}" cy="${vy}" r="19" />`
    : vista.id === "cima"
      ? `<line class="som-volante" x1="${vx - 19}" y1="${vy}" x2="${vx + 19}" y2="${vy}" />`
      : `<line class="som-volante" x1="${vx - 6}" y1="${vy - 18}" x2="${vx + 6}" y2="${vy + 18}" />`;
  // A frente da cabeça (o nariz), para saber para onde o motorista olha.
  const nariz = vista.id === "cima" ? `<path class="som-cabeca" d="M${hx - 5} ${hy - 9} L${hx} ${hy - 16} L${hx + 5} ${hy - 9}" />`
    : vista.id === "lado" ? `<path class="som-cabeca" d="M${hx - 9} ${hy - 5} L${hx - 16} ${hy} L${hx - 9} ${hy + 5}" />` : "";
  const frente = vista.id === "cima" ? `<text class="som-rotulo" x="${(k.x0 + k.x1) / 2}" y="${k.y0 - 7}">FRENTE</text>`
    : vista.id === "lado" ? `<text class="som-rotulo" x="${k.x0 - 9}" y="${(k.y0 + k.y1) / 2}" transform="rotate(-90 ${k.x0 - 9} ${(k.y0 + k.y1) / 2})">FRENTE</text>`
      : `<text class="som-rotulo" x="${k.x0 + 8}" y="${k.y1 + 15}" text-anchor="start">ESQUERDA</text><text class="som-rotulo" x="${k.x1 - 8}" y="${k.y1 + 15}" text-anchor="end">DIREITA</text>`;
  // As bolinhas mais longe do olho primeiro, para a de perto ficar por cima.
  const fundo = vista.id === "cima" ? (p) => p[1] : vista.id === "lado" ? (p) => -p[0] : (p) => p[2];
  const ordem = lista.map((s, i) => i).sort((a, b) => fundo(lista[a].at) - fundo(lista[b].at));
  const pontos = ordem.map((i) => {
    const s = lista[i];
    const [x, y] = ponto(s.at);
    return `<circle class="som-ponto ${i === sel ? "escolhido" : ""}" data-ponto="${i}" cx="${x}" cy="${y}" r="8.5" fill="${SOM_TIPOS[s.kind]?.cor ?? "#999"}" />`;
  }).join("");
  return `<figure class="som-vista">
    <figcaption><b>${vista.nome}</b><span>${vista.dica}</span></figcaption>
    <svg viewBox="${vb}" data-vista="${vista.id}" role="img" aria-label="${vista.nome}">
      ${somDesenho(vista, head)}
      ${frente}
      ${volante}
      <circle class="som-cabeca" cx="${hx}" cy="${hy}" r="10" />${nariz}
      ${pontos}
    </svg>
  </figure>`;
}

/// Onde a caixa está, em palavras, a partir da cabeça do motorista.
function somOnde(s, head) {
  const cm = (v) => Math.round(Math.abs(v) * 100);
  const partes = [];
  const dz = s.at[2] - head[2], dx = s.at[0] - head[0], dy = s.at[1] - head[1];
  if (cm(dz) >= 3) partes.push(`${cm(dz)} cm ${dz < 0 ? "à frente" : "atrás"}`);
  if (cm(dx) >= 3) partes.push(`${cm(dx)} cm ${dx < 0 ? "à esquerda" : "à direita"}`);
  if (cm(dy) >= 3) partes.push(`${cm(dy)} cm ${dy < 0 ? "abaixo" : "acima"}`);
  return partes.length ? `${partes.join(", ")} da sua cabeça` : "na sua cabeça";
}

function somLado(s) {
  if (s.kind === "bass") return "os dois lados";
  return s.at[0] < -SOM_MEIO ? "o lado esquerdo" : s.at[0] > SOM_MEIO ? "o lado direito" : "os dois lados (no meio)";
}

function somEscolhido(cab, lista, sel) {
  if (sel === null || !lista[sel]) {
    return `<article class="cartao som-escolhido"><p class="suave">Clique numa bolinha para mudar o tipo, o volume ou tirar. Arraste para mudar o lugar.</p></article>`;
  }
  const s = lista[sel];
  const tipo = SOM_TIPOS[s.kind];
  const nivel = Math.round(s.level ?? 0);
  return `<article class="cartao som-escolhido">
    <div class="cartao-topo"><h3><span class="som-bolinha som-${s.kind}"></span>${tipo.nome} ${sel + 1}</h3>
      <button type="button" class="botao pequeno" data-acao="somTirar">Tirar</button></div>
    <div class="ajuste"><div><b>Tipo</b><small>Toca ${tipo.explica}.</small></div>
      ${segmento("somTipo", s.kind, Object.entries(SOM_TIPOS).map(([k, t]) => [k, t.nome]))}</div>
    <div class="ajuste"><div><b>Volume</b><small>Mais alto ou mais baixo que as outras.</small></div>
      <div class="lado"><input type="range" id="som-nivel" min="-${SOM_NIVEL}" max="${SOM_NIVEL}" step="1" value="${nivel}" /><b id="som-nivel-valor">${nivel > 0 ? "+" : ""}${nivel} dB</b></div></div>
    <p class="miudo">${esc(somOnde(s, cab.head))} · toca ${somLado(s)}.</p>
    <div class="som-botoes"><button type="button" class="botao" data-acao="somOuvirUm">${ICONES.play}Ouvir só esta</button></div>
  </article>`;
}

function somSalvos(cab) {
  const layouts = estado.cfgMotor?.cabSpeakers?.layouts ?? {};
  const outros = Object.keys(layouts).filter((k) => !cab || k !== somChave(cab.truckId));
  if (!outros.length) return "";
  return `<article class="cartao">
    <div class="cartao-topo"><h3>Outros caminhões com caixas suas</h3></div>
    <ul class="som-salvos">${outros.map((k) => `<li><b>${esc(k)}</b><span class="miudo">${layouts[k].length} caixas</span>
      <button type="button" class="botao pequeno" data-acao="somFabricaDe" data-valor="${esc(k)}">Voltar ao de fábrica</button></li>`).join("")}</ul>
  </article>`;
}

function telaSom() {
  if (!motorAqui()) return semMotor("Som da cabine");
  if (!estado.cfgMotor) return `<section class="tela"><div class="titulo-tela"><h1>Som da cabine</h1></div><div class="carregando">${GIRANDO}Esperando o motor…</div></section>`;
  somSincronizar();
  const cab = estado.motor?.cab;
  const topo = `<div class="titulo-tela"><h1>Som da cabine</h1><p>Onde ficam as caixas de som do caminhão, para a música dos apps (YouTube, Spotify…) soar em 3D. Cada modelo de caminhão guarda as suas.</p></div>
    ${estado.motorAviso ? nota("erro", "Não deu para salvar", esc(estado.motorAviso)) : ""}`;
  if (!cab) {
    return `<section class="tela">${topo}
      ${nota("info", "Entre num caminhão", "Abra o jogo e sente no caminhão: as caixas aparecem aqui, no lugar em que ficam na cabine dele.")}
      ${somSalvos(null)}
    </section>`;
  }
  const s = estado.somCab;
  const lista = s.lista ?? [];
  const salvas = somSalvas(cab) !== null;
  const origem = salvas ? etiqueta("marca", "Suas caixas") : cab.known ? etiqueta("", "De fábrica") : etiqueta("aviso", "Sugeridas");
  const tocando = s.tocando ? `<svg viewBox="0 0 24 24"><rect x="6.5" y="6.5" width="11" height="11" rx="1.5" /></svg>Parar` : `${ICONES.play}Ouvir todas`;
  const cheio = lista.length >= SOM_MAX;
  return `<section class="tela som-tela">
    ${topo}
    ${cab.placing ? nota("info", "Você está posicionando dentro da cabine", "Terminando no jogo (Enter), as mudanças aparecem aqui. Enquanto isso, mexa por lá.") : ""}
    ${!salvas && !cab.known ? nota("aviso", "Caminhão sem caixas conhecidas", "Este caminhão não tinha caixas marcadas: estas são uma sugestão (portas, colunas e teto). Mude à vontade.") : ""}
    <article class="cartao">
      <div class="cartao-topo"><h3>${esc(cab.truckName || somChave(cab.truckId))}</h3>${origem}</div>
      <div class="som-legenda">${Object.entries(SOM_TIPOS).map(([k, t]) => `<span><span class="som-bolinha som-${k}"></span>${t.nome}</span>`).join("")}<span><span class="som-bolinha som-voce"></span>Sua cabeça</span></div>
      <div class="som-vistas ${cab.placing ? "travado" : ""}">${SOM_VISTAS.map((v) => somVista(v, cab, lista, s.sel)).join("")}</div>
      <div class="som-botoes">
        <button type="button" class="botao" data-acao="somAdicionar" data-valor="bass" ${cheio || cab.placing ? "disabled" : ""}><span class="som-bolinha som-bass"></span>Grave</button>
        <button type="button" class="botao" data-acao="somAdicionar" data-valor="mid" ${cheio || cab.placing ? "disabled" : ""}><span class="som-bolinha som-mid"></span>Médio</button>
        <button type="button" class="botao" data-acao="somAdicionar" data-valor="tweeter" ${cheio || cab.placing ? "disabled" : ""}><span class="som-bolinha som-tweeter"></span>Agudo</button>
        <span class="espaco"></span>
        <button type="button" class="botao" data-acao="somOuvir" ${lista.length ? "" : "disabled"}>${tocando}</button>
        <button type="button" class="botao" data-acao="somFabrica" ${salvas && !cab.placing ? "" : "disabled"}>${ICONES.girar}Voltar ao de fábrica</button>
      </div>
      <p class="miudo">${lista.length} de ${SOM_MAX} caixas. Salva sozinho. O som de teste toca aqui no PC, com fone de ouvido fica mais fiel.</p>
    </article>
    ${cab.placing ? "" : somEscolhido(cab, lista, s.sel)}
    <article class="cartao">
      <div class="cartao-topo"><h3>Dentro da cabine</h3></div>
      <p class="suave">Também dá para pôr as caixas olhando dentro do caminhão, com o mouse: no jogo, abra a tela da cabine e vá em <b>Ajustes › Som › Posicionar alto-falantes na cabine</b>.</p>
      <p class="miudo">Lá: 1, 2 e 3 põem grave, médio e agudo onde você olha; clique pega e solta; Tab escolhe uma bolinha que a câmera não alcança e as setas (e PgUp/PgDn) empurram; a rodinha aproxima ou afasta (ou muda o volume); botão direito troca o tipo; Delete tira; Enter termina.</p>
    </article>
    ${somSalvos(cab)}
  </section>`;
}

TELAS.som = telaSom;

// ---- mexer ----

function somMudar(mudar) {
  const s = estado.somCab;
  if (!s.lista) return;
  const lista = copia(s.lista);
  mudar(lista);
  s.lista = lista;
  somSalvar(lista);
  somTocarDeNovo();
}

document.addEventListener("click", (ev) => {
  const alvo = ev.target.closest("button");
  if (!alvo || alvo.disabled) return;
  const s = estado.somCab;
  const cab = estado.motor?.cab;
  if (alvo.dataset.tela === "som") {
    estado.motorAviso = null;
    carregarMotor().then(() => { if (estado.tela === "som") desenhar(); });
    return;
  }
  if (alvo.dataset.tela && alvo.dataset.tela !== "som") { somParar(); return; }
  const acao = alvo.dataset.acao;
  if (acao === "somAdicionar" && cab) {
    // Nasce um pouco à frente da cabeça, onde se vê nas três vistas; cada nova um pouco ao lado da anterior.
    const n = s.lista?.length ?? 0;
    const head = cab.head;
    const cm = (v) => Math.round(v * 100) / 100;
    somMudar((l) => { l.push({ kind: alvo.dataset.valor, at: [cm(head[0] + ((n % 5) - 2) * 0.12), cm(head[1] - 0.1), cm(head[2] - 0.7)], level: 0 }); });
    s.sel = s.lista.length - 1;
    desenhar();
  } else if (acao === "somTirar" && s.sel !== null) {
    const i = s.sel;
    s.sel = null;
    somMudar((l) => { l.splice(i, 1); });
    desenhar();
  } else if (acao === "somTipo" && s.sel !== null) {
    const i = s.sel;
    somMudar((l) => { l[i].kind = alvo.dataset.valor; });
    desenhar();
  } else if (acao === "somFabrica") {
    s.sel = null;
    s.base = "";
    somParar();
    somSalvar(null);
  } else if (acao === "somFabricaDe") {
    const chave = alvo.dataset.valor;
    mudarCfg((c) => { if (c.cabSpeakers?.layouts) delete c.cabSpeakers.layouts[chave]; });
  } else if (acao === "somOuvir") {
    if (s.tocando) somParar(); else somTocar(null);
    desenhar();
  } else if (acao === "somOuvirUm" && s.sel !== null) {
    somTocar(s.sel);
  }
});

document.addEventListener("input", (ev) => {
  if (ev.target.id !== "som-nivel") return;
  const v = Number(ev.target.value);
  const rotulo = document.getElementById("som-nivel-valor");
  if (rotulo) rotulo.textContent = `${v > 0 ? "+" : ""}${v} dB`;
  const s = estado.somCab;
  if (s.sel !== null && s.lista?.[s.sel]) {
    s.lista[s.sel].level = v;
    somAjustarAoVivo();
  }
});

document.addEventListener("change", (ev) => {
  if (ev.target.id !== "som-nivel") return;
  const s = estado.somCab;
  if (s.sel === null) return;
  const i = s.sel;
  somMudar((l) => { l[i].level = Number(ev.target.value); });
});

// Arrastar: a bolinha anda nas duas direções da vista em que foi pega (a terceira fica). As outras vistas
// acompanham na hora, sem redesenhar a tela (que soltaria o mouse); salva ao soltar.
document.addEventListener("pointerdown", (ev) => {
  const svg = ev.target.closest?.("svg[data-vista]");
  if (!svg || estado.tela !== "som" || estado.motor?.cab?.placing) return;
  const s = estado.somCab;
  const alvo = ev.target.closest("[data-ponto]");
  if (!alvo) {
    if (s.sel !== null) { s.sel = null; desenhar(); }
    return;
  }
  ev.preventDefault();
  const i = Number(alvo.dataset.ponto);
  const vista = SOM_VISTAS.find((v) => v.id === svg.dataset.vista);
  s.arrastando = { i, vista, svg, mexeu: false, antes: JSON.stringify(s.lista[i]) };
  if (s.sel !== i) {
    s.sel = i;
    document.querySelectorAll(".som-ponto").forEach((c) => c.classList.toggle("escolhido", Number(c.dataset.ponto) === i));
  }
  svg.setPointerCapture?.(ev.pointerId);
});

document.addEventListener("pointermove", (ev) => {
  const a = estado.somCab.arrastando;
  if (!a) return;
  const m = a.svg.getScreenCTM();
  if (!m) return;
  const p = new DOMPoint(ev.clientX, ev.clientY).matrixTransform(m.inverse());
  const cab = estado.motor?.cab;
  if (!cab) return;
  const c = somCabine(cab.head);
  const s = estado.somCab.lista[a.i];
  const [eh, ev2] = a.vista.eixos;
  const faixa = (e) => (e === 0 ? c.x : e === 1 ? c.y : c.z);
  const prender = (v, e) => Math.min(Math.max(v, faixa(e)[0] - 0.15), faixa(e)[1] + 0.15);
  s.at[eh] = Math.round(prender(p.x / 100, eh) * 100) / 100;
  s.at[ev2] = Math.round(prender((ev2 === 1 ? -p.y : p.y) / 100, ev2) * 100) / 100;
  a.mexeu = true;
  document.querySelectorAll(`svg[data-vista] [data-ponto="${a.i}"]`).forEach((el) => {
    const vista = SOM_VISTAS.find((v) => v.id === el.ownerSVGElement.dataset.vista);
    el.setAttribute("cx", vista.h(s.at));
    el.setAttribute("cy", vista.v(s.at));
  });
  somAjustarAoVivo();
});

function somSoltar() {
  const s = estado.somCab;
  const a = s.arrastando;
  if (!a) return;
  s.arrastando = null;
  if (a.mexeu && JSON.stringify(s.lista[a.i]) !== a.antes) somSalvar(copia(s.lista));
  else desenhar();
}
document.addEventListener("pointerup", somSoltar);
document.addEventListener("pointercancel", somSoltar);

document.addEventListener("keydown", (ev) => {
  if (estado.tela !== "som" || ev.target.closest?.("input, select, textarea")) return;
  const s = estado.somCab;
  if ((ev.key === "Delete" || ev.key === "Backspace") && s.sel !== null && !estado.motor?.cab?.placing) {
    ev.preventDefault();
    const i = s.sel;
    s.sel = null;
    somMudar((l) => { l.splice(i, 1); });
    desenhar();
  } else if (ev.key === "Escape" && s.sel !== null) {
    s.sel = null;
    desenhar();
  }
});

// O motor muda o caminhão ou as caixas (dentro da cabine, outro modelo): a tela acompanha, sem redesenhar à toa.
let somAssinatura = "";
setInterval(() => {
  if (estado.tela !== "som" || document.hidden || estado.somCab.arrastando) return;
  const cab = estado.motor?.cab;
  const assinatura = JSON.stringify([cab?.truckId, cab?.placing, cab?.known, cab && somFonte(cab), Object.keys(estado.cfgMotor?.cabSpeakers?.layouts ?? {})]);
  if (assinatura === somAssinatura) return;
  somAssinatura = assinatura;
  if (!document.activeElement?.matches?.("input, select")) desenhar();
}, 800);

// ---- ouvir: o som de teste em 3D, com os mesmos cortes do jogo ----

/// O que cada caixa toca (Hz, 0 = sem corte), como o motor decide (cab_layout.rs `to_speakers`).
function somFaixas(lista) {
  const lado = (s) => (s.kind === "bass" ? "ambos" : s.at[0] < -SOM_MEIO ? "esq" : s.at[0] > SOM_MEIO ? "dir" : "ambos");
  const encontra = (a, b) => a === b || a === "ambos" || b === "ambos";
  const tem = (kind, l) => lista.some((s) => s.kind === kind && encontra(lado(s), l));
  const grave = lista.some((s) => s.kind === "bass");
  const medios = lista.some((s) => s.kind !== "bass");
  return lista.map((s) => {
    const l = lado(s);
    let faixa;
    if (s.kind === "bass") faixa = [0, medios ? SOM_GRAVE_ATE : 0];
    else if (s.kind === "mid") faixa = [grave ? SOM_GRAVE_ATE : 0, tem("tweeter", l) ? SOM_MEDIO_ATE : 0];
    else if (tem("mid", l)) faixa = [SOM_MEDIO_ATE, 0];
    else faixa = [grave ? SOM_GRAVE_ATE : 0, 0];
    const juntos = lista.filter((o) => o.kind === s.kind && lado(o) === l).length;
    const dividido = juntos > 1 ? -10 * Math.log10(juntos) : 0;
    return { faixa, nivel: (s.level ?? 0) + dividido };
  });
}

let somCtx = null;
let somBuffers = null;

function somContexto() {
  if (!somCtx) somCtx = new AudioContext();
  if (somCtx.state === "suspended") somCtx.resume();
  if (!somBuffers) somBuffers = { rosa: somRuidoRosa(somCtx), batida: somBatida(somCtx) };
  return somCtx;
}

function somRuidoRosa(ctx) {
  const n = Math.floor(ctx.sampleRate * 2);
  const buf = ctx.createBuffer(1, n, ctx.sampleRate);
  const d = buf.getChannelData(0);
  let b0 = 0, b1 = 0, b2 = 0, b3 = 0, b4 = 0, b5 = 0, b6 = 0;
  for (let i = 0; i < n; i++) {
    const w = Math.random() * 2 - 1;
    b0 = 0.99886 * b0 + w * 0.0555179; b1 = 0.99332 * b1 + w * 0.0750759; b2 = 0.969 * b2 + w * 0.153852;
    b3 = 0.8665 * b3 + w * 0.3104856; b4 = 0.55 * b4 + w * 0.5329522; b5 = -0.7616 * b5 - w * 0.016898;
    d[i] = (b0 + b1 + b2 + b3 + b4 + b5 + b6 + w * 0.5362) * 0.09;
    b6 = w * 0.115926;
  }
  return buf;
}

/// Dois compassos de uma batida simples (bumbo, baixo, acordes e chimbal), em loop: tem grave, médio e agudo para
/// ouvir cada caixa no seu lugar.
function somBatida(ctx) {
  const sr = ctx.sampleRate;
  const bpm = 96;
  const tempo = 60 / bpm;
  const n = Math.floor(sr * tempo * 8);
  const buf = ctx.createBuffer(1, n, sr);
  const d = buf.getChannelData(0);
  const soma = (t0, dur, f) => {
    const i0 = Math.floor(t0 * sr);
    const i1 = Math.min(n, i0 + Math.floor(dur * sr));
    for (let i = i0; i < i1; i++) d[i] += f((i - i0) / sr);
  };
  for (let b = 0; b < 8; b++) {
    const t = b * tempo;
    // Bumbo nos tempos 1 e 3.
    if (b % 2 === 0) soma(t, 0.45, (x) => Math.sin(2 * Math.PI * (45 * x + 70 * 0.06 * (1 - Math.exp(-x / 0.06)))) * Math.exp(-x / 0.18) * 0.9);
    // Baixo: lá e ré, colcheias.
    const fb = b < 4 ? 55 : 73.4;
    for (const o of [0, 0.5]) soma(t + o * tempo, tempo * 0.45, (x) => (Math.sin(2 * Math.PI * fb * x) + 0.3 * Math.sin(4 * Math.PI * fb * x)) * Math.exp(-x / 0.25) * 0.35);
    // Chimbal: colcheias de ruído curto.
    for (const o of [0, 0.5]) soma(t + o * tempo, 0.05, (x) => (Math.random() * 2 - 1) * Math.exp(-x / 0.012) * (o ? 0.16 : 0.1));
    // Caixa nos tempos 2 e 4.
    if (b % 2 === 1) soma(t, 0.2, (x) => ((Math.random() * 2 - 1) * 0.5 + Math.sin(2 * Math.PI * 190 * x) * 0.4) * Math.exp(-x / 0.06) * 0.5);
  }
  // Acordes (lá menor, ré menor) a cada compasso, no médio.
  const acordes = [[220, 261.6, 329.6], [293.7, 349.2, 440]];
  acordes.forEach((ac, c) => soma(c * tempo * 4, tempo * 3.8, (x) => ac.reduce((v, f) => v + Math.sin(2 * Math.PI * f * x) + 0.25 * Math.sin(4 * Math.PI * f * x), 0) * Math.min(1, x / 0.02) * Math.exp(-x / 1.4) * 0.09));
  return buf;
}

function somCorte(ctx, tipo, f, entrada) {
  // Linkwitz-Riley de 4ª ordem: dois Butterworth de 2ª em série, como no jogo (cab_sound.js).
  let no = entrada;
  for (let k = 0; k < 2; k++) {
    const b = ctx.createBiquadFilter();
    b.type = tipo;
    b.frequency.value = f;
    b.Q.value = Math.SQRT1_2;
    no.connect(b);
    no = b;
  }
  return no;
}

/// Toca a batida em todas (ou o ruído rosa só numa), cada caixa com o seu corte, o seu volume e o seu lugar.
function somTocar(so) {
  somParar();
  const cab = estado.motor?.cab;
  const lista = estado.somCab.lista;
  if (!cab || !lista?.length) return;
  const ctx = somContexto();
  const [hx, hy, hz] = cab.head;
  const L = ctx.listener;
  if (L.positionX) {
    L.positionX.value = hx; L.positionY.value = hy; L.positionZ.value = hz;
    L.forwardX.value = 0; L.forwardY.value = 0; L.forwardZ.value = -1;
    L.upX.value = 0; L.upY.value = 1; L.upZ.value = 0;
  } else {
    L.setPosition(hx, hy, hz);
    L.setOrientation(0, 0, -1, 0, 1, 0);
  }
  const fonte = ctx.createBufferSource();
  fonte.buffer = so === null ? somBuffers.batida : somBuffers.rosa;
  fonte.loop = true;
  const mestre = ctx.createGain();
  mestre.gain.value = 0.8;
  mestre.connect(ctx.destination);
  const faixas = somFaixas(lista);
  const panners = [];
  lista.forEach((s, i) => {
    if (so !== null && i !== so) { panners.push(null); return; }
    let no = fonte;
    const [baixo, alto] = so === null ? faixas[i].faixa : [0, 0];
    if (baixo > 0) no = somCorte(ctx, "highpass", baixo, no);
    if (alto > 0) no = somCorte(ctx, "lowpass", alto, no);
    const ganho = ctx.createGain();
    ganho.gain.value = Math.pow(10, (so === null ? faixas[i].nivel : 0) / 20);
    const p = ctx.createPanner();
    p.panningModel = "HRTF";
    p.distanceModel = "inverse";
    p.refDistance = 0.5;
    p.rolloffFactor = 1;
    somPosicionar(p, s.at);
    no.connect(ganho);
    ganho.connect(p);
    p.connect(mestre);
    panners.push({ p, ganho });
  });
  fonte.start();
  estado.somCab.tocando = { fonte, mestre, panners, so, quantas: lista.length };
  if (so !== null) setTimeout(() => { if (estado.somCab.tocando?.fonte === fonte) { somParar(); desenhar(); } }, 2500);
}

function somPosicionar(p, at) {
  if (p.positionX) { p.positionX.value = at[0]; p.positionY.value = at[1]; p.positionZ.value = at[2]; }
  else p.setPosition(at[0], at[1], at[2]);
}

function somParar() {
  const t = estado.somCab.tocando;
  if (!t) return;
  estado.somCab.tocando = null;
  try { t.fonte.stop(); } catch {}
  t.mestre.disconnect();
}

/// Arrastando ou mudando o volume enquanto toca: só o lugar e o volume mudam, sem recomeçar.
function somAjustarAoVivo() {
  const t = estado.somCab.tocando;
  const lista = estado.somCab.lista;
  if (!t || !lista) return;
  const faixas = somFaixas(lista);
  t.panners.forEach((x, i) => {
    if (!x || !lista[i]) return;
    somPosicionar(x.p, lista[i].at);
    if (t.so === null) x.ganho.gain.value = Math.pow(10, faixas[i].nivel / 20);
  });
}

/// Pôs, tirou ou trocou o tipo enquanto toca: os cortes mudam, então começa de novo.
function somTocarDeNovo() {
  const t = estado.somCab.tocando;
  if (!t) return;
  if (t.so === null) somTocar(null);
  else somParar();
}

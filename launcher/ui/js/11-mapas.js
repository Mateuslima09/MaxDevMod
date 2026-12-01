// MaxDevMod Launcher — Mapas (dono 2026-12-01): de onde vem o mapa do GPS de cada perfil, o Mapa do jogo (os
// arquivos do jogo e dos mods) ou o Mapa Vivo (o que o plugin leu da memória do jogo), cada um num card com a prévia
// desenhada das estradas e o que tem nele. Carregada depois de 10-navegacao.js: troca a tela de Mapas de lá.
// Rust: launcher/src/mapas.rs (mapas_info, escolher_fonte_mapa, mapa_previa).

"use strict";

estado.mapas = { lista: null, erro: null, aberto: null, previas: {}, carregando: {}, aviso: null, detalhes: false };
// As prévias já mostradas: a entrada animada só na primeira vez (a tela é redesenhada a cada segundo pelo motor).
const previasVistas = new Set();

const FONTES = {
  auto: { titulo: "Automático", texto: "O mapa do jogo; o Mapa Vivo onde o mapa é protegido." },
  jogo: { titulo: "Mapa do jogo", texto: "Lido dos arquivos do jogo e dos mods." },
  vivo: { titulo: "Mapa Vivo", texto: "Lido da memória do jogo pelo plugin, enquanto você joga." },
};
// Os lugares do mapa, na ordem em que aparecem nos cards.
const LUGARES_MAPA = [["fuel", "Postos"], ["parking", "Descanso"], ["service", "Oficinas"], ["garage", "Garagens"], ["dealer", "Concessionárias"], ["recruitment", "Agências"], ["weigh", "Balanças"], ["hotel", "Hotéis"]];
/// Os lugares do mapa que o GPS mostra (sem contar cidades e empresas).
const totalLugares = (montado) => LUGARES_MAPA.reduce((t, [k]) => t + (montado.lugares?.[k] ?? 0), 0);
const NOMES_MAPA = { europe: "Europa (mapa base)", MinasGerais: "Minas Gerais", eldorado: "Eldorado", usa: "Estados Unidos (mapa base)" };

const nomeMapa = (m) => NOMES_MAPA[m] ?? String(m).replace(/([a-z])([A-Z])/g, "$1 $2").replace(/^./, (c) => c.toUpperCase());
const quandoMapa = (s) => (s ? new Date(s * 1000).toLocaleString("pt-BR", { day: "2-digit", month: "short", hour: "2-digit", minute: "2-digit" }) : "—");
const mbMapa = (b) => `${(b / 1048576).toLocaleString("pt-BR", { maximumFractionDigits: 1 })} MB`;
const numMapa = (v) => Number(v ?? 0).toLocaleString("pt-BR");

/// Há quanto tempo, curto ("há 3 h").
function haQuanto(s) {
  if (!s) return "";
  const seg = Math.max(0, Date.now() / 1000 - s);
  if (seg < 90) return "agora há pouco";
  if (seg < 3600) return `há ${Math.round(seg / 60)} min`;
  if (seg < 86400 * 2) return `há ${Math.round(seg / 3600)} h`;
  return `há ${Math.round(seg / 86400)} dias`;
}

async function carregarMapas() {
  try {
    estado.mapas.lista = await chamar("mapas_info");
    estado.mapas.erro = null;
  } catch (e) {
    estado.mapas.erro = String(e);
  }
  const lista = estado.mapas.lista ?? [];
  if (!lista.some((m) => m.pasta === estado.mapas.aberto)) {
    const jogado = estado.motor?.mapFolder ? lista.find((m) => estado.motor.mapFolder.endsWith(m.pasta)) : null;
    estado.mapas.aberto = (jogado ?? lista[0])?.pasta ?? null;
  }
  if (estado.tela === "mapas") desenhar();
  pedirPrevias();
}

/// As prévias do mapa aberto: o Mapa Vivo e o mapa montado, desenhadas uma vez e guardadas como imagem.
function pedirPrevias() {
  const m = estado.mapas.lista?.find((x) => x.pasta === estado.mapas.aberto);
  if (!m) return;
  const pedidos = [];
  if (m.vivo) pedidos.push(["vivo", m.vivo.quando]);
  if (m.montado) pedidos.push(["montado", m.montado.quando]);
  for (const [de, marca] of pedidos) {
    const chave = `${m.pasta}|${de}|${marca}`;
    if (estado.mapas.previas[chave] || estado.mapas.carregando[chave]) continue;
    estado.mapas.carregando[chave] = true;
    chamar("mapa_previa", { pasta: m.pasta, de })
      .then((p) => {
        estado.mapas.previas[chave] = desenharPrevia(p, de === "vivo");
      })
      .catch(() => {
        estado.mapas.previas[chave] = "falhou";
      })
      .finally(() => {
        delete estado.mapas.carregando[chave];
        if (estado.tela === "mapas") desenhar();
      });
  }
}

// ---------------- o desenho da prévia ----------------

// As cores do mapa do MaxDevMod de noite (ui/src/cabin/maps/style.ts): grafite, estradas em cinzas, as rápidas mais
// claras; no Mapa Vivo as rodovias no vermelho da marca.
const CORES_PREVIA = {
  rail: ["#2a3038", 0.8],
  minor: ["#2f363f", 0.9],
  local: ["#4a525e", 1.1],
  trunk: ["#8a939f", 1.6],
  motorway: ["#d4d8de", 2.2],
};

/// Desenha a prévia (as estradas, em graus, e as cidades) numa imagem 2x, e devolve o endereço dela.
function desenharPrevia(p, vivo) {
  const L = 1120, A = 640;
  const c = document.createElement("canvas");
  c.width = L; c.height = A;
  const g = c.getContext("2d");
  // Fundo: o grafite do Launcher com um brilho no centro e uma grade fina, como uma tela de navegação.
  const fundo = g.createRadialGradient(L / 2, A / 2, 40, L / 2, A / 2, L * 0.7);
  fundo.addColorStop(0, "#1a1e24");
  fundo.addColorStop(1, "#0b0d10");
  g.fillStyle = fundo;
  g.fillRect(0, 0, L, A);
  g.strokeStyle = "rgba(255,255,255,0.025)";
  g.lineWidth = 1;
  for (let x = 0; x < L; x += 40) { g.beginPath(); g.moveTo(x + 0.5, 0); g.lineTo(x + 0.5, A); g.stroke(); }
  for (let y = 0; y < A; y += 40) { g.beginPath(); g.moveTo(0, y + 0.5); g.lineTo(L, y + 0.5); g.stroke(); }

  const [o, nn, l, s] = p.caixa;
  const larg = l - o, alt = s - nn;
  if (!(larg > 0 && alt > 0)) return c.toDataURL("image/png");
  const margem = 40;
  const escala = Math.min((L - 2 * margem) / larg, (A - 2 * margem) / alt);
  const dx = (L - larg * escala) / 2 - o * escala;
  const dy = (A - alt * escala) / 2 - nn * escala;
  g.lineCap = "round";
  g.lineJoin = "round";
  const ordem = ["rail", "minor", "local", "trunk", "motorway"];
  for (const classe of ordem) {
    const linhas = p.linhas[classe];
    if (!linhas) continue;
    let [cor, largura] = CORES_PREVIA[classe] ?? CORES_PREVIA.local;
    if (vivo && classe === "motorway") cor = "#ff3a40";
    if (vivo && classe === "trunk") cor = "#e2565b";
    // As rodovias com um brilho por baixo.
    const passes = classe === "motorway" || classe === "trunk" ? [[cor, largura * 3.5, 0.12], [cor, largura, 1]] : [[cor, largura, 1]];
    for (const [corPasse, larguraPasse, alfa] of passes) {
      g.strokeStyle = corPasse;
      g.globalAlpha = alfa;
      g.lineWidth = larguraPasse;
      g.beginPath();
      for (const linha of linhas) {
        g.moveTo(linha[0] * escala + dx, linha[1] * escala + dy);
        for (let i = 2; i < linha.length; i += 2) g.lineTo(linha[i] * escala + dx, linha[i + 1] * escala + dy);
      }
      g.stroke();
    }
  }
  g.globalAlpha = 1;
  // As cidades: um ponto cada; os nomes de algumas, espalhadas, sem se encostar.
  const postas = [];
  g.font = "600 19px Figtree, Segoe UI, sans-serif";
  g.textBaseline = "middle";
  for (const [x, y, nome] of p.cidades) {
    const px = x * escala + dx, py = y * escala + dy;
    g.fillStyle = "#f2f3f5";
    g.beginPath(); g.arc(px, py, 3.2, 0, Math.PI * 2); g.fill();
    g.strokeStyle = "#0b0d10"; g.lineWidth = 1.5; g.stroke();
    const w = g.measureText(nome).width;
    const caixa = [px + 8, py - 12, px + 14 + w, py + 12];
    const cabe = caixa[2] < L - 8 && caixa[1] > 6 && caixa[3] < A - 6;
    const livre = !postas.some((b) => !(caixa[2] < b[0] - 30 || caixa[0] > b[2] + 30 || caixa[3] < b[1] - 22 || caixa[1] > b[3] + 22));
    if (cabe && livre && postas.length < 14 && /\p{L}/u.test(nome) && !/^posto\b/i.test(nome)) {
      postas.push(caixa);
      g.lineWidth = 4; g.strokeStyle = "rgba(11,13,16,0.9)"; g.strokeText(nome, px + 9, py);
      g.fillStyle = "#c9ced6"; g.fillText(nome, px + 9, py);
    }
  }
  // Vinheta nas bordas.
  const vinheta = g.createRadialGradient(L / 2, A / 2, A * 0.45, L / 2, A / 2, L * 0.62);
  vinheta.addColorStop(0, "rgba(0,0,0,0)");
  vinheta.addColorStop(1, "rgba(0,0,0,0.55)");
  g.fillStyle = vinheta;
  g.fillRect(0, 0, L, A);
  return c.toDataURL("image/png");
}

// ---------------- a tela ----------------

const ICONE_JOGO_MAPA = '<svg viewBox="0 0 24 24"><path d="M4 7.5 12 3l8 4.5v9L12 21l-8-4.5z"/><path d="M4 7.5 12 12l8-4.5M12 12v9"/></svg>';
const ICONE_VIVO = '<svg viewBox="0 0 24 24"><path d="M3 12h4l2.5-6 5 12 2.5-6h4"/></svg>';
const ICONE_CADEADO = '<svg viewBox="0 0 24 24"><rect x="5" y="10.5" width="14" height="9.5" rx="2"/><path d="M8.5 10.5V8a3.5 3.5 0 0 1 7 0v2.5"/></svg>';
const ICONE_AUTO = '<svg viewBox="0 0 24 24"><path d="M12 3v3M12 18v3M3 12h3M18 12h3M5.6 5.6l2.1 2.1M16.3 16.3l2.1 2.1M5.6 18.4l2.1-2.1M16.3 7.7l2.1-2.1"/><circle cx="12" cy="12" r="3.2"/></svg>';
const ICONE_OK = '<svg viewBox="0 0 24 24"><path d="M5 12.5l4.5 4.5L19 7.5"/></svg>';

/// O estado do motor para o mapa (montando, pronto, falhou), pelo nome da pasta.
function statusDoMapa(m) {
  const st = estado.motor;
  if (!st) return null;
  const perfil = (st.profileMaps ?? []).find((p) => p.folder === m.pasta);
  if (perfil) return perfil.status;
  if (st.mapFolder && st.mapFolder.endsWith(m.pasta)) return st.map;
  return null;
}

function perfisDoMapa(m) {
  return (estado.motor?.profileMaps ?? []).filter((p) => p.folder === m.pasta);
}

/// Os nomes dos perfis que usam o mapa. O motor diz quais são agora; o Launcher guarda o último que viu de cada
/// pasta, para a aba continuar com o nome do perfil enquanto o motor ainda não leu os perfis.
const PERFIS_GUARDADOS = "maxdev.mapas.perfis";
function nomesPerfisDoMapa(m) {
  let guardados = {};
  try { guardados = JSON.parse(localStorage.getItem(PERFIS_GUARDADOS) ?? "{}") ?? {}; } catch { guardados = {}; }
  const agora = [...new Set(perfisDoMapa(m).map((p) => p.name || String(p.dir).split(/[\\/]/).pop()).filter(Boolean))];
  if (!agora.length) return Array.isArray(guardados[m.pasta]) ? guardados[m.pasta] : [];
  if (JSON.stringify(guardados[m.pasta]) !== JSON.stringify(agora)) {
    guardados[m.pasta] = agora;
    try { localStorage.setItem(PERFIS_GUARDADOS, JSON.stringify(guardados)); } catch { /* sem espaço: só não guarda */ }
  }
  return agora;
}

/// "Perfil Mateus", "Perfis Mateus e Teste", "Perfis Mateus +2".
function rotuloPerfis(nomes) {
  if (!nomes.length) return "";
  if (nomes.length === 1) return `Perfil ${nomes[0]}`;
  if (nomes.length === 2) return `Perfis ${nomes[0]} e ${nomes[1]}`;
  return `Perfis ${nomes[0]} +${nomes.length - 1}`;
}

/// Qual fonte o mapa montado usou: "vivo" ou "jogo".
const fonteEmUso = (m) => (m.montado ? (m.montado.doVivo ? "vivo" : "jogo") : null);

/// Se os arquivos do mapa são protegidos (sem estradas): o motor diz quando montou; antes disso, um mapa montado do
/// Mapa Vivo no automático só podia ser protegido.
const protegido = (m) => m.montado?.arquivosComEstradas === false || (m.montado?.arquivosComEstradas == null && m.montado?.doVivo && m.fonte === "auto");

function previaHtml(m, de, vazio) {
  const marca = de === "vivo" ? m.vivo?.quando : m.montado?.quando;
  const imagem = marca ? estado.mapas.previas[`${m.pasta}|${de}|${marca}`] : null;
  if (imagem && imagem !== "falhou") {
    const chave = `${m.pasta}|${de}|${marca}`;
    const nova = !previasVistas.has(chave);
    previasVistas.add(chave);
    return `<div class="previa-mapa"><img class="${nova ? "nova" : ""}" src="${imagem}" alt="" draggable="false" /></div>`;
  }
  if (!imagem && marca) return `<div class="previa-mapa carregando-previa"><span class="varredura"></span><span>Desenhando a prévia…</span></div>`;
  return `<div class="previa-mapa vazia">${vazio}</div>`;
}

function numeros(lista) {
  return `<dl class="numeros-mapa">${lista.map(([rotulo, valor]) => `<div><dd>${valor}</dd><dt>${esc(rotulo)}</dt></div>`).join("")}</dl>`;
}

function lugaresHtml(montado) {
  if (!montado) return "";
  const chips = LUGARES_MAPA.filter(([k]) => montado.lugares?.[k]).map(([k, r]) => `<span class="chip-lugar"><b>${numMapa(montado.lugares[k])}</b> ${esc(r)}</span>`);
  return chips.length ? `<div class="chips-lugares">${chips.join("")}</div>` : "";
}

function cardJogo(m) {
  const escolhido = m.fonte === "jogo";
  const emUso = fonteEmUso(m) === "jogo";
  const fechado = protegido(m);
  let previa;
  if (emUso) previa = previaHtml(m, "montado", "");
  else if (fechado) previa = `<div class="previa-mapa vazia trancada">${ICONE_CADEADO}<b>Arquivos protegidos</b><span>Este mapa vem criptografado (ModFy): o jogo lê, mas as estradas não podem ser lidas dos arquivos. Por aqui, o GPS teria só as cidades.</span></div>`;
  else previa = `<div class="previa-mapa vazia">${ICONE_JOGO_MAPA}<b>Ainda não montado assim</b><span>Escolha este card e o motor monta o mapa a partir dos arquivos quando o jogo estiver fechado.</span></div>`;
  const dados = emUso
    ? numeros([["Cidades", numMapa(m.montado.cidades)], ["Empresas", numMapa(m.montado.lugares?.company)], ["Lugares", numMapa(totalLugares(m.montado))], ["MB", Math.round(m.montado.bytes / 1048576)]])
    : fechado
      ? `<p class="miudo">Use o Mapa Vivo neste mapa: ele é lido da memória enquanto você joga.</p>`
      : "";
  return cardFonte("jogo", m, {
    icone: ICONE_JOGO_MAPA, titulo: "Mapa do jogo", sub: "Arquivos do jogo e dos mods", escolhido, emUso, previa,
    selo: fechado ? etiqueta("aviso", "Protegido") : emUso ? etiqueta("ok", "Em uso no GPS") : "",
    corpo: dados + (emUso ? lugaresHtml(m.montado) : ""),
    rodape: emUso ? `Montado ${haQuanto(m.montado.quando)} · ${quandoMapa(m.montado.quando)}` : "Mais fiel: tudo o que o mod desenha, com as cores do mapa do jogo.",
  });
}

function cardVivo(m) {
  const escolhido = m.fonte === "vivo";
  const emUso = fonteEmUso(m) === "vivo";
  const v = m.vivo;
  const previa = v
    ? previaHtml(m, "vivo", "")
    : `<div class="previa-mapa vazia">${ICONE_VIVO}<b>Ainda não lido</b><span>Jogue com este perfil uns minutos: o plugin lê o mapa da memória do jogo uma vez por sessão e o guarda aqui.</span></div>`;
  const dados = v
    ? numeros([["Estradas", numMapa(v.estradas)], ["Cruzamentos", numMapa(v.cruzamentos)], ["Cidades", numMapa(v.cidades)], ["Empresas", numMapa(v.empresas)]])
    : "";
  return cardFonte("vivo", m, {
    icone: ICONE_VIVO, titulo: "Mapa Vivo", sub: "Lido da memória do jogo", escolhido, emUso, previa,
    selo: emUso ? etiqueta("ok", "Em uso no GPS") : v ? etiqueta("marca", "Disponível") : etiqueta("", "Sem leitura"),
    corpo: dados + (emUso ? lugaresHtml(m.montado) : v && !v.bruto ? `<p class="miudo">Leitura antiga, sem postos e descanso: jogue de novo para ler outra vez.</p>` : ""),
    rodape: v ? `Lido ${haQuanto(v.quando)} · ${quandoMapa(v.quando)} · ${mbMapa(v.bytes)}` : "Funciona nos mapas protegidos (Minas Gerais, Eldorado…). Só no seu PC; desligado no TruckersMP.",
    vivo: true,
  });
}

function cardFonte(fonte, m, c) {
  // No automático, o card que vale para este mapa fica marcado, mais leve que um escolhido à mão.
  const efetivo = m.fonte === "auto" && (protegido(m) ? "vivo" : "jogo") === fonte;
  const classes = ["card-fonte", c.escolhido ? "escolhido" : "", efetivo ? "efetivo" : "", c.emUso ? "em-uso" : "", c.vivo ? "vivo" : ""].filter(Boolean).join(" ");
  return `<button type="button" class="${classes}" data-acao="mapaFonte" data-fonte="${fonte}" data-pasta="${esc(m.pasta)}" aria-pressed="${c.escolhido}">
    <div class="card-fonte-topo">
      <span class="card-fonte-icone">${c.icone}</span>
      <div><h3>${esc(c.titulo)}${c.vivo ? '<i class="pulso" aria-hidden="true"></i>' : ""}</h3><small>${esc(c.sub)}</small></div>
      ${efetivo ? '<span class="auto-tag">auto</span>' : ""}<span class="card-fonte-marca" aria-hidden="true">${ICONE_OK}</span>
    </div>
    ${c.previa}
    <div class="card-fonte-selo">${c.selo}</div>
    ${c.corpo}
    <p class="card-fonte-rodape">${esc(c.rodape)}</p>
  </button>`;
}

function seletorAuto(m) {
  const auto = m.fonte === "auto";
  return `<div class="linha-auto">
    <button type="button" class="botao-auto ${auto ? "ligado" : ""}" data-acao="mapaFonte" data-fonte="auto" data-pasta="${esc(m.pasta)}" aria-pressed="${auto}">
      ${ICONE_AUTO}<span><b>Automático</b><small>${esc(FONTES.auto.texto)}</small></span><i class="chave" aria-hidden="true"></i>
    </button>
  </div>`;
}

function faixaStatus(m) {
  const s = statusDoMapa(m);
  const jogoAberto = !!estado.motor?.gameConnected;
  const escolha = m.fonte === "auto" ? (protegido(m) ? "vivo" : "jogo") : m.fonte;
  const pendente = m.montado && fonteEmUso(m) !== escolha && !(escolha === "vivo" && !m.vivo);
  if (s?.state === "building") {
    const p = Math.max(0, Math.min(1, s.done ?? 0));
    return `<div class="faixa-mapa montando">
      <div class="linha-progresso"><span>Montando o mapa · ${esc(ETAPA_MAPA[s.stage] ?? "")}</span><b>${Math.round(p * 100)}%</b></div>
      <div class="barra"><span data-p="${p}"></span></div>
    </div>`;
  }
  if (s?.state === "queued" || s?.state === "waitingForMemory") return `<div class="faixa-mapa">${selosMapa(s)}<span>O motor monta assim que puder.</span></div>`;
  if (s?.state === "failed") return `<div class="faixa-mapa erro">${selosMapa(s)}<span>${esc(s.error ?? "")}</span></div>`;
  if (s?.state === "notAllowed") return `<div class="faixa-mapa">${selosMapa(s)}<span>No TruckersMP o MaxDevMod não monta o mapa.</span></div>`;
  if (escolha === "vivo" && !m.vivo) {
    return `<div class="faixa-mapa aviso">${etiqueta("aviso", "Sem Mapa Vivo")}<span>Ainda não há leitura deste mapa: jogue com o perfil uns minutos. Até lá, o GPS segue com o ${m.montado ? "mapa que já está montado" : "mapa do jogo"}.</span></div>`;
  }
  if (pendente) {
    return `<div class="faixa-mapa aviso">${etiqueta("aviso", "Falta montar")}<span>${jogoAberto ? "Feche o jogo: o mapa é montado com ele fechado." : "Clique em montar agora para o GPS usar a sua escolha."}</span>
      <button type="button" class="botao principal" data-acao="mapasDeNovo" ${jogoAberto ? "disabled" : ""}>${ICONES.girar}Montar agora</button></div>`;
  }
  if (m.montado) return `<div class="faixa-mapa ok">${etiqueta("ok", "Pronto")}<span>O GPS usa o ${fonteEmUso(m) === "vivo" ? "Mapa Vivo" : "mapa do jogo"}, montado ${haQuanto(m.montado.quando)}.</span></div>`;
  return `<div class="faixa-mapa">${etiqueta("", "Sem mapa")}<span>Ainda não montado.</span></div>`;
}

function abasMapas(lista) {
  if (lista.length < 2) return "";
  const jogado = estado.motor?.mapFolder;
  return `<div class="abas-mapas" role="tablist">${lista.map((m) => {
    const ativo = m.pasta === estado.mapas.aberto;
    const voce = jogado && jogado.endsWith(m.pasta);
    const perfil = rotuloPerfis(nomesPerfisDoMapa(m));
    return `<button type="button" role="tab" class="aba-mapa ${ativo ? "ativa" : ""} ${perfil ? "com-perfil" : ""}" aria-selected="${ativo}" data-acao="mapaAbrir" data-pasta="${esc(m.pasta)}">
      <span class="sigla-mini">${m.jogo === "ats" ? "ATS" : "ETS2"}</span><span class="nome-aba"><b>${esc(nomeMapa(m.mapa))}</b>${perfil ? `<small>${esc(perfil)}</small>` : ""}</span>${voce ? '<i class="ponto-voce" title="O perfil que você joga"></i>' : ""}
    </button>`;
  }).join("")}</div>`;
}

function telaMapasCards() {
  if (!motorAqui()) return semMotor("Mapas");
  const titulo = `<div class="titulo-tela"><h1>Mapas</h1><p>Escolha de onde vem o mapa do GPS de cada perfil. A prévia mostra as estradas como o GPS vai desenhar.</p></div>`;
  const ms = estado.mapas;
  if (ms.lista === null && !ms.erro) {
    if (!ms.pedido) { ms.pedido = true; carregarMapas().finally(() => { ms.pedido = false; }); }
    return `<section class="tela">${titulo}<div class="carregando">${GIRANDO}Lendo os mapas…</div></section>`;
  }
  if (ms.erro) return `<section class="tela">${titulo}${nota("erro", "Não deu para ler os mapas", esc(ms.erro))}</section>`;
  const lista = ms.lista;
  if (!lista.length) {
    return `<section class="tela">${titulo}${nota("info", "Nenhum mapa ainda", "Abra o jogo uma vez com o MaxDevMod: o motor monta o mapa do perfil que você joga quando o jogo fechar.")}
      <div><button type="button" class="botao" data-acao="mapasDeNovo" ${estado.motor?.gameConnected ? "disabled" : ""}>${ICONES.girar}Montar os mapas agora</button></div></section>`;
  }
  const m = lista.find((x) => x.pasta === ms.aberto) ?? lista[0];
  const nomesPerfis = nomesPerfisDoMapa(m);
  const deFora = m.montado?.deFora?.length ? nota("aviso", "Mods que ficaram de fora", `Não deu para ler: ${m.montado.deFora.map(esc).join(", ")}. O mapa foi montado com o resto.`) : "";
  return `<section class="tela tela-mapas">
    ${titulo}
    ${abasMapas(lista)}
    <div class="cabeca-mapa">
      <div>
        <h2>${esc(nomeMapa(m.mapa))}</h2>
        <p class="miudo">${nomesPerfis.length ? `${nomesPerfis.length === 1 ? "Perfil" : "Perfis"}: ${nomesPerfis.map(esc).join(", ")}` : "Nenhum perfil usa este mapa agora"}${protegido(m) ? " · mapa protegido" : ""}</p>
      </div>
      ${seletorAuto(m)}
    </div>
    ${ms.aviso ? nota("erro", "Não deu para trocar", esc(ms.aviso)) : ""}
    <div class="cards-fonte">${cardJogo(m)}${cardVivo(m)}</div>
    ${faixaStatus(m)}
    ${deFora}
    <details class="detalhes-mapa" ${ms.detalhes ? "open" : ""}>
      <summary data-acao="mapaDetalhes">Detalhes e todos os perfis</summary>
      <dl class="dados">
        <div><dt>Pasta</dt><dd class="caminho">${esc(m.pasta)}</dd></div>
        <div><dt>Escolha</dt><dd>${esc(FONTES[m.fonte]?.titulo ?? m.fonte)}</dd></div>
        <div><dt>Mapa montado</dt><dd>${m.montado ? `${m.montado.doVivo ? "do Mapa Vivo" : "dos arquivos"} · ${quandoMapa(m.montado.quando)} · ${mbMapa(m.montado.bytes)}` : "—"}</dd></div>
        <div><dt>Mapa Vivo</dt><dd>${m.vivo ? `${numMapa(m.vivo.nos)} nós · ${numMapa(m.vivo.estradas)} estradas · ${numMapa(m.vivo.cruzamentos)} cruzamentos · ${mbMapa(m.vivo.bytes)}${m.vivo.bruto ? " · com lugares" : ""}` : "—"}</dd></div>
      </dl>
      <ul class="jogos-lista mapas-lista">${(estado.motor?.profileMaps ?? []).map((p) => `<li><b>${esc(p.name || String(p.dir).split(/[\\/]/).pop())}</b>${p.truckersmp ? ` ${etiqueta("", "TruckersMP")}` : ""}<span class="fim">${selosMapa(p.status)}</span></li>`).join("")}</ul>
      <div><button type="button" class="botao" data-acao="mapasDeNovo" ${estado.motor?.gameConnected ? "disabled" : ""}>${ICONES.girar}Montar os mapas de novo</button></div>
    </details>
  </section>`;
}

TELAS.mapas = telaMapasCards;

// O status do motor muda a lista (um mapa montou, um Mapa Vivo chegou): lida de novo quando o estado dos mapas muda.
let assinaturaMapas = "";
setInterval(() => {
  if (estado.tela !== "mapas" || document.hidden) return;
  const st = estado.motor;
  const assinatura = JSON.stringify([st?.mapBuilt, st?.map?.state, (st?.profileMaps ?? []).map((p) => p.status?.state)]);
  if (assinatura !== assinaturaMapas) {
    assinaturaMapas = assinatura;
    carregarMapas();
  }
}, 1500);

document.addEventListener("click", async (ev) => {
  if (ev.target.closest("summary[data-acao=\"mapaDetalhes\"]")) {
    estado.mapas.detalhes = !estado.mapas.detalhes;
    return;
  }
  const alvo = ev.target.closest("button");
  if (!alvo || alvo.disabled) return;
  if (alvo.dataset.tela === "mapas") {
    estado.mapas.aviso = null;
    carregarMapas();
    return;
  }
  if (alvo.dataset.acao === "mapaAbrir") {
    estado.mapas.aberto = alvo.dataset.pasta;
    desenhar();
    pedirPrevias();
  } else if (alvo.dataset.acao === "mapaFonte") {
    const { pasta, fonte } = alvo.dataset;
    const m = estado.mapas.lista?.find((x) => x.pasta === pasta);
    if (!m) return;
    // Clicar de novo no card escolhido volta ao automático.
    const nova = m.fonte === fonte && fonte !== "auto" ? "auto" : fonte;
    if (nova === m.fonte) return;
    try {
      await chamar("escolher_fonte_mapa", { pasta, fonte: nova });
      m.fonte = nova;
      estado.mapas.aviso = null;
      desenhar();
      // Com o jogo fechado, monta já; com ele aberto, o motor monta quando o jogo fechar.
      if (!estado.motor?.gameConnected) await chamar("prepare_maps_again").catch(() => {});
    } catch (e) {
      estado.mapas.aviso = String(e);
      desenhar();
    }
  }
});

// ---------------- prévia no navegador ----------------

if (previa) {
  // Mapas de mentira, com estradas geradas: um protegido lido pelo Mapa Vivo, um do jogo sem leitura viva.
  const previaMapas = [
    { pasta: "ets2-MinasGerais-cbf29ce484222325", mapa: "MinasGerais", jogo: "ets2", fonte: "auto",
      montado: { quando: Date.now() / 1000 - 5400, doVivo: true, arquivosComEstradas: false, cidades: 66, lugares: { fuel: 100, parking: 107, service: 74, garage: 19, dealer: 15, recruitment: 6, company: 366 }, bytes: 1998821, deFora: [] },
      vivo: { quando: Date.now() / 1000 - 26000, bytes: 6549315, nos: 49876, estradas: 11370, cruzamentos: 3632, cidades: 73, empresas: 557, bruto: true } },
    { pasta: "ets2-europe-cbf29ce484222325", mapa: "europe", jogo: "ets2", fonte: "auto",
      montado: { quando: Date.now() / 1000 - 86400 * 4, doVivo: false, arquivosComEstradas: true, cidades: 78, lugares: { fuel: 507, parking: 680, service: 97, garage: 83, dealer: 55, recruitment: 56, company: 428 }, bytes: 23300421, deFora: [] },
      vivo: null },
  ];
  previaMotor.mapFolder = previaMapas[0].pasta;
  previaMotor.profileMaps = [
    { dir: "C:\\x\\profiles\\4D696E6173", folder: previaMapas[0].pasta, name: "Minas Gerais", status: { state: "ready" } },
    { dir: "C:\\x\\profiles\\4575726F7061", folder: previaMapas[1].pasta, name: "Europa", status: { state: "ready" } },
  ];
  // Uma malha de estradas de mentira: rodovias em curva, estradas locais e cidades.
  function malha(semente, vivo) {
    let s = semente;
    const r = () => ((s = (s * 1103515245 + 12345) >>> 0) / 4294967296);
    const linhas = { motorway: [], trunk: [], local: [], minor: [] };
    const cidades = [];
    const nomes = ["Formiga", "Arcos", "Itaúna", "Lavras", "Oliveira", "Campo Belo", "Divinópolis", "Bambuí", "Pains", "Betim"];
    const pts = nomes.map((nome) => [r() * 1.6, r() * 1.0, nome]);
    for (const [x, y, nome] of pts) cidades.push([x, y, nome]);
    for (let i = 0; i < pts.length; i++) {
      const a = pts[i], b = pts[(i + 3) % pts.length];
      const l = [a[0], a[1]];
      for (let t = 1; t <= 12; t++) { const k = t / 12; l.push(a[0] + (b[0] - a[0]) * k + Math.sin(k * 6 + i) * 0.03, a[1] + (b[1] - a[1]) * k + Math.cos(k * 5 + i) * 0.03); }
      (i % 3 === 0 ? linhas.motorway : linhas.trunk).push(l);
      for (let j = 0; j < 40; j++) {
        const x = a[0] + (r() - 0.5) * 0.3, y = a[1] + (r() - 0.5) * 0.3;
        linhas[j % 3 ? "local" : "minor"].push([x, y, x + (r() - 0.5) * 0.12, y + (r() - 0.5) * 0.12]);
      }
    }
    return { linhas, cidades, caixa: [-0.1, -0.1, 1.7, 1.1] };
  }
  const chamarOriginal = chamar;
  // eslint-disable-next-line no-func-assign
  chamar = async (comando, args) => {
    if (comando === "mapas_info") { await new Promise((r) => setTimeout(r, 300)); return JSON.parse(JSON.stringify(previaMapas)); }
    if (comando === "escolher_fonte_mapa") { previaMapas.find((m) => m.pasta === args.pasta).fonte = args.fonte; return null; }
    if (comando === "mapa_previa") { await new Promise((r) => setTimeout(r, 700)); return malha(args.pasta.length * 7 + (args.de === "vivo" ? 1 : 2), args.de === "vivo"); }
    return chamarOriginal(comando, args);
  };
}

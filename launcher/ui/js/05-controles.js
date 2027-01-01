// MaxDevMod Launcher — Controles: atalhos, abrir com o jogo, Modo Personagem, recursos.
// Parte de ui/js, carregada em ordem pelo index.html (escopo global comum com as outras partes).

"use strict";

// ---------------- Controles (configurações do MaxDevMod) ----------------

estado.cfg = null; // como está gravado
estado.cfgEdit = null; // como está na tela
estado.cfgAppAberto = false;
estado.cfgAviso = null;
estado.pluginAviso = null;
estado.escutando = null; // caminho da tecla esperando o jogador apertar
estado.escutandoBotao = null; // atalho esperando um botão do volante ou controle

const ATALHOS = [
  ["volumeDown", "Diminuir volume"],
  ["playPause", "Tocar / pausar"],
  ["volumeUp", "Aumentar volume"],
  ["phone", "Celular", "Pega ou guarda o celular no jogo"],
  ["character", "Celular no app Personagem"],
  ["hints", "Lista de teclas", "Abre ou fecha a lista de teclas no jogo"],
  ["roughRoad", "Suspensão de emergência", "Levanta a suspensão na estrada ruim"],
  ["backpack", "Mochila", "Abre a mochila (e o porta-luvas dentro do caminhão)"],
  ["needs", "Fome, sede e sono", "Esconde ou mostra os anéis no jogo"],
  ["shop", "Marcar conveniência", "A pé, na porta da loja: marca ou apaga a conveniência ali"],
  ["pump", "Marcar bomba", "A pé, olhando para a bomba: marca ou apaga a bomba ali"],
  ["hotel", "Marcar hotel (em teste)", "A pé, na porta do hotel: marca ou apaga o hotel ali. Só com o teste ligado no administrador"],
  ["quick1", "Mochila, acesso rápido 1", "Usa na hora o item desse quadradinho, sem abrir a mochila"],
  ["quick2", "Mochila, acesso rápido 2"],
  ["quick3", "Mochila, acesso rápido 3"],
  ["quick4", "Mochila, acesso rápido 4"],
];
const RECURSOS = [
  ["/brakeFade", "Fadiga de freio", "Os freios esquentam e perdem força"],
  ["/brakeSmoke", "Fumaça dos freios", "Fumaça 3D quando os freios superaquecem"],
  ["/brakeHud", "HUD de freio", "Temperatura dos freios na tela"],
  ["/gearHud/enabled", "HUD de câmbio", "Marcha, RPM e modo do câmbio"],
  ["/suspensionAuto", "Suspensão automática", "Baixa na estrada, sobe na cidade e no ruim"],
  ["/policeInspection", "Fiscalização da PRF", "Na balança, o policial confere CNH, documentos e peso"],
  ["/needs/drunk", "Ficar bêbado", "Beber muita cerveja deixa a visão mole, dobrada e embaçada por um tempo"],
];
// Quanto tempo as gotas da lataria levam para secar depois da chuva, com o caminhão parado (dono, 2026-12-10); andando,
// o vento seca em um terço. Em segundos, os mesmos do celular (ui/src/shared/dirtRates.ts); 0 no arquivo é o padrão, 45.
const SECAGEM_GOTAS = [[15, "15 s"], [30, "30 s"], [45, "45 s (padrão)"], [90, "1 min 30 s"], [120, "2 min"], [300, "5 min"], [600, "10 min"], [1200, "20 min"]];
function secagemGotas(c, bloq) {
  const atual = Number(c.rainDropsDryS) || 45;
  const perto = SECAGEM_GOTAS.reduce((a, b) => (Math.abs(b[0] - atual) < Math.abs(a[0] - atual) ? b : a))[0];
  return `<div class="ajuste"><div><b>Gotas secam em</b><small>Depois que a chuva para, com o caminhão parado. Andando, o vento seca em um terço disso.</small></div>
    <select data-cfg="/rainDropsDryS" data-numero="1" ${bloq}>${SECAGEM_GOTAS.map(([v, n]) => `<option value="${v}" ${perto === v ? "selected" : ""}>${n}</option>`).join("")}</select></div>`;
}
const ITENS_HUD = [
  ["/hintsItems/getOut", "Sair do caminhão", "Mostra o atalho F8 quando o caminhão está parado"],
  ["/hintsItems/screen", "Usar a tela", "Mostra o atalho da multimídia na cabine"],
  ["/hintsItems/phone", "Abrir celular", "Mostra o atalho do celular na lista"],
  ["/hintsItems/character", "Personagem", "Mostra o atalho do app Personagem"],
  ["/hintsItems/backpack", "Mochila", "Mostra o atalho da mochila / porta-luvas"],
  ["/hintsItems/camera", "Trocar câmera", "Mostra o atalho de 1ª / 3ª pessoa na lista ao andar a pé"],
];

// O ícone que abre a lista de teclas no jogo (dono, 2026-12-22: aparecer ou não, tamanho e canto).
const LUGARES_ICONE = [["bottom", "Embaixo, no meio (padrão)"], ["right", "Lado direito, no meio"], ["topRight", "Em cima, à direita"], ["bottomRight", "Embaixo, à direita"], ["left", "Lado esquerdo, no meio"], ["topLeft", "Em cima, à esquerda"], ["bottomLeft", "Embaixo, à esquerda (junto dos freios)"], ["top", "Em cima, no meio"]];
function iconeTeclas(c, bloq) {
  const { place, size } = c.hintsItems ?? {};
  const tamanho = Number(size) || 100;
  return `<div class="ajuste"><div><b>Mostrar o ícone</b><small>O ícone de teclado na tela. Desligado, a tecla continua abrindo a lista.</small></div>${chave("/hintsItems/hideBar", bloq)}</div>
    <div class="ajuste"><div><b>Lugar na tela</b><small>A lista de teclas abre ao lado do ícone.</small></div>
      <select data-cfg="/hintsItems/place" aria-label="Lugar do ícone na tela" ${bloq}>${LUGARES_ICONE.map(([v, n]) => `<option value="${v}" ${(place ?? "bottom") === v ? "selected" : ""}>${n}</option>`).join("")}</select></div>
    <div class="ajuste"><div><b>Tamanho</b><small>${tamanho}% (vale para o ícone e para a lista)</small></div>
      <input type="range" min="60" max="200" step="10" value="${tamanho}" data-cfg="/hintsItems/size" data-numero="1" aria-label="Tamanho do ícone" ${bloq} /></div>`;
}

const ler = (obj, caminho) => caminho.split("/").slice(1).reduce((o, k) => o?.[k], obj);
function gravar(obj, caminho, valor) {
  const partes = caminho.split("/").slice(1);
  const ultimo = partes.pop();
  const alvo = partes.reduce((o, k) => (o[k] ??= {}), obj);
  alvo[ultimo] = valor;
}
const copia = (v) => JSON.parse(JSON.stringify(v));

// Nomes das teclas: do Windows (o mesmo do app); enquanto não chega, um nome nosso.
const NOMES_TECLA = new Map();
const NOMES_NOSSOS = {
  0x05: "Mouse (voltar)", 0x06: "Mouse (avançar)", 0x08: "Backspace", 0x09: "Tab", 0x0d: "Enter", 0x10: "Shift", 0x11: "Ctrl", 0x12: "Alt",
  0x14: "Caps Lock", 0x20: "Espaço", 0x21: "Page Up", 0x22: "Page Down", 0x23: "End", 0x24: "Home", 0x25: "←", 0x26: "↑", 0x27: "→", 0x28: "↓",
  0x2d: "Insert", 0x2e: "Delete", 0xa0: "Shift esq.", 0xa1: "Shift dir.", 0xa2: "Ctrl esq.", 0xa3: "Ctrl dir.", 0xa4: "Alt esq.", 0xa5: "Alt dir.",
};
function nomeTecla(k) {
  if (NOMES_NOSSOS[k]) return NOMES_NOSSOS[k];
  if (NOMES_TECLA.get(k)) return NOMES_TECLA.get(k);
  if ((k >= 0x30 && k <= 0x39) || (k >= 0x41 && k <= 0x5a)) return String.fromCharCode(k);
  if (k >= 0x70 && k <= 0x87) return "F" + (k - 0x6f);
  if (k >= 0x60 && k <= 0x69) return "Num " + (k - 0x60);
  if (!previa && !NOMES_TECLA.has(k)) {
    NOMES_TECLA.set(k, null);
    chamar("nome_tecla", { tecla: k }).then((n) => { if (n) { NOMES_TECLA.set(k, n); if (["controles", "multijogador"].includes(estado.tela)) desenhar(); } }).catch(() => {});
  }
  return "0x" + k.toString(16).toUpperCase().padStart(2, "0");
}

// Botões de volante e controle (dono, 2026-12-01): o nome vem do Rust, que lê os controles ligados.
const NOMES_BOTAO = new Map();
const chaveBotao = (p) => `${p.button}:${p.device}`;
function nomeBotao(p) {
  const k = chaveBotao(p);
  if (NOMES_BOTAO.has(k)) return NOMES_BOTAO.get(k);
  NOMES_BOTAO.set(k, null);
  chamar("nome_botao", { button: p.button, device: p.device })
    .then((b) => { NOMES_BOTAO.set(k, b); if (["controles", "multijogador"].includes(estado.tela)) desenhar(); })
    .catch(() => {});
  return null;
}

function botaoControle(k, pad, bloq) {
  if (estado.escutandoBotao === k) {
    return `<button type="button" class="tecla controle escutando" data-acao="escutarBotao" data-atalho="${k}">Aperte no volante/controle…</button>`;
  }
  if (!pad) {
    return `<button type="button" class="tecla controle vazio" data-acao="escutarBotao" data-atalho="${k}" title="Usar um botão do volante ou de um controle Xbox/PlayStation" ${bloq}>+ Volante/controle</button>`;
  }
  const b = nomeBotao(pad);
  const titulo = b ? (b.aparelho ? `${b.nome} · ${b.aparelho}` : `${b.nome} · aparelho desligado agora`) : "";
  return `<span class="par-controle"><button type="button" class="tecla controle" data-acao="escutarBotao" data-atalho="${k}" title="${esc(titulo)}" ${bloq}>🎮 ${esc(b ? b.nome : "…")}</button>`
    + `<button type="button" class="tirar-controle" data-acao="tirarBotao" data-atalho="${k}" title="Tirar o botão" ${bloq}>×</button></span>`;
}

// De quem é o botão: um atalho, ou "voz" (apertar para falar, na tela Multijogador).
const donoDoBotao = (k) => (k === "voz" ? estado.cfgEdit.voice : estado.cfgEdit.keybinds[k]);

async function escutarBotao(k) {
  if (estado.escutandoBotao === k) { pararEscutaBotao(); return; }
  estado.escutandoBotao = k;
  estado.escutando = null;
  desenhar();
  let r = null;
  try { r = await chamar("escutar_botao"); } catch { r = null; }
  if (estado.escutandoBotao !== k) return;
  estado.escutandoBotao = null;
  if (r) {
    NOMES_BOTAO.set(chaveBotao(r), r);
    donoDoBotao(k).pad = { button: r.button, device: r.device };
    estado.cfgAviso = null;
  }
  desenhar();
}

function pararEscutaBotao() {
  if (!estado.escutandoBotao) return;
  estado.escutandoBotao = null;
  chamar("parar_escuta_botao").catch(() => {});
  desenhar();
}

async function carregarConfigApp() {
  try {
    const r = await chamar("config_app");
    estado.cfg = r.config;
    estado.cfgEdit = copia(r.config);
    estado.cfgAppAberto = r.appAberto;
  } catch (e) {
    estado.cfgAviso = { erro: String(e) };
    estado.cfg = estado.cfgEdit = null;
  }
  if (["controles", "multijogador"].includes(estado.tela)) desenhar();
}

const mudou = () => estado.cfg && JSON.stringify(estado.cfg) !== JSON.stringify(estado.cfgEdit);

function chave(caminho, bloq) {
  return `<label class="chave"><input type="checkbox" data-cfg="${caminho}" ${ler(estado.cfgEdit, caminho) ? "checked" : ""} ${bloq} /></label>`;
}

function botaoTecla(caminho, valor) {
  const ouvindo = estado.escutando === caminho;
  return `<button type="button" class="tecla ${ouvindo ? "escutando" : ""}" data-acao="escutar" data-caminho="${caminho}">${ouvindo ? "Aperte…" : esc(nomeTecla(valor))}</button>`;
}

// A tecla da roleta igual a outra que já vale a pé: andar (W A S D, Shift, Ctrl, espaço), lanterna (F), lavar (L),
// números das câmeras, descer/subir e trocar de câmera.
const TECLAS_A_PE = [0x57, 0x41, 0x53, 0x44, 0x46, 0x4c, 0x20, 0x10, 0x11, 0xa0, 0xa1, 0xa2, 0xa3];
function teclaDeGestoOcupada({ character: p }) {
  const k = p.gestureKey ?? 0x47;
  return TECLAS_A_PE.includes(k) || (k >= 0x30 && k <= 0x39) || k === p.key || k === (p.cameraKey ?? 0x56);
}

function telaControles() {
  if (!estado.cfgEdit) {
    return `<section class="tela"><div class="titulo-tela"><h1>Controles</h1></div>
      ${estado.cfgAviso?.erro ? nota("erro", "Não deu para ler as configurações do MaxDevMod", esc(estado.cfgAviso.erro)) : `<p class="suave">Carregando…</p>`}</section>`;
  }
  const c = estado.cfgEdit;
  const bloq = estado.cfgAppAberto ? "disabled" : "";
  const teclaTela = c.interaction.key;
  // A mesma combinação em dois atalhos: avisa (o jogo faria as duas coisas).
  // Os do acesso rápido da mochila são com Shift, não com a tecla da tela.
  const comShift = (k) => k.startsWith("quick");
  const combinacao = (k) => `${c.keybinds[k].key}:${c.keybinds[k].withInteractionKey && (comShift(k) ? "shift" : "tela")}`;
  const repetidos = new Set(ATALHOS.map(([k]) => combinacao(k)).filter((x, i, a) => a.indexOf(x) !== i));
  const pads = ATALHOS.map(([k]) => c.keybinds[k].pad).filter(Boolean).map(chaveBotao);
  const padRepetido = (p) => p && pads.filter((x) => x === chaveBotao(p)).length > 1;
  const atalhos = ATALHOS.map(([k, nome, dica]) => {
    const b = c.keybinds[k];
    return `<div class="ajuste"><div><b>${nome}</b>${dica ? `<small>${dica}</small>` : ""}${repetidos.has(combinacao(k)) ? `<small class="aviso-tecla">Mesma tecla de outro atalho</small>` : ""}${padRepetido(b.pad) ? `<small class="aviso-tecla">Mesmo botão de outro atalho</small>` : ""}</div>
      <div class="lado">
        <label class="mais"><input type="checkbox" data-cfg="/keybinds/${k}/withInteractionKey" ${b.withInteractionKey ? "checked" : ""} ${bloq} /> ${comShift(k) ? "Shift" : esc(nomeTecla(teclaTela))} +</label>
        ${botaoTecla(`/keybinds/${k}/key`, b.key)}
        <span class="ou">ou</span>
        ${botaoControle(k, b.pad, bloq)}
      </div></div>`;
  }).join("");
  const recursos = RECURSOS.map(([p, nome, dica]) => `<div class="ajuste"><div><b>${nome}</b><small>${dica}</small></div>${chave(p, bloq)}</div>`).join("");
  const itensHud = ITENS_HUD.map(([p, nome, dica]) => `<div class="ajuste"><div><b>${nome}</b><small>${dica}</small></div>${chave(p, bloq)}</div>`).join("");
  const aviso = estado.cfgAviso;
  const resultado = aviso?.ok ? nota("info", "Configurações salvas", "Já valem na próxima vez que o MaxDevMod abrir.")
    : aviso?.erro === "appAberto" ? nota("aviso", "Feche o MaxDevMod para salvar", "Com ele aberto, ele regravaria as configurações dele por cima.")
    : aviso?.erro ? nota("erro", "Não deu para salvar", esc(aviso.erro)) : "";
  const jogos = estado.situacao?.jogos ?? [];
  const jogoAberto = Boolean(estado.situacao?.jogoAberto);
  const pluginAtivo = jogos.some((j) => j.plugin === "igual" || j.plugin === "diferente" || j.plugin === "sem_referencia");
  const temJogo = jogos.length > 0;
  return `<section class="tela">
    <div class="titulo-tela"><h1>Controles</h1><p>Deixe o MaxDevMod do seu jeito antes de entrar no jogo.</p></div>
    ${estado.cfgAppAberto ? nota("aviso", "O MaxDevMod está aberto", "Feche o MaxDevMod para mudar as configurações por aqui; aberto, use a janela dele.") : ""}
    ${resultado}
    <article class="cartao">
      <div class="cartao-topo"><h3>No jogo</h3></div>
      <div class="ajustes">
        <div class="ajuste">
          <div>
            <b>Iniciar plugin junto com o Euro Truck / ATS</b>
            <small>Sim: o plugin (maxdevmod.dll) carrega quando o jogo abre. Não: o jogo abre limpo, sem o plugin do MaxDevMod.</small>
            ${jogoAberto ? `<small class="aviso-tecla">Feche o jogo para mudar esta opção.</small>` : ""}
            ${estado.pluginAviso ? `<small class="aviso-tecla">${esc(estado.pluginAviso)}</small>` : ""}
          </div>
          <div class="segmento">
            <button type="button" data-acao="pluginNoJogo" data-valor="sim" class="${pluginAtivo ? "ativo" : ""}" ${jogoAberto || !temJogo ? "disabled" : ""}>Sim</button>
            <button type="button" data-acao="pluginNoJogo" data-valor="nao" class="${!pluginAtivo ? "ativo" : ""}" ${jogoAberto || !temJogo ? "disabled" : ""}>Não</button>
          </div>
        </div>
        <div class="ajuste"><div><b>Abrir o Launcher junto com o jogo</b><small>O MaxDevMod Launcher abre quando o ETS2/ATS abre e fecha quando o jogo fecha.</small></div>${chave("/launchWithGame", bloq)}</div>
      </div>
    </article>
    <article class="cartao">
      <div class="cartao-topo"><h3>Tela do caminhão</h3></div>
      <div class="ajustes">
        <div class="ajuste"><div><b>Tecla da tela</b><small>Com ela, o mouse mexe na tela do caminhão.</small></div>${botaoTecla("/interaction/key", teclaTela)}</div>
        <div class="ajuste"><div><b>Como a tecla funciona</b></div>
          <div class="segmento">
            <button type="button" data-acao="modo" data-valor="hold" class="${c.interaction.mode === "hold" ? "ativo" : ""}" ${bloq}>Segurar</button>
            <button type="button" data-acao="modo" data-valor="toggle" class="${c.interaction.mode === "toggle" ? "ativo" : ""}" ${bloq}>Apertar liga/desliga</button>
          </div></div>
        <div class="ajuste"><div><b>Sensibilidade do mouse</b><small>${Number(c.interaction.sensitivity).toFixed(1)}×</small></div>
          <input type="range" min="0.5" max="3" step="0.1" value="${c.interaction.sensitivity}" data-cfg="/interaction/sensitivity" data-numero="1" ${bloq} /></div>
        <div class="ajuste"><div><b>Tamanho do cursor</b></div>
          <select data-cfg="/cursorSize" ${bloq}>${[["small", "Pequeno"], ["normal", "Normal"], ["large", "Grande"], ["larger", "Maior"]].map(([v, n]) => `<option value="${v}" ${c.cursorSize === v ? "selected" : ""}>${n}</option>`).join("")}</select></div>
      </div>
    </article>
    <article class="cartao">
      <div class="cartao-topo"><h3>Atalhos</h3></div>
      <p class="miudo">Clique numa tecla e aperte a nova (vale botão lateral do mouse). Em "Volante/controle", aperte um botão do volante ou de um controle Xbox/PlayStation: ele faz o mesmo que a tecla, e o jogo deixa de usar esse botão. Esc cancela. Os atalhos só funcionam com a janela do jogo na frente.</p>
      <div class="ajustes">${atalhos}</div>
    </article>
    <article class="cartao">
      <div class="cartao-topo"><h3>Modo Personagem</h3></div>
      <div class="ajustes">
        <div class="ajuste"><div><b>Modo Personagem</b><small>Descer do caminhão e andar.</small></div>${chave("/character/enabled", bloq)}</div>
        <div class="ajuste"><div><b>Tecla para descer / subir</b></div>${botaoTecla("/character/key", c.character.key)}</div>
        <div class="ajuste"><div><b>Tecla para trocar de câmera</b><small>Alterna entre 1ª e 3ª pessoa andando a pé.</small></div>${botaoTecla("/character/cameraKey", c.character.cameraKey ?? 0x56)}</div>
        <div class="ajuste"><div><b>Tecla da roleta de gestos</b><small>A pé: segure, escolha com o mouse e solte.</small>${teclaDeGestoOcupada(c) ? `<small class="aviso-tecla">Essa tecla já faz outra coisa a pé.</small>` : ""}</div>${botaoTecla("/character/gestureKey", c.character.gestureKey ?? 0x47)}</div>
        <div class="ajuste"><div><b>Dicas na tela</b></div>${chave("/character/hints", bloq)}</div>
      </div>
    </article>
    <article class="cartao">
      <div class="cartao-topo"><h3>Ícone e lista de teclas</h3></div>
      <p class="miudo">No jogo, um ícone pequeno mostra a tecla que abre a lista de atalhos. O que dá para fazer na hora, como engatar, aparece sozinho ao lado dele.</p>
      <div class="ajustes">${iconeTeclas(c, bloq)}</div>
      <p class="miudo">Quais atalhos aparecem na lista:</p>
      <div class="ajustes">${itensHud}</div>
    </article>
    <article class="cartao">
      <div class="cartao-topo"><h3>Assentos na cabine</h3></div>
      <div class="ajustes">
        <div class="ajuste"><div><b>Trocar de assento</b><small>Olhar para outro banco ou para a cama e apertar a tecla.</small></div>${chave("/character/seats", bloq)}</div>
        <div class="ajuste"><div><b>Tecla para trocar de assento</b><small>Só vale olhando para um banco (o jogo não recebe a tecla nessa hora).</small></div>${botaoTecla("/character/seatKey", c.character.seatKey ?? 0x45)}</div>
        <div class="ajuste"><div><b>Balão sobre o banco</b></div>${chave("/character/seatBubble", bloq)}</div>
        <div class="ajuste"><div><b>Ir para a cama</b></div>${chave("/character/bed", bloq)}</div>
        <div class="ajuste"><div><b>Dirigir de qualquer assento</b><small>Trocar de lugar e continuar dirigindo, do passageiro ou da cama, com o caminhão andando.</small></div>${chave("/character/seatsWhileMoving", bloq)}</div>
        <div class="ajuste"><div><b>Entrar pela porta do passageiro</b></div>${chave("/character/passengerDoor", bloq)}</div>
      </div>
    </article>
    <article class="cartao">
      <div class="cartao-topo"><h3>Recursos</h3></div>
      <div class="ajustes">${recursos}${secagemGotas(c, bloq)}</div>
    </article>
    <div class="barra-salvar">
      <button type="button" class="botao principal" data-acao="salvarConfig" ${!mudou() || estado.cfgAppAberto ? "disabled" : ""}>Salvar</button>
      <button type="button" class="botao" data-acao="desfazerConfig" ${mudou() ? "" : "disabled"}>Desfazer</button>
      <span class="miudo">Faróis, suspensão baixa e resolução da tela ficam na janela do MaxDevMod: elas mexem em arquivos do jogo.</span>
    </div>
  </section>`;
}

// Captura de tecla (como a janela do app faz): Shift, Ctrl e Alt valem quando soltos sozinhos (AltGr manda Ctrl
// junto com Alt direito); os botões laterais do mouse também valem. Esc cancela.
const LADO = { ShiftLeft: 0xa0, ShiftRight: 0xa1, ControlLeft: 0xa2, ControlRight: 0xa3, AltLeft: 0xa4, AltRight: 0xa5, MetaLeft: 0x5b, MetaRight: 0x5c };
// O teclado numérico pelo lugar da tecla (dono, 2026-12-06: não aceitava): com o Num Lock desligado o Windows o manda
// como Home, setas, End...; vale como Num 0 a 9 (e o ponto), que o plugin reconhece com o Num Lock ligado ou não.
const NUMERICO = (code) => (/^Numpad[0-9]$/.test(code) ? 0x60 + Number(code.slice(6)) : code === "NumpadDecimal" ? 0x6e : undefined);
const teclaDo = (e) => LADO[e.code] ?? NUMERICO(e.code) ?? (e.keyCode > 0 && e.keyCode < 0xff ? e.keyCode : null);
const ligavel = (k) => ![0x01, 0x02, 0x04, 0x5b, 0x5c, 0x1b].includes(k);
let modificador = null;
function escolherTecla(k) {
  const caminho = estado.escutando;
  estado.escutando = null;
  modificador = null;
  if (k !== null && ligavel(k)) {
    gravar(estado.cfgEdit, caminho, k);
    estado.cfgAviso = null;
  }
  desenhar();
}
window.addEventListener("keydown", (e) => {
  if (estado.escutandoBotao && e.key === "Escape") { e.preventDefault(); pararEscutaBotao(); return; }
  if (!estado.escutando) return;
  e.preventDefault();
  e.stopPropagation();
  if (e.repeat) return;
  if (e.key === "Escape") { estado.escutando = null; modificador = null; desenhar(); return; }
  const k = teclaDo(e);
  if (k === null) return;
  if (k >= 0xa0 && k <= 0xa5) { modificador = k; return; }
  escolherTecla(k);
}, true);
window.addEventListener("keyup", (e) => {
  if (!estado.escutando || modificador === null) return;
  e.preventDefault();
  if (teclaDo(e) === modificador) escolherTecla(modificador);
}, true);
window.addEventListener("mousedown", (e) => {
  if (!estado.escutando || (e.button !== 3 && e.button !== 4)) return;
  e.preventDefault();
  escolherTecla(e.button === 3 ? 0x05 : 0x06);
}, true);


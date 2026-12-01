// MaxDevMod Launcher — interface. Sem framework e sem dependências: o Tauri entrega `window.__TAURI__`.
// Aberto num navegador comum (sem Tauri), roda em "prévia" com dados simulados para revisar cada estado.

"use strict";

const tauri = window.__TAURI__;
const previa = !tauri;

const ICONES = {
  play: '<svg viewBox="0 0 24 24"><path d="M8 5.5v13l10-6.5z"/></svg>',
  pasta: '<svg viewBox="0 0 24 24"><path d="M3.5 7.5a2 2 0 0 1 2-2h4l2 2h7a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z"/></svg>',
  girar: '<svg viewBox="0 0 24 24"><path d="M19 8.5A7.5 7.5 0 1 0 19.5 14"/><path d="M19 4v4.5h-4.5"/></svg>',
  aviso: '<svg viewBox="0 0 24 24"><path d="M12 4l9 16H3z"/><path d="M12 10v4M12 17v.5"/></svg>',
  info: '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="9"/><path d="M12 11v5M12 8v.5"/></svg>',
  erro: '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="9"/><path d="M9 9l6 6M15 9l-6 6"/></svg>',
  externo: '<svg viewBox="0 0 24 24"><path d="M14 5h5v5M19 5l-8 8"/><path d="M17 14v4a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 5 18V8.5A1.5 1.5 0 0 1 6.5 7H10"/></svg>',
  jogo: '<svg viewBox="0 0 24 24"><rect x="3" y="7" width="18" height="11" rx="3"/><path d="M8 11v3M6.5 12.5h3M15.5 12h.01M17.5 13.5h.01"/></svg>',
};

const RELEASES = "https://github.com/Mateuslima09/MaxDevMod/releases";

// ---------------- dados simulados (só na prévia) ----------------

const jogoEts2 = {
  tipo: "ets2", nome: "Euro Truck Simulator 2", pasta: "C:\\Program Files (x86)\\Steam\\steamapps\\common\\Euro Truck Simulator 2",
  versao: "1.61.1.9", testado: true, encontradoPor: "steam", plugin: "igual", conflitos: [],
};
const jogoAts = {
  tipo: "ats", nome: "American Truck Simulator", pasta: "D:\\SteamLibrary\\steamapps\\common\\American Truck Simulator",
  versao: "1.61.1.9", testado: true, encontradoPor: "steam", plugin: "igual", conflitos: [],
};
const base = {
  launcher: "0.3.0",
  app: { pasta: "%USERPROFILE%\\AppData\\Local\\MaxDevMod", versao: "2.5.3", temPlugin: true },
  appLegado: null, jogos: [jogoEts2, jogoAts], jogoAberto: null, versoesTestadas: "1.61.*",
  transacaoPendente: null, temChave: true, appAberto: false, motor: "launcher",
};
const SIMULADOS = {
  "Tudo pronto": base,
  "Atualização interrompida": { ...base, transacaoPendente: { versaoNova: "2.5.4", versaoAnterior: "2.5.3" } },
  "Launcher sem chave": { ...base, temChave: false },
  "MaxDevMod aberto": { ...base, appAberto: true },
  "App antigo com o motor": { ...base, appAberto: true, motor: "appAntigo" },
  "Motor desligado": { ...base, motor: "desligado" },
  "Atualização falha (arquivo em uso)": { ...base, falhaSimulada: "arquivoEmUso" },
  "Atualização falha e é desfeita": { ...base, falhaSimulada: "falhaRestaurada" },
  "Carregando": "carregando",
  "Nenhum jogo encontrado": { ...base, jogos: [] },
  "App não instalado": { ...base, app: null, jogos: [{ ...jogoEts2, plugin: "ausente" }] },
  "Plugin diferente do app": { ...base, jogos: [jogoEts2, { ...jogoAts, plugin: "diferente" }] },
  "Jogo aberto + versão não testada": { ...base, jogoAberto: "ets2", jogos: [{ ...jogoEts2, versao: "1.62.0.4", testado: false }, jogoAts] },
  "Instalação antiga + conflito": { ...base, appLegado: { pasta: "%USERPROFILE%\\AppData\\Local\\WestPlay", versao: "2.1.4", temPlugin: true }, jogos: [{ ...jogoEts2, conflitos: ["ymnOne"] }] },
  "Erro ao ler": "erro",
};

// ---------------- ponte com o Rust ----------------

async function chamar(comando, args) {
  if (!previa) return tauri.core.invoke(comando, args);
  await new Promise((r) => setTimeout(r, 350));
  const escolhido = SIMULADOS[document.getElementById("previa-estado").value];
  switch (comando) {
    case "situacao":
      if (escolhido === "erro") throw "falhaSimulada";
      if (escolhido === "carregando") return new Promise(() => {});
      return escolhido;
    case "escolher_pasta":
      return { ...jogoAts, encontradoPor: "escolhido", pasta: "E:\\Jogos\\American Truck Simulator" };
    case "historico": {
      const agora = Math.floor(Date.now() / 1000);
      return [
        [agora - 5, "deteccao: app=2.5.3 legado=- jogos=[ets2 1.61.1.9 plugin=igual; ats 1.61.1.9 plugin=igual] aberto=None"],
        [agora - 6, "launcher 0.1.0 iniciado"],
      ];
    }
    case "procurar_atualizacao":
      if (!escolhido.temChave) throw { codigo: "semChave", detalhe: "sem chave pública" };
      return {
        tipo: "disponivel", versao: "2.5.4", canal: "estavel", data: "2026-12-01", tamanho: 38_512_640, jogosTestados: "1.62.*",
        notas: "- Launcher próprio com atualização assinada\n- Correções na Tela Flutuante\n- HUD de câmbio mais leve",
      };
    case "instalar_atualizacao":
      return simularInstalacao(escolhido.falhaSimulada);
    case "cancelar_atualizacao":
      previaCancelar = true;
      return null;
    case "contas":
      return previaContas.map((c) => ({ ...c, entrou: escolhido.appAberto ? null : c.entrou }));
    case "entrar_conta":
      if (escolhido.appAberto) throw "appAberto";
      setTimeout(() => { previaContas.find((c) => c.servico === args.servico).entrou = true; aoContasMudarem(); }, 1200);
      return null;
    case "sair_conta":
      if (escolhido.appAberto) throw "appAberto";
      previaContas.find((c) => c.servico === args.servico).entrou = false;
      return null;
    case "papeis":
      return { papeis: previaPapeis, escolhido: previaEscolhido };
    case "adicionar_papeis":
      previaPapeis.push({ id: "custom:Serra", name: "Serra", light: null, dark: null });
      return { added: ["Serra"], problems: [{ file: "documento.pdf", reason: "notAnImage" }] };
    case "remover_papel":
      previaPapeis = previaPapeis.filter((p) => p.id !== args.id);
      return true;
    case "escolher_papel":
      if (escolhido.appAberto) throw "appAberto";
      previaEscolhido = args.id;
      return null;
    case "config_app":
      return { config: copia(previaConfig), appAberto: !!escolhido.appAberto };
    case "salvar_config_app":
      if (escolhido.appAberto) throw "appAberto";
      previaConfig = copia(args.mudancas);
      return copia(previaConfig);
    case "plano_desinstalar":
      return previaDesinstalado ? { itens: [], jogoAberto: false, appAberto: false } : {
        jogoAberto: escolhido.jogoAberto != null, appAberto: !!escolhido.appAberto,
        itens: [
          { tipo: "plugin", descricao: "Plugin no Euro Truck Simulator 2", caminho: "C:\\Program Files (x86)\\Steam\\steamapps\\common\\Euro Truck Simulator 2\\bin\\win_x64\\plugins\\westplay.dll", bytes: 3300000 },
          { tipo: "opcoes", descricao: "Console e modo desenvolvedor do Euro Truck Simulator 2 voltam a desligados", caminho: "%USERPROFILE%\\Documents\\Euro Truck Simulator 2\\config.cfg", bytes: null },
          { tipo: "pasta", descricao: "Contas logadas, mapas, carteira, papéis de parede e volante", caminho: "%USERPROFILE%\\AppData\\Local\\app.westplay", bytes: 1214000000 },
          { tipo: "pasta", descricao: "Logs, frota, fretes, mod de telas, Mapa Vivo e abrir com o jogo", caminho: "%USERPROFILE%\\Documents\\WestPlay", bytes: 347000000 },
          { tipo: "programa", descricao: "O programa MaxDevMod (atalhos e entrada em Aplicativos instalados)", caminho: "%USERPROFILE%\\AppData\\Local\\MaxDevMod", bytes: 136000000 },
        ],
      };
    case "desinstalar_tudo":
      await new Promise((r) => setTimeout(r, 1200));
      if (escolhido.jogoAberto) throw "jogoAberto";
      if (!args.admin) return { feitos: ["%USERPROFILE%\\AppData\\Local\\app.westplay", "%USERPROFILE%\\Documents\\WestPlay", "opções do Euro Truck Simulator 2", "%USERPROFILE%\\AppData\\Local\\MaxDevMod"], falhas: [], precisaAdmin: ["plugin do Euro Truck Simulator 2"] };
      previaDesinstalado = true;
      return { feitos: ["plugin do Euro Truck Simulator 2"], falhas: [], precisaAdmin: [] };
    case "jogar":
      return null;
    case "situacao_motor":
      return previaMotor;
    case "get_settings":
      return copia(previaCfgMotor);
    case "update_settings":
      previaCfgMotor = copia(args.settings);
      return copia(previaCfgMotor);
    case "ligar_motor":
      if (escolhido.motor === "appAntigo") throw "appAntigoAberto";
      return null;
    case "setup_state":
      return { finished: true, updated: false, gameRunning: !!escolhido.jogoAberto, others: [{ kind: "ats", name: "American Truck Simulator", dir: "D:\\Steam\\American Truck Simulator", version: "1.62.2.2" }], found: [],
        game: { kind: "ets2", name: "Euro Truck Simulator 2", dir: "C:\\Steam\\Euro Truck Simulator 2", version: "1.62.3.3", tested: true } };
    case "install_into_game":
      await new Promise((r) => setTimeout(r, 900));
      return args.administrator ? { plugin: { state: "installed" }, modError: null, done: true } : { plugin: { state: "needsAdministrator" }, modError: null, done: false };
    case "finish_setup":
    case "prepare_maps_again":
    case "set_westplay_open":
      return null;
    case "qr_pontos": {
      // Os endereços da prévia têm a grade de um código real (gerada por qr_pontos); outros, uma grade de mentira.
      if (QR_PREVIA_REAIS[args.texto]) {
        const [tamanho, bits] = QR_PREVIA_REAIS[args.texto];
        return { tamanho, pontos: [...bits].map((b) => b === "1") };
      }
      // Na prévia: uma grade de mentira do tamanho de um código de verdade (37 pontos), só para ver o desenho.
      const n = 37;
      let s = [...args.texto].reduce((a, ch) => (a * 31 + ch.charCodeAt(0)) >>> 0, 7);
      const pontos = Array.from({ length: n * n }, () => { s = (s * 1103515245 + 12345) >>> 0; return (s >>> 16) % 2 === 0; });
      return { tamanho: n, pontos };
    }
    case "nome_tecla":
      return null;
    case "preferencias":
      return previaPreferencias;
    case "salvar_preferencias":
      previaPreferencias = args.preferencias;
      return null;
    default:
      return null;
  }
}

let previaDesinstalado = false;
// Grades reais dos códigos QR da prévia (motor_aqui.rs, testes_qr_previa), para a prévia mostrar o desenho de verdade.
const QR_PREVIA_REAIS = {
  "https://192.168.0.10:47800/p": [33, "111111100101000110100010101111111100000100110000100010000101000001101110101110110001110111101011101101110101111010001111111001011101101110100111001110010001101011101100000100011001101011111001000001111111101010101010101010101111111000000000100010011110010100000000000110110101101001111010000001100101000000011001001101111110111010111100111010100000011010110101001000001001010110100101111101111110100100100000101111011101011110011000100010001000101111101100001010100111100000001101100000111111100011010001001011011011001000100111100011110110011111000001001011111001001001011010011110110101011001100111111101010000100001011111110000001011010010100011001111001111000110100000001000001010110101010111101010010011101011100001010000101111110001110111000110101110101101110000111111011001000000011100110010110011001100010110111110011000000001011111111010001100010100111111101010011111010111101011110100000100000101101010000100010110101110101011000000011101111110010101110101000001111100001110101110101110100101110101000001100011111100000100110101100010011011001111111111100101011001001100100011100"],
  "https://192.168.0.10:47801/v": [33, "111111100101000110100010101111111100000100110000100010000101000001101110101110110001110111101011101101110101111110011111111001011101101110100111101010001001101011101100000100011101111011111001000001111111101010101010101010101111111000000000101010101110010100000000000110110100101001111010000001100101000000011001001101111110111010111100111110100000011010110101001000001001110111101001111101111110100000100110111110011101011110011001000011011000101011101100010110101011110000001101100000111011100010010011001011011011001000100111101011110110011111000001001011111101001001011010011110110101011001010110111101010000100001011111101010000011010010100011001111001101110100100000101010000010110101010111100010010111001000100001010000101111110001010101011110101110101101110000111111001011000000011100110010110011001100000110111110011000000001011101111010001100010100111111101000011110010111101011110100000100000111101010000100010110101110101011001000011101111110010101110101010000111000001110101110101110100101110101000001100011111100000100110101100010011011001111111111100101011001001100100011100"],
  "https://192.168.0.10:47800/c": [33, "111111100101000110100010101111111100000100110000100010000101000001101110101110110001110111101011101101110101111010011111111001011101101110100110101100000001101011101100000100010001111000111001000001111111101010101010101010101111111000000000100110111101010100000000000110110100101001111010000001100101000000011001000101111110111010111100111000100000111010110101001000001001110101101001111101111110100100101100111110111101011110011001100011011001101111101100111010100011111000001101100000111111100011110011001011011011001000000111100011110110011111000001001011111101001001011010011110110101011001110111111101010000100001011111110110011011010010100011001111001111010110100000101000000010110101010111101010010011001010100001010000101111110001010011001110101110101101110000110011111001000000011100110010110010001000010110111110011000000001111111111010001100010100111111101100001110110111101011110100000100000101101110000100010110101110101101001000111101111110010101110101000000111000001110101110101110100101110101000001100011111100000100110101100010011011001111111111100101011001001100100011100"],
};
const QR_PREVIA = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 29 29" shape-rendering="crispEdges"><rect width="29" height="29" fill="#fff"/><path d="M2 2h7v7H2zM20 2h7v7h-7zM2 20h7v7H2zM12 4h2v2h-2zM14 12h3v3h-3zM20 20h3v3h-3zM24 14h2v4h-2z" fill="#000"/></svg>';
let previaMotor = {
  gameConnected: false, game: "ets2", screenDrawing: false, framesPerSecond: 0, westplayOpen: null, truckSupported: null, error: null,
  adapters: [{ id: "a", name: "NVIDIA GeForce RTX 4060" }, { id: "b", name: "Intel UHD" }],
  phoneUrl: "https://192.168.0.10:47800/p", phoneQr: QR_PREVIA, handsetUrl: "https://192.168.0.10:47800/c", handsetQr: QR_PREVIA, wheelUrl: "https://192.168.0.10:47801/v", wheelQr: QR_PREVIA,
  map: { state: "ready" }, mapFolder: "eut2/eldorado", mapBuilt: 1764547200,
  profileMaps: [
    { dir: "C:\\Users\\x\\Documents\\Euro Truck Simulator 2\\profiles\\Eldorado", status: { state: "ready" } },
    { dir: "C:\\Users\\x\\Documents\\Euro Truck Simulator 2\\profiles\\Minas Gerais", status: { state: "building", done: 0.42, stage: "drawing" } },
    { dir: "C:\\Users\\x\\Documents\\Euro Truck Simulator 2\\profiles\\Multiplayer", status: { state: "notAllowed" }, truckersmp: true },
  ],
};
let previaCfgMotor = {
  screen: { truckStrip: "off", split: "off", resolution: "gameDefault", keepScreenOn: false }, graphics: { gpu: null },
  character: { enabled: true, sensitivity: 20, key: 119, person: 6, hints: true, hintsKey: 0, papers: true, coupling: true, refuel: true, payAttendant: true },
  launchWithGame: true, look: { wallpaper: null, iconSet: null },
};
let previaContas = [
  { servico: "youtube", nome: "YouTube e YouTube Music", entrou: true, semAnuncios: true },
  { servico: "spotify", nome: "Spotify", entrou: false, semAnuncios: false },
  { servico: "tiktok", nome: "TikTok", entrou: false, semAnuncios: false },
  { servico: "appleMusic", nome: "Apple Music", entrou: false, semAnuncios: false },
];
let previaPapeis = [
  { id: "custom:Estrada", name: "Estrada", light: null, dark: null },
  { id: "custom:Noite", name: "Noite", light: null, dark: null },
];
let previaEscolhido = "custom:Estrada";
let previaPreferencias = { avisarVersaoNova: true };
let previaConfig = {
  launchWithGame: true,
  interaction: { key: 164, mode: "hold", sensitivity: 1.0 },
  keybinds: {
    volumeUp: { key: 51, withInteractionKey: true }, volumeDown: { key: 49, withInteractionKey: true },
    playPause: { key: 50, withInteractionKey: true }, phone: { key: 52, withInteractionKey: true },
    character: { key: 53, withInteractionKey: true }, hints: { key: 54, withInteractionKey: true },
    roughRoad: { key: 55, withInteractionKey: true },
  },
  character: { enabled: true, key: 119, hints: true },
  cursorSize: "small", brakeFade: true, brakeSmoke: true, brakeHud: true, gearHud: { enabled: true }, suspensionAuto: true,
};

// Na prévia, a instalação anda sozinha pelas 8 etapas, com os mesmos eventos do Launcher real.
let previaCancelar = false;
async function simularInstalacao(falha) {
  previaCancelar = false;
  const passo = (ms) => new Promise((r) => setTimeout(r, ms));
  const total = 38_512_640;
  for (let feitos = 0; feitos <= total; feitos += 2_400_000) {
    if (previaCancelar) throw { codigo: "cancelado", detalhe: "cancelado" };
    aoProgresso({ etapa: 3, feitos: Math.min(feitos, total), total });
    await passo(120);
  }
  for (const etapa of [4, 5, 6, 7]) {
    if (etapa === 5 && falha === "arquivoEmUso") throw { codigo: "arquivoEmUso", detalhe: "arquivo em uso: westplay.exe" };
    if (previaCancelar && etapa <= 4) throw { codigo: "cancelado", detalhe: "cancelado" };
    for (let f = 0; f <= 42; f += 7) {
      aoProgresso({ etapa, feitos: f, total: 42 });
      await passo(60);
    }
    if (etapa === 6 && falha === "falhaRestaurada") throw { codigo: "falhaRestaurada", detalhe: "falha ao trocar ui/index.html; restaurado: true" };
  }
  aoProgresso({ etapa: 8, feitos: 1, total: 1 });
}

// ---------------- estado ----------------

const estado = {
  tela: "visao", situacao: null, carregando: true, erro: null, escolhidos: [], aviso: null,
  // Atualização: parado | procurando | emDia | disponivel | confirmar | instalando | concluido | erro
  atu: { fase: "parado", oferta: null, progresso: null, falha: null, cancelando: false },
  restaurando: false, falhaRestauracao: null,
};

// Progresso real vindo do Rust (bytes no download, arquivos nas outras etapas). Desenha no máximo 1x por quadro.
let quadro = 0;
function aoProgresso(p) {
  estado.atu.progresso = p;
  if (!quadro) quadro = requestAnimationFrame(() => { quadro = 0; if (estado.tela === "atualizacoes") desenhar(); });
}
if (!previa) tauri.event.listen("progresso", (e) => aoProgresso(e.payload));

// O que dizer de cada falha: o que aconteceu, o que foi preservado e o que fazer.
const FALHAS = {
  semChave: ["Atualizações ainda desligadas", "Este Launcher ainda não tem a chave de assinatura do MaxDevMod, então não confia em nenhuma atualização. Nada foi baixado."],
  naoEncontrado: ["Nenhuma release com atualização pelo Launcher", "A release mais recente ainda não tem o manifesto assinado. Nada foi alterado."],
  semConexao: ["Sem conexão com o GitHub", "Seu MaxDevMod continua funcionando como está. Confira a internet e tente de novo."],
  respostaInesperada: ["O GitHub não respondeu como esperado", "Nada foi alterado. Tente de novo em alguns minutos."],
  assinaturaInvalida: ["A assinatura não confere", "O manifesto não veio do MaxDevMod ou foi alterado no caminho. Por segurança, nada foi baixado."],
  manifestoInvalido: ["Release recusada", "O manifesto não segue as regras de segurança do Launcher. Nada foi baixado."],
  origemNaoPermitida: ["Release recusada", "O pacote apontava para fora das releases oficiais. Nada foi baixado."],
  launcherAntigo: ["Este Launcher é antigo para essa versão", "Baixe o Launcher mais novo na página de releases. Nada foi alterado."],
  appAusente: ["MaxDevMod não encontrado", "Instale o MaxDevMod pelo instalador oficial primeiro."],
  espacoInsuficiente: ["Pouco espaço em disco", "A atualização parou antes de mexer em qualquer coisa. Libere espaço e tente de novo."],
  tamanhoErrado: ["O download chegou com tamanho diferente", "O pacote foi descartado e nada foi instalado. Tente de novo."],
  hashIncorreto: ["O download não confere com o publicado", "O pacote foi descartado (SHA-256 diferente) e nada foi instalado. Tente de novo."],
  pacoteInvalido: ["Pacote danificado", "O pacote foi descartado e nada foi instalado. Tente de novo."],
  arquivoInesperado: ["Pacote recusado", "Ele tinha um arquivo fora do manifesto. Por segurança, nada foi instalado."],
  arquivoFaltando: ["Pacote incompleto", "Faltava um arquivo do manifesto. Nada foi instalado."],
  arquivoEmUso: ["Feche o MaxDevMod primeiro", "Ele está aberto (veja também o ícone perto do relógio). Nada foi alterado; feche e tente de novo."],
  semPermissao: ["Sem permissão para trocar os arquivos", "Nada foi alterado. Confira se a pasta do MaxDevMod não está protegida pelo antivírus."],
  backupInvalido: ["Não deu para fazer um backup confiável", "A atualização parou antes da troca. Nada foi alterado."],
  disco: ["Erro de disco", "A atualização parou. Se ela já tinha começado a troca, a versão anterior foi devolvida."],
  cancelado: ["Atualização cancelada", "Nada foi alterado no seu MaxDevMod."],
  falhaRestaurada: ["A troca falhou e foi desfeita", "A versão anterior foi devolvida do backup. Seu MaxDevMod continua como estava."],
  falhaSemRestaurar: ["A troca falhou e não deu para desfazer tudo", "O backup foi guardado. Não tente instalar de novo: use \"Restaurar versão anterior\" na Visão geral ou mande os registros ao suporte."],
  transacaoPendente: ["Há uma atualização interrompida", "Restaure a versão anterior na Visão geral antes de atualizar de novo."],
  ocupado: ["Outra operação em andamento", "Espere ela terminar."],
  semOferta: ["Procure atualizações primeiro", ""],
};

const ETAPAS = ["Consultar", "Comparar", "Preparar", "Validar", "Backup", "Aplicar", "Verificar", "Confirmar"];
const mb = (b) => (b / 1048576).toLocaleString("pt-BR", { maximumFractionDigits: 1, minimumFractionDigits: 1 }) + " MB";

async function carregar() {
  estado.carregando = true;
  estado.erro = null;
  desenhar();
  try {
    estado.situacao = await chamar("situacao");
    document.getElementById("versao-launcher").textContent = estado.situacao.launcher;
  } catch (e) {
    estado.erro = String(e);
  }
  estado.carregando = false;
  desenhar();
  carregarMotor();
}

// ---------------- textos ----------------

const esc = (t) => String(t ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);

const SIGLA = { ets2: "ETS2", ats: "ATS" };
const ENCONTRADO = { steam: "Steam", instalado: "Lista de programas do Windows", escolhido: "Escolhido por você" };
const PLUGIN = {
  igual: ["ok", "Plugin em dia"],
  diferente: ["aviso", "Plugin diferente do app"],
  ausente: ["aviso", "Plugin não instalado"],
  sem_referencia: ["", "Plugin presente"],
  erro: ["erro", "Não deu para ler o plugin"],
};
const CONFLITOS = { ymnOne: "YMN One" };

function etiqueta(tipo, texto) {
  return `<span class="etiqueta ${tipo}">${esc(texto)}</span>`;
}

function nota(tipo, titulo, texto) {
  const icone = tipo === "erro" ? ICONES.erro : tipo === "info" ? ICONES.info : ICONES.aviso;
  return `<div class="nota ${tipo}">${icone}<div><strong>${esc(titulo)}</strong><p>${texto}</p></div></div>`;
}

function cartaoJogo(j) {
  const [tipoPlugin, textoPlugin] = PLUGIN[j.plugin] ?? ["", j.plugin];
  const versao = j.versao
    ? `${esc(j.versao)} ${j.testado ? "" : etiqueta("aviso", "Não testada")}`
    : '<span class="caminho">não deu para ler</span>';
  const conflitos = j.conflitos.length
    ? `<div><dt>Conflito</dt><dd>${j.conflitos.map((c) => etiqueta("erro", `${CONFLITOS[c] ?? c} instalado`)).join(" ")}</dd></div>`
    : "";
  const aberto = estado.situacao?.jogoAberto === j.tipo ? etiqueta("marca", "Aberto agora") : "";
  return `<article class="cartao">
    <div class="cartao-topo">
      <div class="titulo-com-sigla"><span class="sigla">${SIGLA[j.tipo]}</span><h3>${esc(j.nome)}</h3></div>
      ${aberto}
    </div>
    <dl class="dados">
      <div><dt>Versão do jogo</dt><dd>${versao}</dd></div>
      <div><dt>Plugin</dt><dd>${etiqueta(tipoPlugin, textoPlugin)}</dd></div>
      ${conflitos}
      <div><dt>Encontrado em</dt><dd>${esc(ENCONTRADO[j.encontradoPor] ?? j.encontradoPor)}</dd></div>
      <div><dt>Pasta</dt><dd class="caminho">${esc(j.pasta)}</dd></div>
    </dl>
  </article>`;
}

// ---------------- telas ----------------

function telaCarregando() {
  return `<section class="tela"><div class="carregando">
    <svg class="velocimetro" viewBox="0 0 64 64"><circle class="trilho" cx="32" cy="32" r="26"/><circle class="agulha" cx="32" cy="32" r="26"/></svg>
    Procurando o jogo e o MaxDevMod…
  </div></section>`;
}

function telaErro() {
  return `<section class="tela">
    <div class="titulo-tela"><h1>Visão geral</h1></div>
    ${nota("erro", "Não foi possível verificar a instalação", "Nada foi alterado no seu PC. Tente de novo; se continuar, abra os registros em Configurações e mande para o suporte.")}
    <div><button type="button" class="botao" data-acao="recarregar">${ICONES.girar}Tentar de novo</button></div>
  </section>`;
}

function resumo(s) {
  const jogos = [...s.jogos, ...estado.escolhidos];
  if (s.transacaoPendente) {
    const t = s.transacaoPendente;
    const falhou = estado.falhaRestauracao
      ? `<small class="erro-texto">Não deu para restaurar tudo. O backup está guardado; mande os registros ao suporte.</small>`
      : "";
    return {
      titulo: "Uma atualização foi interrompida",
      texto: `A troca para a versão ${esc(t.versaoNova)} não terminou (o Launcher foi fechado no meio). Os arquivos da versão ${esc(t.versaoAnterior ?? "anterior")} estão guardados no backup.`,
      acao: `<button type="button" class="botao principal grande" data-acao="restaurar" ${estado.restaurando ? "disabled" : ""}>${ICONES.girar}${estado.restaurando ? "Restaurando…" : `Restaurar versão ${esc(t.versaoAnterior ?? "anterior")}`}</button>${falhou}`,
    };
  }
  if (!jogos.length) return { semJogo: true };
  if (!s.app) {
    return {
      titulo: "Falta instalar o MaxDevMod",
      texto: "Encontramos o jogo, mas não o MaxDevMod. Por enquanto, instale pelo instalador oficial da página de releases.",
      acao: `<button type="button" class="botao principal grande" data-link="${RELEASES}">${ICONES.externo}Baixar o MaxDevMod</button>`,
    };
  }
  // Os botões de jogar: um por jogo (o primeiro em destaque). Com um jogo aberto, nenhum.
  const jogar = jogos
    .filter((j, i, todos) => todos.findIndex((o) => o.tipo === j.tipo) === i)
    .map((j, i) => `<button type="button" class="botao ${i === 0 ? "principal" : ""} grande" data-acao="jogar" data-jogo="${j.tipo}">${ICONES.play}Jogar ${SIGLA[j.tipo]}</button>`)
    .join("");
  const botoes = `<div class="botoes-jogar">${jogar}</div>`;
  if (s.jogoAberto) {
    return {
      titulo: `${SIGLA[s.jogoAberto]} aberto. Boa viagem!`,
      texto: s.motor !== "desligado"
        ? "A tela do caminhão está ligada. Mudanças no plugin só com o jogo fechado."
        : "A tela do caminhão ainda não ligou. Se ela não aparecer em alguns segundos, ligue aqui.",
      acao: s.motor !== "desligado" ? `<button type="button" class="botao grande" data-tela="tela">Ver a tela do caminhão</button>` : `<button type="button" class="botao principal grande" data-acao="ligarMotor">${ICONES.play}Ligar a tela do caminhão</button>`,
    };
  }
  const conflito = jogos.find((j) => j.conflitos.length);
  if (conflito) {
    const nomes = conflito.conflitos.map((c) => CONFLITOS[c] ?? c).join(", ");
    return {
      titulo: `${esc(nomes)} pode esconder o MaxDevMod`,
      texto: `Ele está instalado no ${SIGLA[conflito.tipo]} e disputa as telas do caminhão. Desative-o para a tela do MaxDevMod aparecer.`,
      acao: botoes,
    };
  }
  const pendente = jogos.find((j) => j.plugin === "diferente" || j.plugin === "ausente");
  if (pendente) {
    return {
      titulo: `Plugin para atualizar no ${SIGLA[pendente.tipo]}`,
      texto: "O plugin no jogo não é o da versão instalada. Ele é trocado sozinho quando a tela do caminhão liga.",
      acao: botoes,
    };
  }
  return { titulo: "Tudo pronto para jogar", texto: "Escolha o jogo. A tela do caminhão liga junto.", acao: botoes };
}

const ATALHOS_VISAO = [
  ["tela", "Tela do caminhão", "Ao vivo, opções e celular", '<svg viewBox="0 0 24 24"><rect x="3" y="5" width="18" height="12" rx="2" /><path d="M9 20h6M12 17v3" /></svg>'],
  ["celular", "Celular e volante", "Códigos QR para o celular", '<svg viewBox="0 0 24 24"><rect x="7" y="2.5" width="10" height="19" rx="2.2" /><path d="M11 18.5h2" /></svg>'],
  ["mapas", "Mapas", "O GPS do MaxDevMod", '<svg viewBox="0 0 24 24"><path d="M9 4.5l-5 2v13l5-2 6 2 5-2v-13l-5 2z" /><path d="M9 4.5v13M15 6.5v13" /></svg>'],
  ["personagem", "Personagem", "Andar a pé, quem desce", '<svg viewBox="0 0 24 24"><circle cx="12" cy="5.5" r="2.2" /><path d="M12 8.5v6M8.5 11l3.5-2.5 3.5 2.5M9.5 21l2.5-6.5 2.5 6.5" /></svg>'],
  ["contas", "Contas", "YouTube, Spotify, TikTok e Apple Music", '<svg viewBox="0 0 24 24"><circle cx="12" cy="8.5" r="3.5" /><path d="M5 19.5a7 7 0 0 1 14 0" /></svg>'],
  ["multimidia", "Multimídia", "Papel de parede da tela", '<svg viewBox="0 0 24 24"><rect x="3.5" y="5" width="17" height="14" rx="2.5" /><circle cx="9" cy="10" r="1.6" /><path d="M5 17l4.5-4.5 3 3 2.5-2.5 4 4" /></svg>'],
  ["controles", "Controles", "Atalhos, personagem e recursos", '<svg viewBox="0 0 24 24"><rect x="2.5" y="6.5" width="19" height="11" rx="2.5" /><path d="M6 10h1M9 10h1M12 10h1M15 10h1M18 10h.5M7 14h10" /></svg>'],
  ["atualizacoes", "Atualizações", "Procurar versão nova", '<svg viewBox="0 0 24 24"><path d="M19 8.5A7.5 7.5 0 0 0 5.2 9" /><path d="M19 4.5v4h-4" /><path d="M5 15.5A7.5 7.5 0 0 0 18.8 15" /><path d="M5 19.5v-4h4" /></svg>'],
];

/// As três peças que fazem o MaxDevMod funcionar, numa linha: a tela do caminhão, o plugin nos jogos e a versão.
function painelSituacao(s, cfg) {
  const jogos = [...s.jogos, ...estado.escolhidos];
  const tela = s.motor === "launcher"
    ? [etiqueta("ok", "Ligada"), "Rodando dentro do Launcher."]
    : s.appAberto
      ? [etiqueta("ok", "Ligada"), "Pelo MaxDevMod antigo, ainda aberto."]
      : cfg?.launchWithGame
      ? [etiqueta("", "Liga com o jogo"), "Abre sozinha quando o ETS2 ou o ATS abrem."]
      : [etiqueta("aviso", "Desligada"), `Não abre com o jogo. <button type="button" class="link" data-tela="controles">Mudar em Controles</button>`];
  const pendentes = jogos.filter((j) => j.plugin !== "igual");
  const plugin = !pendentes.length
    ? [etiqueta("ok", "Em dia"), jogos.length > 1 ? "Nos dois jogos." : "No jogo."]
    : [etiqueta("aviso", "Atenção"), `${pendentes.map((j) => SIGLA[j.tipo]).join(" e ")}: ${esc((PLUGIN[pendentes[0].plugin] ?? ["", pendentes[0].plugin])[1])}.`];
  const novo = ["disponivel", "confirmar"].includes(estado.atu.fase);
  const versao = [novo ? etiqueta("marca", "Versão nova") : etiqueta("", esc(s.app?.versao ?? "—")), `MaxDevMod ${esc(s.app?.versao ?? "")} · Launcher ${esc(s.launcher)}`];
  const peca = (titulo, [selo, texto], extra = "") => `<div class="peca"><div class="peca-topo"><span>${titulo}</span>${selo}</div><p>${texto}</p>${extra}</div>`;
  const ligar = s.motor === "desligado"
    ? `<button type="button" class="botao pequeno" data-acao="ligarMotor">Ligar agora</button>`
    : "";
  return `<article class="cartao situacao">
    ${peca("Tela do caminhão", tela, ligar)}
    ${peca("Plugin no jogo", plugin)}
    ${peca("Versão", versao, `<button type="button" class="botao pequeno" data-tela="atualizacoes">${novo ? "Ver novidade" : "Procurar"}</button>`)}
  </article>`;
}

function listaJogos(jogos, s) {
  const linhas = jogos.map((j) => {
    const [t, txt] = PLUGIN[j.plugin] ?? ["", j.plugin];
    const aberto = s.jogoAberto === j.tipo ? etiqueta("marca", "Aberto agora") : "";
    const versao = j.versao ? `${esc(j.versao)}${j.testado ? "" : ` ${etiqueta("aviso", "não testada")}`}` : "versão ?";
    return `<li><span class="sigla">${SIGLA[j.tipo]}</span><b>${esc(j.nome)}</b><span class="suave">${versao}</span><span class="fim">${aberto}${etiqueta(t, txt)}</span></li>`;
  }).join("");
  return `<article class="cartao">
    <div class="cartao-topo"><h3>Seus jogos</h3><button type="button" class="link" data-tela="instalacao">Detalhes</button></div>
    <ul class="jogos-lista">${linhas}</ul>
  </article>`;
}

async function telaVisao() {
  const s = estado.situacao;
  const r = resumo(s);
  if (r.semJogo) {
    return `<section class="tela"><div class="vazio">
      <div class="icone">${ICONES.jogo}</div>
      <h2>Não encontramos o ETS2 nem o ATS</h2>
      <p>Procuramos nas bibliotecas da Steam e nos programas instalados. Se o jogo está em outra pasta, mostre onde ele fica.</p>
      <button type="button" class="botao principal" data-acao="escolher">${ICONES.pasta}Escolher pasta do jogo</button>
    </div></section>`;
  }
  // "Abrir junto com o jogo" vem das configurações do MaxDevMod (só leitura aqui).
  const cfg = s.app ? await chamar("config_app").then((x) => x.config).catch(() => null) : null;
  const jogos = [...s.jogos, ...estado.escolhidos];
  const legado = s.appLegado
    ? nota("info", `Instalação antiga encontrada (${esc(s.appLegado.versao ?? "versão desconhecida")})`, "Há um WestPlay antigo neste PC. O Launcher só avisa e não mexe nele; você pode desinstalá-lo pelo Windows quando quiser.")
    : "";
  const falhaJogar = estado.falhaJogar
    ? nota("erro", "Não deu para abrir o jogo", "Abra pela Steam. Se continuar, mande os registros ao suporte (Configurações → Diagnóstico).")
    : "";
  const atalhos = s.app
    ? `<div class="atalhos">${ATALHOS_VISAO.map(([tela, nome, texto, icone]) => `<button type="button" class="atalho" data-tela="${tela}">${icone}<span><b>${nome}</b><small>${texto}</small></span></button>`).join("")}</div>`
    : "";
  return `<section class="tela">
    <div class="heroi">
      <div>
        <img class="heroi-logo" src="marca/maxdevmod-logo.png" alt="MaxDevMod" />
        <h2>${r.titulo}</h2>
        <p>${r.texto}</p>
      </div>
      <div class="acoes">${r.acao ?? ""}</div>
    </div>
    ${falhaJogar}${novidade()}${legado}
    ${s.app ? painelSituacao(s, cfg) : ""}
    ${atalhos}
    ${listaJogos(jogos, s)}
  </section>`;
}

function telaInstalacao() {
  const s = estado.situacao;
  const jogos = [...s.jogos, ...estado.escolhidos];
  return `<section class="tela">
    <div class="titulo-tela"><h1>Instalação</h1><p>Onde o MaxDevMod vai funcionar.</p></div>
    ${cartaoNoJogo()}
    <div class="grade">${jogos.map(cartaoJogo).join("") || '<p class="suave">Nenhum jogo encontrado ainda.</p>'}</div>
    <div class="linha-botoes">
      <button type="button" class="botao" data-acao="escolher">${ICONES.pasta}Adicionar pasta do jogo</button>
    </div>
    ${estado.aviso ? nota("aviso", "Essa pasta não é do jogo", "Escolha a pasta que tem o <b>base.scs</b> e o executável (amtrucks.exe ou eurotrucks2.exe), por exemplo …\\steamapps\\common\\Euro Truck Simulator 2.") : ""}
  </section>`;
}

function listaEtapas(atual) {
  return `<ol class="etapas">${ETAPAS.map((p, i) => {
    const n = i + 1;
    const classe = atual == null ? "" : n < atual ? "feita" : n === atual ? "atual" : "";
    return `<li class="${classe}">${p}</li>`;
  }).join("")}</ol>`;
}

function notasHtml(texto) {
  const linhas = String(texto ?? "").split("\n").map((l) => l.trim()).filter(Boolean);
  if (!linhas.length) return "";
  return `<ul class="notas">${linhas.map((l) => `<li>${esc(l.replace(/^[-*]\s*/, ""))}</li>`).join("")}</ul>`;
}

function cartaoOferta(o, rodape) {
  return `<article class="cartao destaque">
    <div class="cartao-topo"><h3>MaxDevMod ${esc(o.versao)} disponível</h3>${etiqueta("marca", o.canal === "beta" ? "Beta" : "Estável")}</div>
    <dl class="dados">
      <div><dt>Publicada em</dt><dd>${esc(o.data)}</dd></div>
      <div><dt>Download</dt><dd>${mb(o.tamanho)}</dd></div>
      <div><dt>Jogo testado</dt><dd>${esc(o.jogosTestados)}</dd></div>
    </dl>
    ${notasHtml(o.notas)}
    ${rodape}
  </article>`;
}

function blocoProgresso() {
  const p = estado.atu.progresso ?? { etapa: 1, feitos: 0, total: 0 };
  const fracao = p.total ? Math.min(1, p.feitos / p.total) : 0;
  const detalhe = p.etapa === 3
    ? `${mb(p.feitos)} de ${mb(p.total)}`
    : p.total > 1 ? `${p.feitos} de ${p.total} arquivos` : "";
  const podeCancelar = p.etapa <= 4 && !estado.atu.cancelando;
  return `<article class="cartao">
    <div class="cartao-topo"><h3>Atualizando para ${esc(estado.atu.oferta?.versao ?? "")}</h3>${etiqueta("marca", `Etapa ${p.etapa} de 8`)}</div>
    ${listaEtapas(p.etapa)}
    <div class="barra" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow="${Math.round(fracao * 100)}"><span data-p="${fracao}"></span></div>
    <div class="linha-progresso"><b>${ETAPAS[p.etapa - 1]}</b><span>${detalhe}</span></div>
    <div class="linha-botoes">
      ${podeCancelar
        ? `<button type="button" class="botao" data-acao="cancelar">Cancelar</button>`
        : `<span class="miudo">${estado.atu.cancelando ? "Cancelando…" : "Trocando os arquivos: não feche o Launcher. Se algo falhar, a versão anterior volta sozinha."}</span>`}
    </div>
  </article>`;
}

function telaAtualizacoes() {
  const s = estado.situacao;
  const a = estado.atu;
  const instalada = s.app?.versao;
  let principal;
  if (a.fase === "instalando") {
    principal = blocoProgresso();
  } else if (a.fase === "confirmar") {
    principal = cartaoOferta(a.oferta, `
      ${nota("aviso", "Antes de instalar", `O Launcher vai baixar ${mb(a.oferta.tamanho)}, conferir tudo, guardar um backup da versão ${esc(instalada ?? "atual")} e trocar os arquivos do app. Feche o MaxDevMod antes. O plugin no jogo é atualizado pelo próprio MaxDevMod quando você abrir.`)}
      <div class="linha-botoes">
        <button type="button" class="botao principal" data-acao="instalar">Instalar agora</button>
        <button type="button" class="botao" data-acao="naoAgora">Agora não</button>
      </div>`);
  } else if (a.fase === "disponivel") {
    principal = cartaoOferta(a.oferta, `<div class="linha-botoes">
      <button type="button" class="botao principal" data-acao="pedirInstalar">Baixar e instalar</button>
      <button type="button" class="botao" data-link="${RELEASES}">${ICONES.externo}Ver na página</button></div>`);
  } else if (a.fase === "concluido") {
    principal = `<article class="cartao destaque">
      <div class="cartao-topo"><h3>MaxDevMod ${esc(a.oferta?.versao ?? "")} instalado</h3>${etiqueta("ok", "Concluído")}</div>
      ${listaEtapas(9)}
      <p class="suave">Tudo conferido. Abra o MaxDevMod: ele atualiza o plugin no jogo sozinho. O backup da versão anterior foi guardado.</p>
      <div class="linha-botoes"><button type="button" class="botao principal" data-acao="abrir">${ICONES.play}Abrir MaxDevMod</button></div>
    </article>`;
  } else {
    const [titulo, texto] = a.falha ? (FALHAS[a.falha.codigo] ?? ["Algo deu errado", "Nada foi alterado."]) : [];
    const resultado = a.fase === "procurando"
      ? `<p class="suave">Consultando as releases oficiais…</p>`
      : a.fase === "emDia"
        ? nota("info", "Você está na versão mais recente", `MaxDevMod ${esc(instalada ?? "")} é a última versão publicada no canal estável.`)
        : a.fase === "erro"
          ? nota(a.falha.codigo === "cancelado" ? "info" : "erro", titulo, `${esc(texto)}${a.falha.detalhe ? `<br><span class="miudo">Detalhe: ${esc(a.falha.detalhe)}</span>` : ""}`)
          : !s.temChave
            ? nota("info", "Atualizações ainda desligadas", "Este Launcher ainda não tem a chave de assinatura do MaxDevMod. Sem ela, ele não confia em nenhuma atualização.")
            : "";
    principal = `<article class="cartao">
      <div class="cartao-topo"><h3>MaxDevMod ${esc(instalada ?? "não instalado")}</h3>${etiqueta("", "Canal estável")}</div>
      ${resultado}
      <div class="linha-botoes">
        <button type="button" class="botao principal" data-acao="procurar" ${a.fase === "procurando" || !s.app ? "disabled" : ""}>${ICONES.girar}Procurar atualizações</button>
        <button type="button" class="botao" data-link="${RELEASES}">${ICONES.externo}Ver releases</button>
      </div>
    </article>`;
  }
  const explicacao = a.fase === "instalando" || a.fase === "concluido" ? "" : `<article class="cartao">
      <div class="cartao-topo"><h3>Como cada atualização é aplicada</h3></div>
      ${listaEtapas(null)}
      <p class="miudo">A release só é aceita com a assinatura do MaxDevMod e o SHA-256 de cada arquivo. Se algo falhar depois de começar a troca, o Launcher devolve a versão anterior do backup.</p>
    </article>`;
  return `<section class="tela">
    <div class="titulo-tela"><h1>Atualizações</h1><p>Você decide quando atualizar. Nada é instalado sem você pedir.</p></div>
    ${principal}${explicacao}
  </section>`;
}

function telaReparar() {
  const s = estado.situacao;
  const jogos = [...s.jogos, ...estado.escolhidos];
  const linhas = jogos.map((j) => {
    const [t, txt] = PLUGIN[j.plugin] ?? ["", j.plugin];
    return `<div><dt>${SIGLA[j.tipo]}</dt><dd>${etiqueta(t, txt)}</dd></div>`;
  }).join("");
  return `<section class="tela">
    <div class="titulo-tela"><h1>Reparar</h1><p>Confere se o plugin em cada jogo é o mesmo do app. Só leitura.</p></div>
    <article class="cartao">
      <div class="cartao-topo"><h3>Verificação</h3>${etiqueta("", "Somente leitura")}</div>
      <dl class="dados">${linhas || "<div><dt>Jogos</dt><dd>nenhum encontrado</dd></div>"}</dl>
      <div class="linha-botoes">
        <button type="button" class="botao" data-acao="recarregar">${ICONES.girar}Verificar de novo</button>
        <button type="button" class="botao principal" disabled>Reparar</button>
      </div>
    </article>
    ${nota("info", "Reparo automático: depois da instalação", "Ele vai usar o manifesto oficial para repor só os arquivos do MaxDevMod. Arquivos do jogo, perfis, saves e outros mods nunca são tocados.")}
  </section>`;
}

async function telaHistorico() {
  const itens = await chamar("historico").catch(() => []);
  const data = (s) => new Date(s * 1000).toLocaleString("pt-BR", { dateStyle: "short", timeStyle: "medium" });
  const lista = itens.length
    ? `<ul class="registro">${itens.map(([s, t]) => `<li><time>${data(s)}</time><span>${esc(t)}</span></li>`).join("")}</ul>`
    : '<p class="suave">Nada registrado ainda.</p>';
  return `<section class="tela">
    <div class="titulo-tela"><h1>Histórico</h1><p>O que o Launcher fez, do mais recente para o mais antigo.</p></div>
    <article class="cartao">${lista}</article>
    <div><button type="button" class="botao" data-acao="registros">${ICONES.pasta}Abrir pasta de registros</button></div>
  </section>`;
}

function telaConfig() {
  const s = estado.situacao;
  return `<section class="tela">
    <div class="titulo-tela"><h1>Configurações</h1></div>
    <article class="cartao">
      <div class="cartao-topo"><h3>Canal de atualização</h3></div>
      <div class="opcoes">
        <label class="opcao"><input type="radio" name="canal" checked /><span>Estável<small>Versões testadas. Recomendado.</small></span></label>
        <label class="opcao"><input type="radio" name="canal" disabled /><span>Beta<small>Em breve: novidades antes, para quem quer testar.</small></span></label>
      </div>
    </article>
    <article class="cartao">
      <div class="cartao-topo"><h3>Animação de entrada</h3></div>
      <div class="ajuste"><div><b>Ao abrir o Launcher</b><small>Clique na animação para pular.</small></div>
        <div class="lado">
          <div class="segmento">${ABERTURAS.map(([v, n]) => `<button type="button" data-acao="abertura" data-valor="${v}" class="${aberturaEscolhida() === v ? "ativo" : ""}">${n}</button>`).join("")}</div>
          <button type="button" class="botao pequeno" data-acao="verAbertura" ${aberturaEscolhida() === "nenhuma" ? "disabled" : ""}>Ver agora</button>
        </div></div>
    </article>
    <article class="cartao">
      <div class="cartao-topo"><h3>Avisos</h3></div>
      <label class="opcao"><input type="checkbox" id="avisar-versao" ${estado.preferencias.avisarVersaoNova ? "checked" : ""} />
        <span>Avisar quando houver versão nova<small>O Launcher procura ao abrir e a cada 6 horas. Só avisa: nada é instalado sem você pedir.</small></span></label>
    </article>
    <article class="cartao">
      <div class="cartao-topo"><h3>Diagnóstico</h3></div>
      <p class="suave">Os registros ficam só no seu PC, sem o seu nome de usuário. Nada é enviado.</p>
      <div><button type="button" class="botao" data-acao="registros">${ICONES.pasta}Abrir pasta de registros</button></div>
    </article>
    <article class="cartao">
      <div class="cartao-topo"><h3>Sobre</h3></div>
      <dl class="dados">
        <div><dt>Launcher</dt><dd>${esc(s?.launcher ?? "—")}</dd></div>
        <div><dt>Jogo testado</dt><dd>${esc(s?.versoesTestadas ?? "—")}</dd></div>
      </dl>
      <p class="creditos">MaxDevMod — feito por MaxDev. Baseado no WestPlay, de enes-less.</p>
    </article>
  </section>`;
}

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

// ---------------- aviso de versão nova ----------------

estado.preferencias = { avisarVersaoNova: true };
let relogioAviso = 0;

async function procurarEmSilencio() {
  const s = estado.situacao;
  if (!estado.preferencias.avisarVersaoNova || !s?.temChave || !s?.app || estado.atu.fase === "instalando") return;
  try {
    const r = await chamar("procurar_atualizacao");
    if (r.tipo === "disponivel" && estado.atu.fase !== "instalando") {
      const nova = estado.atu.oferta?.versao !== r.versao;
      Object.assign(estado.atu, { fase: "disponivel", oferta: r, falha: null });
      marcarNovidade();
      if (nova && !previa) tauri.window.getCurrentWindow().requestUserAttention(2).catch(() => {});
      desenhar();
    }
  } catch {
    // Sem internet ou sem release: tenta de novo na próxima vez, sem incomodar.
  }
}

function agendarAviso() {
  clearInterval(relogioAviso);
  if (!estado.preferencias.avisarVersaoNova) return;
  setTimeout(procurarEmSilencio, previa ? 1500 : 8000);
  relogioAviso = setInterval(procurarEmSilencio, 6 * 60 * 60 * 1000);
}

// ---------------- Controles (configurações do MaxDevMod) ----------------

estado.cfg = null; // como está gravado
estado.cfgEdit = null; // como está na tela
estado.cfgAppAberto = false;
estado.cfgAviso = null;
estado.escutando = null; // caminho da tecla esperando o jogador apertar

const ATALHOS = [
  ["volumeDown", "Diminuir volume"],
  ["playPause", "Tocar / pausar"],
  ["volumeUp", "Aumentar volume"],
  ["phone", "Celular", "Pega ou guarda o celular no jogo"],
  ["character", "Celular no app Personagem"],
  ["hints", "Dicas de teclas", "Mostra ou esconde a barra de dicas"],
  ["roughRoad", "Suspensão de emergência", "Levanta a suspensão na estrada ruim"],
];
const RECURSOS = [
  ["/brakeFade", "Fadiga de freio", "Os freios esquentam e perdem força"],
  ["/brakeSmoke", "Fumaça dos freios", "Fumaça 3D quando os freios superaquecem"],
  ["/brakeHud", "HUD de freio", "Temperatura dos freios na tela"],
  ["/gearHud/enabled", "HUD de câmbio", "Marcha, RPM e modo do câmbio"],
  ["/suspensionAuto", "Suspensão automática", "Baixa na estrada, sobe na cidade e no ruim"],
];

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
    chamar("nome_tecla", { tecla: k }).then((n) => { if (n) { NOMES_TECLA.set(k, n); if (estado.tela === "controles") desenhar(); } }).catch(() => {});
  }
  return "0x" + k.toString(16).toUpperCase().padStart(2, "0");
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
  if (estado.tela === "controles") desenhar();
}

const mudou = () => estado.cfg && JSON.stringify(estado.cfg) !== JSON.stringify(estado.cfgEdit);

function chave(caminho, bloq) {
  return `<label class="chave"><input type="checkbox" data-cfg="${caminho}" ${ler(estado.cfgEdit, caminho) ? "checked" : ""} ${bloq} /></label>`;
}

function botaoTecla(caminho, valor) {
  const ouvindo = estado.escutando === caminho;
  return `<button type="button" class="tecla ${ouvindo ? "escutando" : ""}" data-acao="escutar" data-caminho="${caminho}">${ouvindo ? "Aperte…" : esc(nomeTecla(valor))}</button>`;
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
  const combinacao = (b) => `${b.key}:${b.withInteractionKey}`;
  const repetidos = new Set(ATALHOS.map(([k]) => combinacao(c.keybinds[k])).filter((x, i, a) => a.indexOf(x) !== i));
  const atalhos = ATALHOS.map(([k, nome, dica]) => {
    const b = c.keybinds[k];
    return `<div class="ajuste"><div><b>${nome}</b>${dica ? `<small>${dica}</small>` : ""}${repetidos.has(combinacao(b)) ? `<small class="aviso-tecla">Mesma tecla de outro atalho</small>` : ""}</div>
      <div class="lado">
        <label class="mais"><input type="checkbox" data-cfg="/keybinds/${k}/withInteractionKey" ${b.withInteractionKey ? "checked" : ""} ${bloq} /> ${esc(nomeTecla(teclaTela))} +</label>
        ${botaoTecla(`/keybinds/${k}/key`, b.key)}
      </div></div>`;
  }).join("");
  const recursos = RECURSOS.map(([p, nome, dica]) => `<div class="ajuste"><div><b>${nome}</b><small>${dica}</small></div>${chave(p, bloq)}</div>`).join("");
  const aviso = estado.cfgAviso;
  const resultado = aviso?.ok ? nota("info", "Configurações salvas", "Já valem na próxima vez que o MaxDevMod abrir.")
    : aviso?.erro === "appAberto" ? nota("aviso", "Feche o MaxDevMod para salvar", "Com ele aberto, ele regravaria as configurações dele por cima.")
    : aviso?.erro ? nota("erro", "Não deu para salvar", esc(aviso.erro)) : "";
  return `<section class="tela">
    <div class="titulo-tela"><h1>Controles</h1><p>Deixe o MaxDevMod do seu jeito antes de entrar no jogo.</p></div>
    ${estado.cfgAppAberto ? nota("aviso", "O MaxDevMod está aberto", "Feche o MaxDevMod para mudar as configurações por aqui; aberto, use a janela dele.") : ""}
    ${resultado}
    <article class="cartao">
      <div class="cartao-topo"><h3>No jogo</h3></div>
      <div class="ajustes">
        <div class="ajuste"><div><b>Abrir junto com o jogo</b><small>O MaxDevMod abre quando o ETS2/ATS abre e fecha quando o jogo fecha.</small></div>${chave("/launchWithGame", bloq)}</div>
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
      <p class="miudo">Clique numa tecla e aperte a nova (vale botão lateral do mouse). Esc cancela.</p>
      <div class="ajustes">${atalhos}</div>
    </article>
    <article class="cartao">
      <div class="cartao-topo"><h3>Modo Personagem</h3></div>
      <div class="ajustes">
        <div class="ajuste"><div><b>Modo Personagem</b><small>Descer do caminhão e andar.</small></div>${chave("/character/enabled", bloq)}</div>
        <div class="ajuste"><div><b>Tecla para descer / subir</b></div>${botaoTecla("/character/key", c.character.key)}</div>
        <div class="ajuste"><div><b>Dicas na tela</b></div>${chave("/character/hints", bloq)}</div>
      </div>
    </article>
    <article class="cartao">
      <div class="cartao-topo"><h3>Recursos</h3></div>
      <div class="ajustes">${recursos}</div>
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
const teclaDo = (e) => LADO[e.code] ?? (e.keyCode > 0 && e.keyCode < 0xff ? e.keyCode : null);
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

// ---------------- abertura ----------------

// ---------------- abertura "Ignição" ----------------
// Uma estrada à noite vista de dentro: rastros de luz (lanternas, faróis, postes) passam e aceleram; no auge, um
// clarão de ignição; os rastros viram milhares de partículas que voam e montam o logo com as cores reais dele
// (cada partícula é um pixel do logo); o logo nítido assume e faíscas sobem. Tudo desenhado ao vivo no canvas.
function ignicao(el) {
  const canvas = el.querySelector(".abertura-canvas");
  const img = el.querySelector(".abertura-logo img");
  const ctx = canvas.getContext("2d");
  const dpr = Math.min(window.devicePixelRatio || 1, 2);
  let W = 0, H = 0;
  const medir = () => {
    W = el.clientWidth; H = el.clientHeight;
    canvas.width = Math.round(W * dpr); canvas.height = Math.round(H * dpr);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  };
  medir();
  window.addEventListener("resize", medir);

  const rnd = (a, b) => a + Math.random() * (b - a);
  const suave = (x) => (x <= 0 ? 0 : x >= 1 ? 1 : x * x * (3 - 2 * x));
  const entraSai = (x) => (x < 0.5 ? 4 * x * x * x : 1 - Math.pow(-2 * x + 2, 3) / 2);
  const horizonte = () => H * 0.5 + 6;
  const foco = () => Math.min(W, H) * 0.62;
  const proj = (x, y, z) => [W / 2 + (x * foco()) / z, horizonte() + (y * foco()) / z];

  // Rastros de luz: a maioria vermelha (lanternas), alguns brancos (faróis), âmbar (laterais) e postes no alto.
  const CORES = [[255, 38, 46], [255, 38, 46], [255, 38, 46], [255, 70, 52], [255, 244, 228], [255, 176, 70]];
  const novoRastro = (perto) => {
    const alto = Math.random() < 0.16;
    const lado = Math.random() < 0.5 ? -1 : 1;
    return {
      x: alto ? lado * rnd(3.8, 7) : lado * rnd(0.5, 4.2),
      y: alto ? -rnd(1.4, 2.6) : rnd(0.55, 1.2),
      z: perto ? rnd(0.3, 5) : rnd(4, 5.5),
      len: rnd(0.4, 1.3),
      cor: alto ? [255, 214, 160] : CORES[(Math.random() * CORES.length) | 0],
      w: rnd(0.9, 2.6),
    };
  };
  const rastros = Array.from({ length: 190 }, () => novoRastro(true));
  const marcas = Array.from({ length: 14 }, (_, i) => 0.4 + i * 0.42); // faixas da pista (z)

  // Partículas do logo: montadas quando a imagem estiver pronta.
  let particulas = null;
  const montar = () => {
    const caixa = img.getBoundingClientRect();
    const base = el.getBoundingClientRect();
    const w = Math.round(caixa.width), h = Math.round(caixa.height);
    if (!w || !h) return;
    const off = document.createElement("canvas");
    off.width = w; off.height = h;
    const o = off.getContext("2d");
    o.drawImage(img, 0, 0, w, h);
    const dados = o.getImageData(0, 0, w, h).data;
    let passo = 2;
    const conta = (p) => { let n = 0; for (let y = 0; y < h; y += p) for (let x = 0; x < w; x += p) if (dados[(y * w + x) * 4 + 3] > 120) n++; return n; };
    while (conta(passo) > 7500) passo++;
    const lista = [];
    for (let y = 0; y < h; y += passo) {
      for (let x = 0; x < w; x += passo) {
        const i = (y * w + x) * 4;
        if (dados[i + 3] <= 120) continue;
        lista.push({
          tx: caixa.left - base.left + x + rnd(-0.4, 0.4), ty: caixa.top - base.top + y + rnd(-0.4, 0.4),
          r: dados[i], g: dados[i + 1], b: dados[i + 2],
          atraso: rnd(0, 0.32) + (x / w) * 0.18, sx: 0, sy: 0, px: 0, py: 0,
        });
      }
    }
    particulas = lista;
  };
  (img.complete ? Promise.resolve() : img.decode()).then(montar).catch(() => {});

  const faiscas = Array.from({ length: 70 }, () => ({ x: 0, y: 0, vy: 0, vida: 0, ativa: false }));
  const t0 = performance.now();
  let anterior = t0;
  let lancadas = false;

  const quadro = (agora) => {
    if (!el.isConnected) { window.removeEventListener("resize", medir); return; }
    const t = (agora - t0) / 1000;
    const dt = Math.min(0.05, (agora - anterior) / 1000);
    anterior = agora;
    ctx.clearRect(0, 0, W, H);
    ctx.globalCompositeOperation = "lighter";

    // 1. Estrada e rastros (0 a ~1,6 s), acelerando até a ignição.
    const presenca = suave(t / 0.35) * (1 - suave((t - 1.15) / 0.45));
    const velocidade = 1.1 + 15 * Math.pow(suave(t / 1.15), 2.2);
    if (presenca > 0.01) {
      // pista: bordas vermelhas e faixas brancas correndo
      const [ax, ay] = proj(-3.3, 1.35, 6), [bx, by] = proj(-3.3, 1.35, 0.25);
      const [cx2, cy2] = proj(3.3, 1.35, 6), [dx2, dy2] = proj(3.3, 1.35, 0.25);
      ctx.lineWidth = 2;
      ctx.strokeStyle = `rgba(226,36,43,${0.55 * presenca})`;
      ctx.beginPath(); ctx.moveTo(ax, ay); ctx.lineTo(bx, by); ctx.moveTo(cx2, cy2); ctx.lineTo(dx2, dy2); ctx.stroke();
      for (let i = 0; i < marcas.length; i++) {
        marcas[i] -= velocidade * dt * 0.5;
        if (marcas[i] < 0.2) marcas[i] += marcas.length * 0.42;
        const z = marcas[i];
        const [x1, y1] = proj(0, 1.35, z), [x2, y2] = proj(0, 1.35, z + 0.18);
        ctx.strokeStyle = `rgba(255,255,255,${0.32 * presenca * Math.min(1, 2.5 / z)})`;
        ctx.lineWidth = Math.max(0.6, 5 / z);
        ctx.beginPath(); ctx.moveTo(x1, y1); ctx.lineTo(x2, y2); ctx.stroke();
      }
      for (const r of rastros) {
        r.z -= velocidade * dt;
        if (r.z < 0.18) Object.assign(r, novoRastro(false));
        const esticar = r.len * (1 + velocidade * 0.11);
        const [x1, y1] = proj(r.x, r.y, r.z), [x2, y2] = proj(r.x, r.y, r.z + esticar);
        const a = presenca * Math.min(1, 1.8 / r.z) * 0.95;
        const g = ctx.createLinearGradient(x1, y1, x2, y2);
        const [cr, cg, cb] = r.cor;
        g.addColorStop(0, `rgba(${cr},${cg},${cb},${a})`);
        g.addColorStop(1, `rgba(${cr},${cg},${cb},0)`);
        ctx.strokeStyle = g;
        ctx.lineWidth = Math.min(7, Math.max(0.6, (r.w * 1.6) / r.z));
        ctx.lineCap = "round";
        ctx.beginPath(); ctx.moveTo(x1, y1); ctx.lineTo(x2, y2); ctx.stroke();
      }
    }

    // 2. Clarão da ignição.
    const clarao = Math.max(0, 1 - Math.abs(t - 1.28) / 0.2);
    if (clarao > 0) {
      const rg = ctx.createRadialGradient(W / 2, horizonte(), 0, W / 2, horizonte(), Math.max(W, H) * 0.7);
      rg.addColorStop(0, `rgba(255,255,255,${0.85 * clarao})`);
      rg.addColorStop(0.18, `rgba(255,120,110,${0.55 * clarao})`);
      rg.addColorStop(1, "rgba(226,36,43,0)");
      ctx.fillStyle = rg;
      ctx.fillRect(0, 0, W, H);
    }

    // 3. As partículas saem dos rastros e montam o logo (1,15 s a ~2,4 s).
    if (particulas && t >= 1.15) {
      if (!lancadas) {
        lancadas = true;
        const cabecas = rastros.map((r) => proj(r.x, r.y, Math.max(r.z, 0.3)));
        for (const p of particulas) {
          const [hx, hy] = cabecas[(Math.random() * cabecas.length) | 0];
          p.sx = p.px = hx + rnd(-40, 40);
          p.sy = p.py = hy + rnd(-20, 20);
        }
      }
      const some = 1 - suave((t - 2.2) / 0.45);
      if (some > 0.01) {
        for (const p of particulas) {
          const k = entraSai(Math.min(1, Math.max(0, (t - 1.15 - p.atraso) / 0.78)));
          const x = p.sx + (p.tx - p.sx) * k;
          const y = p.sy + (p.ty - p.sy) * k;
          const quente = 1 - k; // vermelho de rastro no começo, cor do logo no fim
          const r = Math.min(255, p.r * k + 255 * quente);
          const g = Math.min(255, p.g * k + 50 * quente);
          const b = Math.min(255, p.b * k + 55 * quente);
          if (k < 1 && k > 0) {
            ctx.strokeStyle = `rgba(${r | 0},${g | 0},${b | 0},${0.35 * some})`;
            ctx.lineWidth = 1;
            ctx.beginPath(); ctx.moveTo(p.px, p.py); ctx.lineTo(x, y); ctx.stroke();
          }
          ctx.fillStyle = `rgba(${r | 0},${g | 0},${b | 0},${(0.55 + 0.45 * k) * some})`;
          ctx.fillRect(x - 0.9, y - 0.9, 1.8, 1.8);
          p.px = x; p.py = y;
        }
      }
    }

    // 4. Faíscas subindo do logo depois que ele assume.
    if (particulas && t > 2.15) {
      for (const f of faiscas) {
        if (!f.ativa && Math.random() < 0.06) {
          const p = particulas[(Math.random() * particulas.length) | 0];
          Object.assign(f, { x: p.tx, y: p.ty, vy: rnd(14, 38), vx: rnd(-6, 6), vida: 1, ativa: true });
        }
        if (!f.ativa) continue;
        f.vida -= dt * rnd(0.5, 0.9);
        f.y -= f.vy * dt; f.x += f.vx * dt;
        if (f.vida <= 0) { f.ativa = false; continue; }
        ctx.fillStyle = `rgba(255,${90 + 120 * f.vida | 0},80,${0.8 * f.vida})`;
        ctx.fillRect(f.x - 1, f.y - 1, 2, 2);
      }
    }

    ctx.globalCompositeOperation = "source-over";
    requestAnimationFrame(quadro);
  };
  requestAnimationFrame(quadro);
}
// Qual abertura: "ignicao" (padrão), "caminhao", "velocimetro" ou "nenhuma". Guardada no próprio Launcher.
const ABERTURAS = [["ignicao", "Ignição"], ["caminhao", "Caminhão"], ["velocimetro", "Velocímetro"], ["nenhuma", "Desligada"]];
const aberturaEscolhida = () => localStorage.getItem("maxdev.abertura") ?? "ignicao";
const MOLDE_ABERTURA = document.getElementById("abertura")?.cloneNode(true);

function abertura(forcar) {
  let el = document.getElementById("abertura");
  if (!el && forcar && MOLDE_ABERTURA) {
    el = MOLDE_ABERTURA.cloneNode(true);
    document.body.prepend(el);
  }
  if (!el) return;
  const tipo = aberturaEscolhida();
  if (tipo === "nenhuma" || (!forcar && matchMedia("(prefers-reduced-motion: reduce)").matches)) { el.remove(); return; }
  el.classList.add({ velocimetro: "v-velocimetro", caminhao: "v-caminhao" }[tipo] ?? "v-ignicao");
  if (tipo !== "velocimetro" && tipo !== "caminhao") ignicao(el);
  // As marcas do mostrador, de -135° a +135°.
  const marcas = el.querySelector(".marcas");
  marcas.replaceChildren();
  for (let i = 0; i <= 12; i++) {
    const a = ((-135 + i * 22.5) * Math.PI) / 180;
    const r1 = i % 3 === 0 ? 70 : 76;
    const l = document.createElementNS("http://www.w3.org/2000/svg", "line");
    l.setAttribute("x1", 100 + r1 * Math.sin(a)); l.setAttribute("y1", 100 - r1 * Math.cos(a));
    l.setAttribute("x2", 100 + 82 * Math.sin(a)); l.setAttribute("y2", 100 - 82 * Math.cos(a));
    l.style.animationDelay = `${0.35 + i * 0.05}s`;
    if (i >= 10) l.style.stroke = "#e2242b";
    marcas.appendChild(l);
  }
  let foi = false;
  const sair = () => {
    if (foi) return;
    foi = true;
    el.classList.add("saindo");
    setTimeout(() => el.remove(), 470);
  };
  setTimeout(sair, { velocimetro: 2350, caminhao: 2800 }[tipo] ?? 3500);
  el.addEventListener("click", sair);
  setTimeout(() => window.addEventListener("keydown", sair, { once: true }), 100);
}
// Prévia com ?captura (fotos para o site): sem a abertura, sem a caixa da prévia, na tela e no estado pedidos.
const CAPTURA = previa ? new URLSearchParams(location.search) : null;
if (!CAPTURA?.has("captura")) abertura(false);
else document.getElementById("abertura")?.remove();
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

// ---------------------------------------------------------------- Modo administrador
// Só para o dono, com senha. A liberação vive no Rust (cada comando confere); aqui só a tela.
const ADR = [[1, "Explosivos"], [2, "Gases"], [4, "Líquidos inflamáveis"], [8, "Sólidos inflamáveis"], [16, "Tóxicos"], [32, "Corrosivos"]];
const HABILIDADES = [["longDist", "Longa distância"], ["heavy", "Carga pesada"], ["fragile", "Carga frágil"], ["urgent", "Entregas urgentes"], ["mechanical", "Direção econômica"]];
const TAMANHOS = { nenhuma: "Sem garagem", minuscula: "Minúscula (1 vaga)", pequena: "Pequena (3 vagas)", grande: "Grande (5 vagas)", desconhecido: "Tamanho desconhecido" };
const num = (n) => Number(n ?? 0).toLocaleString("pt-BR");
estado.adm = { liberado: false, carregando: false, perfis: null, caminho: null, resumo: null, erro: null, aviso: null, ocupado: false };

function textoFalhaAdm(e) {
  const s = String(e ?? "");
  if (s === "senhaErrada") return "Senha errada.";
  if (s.startsWith("travado:")) return `Muitas tentativas erradas. Espere ${s.split(":")[1]} segundos.`;
  if (s === "jogoAberto") return "Feche o ETS2/ATS primeiro: com o jogo aberto, ele gravaria o save por cima.";
  if (s === "saveDesconhecido") return "Esse save não existe mais. Recarregue a lista.";
  if (s === "binario") return "Esse save está em formato binário. Use g_save_format 2 no config.cfg do jogo, salve de novo e volte.";
  if (s.startsWith("invalido: ")) return s.slice(10);
  return s;
}

async function carregarAdmin() {
  const a = estado.adm;
  a.liberado = !!(await chamar("admin_estado").catch(() => false));
  if (a.liberado && !a.perfis) await carregarPerfisAdmin();
  if (estado.tela === "admin") desenhar();
}

async function carregarPerfisAdmin() {
  const a = estado.adm;
  a.carregando = true;
  try {
    a.perfis = (await chamar("admin_perfis")) ?? [];
    const todos = a.perfis.flatMap((p) => p.saves);
    if (!todos.some((s) => s.caminho === a.caminho)) a.caminho = a.perfis[0]?.saves[0]?.caminho ?? null;
    await carregarResumoAdmin();
  } catch (e) {
    if (String(e) === "bloqueado") a.liberado = false;
    a.erro = textoFalhaAdm(e);
  }
  a.carregando = false;
}

async function carregarResumoAdmin() {
  const a = estado.adm;
  a.resumo = null;
  if (!a.caminho) return;
  try {
    a.resumo = await chamar("admin_resumo", { caminho: a.caminho });
  } catch (e) {
    if (String(e) === "bloqueado") a.liberado = false;
    a.erro = textoFalhaAdm(e);
  }
}

async function aplicarAdmin(alteracao, feito) {
  const a = estado.adm;
  a.ocupado = true; a.erro = null; a.aviso = null;
  desenhar();
  try {
    a.resumo = await chamar("admin_aplicar", { caminho: a.caminho, alteracao });
    a.aviso = feito;
  } catch (e) {
    if (String(e) === "bloqueado") a.liberado = false;
    a.erro = textoFalhaAdm(e);
  }
  a.ocupado = false;
  desenhar();
}

function telaAdmin() {
  const a = estado.adm;
  const titulo = `<div class="titulo-tela"><h1>Administrador</h1><p>Ferramentas de teste do dono do MaxDevMod.</p></div>`;
  if (!a.liberado) {
    return `<section class="tela">${titulo}
      ${a.erro ? nota("erro", "Não entrou", esc(a.erro)) : ""}
      <article class="cartao adm-senha">
        <div class="cartao-topo"><h3>Área restrita</h3>${etiqueta("marca", "Senha")}</div>
        <p class="suave">Digite a senha de administrador para abrir as ferramentas.</p>
        <form id="adm-form" class="adm-linha" autocomplete="off">
          <input id="adm-senha" class="adm-campo" type="password" autocomplete="off" spellcheck="false" placeholder="Senha" ${a.ocupado ? "disabled" : ""} />
          <button type="submit" class="botao principal" ${a.ocupado ? "disabled" : ""}>${a.ocupado ? "Conferindo…" : "Entrar"}</button>
        </form>
      </article></section>`;
  }
  const perfis = a.perfis ?? [];
  const opcoes = perfis.map((p) => `<optgroup label="${esc(SIGLA[p.jogo] ?? p.jogo)} · ${esc(p.nome)}">${p.saves.map((s) =>
    `<option value="${esc(s.caminho)}" ${s.caminho === a.caminho ? "selected" : ""}>${esc(p.nome)} · ${esc(s.pasta)} · ${new Date(s.modificado * 1000).toLocaleString("pt-BR")}</option>`).join("")}</optgroup>`).join("");
  const r = a.resumo;
  const bloq = a.ocupado || !r ? "disabled" : "";
  const topo = `<section class="tela">${titulo}
    ${nota("aviso", "Feche o jogo antes de mudar", "Cada mudança grava direto no save escolhido (com backup em Documentos\\MaxDevMod-backups\\admin). Depois, abra o jogo e carregue esse mesmo save.")}
    ${a.erro ? nota("erro", "Não deu certo", esc(a.erro)) : ""}
    ${a.aviso ? nota("info", "Feito", esc(a.aviso)) : ""}
    <article class="cartao">
      <div class="cartao-topo"><h3>Save</h3><button type="button" class="botao" data-acao="admSair">Sair do modo administrador</button></div>
      ${perfis.length ? `<select id="adm-save" class="adm-campo largo">${opcoes}</select>` : `<p class="suave">${a.carregando ? "Procurando perfis…" : "Nenhum perfil com save encontrado."}</p>`}
      <div class="linha-botoes"><button type="button" class="botao" data-acao="admRecarregar">${ICONES.girar}Recarregar</button></div>
    </article>`;
  if (!r) return `${topo}${a.carregando ? `<p class="suave">Lendo o save…</p>` : ""}</section>`;
  const donas = r.garagens.filter((g) => g.status !== 0);
  const livres = r.garagens.filter((g) => g.status === 0);
  const hab = r.habilidades;
  return `${topo}
    <article class="cartao">
      <div class="cartao-topo"><h3>Perfil</h3></div>
      <dl class="dados">
        <div><dt>Dinheiro</dt><dd><b>${num(r.dinheiro)}</b></dd></div>
        <div><dt>Experiência</dt><dd>${num(r.xp)} XP · nível ≈ ${num(r.nivel)}</dd></div>
        <div><dt>Habilidades</dt><dd>${num(r.pontosGastos)} pontos usados · ≈ ${num(Math.max(0, r.pontosLivres))} livres</dd></div>
        <div><dt>Sede</dt><dd>${esc(r.sede ?? "nenhuma")}</dd></div>
      </dl>
    </article>
    <div class="grade">
      <article class="cartao">
        <div class="cartao-topo"><h3>Dinheiro</h3></div>
        <div class="adm-linha"><input id="adm-dinheiro" class="adm-campo" type="number" step="1000" value="100000" ${bloq} />
          <button type="button" class="botao principal" data-acao="admDinheiro" ${bloq}>Adicionar</button></div>
        <div class="linha-botoes">${[100000, 1000000, 10000000].map((v) => `<button type="button" class="botao" data-acao="admDinheiro" data-valor="${v}" ${bloq}>+ ${num(v)}</button>`).join("")}</div>
      </article>
      <article class="cartao">
        <div class="cartao-topo"><h3>Níveis e pontos de habilidade</h3></div>
        <p class="miudo">Cada nível dá 1 ponto de habilidade.</p>
        <div class="adm-linha"><input id="adm-niveis" class="adm-campo" type="number" min="1" max="1000" value="1" ${bloq} />
          <button type="button" class="botao principal" data-acao="admNiveis" ${bloq}>Adicionar níveis</button></div>
        <div class="adm-linha"><input id="adm-pontos" class="adm-campo" type="number" min="1" max="1000" value="1" ${bloq} />
          <button type="button" class="botao" data-acao="admPontos" ${bloq}>Adicionar pontos</button></div>
      </article>
    </div>
    <article class="cartao">
      <div class="cartao-topo"><h3>Habilidades</h3><button type="button" class="botao" data-acao="admTudo" ${bloq}>Liberar todas</button></div>
      <div class="ajustes">
        <div class="ajuste"><div><b>ADR (cargas perigosas)</b><small>Cada classe é um ponto.</small></div>
          <div class="adm-adr">${ADR.map(([bit, nome]) => `<label><input type="checkbox" data-adr="${bit}" ${hab.adr & bit ? "checked" : ""} ${bloq} /> ${nome}</label>`).join("")}</div></div>
        ${HABILIDADES.map(([k, nome]) => `<div class="ajuste"><div><b>${nome}</b></div>
          <select data-hab="${k}" ${bloq}>${[0, 1, 2, 3, 4, 5, 6].map((n) => `<option value="${n}" ${hab[k] === n ? "selected" : ""}>${n === 0 ? "Nenhum" : `Nível ${n}`}</option>`).join("")}</select></div>`).join("")}
      </div>
      <div class="linha-botoes"><button type="button" class="botao principal" data-acao="admHabilidades" ${bloq}>Salvar habilidades</button></div>
    </article>
    <article class="cartao">
      <div class="cartao-topo"><h3>Garagens</h3>${etiqueta("ok", `${donas.length} suas`)}</div>
      <dl class="dados">${donas.map((g) => `<div><dt>${esc(g.cidade)}</dt><dd>${esc(TAMANHOS[g.tamanho] ?? g.tamanho)}
        ${g.tamanho === "grande" ? "" : ` <button type="button" class="botao" data-acao="admMelhorar" data-cidade="${esc(g.cidade)}" ${bloq}>Melhorar</button>`}</dd></div>`).join("") || `<p class="suave">Nenhuma garagem ainda.</p>`}</dl>
      ${livres.length ? `<div class="adm-linha">
        <select id="adm-cidade" class="adm-campo" ${bloq}>${livres.map((g) => `<option value="${esc(g.cidade)}">${esc(g.cidade)}</option>`).join("")}</select>
        <select id="adm-tamanho" class="adm-campo" ${bloq}><option value="minuscula">Minúscula</option><option value="pequena">Pequena</option><option value="grande">Grande</option></select>
        <button type="button" class="botao principal" data-acao="admComprar" ${bloq}>Comprar garagem</button></div>` : ""}
      <p class="miudo">De graça: o dinheiro não muda. A primeira garagem vira a sede.</p>
    </article>
  </section>`;
}

function habilidadesDaTela() {
  const h = { adr: 0 };
  document.querySelectorAll("[data-adr]").forEach((c) => { if (c.checked) h.adr |= Number(c.dataset.adr); });
  document.querySelectorAll("[data-hab]").forEach((s) => { h[s.dataset.hab] = Number(s.value); });
  return h;
}

document.addEventListener("submit", async (ev) => {
  if (ev.target.id !== "adm-form") return;
  ev.preventDefault();
  const campo = document.getElementById("adm-senha");
  const senha = campo.value;
  campo.value = "";
  if (!senha) return;
  const a = estado.adm;
  a.ocupado = true; a.erro = null;
  desenhar();
  try {
    await chamar("admin_entrar", { senha });
    a.liberado = true;
    a.perfis = null;
    await carregarPerfisAdmin();
  } catch (e) {
    a.erro = textoFalhaAdm(e);
  }
  a.ocupado = false;
  desenhar();
});

document.addEventListener("change", async (ev) => {
  if (ev.target.id !== "adm-save") return;
  estado.adm.caminho = ev.target.value;
  estado.adm.erro = null; estado.adm.aviso = null;
  await carregarResumoAdmin();
  desenhar();
});

document.addEventListener("click", async (ev) => {
  const alvo = ev.target.closest("button");
  if (!alvo || alvo.disabled || !alvo.dataset.acao?.startsWith("adm")) return;
  const a = estado.adm;
  const valor = (id) => Number(document.getElementById(id)?.value);
  switch (alvo.dataset.acao) {
    case "admSair":
      await chamar("admin_sair").catch(() => {});
      estado.adm = { ...estado.adm, liberado: false, perfis: null, resumo: null, erro: null, aviso: null };
      desenhar();
      break;
    case "admRecarregar":
      a.erro = null; a.aviso = null; a.perfis = null;
      desenhar();
      await carregarPerfisAdmin();
      desenhar();
      break;
    case "admDinheiro": {
      const v = alvo.dataset.valor ? Number(alvo.dataset.valor) : valor("adm-dinheiro");
      if (!Number.isFinite(v) || v === 0) return;
      aplicarAdmin({ tipo: "dinheiro", valor: Math.trunc(v) }, `${num(v)} adicionados ao saldo.`);
      break;
    }
    case "admNiveis":
    case "admPontos": {
      const v = valor(alvo.dataset.acao === "admNiveis" ? "adm-niveis" : "adm-pontos");
      if (!(v >= 1 && v <= 1000)) { a.erro = "Escolha de 1 a 1000."; desenhar(); return; }
      aplicarAdmin({ tipo: "niveis", quantidade: Math.trunc(v) }, alvo.dataset.acao === "admNiveis" ? `${v} nível(is) a mais.` : `${v} ponto(s) de habilidade a mais.`);
      break;
    }
    case "admTudo":
      aplicarAdmin({ tipo: "habilidades", habilidades: { adr: 63, longDist: 6, heavy: 6, fragile: 6, urgent: 6, mechanical: 6 } }, "Todas as habilidades liberadas no máximo.");
      break;
    case "admHabilidades":
      aplicarAdmin({ tipo: "habilidades", habilidades: habilidadesDaTela() }, "Habilidades salvas.");
      break;
    case "admComprar": {
      const cidade = document.getElementById("adm-cidade")?.value;
      const tamanho = document.getElementById("adm-tamanho")?.value;
      if (cidade) aplicarAdmin({ tipo: "comprarGaragem", cidade, tamanho }, `Garagem em ${cidade} comprada.`);
      break;
    }
    case "admMelhorar":
      aplicarAdmin({ tipo: "melhorarGaragem", cidade: alvo.dataset.cidade }, `Garagem em ${alvo.dataset.cidade} melhorada.`);
      break;
  }
});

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
  ["wt", "Tatuado"], ["wm", "Madame"], ["wc", "Fazendeiro"], ["wh", "Pistoleiro"], null, ["wo", "Engenheira"], ["wx", "MaxDevMod"],
];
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
    <article class="cartao">
      <div class="cartao-topo"><h3>O que fazer a pé</h3></div>
      ${recursos}
    </article>
  </section>`;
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

const TELAS = { admin: telaAdmin, visao: telaVisao, instalacao: telaInstalacao, atualizacoes: telaAtualizacoes, contas: telaContas, multimidia: telaMultimidia, controles: telaControles, reparar: telaReparar, historico: telaHistorico, config: telaConfig, desinstalar: telaDesinstalar, tela: telaTela, mapas: telaMapas, personagem: telaPersonagem, celular: telaCelular };

let desenho = 0;
async function desenhar() {
  const meu = ++desenho;
  const main = document.getElementById("conteudo");
  let html;
  if (estado.carregando) html = telaCarregando();
  else if (estado.erro && estado.tela !== "config" && estado.tela !== "historico") html = telaErro();
  else html = await TELAS[estado.tela]();
  if (meu !== desenho) return;
  // A entrada animada só quando a tela muda; redesenhos da mesma tela (progresso) não piscam.
  main.classList.toggle("parado", main.dataset.tela === estado.tela && !estado.carregando);
  main.dataset.tela = estado.carregando ? "" : estado.tela;
  main.innerHTML = html;
  // A política de segurança não deixa estilo no HTML; a largura da barra é posta aqui.
  main.querySelectorAll("[data-p]").forEach((el) => el.style.setProperty("--p", el.dataset.p));
}

// ---------------- ações ----------------

async function escolher() {
  estado.aviso = null;
  try {
    const jogo = await chamar("escolher_pasta");
    if (jogo && ![...estado.situacao.jogos, ...estado.escolhidos].some((j) => j.pasta === jogo.pasta)) {
      estado.escolhidos.push(jogo);
    }
  } catch (e) {
    if (String(e) === "naoEhOJogo") {
      estado.aviso = "naoEhOJogo";
      estado.tela = "instalacao";
      marcarMenu();
    }
  }
  desenhar();
}

const comoFalha = (e) => (e && typeof e === "object" && e.codigo ? e : { codigo: String(e), detalhe: "" });

async function procurar() {
  Object.assign(estado.atu, { fase: "procurando", falha: null, oferta: null });
  desenhar();
  try {
    const r = await chamar("procurar_atualizacao");
    if (r.tipo === "disponivel") {
      estado.atu.oferta = r;
      estado.atu.fase = "disponivel";
    } else {
      estado.atu.fase = "emDia";
    }
  } catch (e) {
    Object.assign(estado.atu, { fase: "erro", falha: comoFalha(e) });
  }
  marcarNovidade();
  desenhar();
}

async function instalar() {
  Object.assign(estado.atu, { fase: "instalando", falha: null, cancelando: false, progresso: { etapa: 3, feitos: 0, total: estado.atu.oferta.tamanho } });
  desenhar();
  try {
    await chamar("instalar_atualizacao");
    estado.atu.fase = "concluido";
  } catch (e) {
    Object.assign(estado.atu, { fase: "erro", falha: comoFalha(e) });
  }
  estado.atu.cancelando = false;
  marcarNovidade();
  // A versão instalada (ou uma transação interrompida) mudou: lê o PC de novo, sem sair desta tela.
  try {
    estado.situacao = await chamar("situacao");
  } catch {}
  desenhar();
}

async function restaurar() {
  estado.restaurando = true;
  estado.falhaRestauracao = null;
  desenhar();
  try {
    await chamar("restaurar_versao_anterior");
  } catch (e) {
    estado.falhaRestauracao = comoFalha(e);
  }
  estado.restaurando = false;
  carregar();
}

/// Um ponto vermelho em "Atualizações" quando há versão nova esperando.
function marcarNovidade() {
  const botao = document.querySelector('#menu button[data-tela="atualizacoes"]');
  botao?.classList.toggle("novidade", ["disponivel", "confirmar"].includes(estado.atu.fase));
}

function marcarMenu() {
  document.querySelectorAll("#menu button").forEach((b) => b.classList.toggle("ativo", b.dataset.tela === estado.tela));
}

document.addEventListener("click", async (ev) => {
  const alvo = ev.target.closest("button");
  if (!alvo || alvo.disabled) return;
  if (alvo.dataset.tela) {
    estado.tela = alvo.dataset.tela;
    estado.aviso = null;
    // Contas e papéis são lidos de novo a cada visita (podem ter mudado no app).
    if (estado.tela === "contas") { estado.contas = null; estado.contaErro = null; estado.contaSair = null; carregarContas(); }
    if (estado.tela === "multimidia") { estado.papeis = null; estado.papelAviso = null; estado.papelRemover = null; carregarPapeis(); }
    if (estado.tela === "desinstalar" && !["apagando", "admin", "fim"].includes(estado.des.fase)) carregarPlanoDesinstalar();
    if (estado.tela === "admin") { estado.adm.erro = null; estado.adm.aviso = null; carregarAdmin(); }
    if (["tela", "mapas", "personagem", "celular"].includes(estado.tela)) { estado.motorAviso = null; carregarMotor(); }
    if (estado.tela === "instalacao") { estado.noJogo = { fase: "parado", relatorio: null, erro: null }; carregarSetup(); }
    if (estado.tela === "controles" && !mudou()) { estado.cfgEdit = null; estado.cfgAviso = null; estado.escutando = null; carregarConfigApp(); }
    marcarMenu();
    await desenhar();
    document.getElementById("conteudo").scrollTop = 0;
  } else if (alvo.dataset.link) {
    if (!previa) chamar("abrir_link", { url: alvo.dataset.link }).catch(() => {});
  } else if (alvo.dataset.janela && !previa) {
    const janela = tauri.window.getCurrentWindow();
    ({ minimizar: () => janela.minimize(), maximizar: () => janela.toggleMaximize(), fechar: () => janela.close() })[alvo.dataset.janela]();
  } else if (alvo.dataset.acao === "recarregar") {
    carregar();
  } else if (alvo.dataset.acao === "escolher") {
    escolher();
  } else if (alvo.dataset.acao === "registros") {
    chamar("abrir_registros").catch(() => {});
  } else if (alvo.dataset.acao === "procurar") {
    procurar();
  } else if (alvo.dataset.acao === "pedirInstalar") {
    estado.atu.fase = "confirmar";
    desenhar();
  } else if (alvo.dataset.acao === "naoAgora") {
    estado.atu.fase = "disponivel";
    desenhar();
  } else if (alvo.dataset.acao === "instalar") {
    instalar();
  } else if (alvo.dataset.acao === "cancelar") {
    estado.atu.cancelando = true;
    desenhar();
    chamar("cancelar_atualizacao").catch(() => {});
  } else if (alvo.dataset.acao === "desConfirmar") {
    estado.des.fase = "confirmar";
    desenhar();
  } else if (alvo.dataset.acao === "desCancelar") {
    estado.des.fase = "lista";
    desenhar();
  } else if (alvo.dataset.acao === "desApagar") {
    desinstalarTudo(false);
  } else if (alvo.dataset.acao === "desAdmin") {
    desinstalarTudo(true);
  } else if (alvo.dataset.acao === "desFim") {
    estado.des.fase = "fim";
    desenhar();
  } else if (alvo.dataset.acao === "desRecomecar") {
    estado.des.relatorio = null;
    carregarPlanoDesinstalar();
  } else if (alvo.dataset.acao === "desSair") {
    if (previa) carregarPlanoDesinstalar();
    else chamar("sair_apos_desinstalar").catch(() => {});
  } else if (alvo.dataset.acao === "restaurar") {
    restaurar();
  } else if (alvo.dataset.acao === "abertura") {
    localStorage.setItem("maxdev.abertura", alvo.dataset.valor);
    desenhar();
  } else if (alvo.dataset.acao === "verAbertura") {
    abertura(true);
  } else if (alvo.dataset.acao === "escutar") {
    if (estado.cfgAppAberto) return;
    estado.escutando = estado.escutando === alvo.dataset.caminho ? null : alvo.dataset.caminho;
    modificador = null;
    desenhar();
  } else if (alvo.dataset.acao === "modo") {
    estado.cfgEdit.interaction.mode = alvo.dataset.valor;
    estado.cfgAviso = null;
    desenhar();
  } else if (alvo.dataset.acao === "desfazerConfig") {
    estado.cfgEdit = copia(estado.cfg);
    estado.cfgAviso = null;
    desenhar();
  } else if (alvo.dataset.acao === "salvarConfig") {
    try {
      const salvo = await chamar("salvar_config_app", { mudancas: estado.cfgEdit });
      estado.cfg = salvo;
      estado.cfgEdit = copia(salvo);
      estado.cfgAviso = { ok: true };
    } catch (e) {
      estado.cfgAviso = { erro: String(e) };
      if (String(e) === "appAberto") estado.cfgAppAberto = true;
    }
    desenhar();
  } else if (alvo.dataset.acao === "entrar") {
    estado.contaErro = null;
    try {
      await chamar("entrar_conta", { servico: alvo.dataset.servico });
    } catch (e) {
      estado.contaErro = String(e);
    }
    desenhar();
  } else if (alvo.dataset.acao === "sair") {
    estado.contaSair = alvo.dataset.servico;
    desenhar();
  } else if (alvo.dataset.acao === "naoSair") {
    estado.contaSair = null;
    desenhar();
  } else if (alvo.dataset.acao === "confirmarSair") {
    estado.contaSair = null;
    estado.contaErro = null;
    try {
      await chamar("sair_conta", { servico: alvo.dataset.servico });
    } catch (e) {
      estado.contaErro = String(e);
    }
    carregarContas();
  } else if (alvo.dataset.acao === "recarregarContas") {
    estado.contaErro = null;
    estado.situacao = await chamar("situacao").catch(() => estado.situacao);
    carregarContas();
  } else if (alvo.dataset.acao === "irAtualizacoes") {
    estado.tela = "atualizacoes";
    marcarMenu();
    desenhar();
  } else if (alvo.dataset.acao === "adicionarPapel") {
    try {
      const r = await chamar("adicionar_papeis");
      if (r) estado.papelAviso = r;
    } catch (e) {
      estado.papelAviso = { erro: String(e) };
    }
    carregarPapeis();
  } else if (alvo.dataset.acao === "usarPapel") {
    estado.papelAviso = null;
    try {
      await chamar("escolher_papel", { id: alvo.dataset.id || null });
    } catch (e) {
      estado.papelAviso = { erro: String(e) };
    }
    carregarPapeis();
  } else if (alvo.dataset.acao === "removerPapel") {
    estado.papelRemover = alvo.dataset.id;
    desenhar();
  } else if (alvo.dataset.acao === "naoRemover") {
    estado.papelRemover = null;
    desenhar();
  } else if (alvo.dataset.acao === "confirmarRemover") {
    estado.papelRemover = null;
    estado.papelAviso = null;
    try {
      await chamar("remover_papel", { id: alvo.dataset.id });
    } catch (e) {
      estado.papelAviso = { erro: String(e) };
    }
    carregarPapeis();
  } else if (alvo.dataset.acao === "jogar") {
    alvo.disabled = true;
    estado.falhaJogar = false;
    try {
      await chamar("jogar", { jogo: alvo.dataset.jogo });
      setTimeout(() => { if (estado.tela === "visao") carregar(); }, 15000);
    } catch {
      estado.falhaJogar = true;
      desenhar();
    }
    setTimeout(() => (alvo.disabled = false), 4000);
  } else if (alvo.dataset.acao === "ligarMotor") {
    alvo.disabled = true;
    estado.motorAviso = null;
    try {
      await chamar("ligar_motor");
    } catch (e) {
      estado.motorAviso = String(e);
    }
    try { estado.situacao = await chamar("situacao"); } catch {}
    await carregarMotor();
    desenhar();
  } else if (["split", "resolucao", "faixa"].includes(alvo.dataset.acao)) {
    const campo = { split: "split", resolucao: "resolution", faixa: "truckStrip" }[alvo.dataset.acao];
    mudarCfg((c) => { c.screen[campo] = alvo.dataset.valor; });
  } else if (alvo.dataset.acao === "pessoa") {
    mudarCfg((c) => { c.character.person = Number(alvo.dataset.valor); });
  } else if (alvo.dataset.acao === "mapasDeNovo") {
    alvo.disabled = true;
    await chamar("prepare_maps_again").catch(() => {});
  } else if (alvo.dataset.acao === "instalarJogo" || alvo.dataset.acao === "instalarJogoAdmin") {
    instalarNoJogo(alvo.dataset.dir, alvo.dataset.acao === "instalarJogoAdmin");
  } else if (alvo.dataset.acao === "abrir") {
    alvo.disabled = true;
    try {
      await chamar("abrir_maxdevmod");
    } catch {
      estado.erro = null;
    }
    setTimeout(() => (alvo.disabled = false), 2500);
  }
});

if (previa) {
  const caixa = document.getElementById("previa");
  const sel = document.getElementById("previa-estado");
  sel.innerHTML = Object.keys(SIMULADOS).map((k) => `<option>${esc(k)}</option>`).join("");
  sel.addEventListener("change", () => { estado.escolhidos = []; estado.atu = { fase: "parado", oferta: null, progresso: null, falha: null, cancelando: false }; estado.falhaRestauracao = null; marcarNovidade(); carregar(); });
  if (CAPTURA.has("estado")) sel.value = CAPTURA.get("estado");
  if (CAPTURA.has("conectado")) Object.assign(previaMotor, { gameConnected: true, screenDrawing: true, framesPerSecond: 60, westplayOpen: true });
  if (CAPTURA.has("tela")) { estado.tela = CAPTURA.get("tela"); marcarMenu(); }
  caixa.hidden = CAPTURA.has("captura");
}

// O aviso de versão nova também aparece na Visão geral.
function novidade() {
  if (!["disponivel", "confirmar"].includes(estado.atu.fase) || !estado.atu.oferta) return "";
  return `<div class="nota novidade-nota">${ICONES.info}<div><strong>MaxDevMod ${esc(estado.atu.oferta.versao)} disponível</strong>
    <p>Uma versão nova foi publicada. Instale quando quiser.</p></div>
    <button type="button" class="botao principal" data-acao="irAtualizacoes">Ver novidades</button></div>`;
}

document.addEventListener("change", (ev) => {
  const campo = ev.target;
  if (!campo.dataset?.cfg || !estado.cfgEdit) return;
  const valor = campo.type === "checkbox" ? campo.checked : campo.dataset.numero ? Number(campo.value) : campo.value;
  gravar(estado.cfgEdit, campo.dataset.cfg, valor);
  estado.cfgAviso = null;
  desenhar();
});

document.addEventListener("change", async (ev) => {
  const campo = ev.target;
  if (campo.dataset?.cfgMotor) {
    mudarCfg((c) => gravar(c, campo.dataset.cfgMotor, campo.checked));
  } else if (campo.id === "westplay-aberto") {
    campo.disabled = true;
    await chamar("set_westplay_open", { open: campo.checked }).catch(() => {});
  } else if (campo.dataset?.acaoSelect === "gpu") {
    mudarCfg((c) => { c.graphics = { ...(c.graphics ?? {}), gpu: campo.value || null }; });
  } else if (campo.id === "sensibilidade") {
    mudarCfg((c) => { c.character.sensitivity = Number(campo.value); });
  }
});

document.addEventListener("input", (ev) => {
  if (ev.target.id !== "sensibilidade") return;
  const valor = document.getElementById("sensibilidade-valor");
  if (valor) valor.textContent = ev.target.value;
});

document.addEventListener("change", async (ev) => {
  if (ev.target.id !== "avisar-versao") return;
  estado.preferencias = { ...estado.preferencias, avisarVersaoNova: ev.target.checked };
  await chamar("salvar_preferencias", { preferencias: estado.preferencias }).catch(() => {});
  if (!CAPTURA?.has("captura")) agendarAviso();
});

(async () => {
  estado.preferencias = (await chamar("preferencias").catch(() => null)) ?? estado.preferencias;
  await carregar();
  if (!CAPTURA?.has("captura")) agendarAviso();
})();

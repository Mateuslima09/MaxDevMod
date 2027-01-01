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
  launcher: "0.4.4",
  app: { pasta: "%USERPROFILE%\\AppData\\Local\\MaxDevMod", versao: "2.5.3", temPlugin: true },
  appLegado: null, jogos: [jogoEts2, jogoAts], jogoAberto: null, versoesTestadas: "1.61.*",
  transacaoPendente: null, temChave: true, launcherInstalado: true, appAberto: false, motor: "launcher",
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
    case "sala_situacao":
      return { fase: "naSala", pessoas: [{ nome: "Tr Pereira", metros: 12, aPe: true }, { nome: "MarcosAP", metros: 2350, aPe: false }, { nome: "Novato", metros: null, aPe: false }], emOutroServidor: ["Zé do Truck"] };
    case "ajustes_situacao": {
      const quando = Math.floor(Date.now() / 1000) - 600;
      return { pasta: "%USERPROFILE%\\Documents\\MaxDevMod Configurações", jogoAberto: !!escolhido.jogoAberto, arquivos: [
        { nome: "MaxDevMod-Configuracoes-Automatico.json", quando, launcher: "0.5.6", automatico: true, novo: CAPTURA.has("oferta") },
        { nome: "MaxDevMod-Configuracoes.json", quando: quando - 86400, launcher: "0.5.6", automatico: false, novo: false },
      ] };
    }
    case "ajustes_salvar":
      return "MaxDevMod-Configuracoes-2.json";
    case "ajustes_trazer":
      return "MaxDevMod-Configuracoes.json";
    case "ajustes_recuperar":
    case "ajustes_ignorar":
    case "ajustes_abrir_pasta":
      return null;
    case "sala_procurar":
      return null;
    case "convoy_tamanho":
      return 128;
    case "definir_convoy_tamanho":
      return args.tamanho;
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
    case "sensor_re":
      return [{ jogo: "ETS2", desligado: true, fechamentos: 3 }];
    case "reativar_sensor_re":
      return ["ETS2"];
    case "gerar_diagnostico":
      await new Promise((r) => setTimeout(r, 900));
      return {
        path: "C:\\Users\\Voce\\Documents\\MaxDevMod\\logs\\MaxDevMod-Diagnostico-1780000000.txt",
        summary: "",
        issues: escolhido.jogoAberto ? [] : ["ETS2: o game.log.txt nao mostra 'loading maxdevmod' — o jogo pode nao ter carregado a DLL."],
      };
    case "procurar_atualizacao":
      if (!escolhido.temChave) throw { codigo: "semChave", detalhe: "sem chave pública" };
      return {
        tipo: "disponivel", versao: "0.4.2", canal: "estavel", data: "2026-12-10", tamanho: 31_457_280, jogosTestados: "1.62.*",
        mudancas: { launcher: true, plugin: true, telas: 12, outros: 1 },
        notas: "- O Launcher se atualiza sozinho\n- Correções na Tela Flutuante\n- HUD de câmbio mais leve",
      };
    case "instalar_atualizacao":
      return simularInstalacao(escolhido.falhaSimulada);
    case "cancelar_atualizacao":
      previaCancelar = true;
      return null;
    case "reiniciar_launcher":
      location.reload();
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
    case "admin_estado":
      return previaAdmin.liberado || !previaAdmin.senha.pedeSenha;
    case "admin_entrar":
      if (args.senha !== "previa") throw "senhaErrada";
      previaAdmin.liberado = true;
      return null;
    case "admin_sair":
      previaAdmin.liberado = false;
      return null;
    case "admin_senha_situacao":
      return previaAdmin.senha;
    case "admin_pedir_senha":
      previaAdmin.senha = { ...previaAdmin.senha, pedeSenha: args.pedir };
      return previaAdmin.senha;
    case "admin_redefinir_senha":
      previaAdmin.senha = { ...previaAdmin.senha, senhaPropria: true };
      return previaAdmin.senha;
    case "admin_voltar_senha_original":
      previaAdmin.senha = { ...previaAdmin.senha, senhaPropria: false };
      return previaAdmin.senha;
    case "admin_perfis":
      return [];
    case "admin_sondas":
      if (!previaAdmin.liberado && previaAdmin.senha.pedeSenha) throw "bloqueado";
      previaConfig.probes = args.valor >>> 0;
      return previaConfig.probes;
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
    case "escutar_botao":
      await new Promise((r) => setTimeout(r, 1500));
      return { button: 16777220, device: 203702381, nome: "Botão 5", aparelho: "Logitech G29 Driving Force Racing Wheel USB" };
    case "nome_botao":
      return { button: args.button, device: args.device, nome: "Botão 5", aparelho: "Logitech G29 Driving Force Racing Wheel USB" };
    case "preferencias":
      return previaPreferencias;
    case "salvar_preferencias":
      previaPreferencias = args.preferencias;
      return null;
    case "boas_vindas":
      // Na prévia aparece sempre (para revisar); `?semboasvindas` tira.
      return !new URLSearchParams(location.search).has("semboasvindas");
    case "boas_vindas_vista":
      return null;
    default:
      return null;
  }
}

let previaDesinstalado = false;
// Modo administrador na prévia: já liberado com ?admin na URL; senão, a senha "previa" (só na prévia, sem Rust).
const previaAdmin = { liberado: new URLSearchParams(location.search).has("admin"), senha: { pedeSenha: true, senhaPropria: false } };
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
  // O caminhão no jogo, para a tela Som da cabine: um Scania S com as caixas de fábrica.
  cab: {
    truckId: "vehicle.scania.s_2016", truckName: "Scania S", head: [-0.52, 1.18, -0.02], known: true, placing: false, placed: null,
    own: [
      { kind: "mid", at: [-1.06, 0.46, -0.62], level: 0 }, { kind: "mid", at: [0.99, 0.46, -0.62], level: 0 },
      { kind: "tweeter", at: [-1.03, 1.23, -0.99], level: 0 }, { kind: "tweeter", at: [0.98, 1.23, -0.99], level: 0 },
      { kind: "bass", at: [-0.52, 2.18, -0.32], level: 0 },
    ],
  },
};
let previaCfgMotor = {
  screen: { truckStrip: "off", split: "off", resolution: "gameDefault", keepScreenOn: false }, graphics: { gpu: null },
  character: { enabled: true, sensitivity: 20, key: 119, cameraKey: 86, gestureKey: 71, person: 6, hints: true, hintsKey: 0, papers: true, coupling: true, refuel: true, payAttendant: true,
    seats: true, seatBubble: true, seatKey: 69, bed: true, bedBack: 55, passengerDoor: true, seatsWhileMoving: false },
  launchWithGame: true, look: { wallpaper: null, iconSet: null },
  cabSpeakers: { layouts: { "volvo.fh16_2012": [{ kind: "mid", at: [-1, 0.5, -0.6], level: 0 }, { kind: "bass", at: [0, 1.8, 0.4], level: 0 }] } },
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
let previaPreferencias = { avisarVersaoNova: true, atualizarSozinho: true };
let previaConfig = {
  launchWithGame: true,
  interaction: { key: 164, mode: "hold", sensitivity: 1.0 },
  keybinds: {
    volumeUp: { key: 51, withInteractionKey: true }, volumeDown: { key: 49, withInteractionKey: true },
    playPause: { key: 50, withInteractionKey: true }, phone: { key: 52, withInteractionKey: true, pad: { button: 16777220, device: 203702381 } },
    character: { key: 53, withInteractionKey: true }, hints: { key: 54, withInteractionKey: true },
    roughRoad: { key: 55, withInteractionKey: true }, backpack: { key: 73, withInteractionKey: false }, needs: { key: 56, withInteractionKey: true }, shop: { key: 69, withInteractionKey: true }, pump: { key: 66, withInteractionKey: true }, hotel: { key: 72, withInteractionKey: true },
    quick1: { key: 98, withInteractionKey: false }, quick2: { key: 99, withInteractionKey: false }, quick3: { key: 100, withInteractionKey: false }, quick4: { key: 101, withInteractionKey: false },
  },
  character: { enabled: true, key: 119, cameraKey: 86, gestureKey: 71, hints: true, seats: true, seatKey: 69, seatBubble: true, bed: true, passengerDoor: true, seatsWhileMoving: false },
  voice: { pushToTalk: false, key: 20, pad: null },
  multiplayer: { enabled: false, voiceVolume: 100, voiceCard: true, nameTags: true, nearest: 10, room: "", roomPassword: "" },
  cursorSize: "small", brakeFade: true, brakeSmoke: true, brakeHud: true, policeInspection: true, rainDropsDryS: 0, gearHud: { enabled: true }, suspensionAuto: true, needs: { drunk: true },
  hintsItems: { getOut: true, screen: true, phone: true, character: true, backpack: true, hideBar: true, camera: true, place: "bottom", size: 0 },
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
  appAusente: ["Esta cópia do Launcher não se atualiza", "Só o Launcher instalado pelo instalador oficial se atualiza sozinho. Baixe o instalador em maxdevmod.com.br."],
  jogoAberto: ["Feche o jogo primeiro", "O ETS2 ou o ATS está aberto e usa os arquivos do Launcher. Nada foi alterado; feche o jogo e tente de novo."],
  espacoInsuficiente: ["Pouco espaço em disco", "A atualização parou antes de mexer em qualquer coisa. Libere espaço e tente de novo."],
  tamanhoErrado: ["O download chegou com tamanho diferente", "O pacote foi descartado e nada foi instalado. Tente de novo."],
  hashIncorreto: ["O download não confere com o publicado", "O pacote foi descartado (SHA-256 diferente) e nada foi instalado. Tente de novo."],
  pacoteInvalido: ["Pacote danificado", "O pacote foi descartado e nada foi instalado. Tente de novo."],
  arquivoInesperado: ["Pacote recusado", "Ele tinha um arquivo fora do manifesto. Por segurança, nada foi instalado."],
  arquivoFaltando: ["Pacote incompleto", "Faltava um arquivo do manifesto. Nada foi instalado."],
  arquivoEmUso: ["Um arquivo do Launcher está em uso", "Outro programa está com ele aberto (o MaxDevMod antigo, um antivírus). Nada foi alterado; feche-o e tente de novo."],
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
  desativado: ["aviso", "Plugin desativado"],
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


// MaxDevMod Launcher — Navegação: tabela de telas, desenhar, botões, prévia e início.
// Parte de ui/js, carregada em ordem pelo index.html (escopo global comum com as outras partes).

"use strict";

const TELAS = { admin: telaAdmin, visao: telaVisao, instalacao: telaInstalacao, atualizacoes: telaAtualizacoes, contas: telaContas, multimidia: telaMultimidia, controles: telaControles, multijogador: (...a) => telaMultijogador(...a), reparar: telaReparar, historico: telaHistorico, config: telaConfig, desinstalar: telaDesinstalar, tela: telaTela, mapas: telaMapas, personagem: telaPersonagem, celular: telaCelular };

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
  // Num redesenho da mesma tela (o motor redesenha Mapas a cada segundo) o que está sob o mouse nasce de novo: sem
  // transições nesse quadro, o card não anima de novo como se fosse clicado (dono 2026-12-01: "fica clicando sozinho").
  const mesmaTela = main.classList.contains("parado");
  if (mesmaTela) main.classList.add("sem-transicao");
  main.innerHTML = html;
  if (mesmaTela) requestAnimationFrame(() => requestAnimationFrame(() => { if (meu === desenho) main.classList.remove("sem-transicao"); }));
  // A política de segurança não deixa estilo no HTML; a largura da barra é posta aqui.
  main.querySelectorAll("[data-p]").forEach((el) => el.style.setProperty("--p", el.dataset.p));
  main.querySelectorAll("[data-cor]").forEach((el) => { el.style.background = el.dataset.cor; });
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

async function instalar(automatica = false) {
  Object.assign(estado.atu, { fase: "instalando", automatica, falhaAuto: null, falha: null, cancelando: false, progresso: { etapa: 3, feitos: 0, total: estado.atu.oferta.tamanho } });
  desenhar();
  try {
    await chamar("instalar_atualizacao");
    estado.atu.fase = "concluido";
  } catch (e) {
    const falha = comoFalha(e);
    // Na automática, o que só pede para tentar depois (jogo ou arquivo em uso) volta a ser a oferta, sem tela de erro.
    if (automatica && (falha.codigo === "jogoAberto" || falha.codigo === "arquivoEmUso")) {
      Object.assign(estado.atu, { fase: "disponivel", falhaAuto: falha });
    } else {
      Object.assign(estado.atu, { fase: "erro", falha });
    }
  }
  if (automatica && estado.atu.fase === "concluido" && !previa) tauri.window.getCurrentWindow().requestUserAttention(2).catch(() => {});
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
  // Com o menu rolado, traz o item ativo para a vista (ex.: ao abrir uma tela por atalho).
  document.querySelector("#menu button.ativo")?.scrollIntoView({ block: "nearest" });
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
    if (["controles", "multijogador"].includes(estado.tela) && !mudou()) { estado.cfgEdit = null; estado.cfgAviso = null; estado.escutando = null; carregarConfigApp(); }
    if (estado.tela === "multijogador") carregarConvoy();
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
  } else if (alvo.dataset.acao === "diagnostico") {
    gerarDiagnostico();
  } else if (alvo.dataset.acao === "reativarSensor") {
    estado.sensorRe = { ...(estado.sensorRe ?? {}), reativando: true, feito: null, erro: null };
    desenhar();
    chamar("reativar_sensor_re")
      .then((feito) => chamar("sensor_re").then((jogos) => { estado.sensorRe = { jogos, feito }; }))
      .catch((e) => { estado.sensorRe = { ...(estado.sensorRe ?? {}), reativando: false, erro: String(e) }; })
      .finally(() => desenhar());
  } else if (alvo.dataset.acao === "registros") {
    chamar("abrir_registros").catch(() => {});
  } else if (alvo.dataset.acao === "procurar") {
    procurar();
  } else if (alvo.dataset.acao === "pedirInstalar") {
    estado.atu.fase = "confirmar";
    desenhar();
  } else if (alvo.dataset.acao === "reiniciar") {
    alvo.disabled = true;
    chamar("reiniciar_launcher").catch((e) => { alvo.disabled = false; Object.assign(estado.atu, { fase: "erro", falha: comoFalha(e) }); desenhar(); });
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
    levarAberturaParaTela(alvo.dataset.valor);
    desenhar();
  } else if (alvo.dataset.acao === "verAbertura") {
    abertura(true);
  } else if (alvo.dataset.acao === "verBoasVindas") {
    boasVindas(true);
  } else if (alvo.dataset.acao === "escutar") {
    if (estado.cfgAppAberto) return;
    if (estado.escutandoBotao) pararEscutaBotao();
    estado.escutando = estado.escutando === alvo.dataset.caminho ? null : alvo.dataset.caminho;
    modificador = null;
    desenhar();
  } else if (alvo.dataset.acao === "escutarBotao") {
    if (estado.cfgAppAberto) return;
    escutarBotao(alvo.dataset.atalho);
  } else if (alvo.dataset.acao === "tirarBotao") {
    if (estado.cfgAppAberto) return;
    if (alvo.dataset.atalho === "voz") estado.cfgEdit.voice.pad = null;
    else delete estado.cfgEdit.keybinds[alvo.dataset.atalho].pad;
    estado.cfgAviso = null;
    desenhar();
  } else if (alvo.dataset.acao === "pluginNoJogo") {
    const ativo = alvo.dataset.valor === "sim";
    estado.pluginAviso = null;
    try {
      estado.situacao = await chamar("alternar_plugin_jogo", { ativo });
    } catch (e) {
      estado.pluginAviso = String(e);
    }
    desenhar();
  } else if (alvo.dataset.acao === "modo") {
    estado.cfgEdit.interaction.mode = alvo.dataset.valor;
    estado.cfgAviso = null;
    desenhar();
  } else if (alvo.dataset.acao === "desfazerConfig") {
    estado.cfgEdit = copia(estado.cfg);
    estado.cfgAviso = null;
    desenhar();
  } else if (alvo.dataset.acao?.startsWith("sala")) {
    acaoSala(alvo.dataset.acao);
  } else if (alvo.dataset.acao === "convoyTamanho") {
    definirConvoy(Number(alvo.dataset.valor));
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
  } else if (alvo.dataset.acao === "peca") {
    const { peca, valor } = alvo.dataset;
    mudarCfg((c) => {
      const antes = { ...ROUPA_PADRAO, ...(c.character.outfit ?? {}) };
      c.character.outfit = { ...antes, [peca]: Number(valor) };
    });
  } else if (alvo.dataset.acao === "roupaPadrao") {
    mudarCfg((c) => { c.character.outfit = { ...ROUPA_PADRAO }; });
  } else if (alvo.dataset.acao === "mapasDeNovo") {
    alvo.disabled = true;
    await chamar("prepare_maps_again").catch(() => {});
  } else if (alvo.dataset.acao === "instalarDaVisao") {
    // Da Visão geral: liga o motor se preciso, acha o jogo e instala nele (o mesmo da tela Instalação).
    alvo.disabled = true;
    estado.noJogo = { fase: "instalando", relatorio: null, erro: null };
    await desenhar();
    try {
      if (!motorAqui()) {
        await chamar("ligar_motor");
        estado.situacao = await chamar("situacao");
      }
      await carregarSetup();
      const st = estado.setup;
      const dir = st?.game?.dir ?? st?.found?.[0]?.dir;
      if (!dir) throw new Error("gameGone");
      await instalarNoJogo(dir, alvo.dataset.admin === "1");
      // Pasta protegida: o mesmo clique já pede a permissão do Windows.
      if (alvo.dataset.pedir && estado.noJogo.relatorio?.plugin?.state === "needsAdministrator") await instalarNoJogo(dir, true);
    } catch (e) {
      estado.noJogo = { fase: "parado", relatorio: null, erro: String(e?.message ?? e) };
      desenhar();
    }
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
  } else if (campo.id === "distancia-cama") {
    mudarCfg((c) => { c.character.bedBack = Number(campo.value); });
  }
});

document.addEventListener("input", (ev) => {
  if (ev.target.id === "distancia-cama") {
    const valor = document.getElementById("distancia-cama-valor");
    if (valor) valor.textContent = `${ev.target.value} cm`;
    return;
  }
  if (ev.target.id !== "sensibilidade") return;
  const valor = document.getElementById("sensibilidade-valor");
  if (valor) valor.textContent = ev.target.value;
});

document.addEventListener("change", (ev) => {
  if (ev.target.id !== "abertura-som") return;
  localStorage.setItem("maxdev.aberturaSom", ev.target.checked ? "ligado" : "desligado");
});

document.addEventListener("change", async (ev) => {
  if (ev.target.id !== "avisar-versao" && ev.target.id !== "atualizar-sozinho") return;
  const campo = ev.target.id === "avisar-versao" ? "avisarVersaoNova" : "atualizarSozinho";
  estado.preferencias = { ...estado.preferencias, [campo]: ev.target.checked };
  desenhar();
  await chamar("salvar_preferencias", { preferencias: estado.preferencias }).catch(() => {});
  if (!CAPTURA?.has("captura")) agendarAviso();
});

(async () => {
  estado.preferencias = (await chamar("preferencias").catch(() => null)) ?? estado.preferencias;
  await carregar();
  if (!CAPTURA?.has("captura")) agendarAviso();
  else if (CAPTURA.has("procurar")) procurar(); // captura de tela da oferta de atualização
})();

// A tela do caminhão toca a mesma abertura do Launcher (dono 2026-12-01: "se eu mudar no Launcher muda na tela do
// caminhão também"): a escolha vai para as configurações do MaxDevMod (look.intro), que o motor manda para a tela.
function levarAberturaParaTela(abertura) {
  if (previa) return;
  chamar("salvar_config_app", { mudancas: { look: { intro: abertura } } }).catch(() => {});
}
// Ao abrir: se a tela do caminhão ficou com outra (escolhida antes desta versão), acerta uma vez.
if (!previa) {
  setTimeout(() => {
    chamar("config_app")
      .then((r) => { if (r?.config?.look && r.config.look.intro !== aberturaEscolhida()) levarAberturaParaTela(aberturaEscolhida()); })
      .catch(() => {});
  }, 3000);
}

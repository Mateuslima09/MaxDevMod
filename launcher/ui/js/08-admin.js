// MaxDevMod Launcher — Modo administrador.
// Parte de ui/js, carregada em ordem pelo index.html (escopo global comum com as outras partes).

"use strict";

// ---------------------------------------------------------------- Modo administrador
// Só para o dono, com senha. A liberação vive no Rust (cada comando confere); aqui só a tela.
const ADR = [[1, "Explosivos"], [2, "Gases"], [4, "Líquidos inflamáveis"], [8, "Sólidos inflamáveis"], [16, "Tóxicos"], [32, "Corrosivos"]];
const HABILIDADES = [["longDist", "Longa distância"], ["heavy", "Carga pesada"], ["fragile", "Carga frágil"], ["urgent", "Entregas urgentes"], ["mechanical", "Direção econômica"]];
const TAMANHOS = { nenhuma: "Sem garagem", minuscula: "Minúscula (1 vaga)", pequena: "Pequena (3 vagas)", grande: "Grande (5 vagas)", desconhecido: "Tamanho desconhecido" };
const num = (n) => Number(n ?? 0).toLocaleString("pt-BR");
estado.adm = { liberado: false, carregando: false, perfis: null, caminho: null, resumo: null, erro: null, aviso: null, ocupado: false, sondas: null,
  senha: null, senhaErro: null, senhaAviso: null, senhaOcupada: false, redefinindo: false };

// Sondas e diagnósticos do plugin (dono, 09/12/2026): cada uma só roda com a sua chave e a geral ligadas; todas
// desligadas por padrão. Os bits são os de crates/shared/src/probes.rs (Probe), na mesma ordem.
const SONDA_GERAL = 2 ** 31;
const SONDAS = [
  [0, "Banco do motorista", "Onde o jogo guarda o ajuste do banco. Lê cerca de 1 MB da memória 5 vezes por segundo.", "alto"],
  [1, "Animação do personagem", "Onde o jogo guarda o tempo da animação; cria dois personagens a mais, uma vez por partida.", "médio"],
  [2, "Medições do andar", "Mede o andar do personagem a cada quadro e escreve no log.", "baixo"],
  [3, "Retrovisores", "Copia quadros do retrovisor da placa de vídeo ao dar ré. Trava a imagem um instante a cada cópia.", "alto"],
  [4, "Consultas da placa de vídeo", "Conta as perguntas do jogo à placa de vídeo. Liga ganchos a mais no jogo.", "médio"],
  [5, "Interface e retrovisores virtuais", "Grava os desenhos da interface num arquivo, uma vez por partida.", "médio"],
  [6, "Câmera de ré", "Grava o que é desenhado na imagem da câmera de ré num arquivo.", "alto"],
  [7, "Sujeira", "Quanto a sujeira e as gotas custam por quadro, a cada 3 s; resumo dos materiais do caminhão a cada 90 s e, com Ver peças, o rastreio de cada peça.", "médio"],
  [8, "Freio (fumaça e fadiga)", "Temperatura e força do freio no log a cada 1 a 3 segundos.", "baixo"],
  [9, "Luz de teto", "Onde a cabine foi achada, no log a cada 10 segundos.", "baixo"],
  [10, "Tela flutuante", "A procura da cabine, no log a cada 10 segundos.", "baixo"],
  [11, "Texturas", "Todo tipo de textura que o jogo cria, num arquivo regravado a cada 5 segundos.", "baixo"],
  [12, "Mapa Vivo", "O relatório do que foi achado na memória (mapa-vivo-sonda-5.txt). O mapa em si é lido sempre, mesmo desligada.", "baixo"],
  [13, "Multijogador (Convoy)", "Quem está na sessão de Convoy, lido do registro do jogo (game.log.txt). No Convoy, entra na sala dos jogadores com MaxDevMod (rede do BitTorrent, sem servidor) e escreve no log quem achou. Não precisa dela para jogar: a chave da tela Multijogador já liga tudo, e basta uma das duas.", "baixo"],
  [14, "Jogador de teste", "Um jogador falso na sala do multijogador, no próprio Launcher, com o nome de um jogador de verdade da sessão: aparece como uma pessoa andando em círculo, de 8 metros, onde você desceu do caminhão. Quando você fala no microfone, ele repete o que você disse, do lugar dele. Precisa do multijogador ligado (na tela Multijogador).", "baixo"],
  [15, "Menu do jogo (Convoy)", "Anota no registro do plugin o que muda no mouse (cursor, se fica preso na janela) quando os menus do jogo abrem e fecham. No Convoy o jogo não pausa no menu: é para achar como esconder o plugin nele.", "baixo"],
  [16, "Rádio PX (ouvir a sua voz)", "Segure a tecla de falar do Rádio PX: ele grava pelo microfone do Windows, até 15 segundos. Ao soltar, você ouve a sua voz como sairia em outro rádio, com o chiado e o bipe. O áudio fica só na memória e não é enviado. Precisa do Rádio PX ligado no celular do jogo e da chave do caminhão ligada.", "baixo"],
  [17, "Profundidade da cabine", "Grava em arquivos (logs, pasta profundidade) o que está perto e longe na cabine, 4 vezes, uma a cada 5 segundos, com a tela flutuante ou o Rádio PX ligados.", "médio"],
  [18, "Conexão por site (Convoy)", "Teste para quando a internet de um dos dois bloqueia a busca normal: os jogadores se acham também por conexão de site. Por esse caminho vai só o personagem, sem a voz. Os dois precisam ligar.", "baixo"],
  [19, "Pés da carreta de verdade", "Teste: os pés da carreta sobem e descem no jogo conforme você gira a manivela, mesmo com ela desengatada. Anota no registro do plugin o que achou. Só no Euro Truck; não roda no TruckersMP.", "baixo"],
  [20, "Loja por dentro (em teste)", "Apertar E na porta da conveniência leva para dentro da loja, em vez de abrir o menu. E pega o produto da prateleira ou da geladeira, paga com a atendente na maquininha, toma banho no banheiro e sai pela porta. Não roda no TruckersMP.", "baixo"],
  [21, "Hotel (em teste)", "A pé, na porta de um hotel, Alt + H marca o lugar e E entra. Dentro: alugue a diária na recepção com o dinheiro do jogo, abra a porta do quarto 101, durma, tome banho e use o computador, que mostra a tela do caminhão. Não roda no TruckersMP.", "baixo"],
];

async function carregarSondas() {
  const r = await chamar("config_app").catch(() => null);
  estado.adm.sondas = Number(r?.config?.probes ?? 0) >>> 0;
}

async function gravarSondas(valor) {
  const a = estado.adm;
  a.ocupado = true; a.erro = null; a.aviso = null;
  desenhar();
  try {
    a.sondas = Number(await chamar("admin_sondas", { valor: valor >>> 0 })) >>> 0;
    a.aviso = "Sondas salvas. Com o MaxDevMod aberto, valem na hora no jogo.";
  } catch (e) {
    if (String(e) === "bloqueado") a.liberado = false;
    a.erro = textoFalhaAdm(e);
  }
  a.ocupado = false;
  desenhar();
}

function cartaoSondas() {
  const a = estado.adm;
  if (a.sondas === null) return `<article class="cartao"><div class="cartao-topo"><h3>Sondas e diagnósticos</h3></div><p class="suave">Lendo…</p></article>`;
  const v = a.sondas;
  const geral = (v & SONDA_GERAL) !== 0;
  const bloq = a.ocupado ? "disabled" : "";
  const ligadas = SONDAS.filter(([bit]) => v & (1 << bit)).length;
  return `<article class="cartao">
      <div class="cartao-topo"><h3>Sondas e diagnósticos</h3>${etiqueta(geral && ligadas ? "aviso" : "ok", geral && ligadas ? `${ligadas} ligada(s)` : "Tudo desligado")}</div>
      <p class="suave">Testes do plugin que gastam desempenho no jogo. Deixe tudo desligado para jogar; ligue só o que for testar. Cada sonda só roda com a chave geral e a dela ligadas.</p>
      <div class="ajustes">
        <div class="ajuste"><div><b>Chave geral</b><small>Desligada, nenhuma sonda roda, seja qual for a chave dela.</small></div>
          <label><input type="checkbox" data-sonda="geral" ${geral ? "checked" : ""} ${bloq} /> Ligada</label></div>
        ${SONDAS.map(([bit, nome, texto, custo]) => `<div class="ajuste"><div><b>${nome}</b><small>${texto} Custo: ${custo}.</small></div>
          <label><input type="checkbox" data-sonda="${bit}" ${v & (1 << bit) ? "checked" : ""} ${bloq} /> Ligada</label></div>`).join("")}
      </div>
      <div class="linha-botoes"><button type="button" class="botao" data-acao="admSondasDesligar" ${bloq}>Desligar todas</button></div>
    </article>`;
}

function textoFalhaAdm(e) {
  const s = String(e ?? "");
  if (s === "senhaErrada") return "Senha errada.";
  if (s.startsWith("travado:")) return `Muitas tentativas erradas. Espere ${s.split(":")[1]} segundos.`;
  if (s === "jogoAberto") return "Feche o ETS2/ATS primeiro: com o jogo aberto, ele gravaria o save por cima.";
  if (s === "saveDesconhecido") return "Esse save não existe mais. Recarregue a lista.";
  if (s === "binario") return "Esse save está em formato binário. Use g_save_format 2 no config.cfg do jogo, salve de novo e volte.";
  if (s.startsWith("invalido: ")) return s.slice(10);
  if (s === "bloqueado") return "O modo administrador foi bloqueado. Entre de novo com a senha.";
  return s;
}

async function carregarSenhaAdmin() {
  estado.adm.senha = await chamar("admin_senha_situacao").catch(() => null);
}

// Chamadas que mudam a senha (desligar, ligar, redefinir): o resultado vai para o cartão "Senha".
async function mudarSenhaAdmin(comando, args, feito) {
  const a = estado.adm;
  a.senhaOcupada = true; a.senhaErro = null; a.senhaAviso = null;
  desenhar();
  try {
    a.senha = await chamar(comando, args);
    a.senhaAviso = feito;
    a.redefinindo = false;
  } catch (e) {
    if (String(e) === "bloqueado") a.liberado = false;
    a.senhaErro = textoFalhaAdm(e);
  }
  a.senhaOcupada = false;
  desenhar();
}

function cartaoSenhaAdmin() {
  const a = estado.adm;
  const s = a.senha;
  if (!s) return "";
  const bloq = a.senhaOcupada ? "disabled" : "";
  const redefinir = a.redefinindo
    ? `<form id="adm-redefinir" class="adm-redefinir" autocomplete="off">
        <input id="adm-nova" class="adm-campo" type="password" autocomplete="new-password" spellcheck="false" placeholder="Senha nova" ${bloq} />
        <input id="adm-nova2" class="adm-campo" type="password" autocomplete="new-password" spellcheck="false" placeholder="Repita a senha nova" ${bloq} />
        <div class="linha-botoes">
          <button type="submit" class="botao principal" ${bloq}>${a.senhaOcupada ? "Salvando…" : "Salvar senha nova"}</button>
          <button type="button" class="botao" data-acao="admRedefinirCancelar" ${bloq}>Cancelar</button>
        </div>
      </form>`
    : `<div class="linha-botoes">
        <button type="button" class="botao" data-acao="admRedefinir" ${bloq}>Redefinir senha</button>
        ${s.senhaPropria ? `<button type="button" class="botao" data-acao="admVoltarOriginal" ${bloq}>Voltar para a senha original</button>` : ""}
      </div>`;
  return `<article class="cartao">
      <div class="cartao-topo"><h3>Senha</h3>${s.pedeSenha ? etiqueta("ok", "Pedindo a senha") : etiqueta("aviso", "Senha desligada")}</div>
      ${a.senhaErro ? nota("erro", "Não deu certo", esc(a.senhaErro)) : ""}
      ${a.senhaAviso ? nota("info", "Feito", esc(a.senhaAviso)) : ""}
      <div class="ajustes">
        <div class="ajuste"><div><b>Pedir a senha</b><small>${s.pedeSenha
          ? "Desligue para o Launcher abrir esta tela direto, sem perguntar a senha, neste PC."
          : "Desligada: esta tela abre direto neste PC. Ligue de novo para voltar a pedir a senha."}</small></div>
          <label class="chave"><input type="checkbox" id="adm-pedir-senha" ${s.pedeSenha ? "checked" : ""} ${bloq} /></label></div>
      </div>
      <p class="miudo">${s.senhaPropria
        ? "Você está usando uma senha nova. A senha original também continua abrindo, caso você esqueça a nova."
        : "Redefinir troca a senha por uma escolhida por você. A original continua abrindo, caso você esqueça a nova."}</p>
      ${redefinir}
    </article>`;
}

async function carregarAdmin() {
  const a = estado.adm;
  a.liberado = !!(await chamar("admin_estado").catch(() => false));
  if (a.liberado) await carregarSondas();
  if (a.liberado && !a.senha) await carregarSenhaAdmin();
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
    </article>
    ${cartaoSenhaAdmin()}
    ${cartaoSondas()}
    ${cartaoDiagnostico()}`;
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
  if (ev.target.id !== "adm-redefinir") return;
  ev.preventDefault();
  const a = estado.adm;
  const nova = document.getElementById("adm-nova").value;
  const repetida = document.getElementById("adm-nova2").value;
  a.senhaErro = null; a.senhaAviso = null;
  if (nova.length < 4) { a.senhaErro = "A senha nova precisa de pelo menos 4 caracteres."; desenhar(); return; }
  if (nova !== repetida) { a.senhaErro = "As duas senhas novas não são iguais."; desenhar(); return; }
  await mudarSenhaAdmin("admin_redefinir_senha", { nova }, "Senha redefinida. Da próxima vez, entre com a senha nova.");
});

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
    await carregarSondas();
    await carregarSenhaAdmin();
    await carregarPerfisAdmin();
  } catch (e) {
    a.erro = textoFalhaAdm(e);
  }
  a.ocupado = false;
  desenhar();
});

document.addEventListener("change", async (ev) => {
  const sonda = ev.target.dataset?.sonda;
  if (sonda !== undefined && estado.adm.sondas !== null) {
    const bit = sonda === "geral" ? SONDA_GERAL : 1 << Number(sonda);
    const v = estado.adm.sondas >>> 0;
    await gravarSondas(ev.target.checked ? (v | bit) : (v & ~bit));
    return;
  }
  if (ev.target.id !== "adm-pedir-senha") return;
  const pedir = ev.target.checked;
  await mudarSenhaAdmin("admin_pedir_senha", { pedir }, pedir
    ? "Senha ligada. O Launcher volta a pedir a senha na próxima vez que abrir esta tela."
    : "Senha desligada. Neste PC, esta tela abre direto, sem pedir a senha.");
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
      estado.adm = { ...estado.adm, liberado: false, perfis: null, resumo: null, erro: null, aviso: null, senha: null, senhaErro: null, senhaAviso: null, redefinindo: false };
      desenhar();
      break;
    case "admSondasDesligar":
      await gravarSondas(0);
      break;
    case "admRedefinir":
      a.redefinindo = true; a.senhaErro = null; a.senhaAviso = null;
      desenhar();
      document.getElementById("adm-nova")?.focus();
      break;
    case "admRedefinirCancelar":
      a.redefinindo = false; a.senhaErro = null;
      desenhar();
      break;
    case "admVoltarOriginal":
      mudarSenhaAdmin("admin_voltar_senha_original", undefined, "Pronto: só a senha original abre de novo.");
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


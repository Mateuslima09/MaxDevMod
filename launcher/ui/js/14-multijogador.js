// MaxDevMod Launcher — Multijogador: tudo do multijogador no Convoy num lugar só (dono, 2026-12-21: "uma tela
// separada logo abaixo com todas as configurações do multijogador"). As opções são as mesmas configurações do
// MaxDevMod da tela Controles (estado.cfg / estado.cfgEdit, o mesmo Salvar); o tamanho do Convoy vai direto no
// config.cfg do jogo, com o jogo fechado. O jogador de teste é teste: fica no Administrador (regra das sondas).
// Parte de ui/js, carregada em ordem pelo index.html (escopo global comum com as outras partes).

"use strict";

estado.convoy = { tamanho: undefined, erro: null };

async function carregarConvoy() {
  try {
    estado.convoy = { tamanho: await chamar("convoy_tamanho"), erro: null };
  } catch (e) {
    estado.convoy = { tamanho: null, erro: String(e) };
  }
  if (estado.tela === "multijogador") desenhar();
}

async function definirConvoy(tamanho) {
  try {
    estado.convoy = { tamanho: await chamar("definir_convoy_tamanho", { tamanho }), erro: null };
  } catch (e) {
    estado.convoy = { ...estado.convoy, erro: String(e) };
  }
  desenhar();
}

const ERROS_CONVOY = {
  jogoAberto: "Feche o jogo para mudar: ele regrava as opções dele ao fechar.",
  semConfig: "Não achei o config.cfg do jogo em Documentos. Abra o jogo uma vez e tente de novo.",
  tamanhoInvalido: "Só 8 ou 128.",
};

// ---- A sala privada (dono, 2026-12-21): criar, copiar o código, entrar com o código, senha se quiser. Vale na hora
// (não espera o Salvar) e liga o multijogador. Sem sala: o automático, todos da mesma sessão de Convoy.

// Sem 0/O e 1/I/L: o código também é ditado e digitado.
const LETRAS_SALA = "23456789ABCDEFGHJKMNPQRSTUVWXYZ";
const TAMANHO_CODIGO = 10;

estado.sala = { codigo: "", senhaCriar: "", senhaEntrar: "", erro: null, copiado: false, ocupado: false, agora: null };

function codigoNovo() {
  const letras = [];
  while (letras.length < TAMANHO_CODIGO) {
    // Só os valores que dividem por igual, para nenhuma letra sair mais que outra.
    for (const v of crypto.getRandomValues(new Uint8Array(16))) {
      if (v < 256 - (256 % LETRAS_SALA.length) && letras.length < TAMANHO_CODIGO) letras.push(LETRAS_SALA[v % LETRAS_SALA.length]);
    }
  }
  return letras.join("");
}

const limparCodigo = (texto) => String(texto ?? "").toUpperCase().replace(/[^0-9A-Z]/g, "");
const codigoBonito = (codigo) => `${codigo.slice(0, 5)}-${codigo.slice(5)}`;

async function gravarSala(room, roomPassword) {
  const s = estado.sala;
  s.ocupado = true; s.erro = null; s.copiado = false;
  desenhar();
  try {
    const multiplayer = room ? { room, roomPassword, enabled: true } : { room, roomPassword };
    const salvo = await chamar("salvar_config_app", { mudancas: { multiplayer } });
    // Na prévia a resposta simulada pode não trazer a mudança. O resto que estava sendo editado fica como estava.
    estado.cfg = salvo?.multiplayer ? salvo : estado.cfg;
    for (const c of [estado.cfg, estado.cfgEdit]) if (c) c.multiplayer = { ...c.multiplayer, ...multiplayer };
    Object.assign(s, { codigo: "", senhaCriar: "", senhaEntrar: "", agora: null });
  } catch (e) {
    s.erro = String(e) === "appAberto" ? "Feche o MaxDevMod antigo para mudar a sala." : String(e);
  }
  s.ocupado = false;
  desenhar();
  lerSala();
}

async function acaoSala(acao) {
  const s = estado.sala;
  if (s.ocupado) return;
  if (acao === "salaCriar") {
    gravarSala(codigoNovo(), s.senhaCriar.trim());
  } else if (acao === "salaEntrar") {
    const codigo = limparCodigo(s.codigo);
    if (codigo.length !== TAMANHO_CODIGO || [...codigo].some((l) => !LETRAS_SALA.includes(l))) {
      s.erro = "Esse código não parece certo. Ele tem 10 letras e números, como ABCDE-23456.";
      desenhar();
      return;
    }
    gravarSala(codigo, s.senhaEntrar.trim());
  } else if (acao === "salaProcurar") {
    await chamar("sala_procurar").catch(() => {});
    s.procurou = Date.now();
    lerSala();
  } else if (acao === "salaSair") {
    gravarSala("", "");
  } else if (acao === "salaCopiar") {
    try {
      await navigator.clipboard.writeText(codigoBonito(limparCodigo(estado.cfg?.multiplayer?.room)));
      s.copiado = true; s.erro = null;
    } catch {
      s.erro = "Não deu para copiar. Selecione o código e use Ctrl+C.";
    }
    desenhar();
  }
}

document.addEventListener("input", (ev) => {
  const campo = ev.target.dataset?.sala;
  if (campo) estado.sala[campo] = ev.target.value;
});

const distancia = (m) => m == null ? "" : m < 1000 ? `a ${Math.round(m)} m` : `a ${(m / 1000).toFixed(1).replace(".", ",")} km`;

// Quem está conectado agora (dono, 2026-12-23: "saber quem que tá na minha sala privada").
function textoSala() {
  const agora = estado.sala.agora;
  if (!agora) return `<p class="suave">Verificando…</p>`;
  const fora = agora.emOutroServidor ?? [];
  const aviso = fora.length
    ? `<b class="sala-aviso">${fora.map(esc).join(", ")} ${fora.length > 1 ? "estão" : "está"} com o código certo, mas em outro servidor de Convoy. Entrem todos no mesmo servidor.</b>`
    : "";
  if (agora.fase === "fora") return `<p class="suave">${estado.cfg?.multiplayer?.room ? "Esperando você abrir o jogo." : "Esperando você entrar num servidor de Convoy."}</p>`;
  if (agora.fase === "procurando") {
    const dica = estado.cfg?.multiplayer?.room ? " Se ninguém aparecer, confira se o código e a senha são iguais em todos." : "";
    return `<p class="suave">Procurando. Pode levar até uns 2 minutos.${dica}</p>${aviso}`;
  }
  const linhas = agora.pessoas.map((p) => `<li><span class="ponto"></span><b>${esc(p.nome)}</b><small>${[p.aPe ? "a pé" : "no caminhão", distancia(p.metros)].filter(Boolean).join(", ")}</small></li>`);
  return `<ul class="sala-pessoas"><li><span class="ponto"></span><b>Você</b></li>${linhas.join("")}</ul>${aviso}`;
}

function etiquetaSala() {
  const agora = estado.sala.agora;
  const n = agora?.fase === "naSala" ? agora.pessoas.length : 0;
  return n ? etiqueta("ok", n === 1 ? "1 conectado" : `${n} conectados`) : etiqueta("aviso", agora?.fase === "procurando" ? "Procurando" : "Ninguém ainda");
}

// Só com a busca ligada e ninguém achado; some uns segundos depois do clique, para a busca nova começar.
const podeProcurar = () => estado.sala.agora?.fase === "procurando" && Date.now() - (estado.sala.procurou ?? 0) > 10000;

function cartaoConectados() {
  if (!estado.cfg?.multiplayer?.enabled) return "";
  return `<article class="cartao">
      <div class="cartao-topo"><h3>${estado.cfg.multiplayer.room ? "Quem está na sala" : "Quem está conectado"}</h3><span id="sala-etiqueta">${etiquetaSala()}</span></div>
      <div id="sala-agora">${textoSala()}</div>
      <div class="linha-botoes" style="margin-top: 12px" id="sala-procurar" ${podeProcurar() ? "" : "hidden"}><button type="button" class="botao" data-acao="salaProcurar">Procurar de novo</button></div>
    </article>`;
}

// Só o texto muda (a tela não é redesenhada: não atrapalha quem está digitando).
async function lerSala() {
  if (estado.tela !== "multijogador" || !estado.cfg?.multiplayer?.enabled) return;
  estado.sala.agora = await chamar("sala_situacao").catch(() => null);
  const lugar = document.getElementById("sala-agora");
  if (lugar) lugar.innerHTML = textoSala();
  const selo = document.getElementById("sala-etiqueta");
  if (selo) selo.innerHTML = etiquetaSala();
  const procurar = document.getElementById("sala-procurar");
  if (procurar) procurar.hidden = !podeProcurar();
}
setInterval(lerSala, 2000);

function cartaoSala(bloq) {
  const s = estado.sala;
  // A sala que vale é a gravada, não a que está sendo editada.
  const { room, roomPassword } = estado.cfg?.multiplayer ?? {};
  const codigo = limparCodigo(room);
  const parado = bloq || s.ocupado ? "disabled" : "";
  const erro = s.erro ? `<small class="aviso-tecla">${esc(s.erro)}</small>` : "";
  if (codigo) {
    return `<article class="cartao">
      <div class="cartao-topo"><h3>Sala privada</h3>${etiqueta("ok", "Numa sala")}</div>
      <div class="ajustes">
        <div class="ajuste">
          <div><b class="sala-codigo">${esc(codigoBonito(codigo))}</b>
            <small>Mande este código para os seus amigos${roomPassword ? `, junto com a senha: <b class="sala-senha">${esc(roomPassword)}</b>` : ""}. Você só vê e ouve quem está nesta sala, e só eles veem e ouvem você.</small>
            ${erro}</div>
          <div class="linha-botoes">
            <button type="button" class="botao principal" data-acao="salaCopiar">${s.copiado ? "Copiado" : "Copiar código"}</button>
            <button type="button" class="botao" data-acao="salaSair" ${parado}>Sair da sala</button>
          </div>
        </div>
      </div>
    </article>`;
  }
  const campo = (nome, dica, tamanho) => `<input class="adm-campo sala-campo" type="text" autocomplete="off" spellcheck="false" maxlength="${tamanho}" placeholder="${dica}" aria-label="${dica}" data-sala="${nome}" value="${esc(s[nome])}" ${parado} />`;
  return `<article class="cartao">
      <div class="cartao-topo"><h3>Sala privada</h3>${etiqueta("aviso", "Automático")}</div>
      <p class="suave">Sem sala, você encontra sozinho quem tem o MaxDevMod no mesmo servidor. Numa sala, só os seus amigos, e a busca começa assim que o jogo abre: ninguém de fora vê ou ouve vocês. Todos precisam estar no mesmo servidor de Convoy.</p>
      <div class="ajustes">
        <div class="ajuste"><div><b>Criar uma sala</b><small>Gera um código para mandar aos amigos. A senha é opcional.</small></div>
          <div class="linha-botoes">${campo("senhaCriar", "Senha (opcional)", 40)}<button type="button" class="botao principal" data-acao="salaCriar" ${parado}>Criar sala</button></div></div>
        <div class="ajuste"><div><b>Entrar numa sala</b><small>Cole o código que o seu amigo mandou, e a senha se ele pôs uma.</small>${erro}</div>
          <div class="linha-botoes">${campo("codigo", "Código", 20)}${campo("senhaEntrar", "Senha (se tiver)", 40)}<button type="button" class="botao" data-acao="salaEntrar" ${parado}>Entrar</button></div></div>
      </div>
    </article>`;
}

function telaMultijogador() {
  if (!estado.cfgEdit) {
    return `<section class="tela"><div class="titulo-tela"><h1>Multijogador</h1></div>
      ${estado.cfgAviso?.erro ? nota("erro", "Não deu para ler as configurações do MaxDevMod", esc(estado.cfgAviso.erro)) : `<p class="suave">Carregando…</p>`}</section>`;
  }
  const c = estado.cfgEdit;
  const bloq = estado.cfgAppAberto ? "disabled" : "";
  const mp = c.multiplayer ?? {};
  const volume = Math.min(200, Math.max(25, Number(mp.voiceVolume ?? 100)));
  const pessoas = [5, 10, 15, 20].includes(Number(mp.nearest)) ? Number(mp.nearest) : 10;
  const ligado = Boolean(mp.enabled);
  const jogoAberto = estado.situacao?.jogoAberto != null;
  const tamanho = estado.convoy.tamanho;
  const aviso = estado.cfgAviso;
  const resultado = aviso?.ok ? nota("info", "Configurações salvas", "Já valem no jogo.")
    : aviso?.erro === "appAberto" ? nota("aviso", "Feche o MaxDevMod para salvar", "Com ele aberto, ele regravaria as configurações dele por cima.")
    : aviso?.erro ? nota("erro", "Não deu para salvar", esc(aviso.erro)) : "";
  const convoyErro = estado.convoy.erro ? `<small class="aviso-tecla">${esc(ERROS_CONVOY[estado.convoy.erro] ?? estado.convoy.erro)}</small>` : "";
  return `<section class="tela">
    <div class="titulo-tela"><h1>Multijogador</h1><p>Ver e ouvir os outros jogadores com MaxDevMod no mesmo servidor de Convoy. Não funciona no TruckersMP.</p></div>
    ${estado.cfgAppAberto ? nota("aviso", "O MaxDevMod está aberto", "Feche o MaxDevMod para mudar as configurações por aqui; aberto, use a janela dele.") : ""}
    ${resultado}
    <article class="cartao">
      <div class="cartao-topo"><h3>Multijogador no Convoy</h3>${etiqueta(ligado ? "ok" : "aviso", ligado ? "Ligado" : "Desligado")}</div>
      <div class="ajustes">
        <div class="ajuste"><div><b>Ligar o multijogador</b><small>No servidor de Convoy, acha os outros jogadores com MaxDevMod que estão na mesma sessão (pela rede, sem servidor nosso, de graça). Você ouve quem está perto e vê quem desce do caminhão. Só as pessoas mais perto, no número escolhido abaixo.</small></div>${chave("/multiplayer/enabled", bloq)}</div>
        <div class="ajuste"><div><b>Quantas pessoas ver e ouvir <span class="selo-beta">Beta</span></b><small>As mais perto de você. Mais gente pesa mais no jogo e na internet: se o jogo ficar lento, diminua. O normal é 10.</small></div>
          <select data-cfg="/multiplayer/nearest" data-numero="1" aria-label="Quantas pessoas ver e ouvir" ${bloq}>${[5, 10, 15, 20].map((n) => `<option value="${n}" ${pessoas === n ? "selected" : ""}>${n} pessoas</option>`).join("")}</select></div>
      </div>
    </article>
    ${cartaoSala(bloq)}
    ${cartaoConectados()}
    <article class="cartao">
      <div class="cartao-topo"><h3>Voz</h3></div>
      <div class="ajustes">
        <div class="ajuste"><div><b>Apertar para falar</b><small>Ligado: o microfone só manda a sua voz enquanto você segura a tecla ou o botão. Desligado: ele abre sozinho quando você fala.</small></div>${chave("/voice/pushToTalk", bloq)}</div>
        <div class="ajuste"><div><b>Tecla para falar</b><small>Vale tecla, botão lateral do mouse ou botão do volante ou controle, com qualquer janela na frente. No volante, escolha um botão que não faça nada no jogo: ele continua valendo lá também.</small></div>
          <div class="lado">${botaoTecla("/voice/key", c.voice?.key ?? 0x14)}<span class="ou">ou</span>${botaoControle("voz", c.voice?.pad, bloq)}</div></div>
        <div class="ajuste"><div><b>Volume das vozes</b><small>${volume}% do normal. O som também cai com a distância: some depois de uns 45 metros.</small></div>
          <input type="range" min="25" max="200" step="5" value="${volume}" data-cfg="/multiplayer/voiceVolume" data-numero="1" ${bloq} /></div>
        <div class="ajuste"><div><b>Mostrar quem está falando</b><small>Um cartão à esquerda da tela, com o microfone e o nome de quem fala (você em vermelho, os outros em verde).</small></div>${chave("/multiplayer/voiceCard", bloq)}</div>
        <div class="ajuste"><div><b>Nome em cima da cabeça</b><small>O nome de cada jogador que está a pé, em cima do personagem dele. O alto-falante verde de quem está falando aparece mesmo com o nome desligado.</small></div>${chave("/multiplayer/nameTags", bloq)}</div>
      </div>
    </article>
    <article class="cartao">
      <div class="cartao-topo"><h3>Servidores grandes</h3></div>
      <div class="ajustes">
        <div class="ajuste">
          <div>
            <b>Tamanho do Convoy</b>
            <small>Servidores grandes, como o do RBR, só aparecem na lista do jogo com 128. O padrão do jogo é 8.${tamanho === undefined ? "" : tamanho === null ? " Agora: não diz (8)." : ` Agora: ${tamanho}.`}</small>
            ${jogoAberto ? `<small class="aviso-tecla">Feche o jogo para mudar esta opção.</small>` : ""}
            ${convoyErro}
          </div>
          <div class="segmento">
            ${[8, 128].map((n) => `<button type="button" data-acao="convoyTamanho" data-valor="${n}" class="${(tamanho ?? 8) === n ? "ativo" : ""}" ${jogoAberto ? "disabled" : ""}>${n}</button>`).join("")}
          </div>
        </div>
      </div>
    </article>
    <p class="miudo">O jogador de teste (para testar sozinho, sem outro PC) fica na tela de Administrador.</p>
    <div class="barra-salvar">
      <button type="button" class="botao principal" data-acao="salvarConfig" ${!mudou() || estado.cfgAppAberto ? "disabled" : ""}>Salvar</button>
      <button type="button" class="botao" data-acao="desfazerConfig" ${mudou() ? "" : "disabled"}>Desfazer</button>
    </div>
  </section>`;
}

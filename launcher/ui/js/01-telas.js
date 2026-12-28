// MaxDevMod Launcher — Telas principais: Visão geral, Instalação, Atualizações, Reparar, Histórico e Configurações.
// Parte de ui/js, carregada em ordem pelo index.html (escopo global comum com as outras partes).

"use strict";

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
  // O Launcher instalado já é o MaxDevMod (motor e plugin dentro dele): sem o app antigo, ele mesmo instala no jogo
  // (dono 2026-12-09: depois de instalar do zero, a tela mandava baixar o app antigo da página de releases).
  const semPlugin = jogos.find((j) => j.plugin === "ausente");
  if (s.launcherInstalado && semPlugin) {
    const ocupado = estado.noJogo?.fase === "instalando";
    const r = estado.noJogo?.relatorio;
    const precisaAdmin = r?.plugin?.state === "needsAdministrator" || r?.plugin?.state === "declined";
    const erro = estado.noJogo?.erro || (r && !r.done && r.plugin?.state && r.plugin.state !== "installed")
      ? `<small class="erro-texto">${precisaAdmin ? "A pasta do jogo é protegida: clique de novo e diga Sim no Windows." : "Não deu para instalar. Feche o jogo e tente de novo, ou use a tela Instalação."}</small>`
      : "";
    return {
      titulo: `Falta instalar no ${SIGLA[semPlugin.tipo]}`,
      texto: "O MaxDevMod já está no seu PC. Falta só colocar o plugin no jogo: um clique, com o jogo fechado.",
      acao: `<button type="button" class="botao principal grande" data-acao="instalarDaVisao" data-admin="${precisaAdmin ? "1" : ""}" ${ocupado || s.jogoAberto ? "disabled" : ""}>${ICONES.download ?? ""}${ocupado ? "Instalando…" : "Instalar no jogo"}</button>${erro}`,
    };
  }
  if (!s.app && !s.launcherInstalado) {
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
    const antigo = s.launcherInstalado && jogos.some((j) => j.tipo === s.jogoAberto && j.plugin === "diferente");
    if (antigo) {
      return {
        titulo: `Feche o ${SIGLA[s.jogoAberto]} para terminar a atualização`,
        texto: "O jogo ainda está com o plugin da versão anterior, e as novidades não aparecem nele. O Launcher troca sozinho quando o jogo fechar.",
        acao: s.motor !== "desligado" ? `<button type="button" class="botao grande" data-tela="tela">Ver a tela do caminhão</button>` : `<button type="button" class="botao principal grande" data-acao="ligarMotor">${ICONES.play}Ligar a tela do caminhão</button>`,
      };
    }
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
  if (pendente && s.launcherInstalado) {
    const ocupado = estado.noJogo?.fase === "instalando";
    const r = estado.noJogo?.relatorio;
    const erro = !ocupado && (estado.noJogo?.erro || (r && !r.done))
      ? `<small class="erro-texto">${r?.plugin?.state === "declined" ? "O Windows não deixou: clique de novo e diga Sim." : "Não deu para atualizar. Feche o jogo e tente de novo, ou use a tela Instalação."}</small>`
      : "";
    return {
      titulo: `Falta atualizar o plugin no ${SIGLA[pendente.tipo]}`,
      texto: "O jogo está com o plugin de outra versão, e as novidades não aparecem nele. Clique para trocar; se o Windows pedir permissão, diga Sim.",
      acao: `<button type="button" class="botao principal grande" data-acao="instalarDaVisao" data-pedir="1" ${ocupado ? "disabled" : ""}>${ICONES.download ?? ""}${ocupado ? "Atualizando…" : "Atualizar no jogo"}</button>${erro}`,
    };
  }
  if (pendente) {
    return {
      titulo: `Plugin para atualizar no ${SIGLA[pendente.tipo]}`,
      texto: "O plugin no jogo não é o da versão instalada. Instale de novo pela tela Instalação, com o jogo fechado.",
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
  const versao = s.app
    ? [novo ? etiqueta("marca", "Versão nova") : etiqueta("", esc(s.app.versao ?? "—")), `MaxDevMod ${esc(s.app.versao ?? "")} · Launcher ${esc(s.launcher)}`]
    : [novo ? etiqueta("marca", "Versão nova") : etiqueta("", esc(s.launcher)), `MaxDevMod Launcher ${esc(s.launcher)}`];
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
  // O MaxDevMod está no PC: pelo app antigo ou pelo próprio Launcher instalado (que já tem o motor e o plugin; dono
  // 2026-12-09: instalado do zero, sem o app antigo, a Visão geral perdia o painel e os atalhos).
  const instalado = Boolean(s.app || s.launcherInstalado);
  const cfg = instalado ? await chamar("config_app").then((x) => x.config).catch(() => null) : null;
  const jogos = [...s.jogos, ...estado.escolhidos];
  const legado = s.appLegado
    ? nota("info", `Instalação antiga encontrada (${esc(s.appLegado.versao ?? "versão desconhecida")})`, "Há um WestPlay antigo neste PC. O Launcher só avisa e não mexe nele; você pode desinstalá-lo pelo Windows quando quiser.")
    : "";
  const falhaJogar = estado.falhaJogar
    ? nota("erro", "Não deu para abrir o jogo", "Abra pela Steam. Se continuar, mande os registros ao suporte (Configurações → Diagnóstico).")
    : "";
  const atalhos = instalado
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
    ${instalado ? painelSituacao(s, cfg) : ""}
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

// O que a versão troca neste PC (o Launcher compara cada arquivo antes de oferecer).
function blocoMudancas(m) {
  if (!m) return "";
  const itens = [];
  if (m.launcher) itens.push(["O Launcher", "o programa em si: ele reinicia no fim."]);
  if (m.plugin) itens.push(["O plugin do jogo", "o Launcher troca sozinho no jogo depois de atualizar."]);
  if (m.telas) itens.push(["As telas da cabine", `${m.telas} ${m.telas === 1 ? "arquivo" : "arquivos"} da tela do caminhão, do celular e do volante.`]);
  if (m.outros) itens.push(["Outros arquivos", `${m.outros} (licenças e notas).`]);
  if (!itens.length) itens.push(["Nada muda nos arquivos", "os arquivos deste PC já são os desta versão."]);
  return `<div class="mudancas"><h4>O que esta versão troca no seu PC</h4><ul class="lista-simples">${itens.map(([t, d]) => `<li><b>${t}</b>: ${d}</li>`).join("")}</ul>
    ${m.plugin ? "" : `<p class="miudo">O plugin do jogo não muda: não precisa mexer no jogo.</p>`}</div>`;
}

function cartaoOferta(o, rodape) {
  const falhaAuto = estado.atu.falhaAuto
    ? nota("aviso", "A atualização automática ficou para depois", estado.atu.falhaAuto.codigo === "jogoAberto"
      ? "O jogo estava aberto. Ela tenta de novo na próxima busca, ou instale agora com o jogo fechado."
      : "Um arquivo do Launcher estava em uso. Ela tenta de novo na próxima busca, ou instale agora.")
    : "";
  return `<article class="cartao destaque">
    <div class="cartao-topo"><h3>MaxDevMod ${esc(o.versao)} disponível</h3>${etiqueta("marca", o.canal === "beta" ? "Beta" : "Estável")}</div>
    <dl class="dados">
      <div><dt>Publicada em</dt><dd>${esc(o.data)}</dd></div>
      <div><dt>Download</dt><dd>${mb(o.tamanho)}</dd></div>
      <div><dt>Jogo testado</dt><dd>${esc(o.jogosTestados)}</dd></div>
    </dl>
    ${falhaAuto}
    ${o.notas ? `<h4>Novidades</h4>${notasHtml(o.notas)}` : ""}
    ${blocoMudancas(o.mudancas)}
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
  // Desde a 0.4.1 a atualização troca o próprio Launcher (com a tela da cabine e o plugin que vêm com ele).
  const instalada = s.launcher;
  let principal;
  if (a.fase === "instalando") {
    principal = blocoProgresso();
  } else if (a.fase === "confirmar") {
    principal = cartaoOferta(a.oferta, `
      ${nota("aviso", "Antes de instalar", `O Launcher vai baixar ${mb(a.oferta.tamanho)}, conferir tudo, guardar um backup da versão ${esc(instalada ?? "atual")} e trocar os arquivos dele. Feche o jogo antes. No fim, é só reiniciar o Launcher.`)}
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
      <div class="cartao-topo"><h3>Launcher ${esc(a.oferta?.versao ?? "")} instalado${a.automatica ? " sozinho" : ""}</h3>${etiqueta("ok", "Concluído")}</div>
      ${listaEtapas(9)}
      <p class="suave">Tudo conferido, e o backup da versão anterior foi guardado. Reinicie o Launcher para usar a versão nova (ou ela abre na próxima vez que você abrir o Launcher).${a.oferta?.mudancas?.plugin ? " Esta versão trouxe um plugin novo: instale no jogo pela tela Instalação, com o jogo fechado." : ""}</p>
      <div class="linha-botoes"><button type="button" class="botao principal" data-acao="reiniciar">${ICONES.girar}Reiniciar o Launcher</button></div>
    </article>`;
  } else {
    const [titulo, texto] = a.falha ? (FALHAS[a.falha.codigo] ?? ["Algo deu errado", "Nada foi alterado."]) : [];
    const resultado = a.fase === "procurando"
      ? `<p class="suave">Consultando as releases oficiais…</p>`
      : a.fase === "emDia"
        ? nota("info", "Você está na versão mais recente", `O Launcher ${esc(instalada ?? "")} é a última versão publicada no canal estável.`)
        : a.fase === "erro"
          ? nota(a.falha.codigo === "cancelado" ? "info" : "erro", titulo, `${esc(texto)}${a.falha.detalhe ? `<br><span class="miudo">Detalhe: ${esc(a.falha.detalhe)}</span>` : ""}`)
          : !s.temChave
            ? nota("info", "Atualizações ainda desligadas", "Este Launcher ainda não tem a chave de assinatura do MaxDevMod. Sem ela, ele não confia em nenhuma atualização.")
            : !s.launcherInstalado
              ? nota("info", "Esta cópia não se atualiza", "Só o Launcher instalado pelo instalador oficial se atualiza sozinho. Baixe o instalador em maxdevmod.com.br.")
              : "";
    principal = `<article class="cartao">
      <div class="cartao-topo"><h3>MaxDevMod Launcher ${esc(instalada ?? "")}</h3>${etiqueta("", "Canal estável")}</div>
      ${resultado}
      <div class="linha-botoes">
        <button type="button" class="botao principal" data-acao="procurar" ${a.fase === "procurando" || !s.launcherInstalado ? "disabled" : ""}>${ICONES.girar}Procurar atualizações</button>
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
    <div class="titulo-tela"><h1>Atualizações</h1><p>${estado.preferencias.avisarVersaoNova && estado.preferencias.atualizarSozinho ? "Versões novas são instaladas sozinhas, com o jogo fechado. Dá para desligar em Configurações." : "Você decide quando atualizar. Nada é instalado sem você pedir."}</p></div>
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

// Relatório para o suporte: um .txt com tudo o que ajuda a achar um erro (Launcher, plugin, app, jogo), gerado no PC
// do jogador e mandado por ele. Fica em Configurações, Histórico e no Administrador.
estado.diag = { gerando: false, resultado: null, erro: null };

async function gerarDiagnostico() {
  const d = estado.diag;
  d.gerando = true; d.resultado = null; d.erro = null;
  desenhar();
  try {
    d.resultado = await chamar("gerar_diagnostico");
  } catch (e) {
    d.erro = String(e ?? "");
  }
  d.gerando = false;
  desenhar();
}

// O sensor de ré (owner 2026-12-06): a proteção do plugin o desliga quando o jogo fecha 3 vezes seguidas durante o
// teste dele (fechar para atualizar também conta). Aqui se vê e se religa, sem pedir a ninguém.
function cartaoSensorRe() {
  const s = estado.sensorRe;
  if (!s) {
    estado.sensorRe = { carregando: true };
    chamar("sensor_re")
      .then((jogos) => { estado.sensorRe = { jogos }; if (estado.tela === "config") desenhar(); })
      .catch(() => { estado.sensorRe = { jogos: [] }; });
  }
  const jogos = s?.jogos ?? [];
  const desligados = jogos.filter((j) => j.desligado).map((j) => j.jogo);
  const situacao = s?.carregando
    ? ""
    : desligados.length
      ? nota("aviso", `Sensor desligado pela proteção (${desligados.join(", ")})`, "O jogo fechou 3 vezes seguidas enquanto o sensor era testado (fechar o jogo para atualizar também conta). Toque em Reativar e abra o jogo de novo.")
      : "";
  const pronto = s?.feito
    ? nota("info", "Sensor reativado", s.feito.length ? `Ele volta na próxima vez que você abrir o jogo (${esc(s.feito.join(", "))}). Se o jogo já estiver aberto, feche e abra de novo.` : "Ele já estava ligado. Se o bip não toca, feche e abra o jogo.")
    : "";
  const erro = s?.erro ? nota("erro", "Não deu para reativar", esc(s.erro)) : "";
  return `<article class="cartao">
      <div class="cartao-topo"><h3>Sensor de ré</h3>${desligados.length ? etiqueta("aviso", "Desligado") : s?.carregando ? "" : etiqueta("ok", "Ligado")}</div>
      <p class="suave">O bip da ré parou? Por segurança, o MaxDevMod desliga o sensor se o jogo fechar 3 vezes seguidas enquanto ele ainda está em teste. Este botão religa o sensor.</p>
      ${situacao}${pronto}${erro}
      <div class="linha-botoes">
        <button type="button" class="botao principal" data-acao="reativarSensor" ${s?.reativando ? "disabled" : ""}>${s?.reativando ? "Reativando…" : "Reativar sensor de ré"}</button>
      </div>
    </article>`;
}

function cartaoDiagnostico() {
  const d = estado.diag;
  const r = d.resultado;
  const problemas = r?.issues?.length
    ? `<p><b>O relatório já aponta:</b></p><ul class="lista-simples">${r.issues.map((i) => `<li>${esc(i)}</li>`).join("")}</ul>`
    : "";
  return `<article class="cartao">
      <div class="cartao-topo"><h3>Relatório para o suporte</h3>${etiqueta("marca", "Diagnóstico")}</div>
      <p class="suave">Deu erro? Gere o relatório e mande o arquivo para o suporte do MaxDevMod. Ele junta, num arquivo só, o registro do Launcher, os logs do plugin e do app, a conexão do multijogador (sem o código da sala), o log e o crash do jogo, e confere os problemas mais comuns. Seu nome de usuário sai dos caminhos, e nada é enviado sozinho.</p>
      ${d.erro ? nota("erro", "Não deu para gerar o relatório", esc(d.erro)) : ""}
      ${r ? nota("info", "Relatório pronto", `A pasta abriu com o arquivo selecionado: é só anexar e mandar.<br><small>${esc(r.path)}</small>`) + problemas : ""}
      <div class="linha-botoes">
        <button type="button" class="botao principal" data-acao="diagnostico" ${d.gerando ? "disabled" : ""}>${d.gerando ? "Gerando…" : "Gerar relatório"}</button>
        <button type="button" class="botao" data-acao="registros">${ICONES.pasta}Abrir pasta de registros</button>
      </div>
    </article>`;
}

async function telaHistorico() {
  const itens = await chamar("historico").catch(() => []);
  const data = (s) => new Date(s * 1000).toLocaleString("pt-BR", { dateStyle: "short", timeStyle: "medium" });
  const lista = itens.length
    ? `<ul class="registro">${itens.map(([s, t]) => `<li><time>${data(s)}</time><span>${esc(t)}</span></li>`).join("")}</ul>`
    : '<p class="suave">Nada registrado ainda.</p>';
  return `<section class="tela">
    <div class="titulo-tela"><h1>Histórico</h1><p>O que o Launcher fez, do mais recente para o mais antigo.</p></div>
    ${cartaoDiagnostico()}
    <article class="cartao">${lista}</article>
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
      <label class="opcao"><input type="checkbox" id="abertura-som" ${aberturaSomLigado() ? "checked" : ""} ${aberturaEscolhida() === "ignicao" ? "" : "disabled"} />
        <span>Som na abertura Ignição<small>Partida do motor, ronco e o clarão, junto com a animação.</small></span></label>
      <div class="ajuste"><div><b>Boas-vindas</b><small>A apresentação da primeira instalação.</small></div>
        <div class="lado"><button type="button" class="botao pequeno" data-acao="verBoasVindas">Ver de novo</button></div></div>
    </article>
    <article class="cartao">
      <div class="cartao-topo"><h3>Atualizações</h3></div>
      <label class="opcao"><input type="checkbox" id="avisar-versao" ${estado.preferencias.avisarVersaoNova ? "checked" : ""} />
        <span>Procurar versão nova sozinho<small>O Launcher procura ao abrir e a cada 6 horas, e avisa quando houver.</small></span></label>
      <label class="opcao"><input type="checkbox" id="atualizar-sozinho" ${estado.preferencias.atualizarSozinho ? "checked" : ""} ${estado.preferencias.avisarVersaoNova ? "" : "disabled"} />
        <span>Instalar sozinho<small>Encontrou versão nova e o jogo está fechado: baixa, confere e instala, com backup. Desligado, ele só avisa e você decide.</small></span></label>
    </article>
    ${cartaoSensorRe()}
    ${cartaoDiagnostico()}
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


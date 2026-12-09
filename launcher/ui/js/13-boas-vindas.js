// MaxDevMod Launcher — Boas-vindas (dono 2026-12-09): só na primeira instalação, depois da abertura. Quatro passos
// como quatro marchas: quem somos, gratuito de verdade, o que vem no caminhão e a partida. Cada troca de passo é uma
// troca de marcha (as faixas de luz do fundo aceleram). Quem decide se é a primeira vez é o Rust (`boas_vindas.rs`);
// visto (ou pulado) uma vez, não volta. Configurações › "Ver as boas-vindas" mostra de novo.
// Parte de ui/js, carregada em ordem pelo index.html (escopo global comum com as outras partes).

"use strict";

const BV_ICONES = {
  tela: '<svg viewBox="0 0 24 24"><rect x="3" y="5" width="18" height="12" rx="2"/><path d="M9 20h6M12 17v3"/></svg>',
  celular: '<svg viewBox="0 0 24 24"><rect x="7" y="2.5" width="10" height="19" rx="2.2"/><path d="M11 18.5h2"/></svg>',
  volante: '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="8.5"/><circle cx="12" cy="12" r="2.2"/><path d="M3.8 10.5l6.1 1M20.2 10.5l-6.1 1M12 14.2v6.3"/></svg>',
  mapa: '<svg viewBox="0 0 24 24"><path d="M9 4.5l-5 2v13l5-2 6 2 5-2v-13l-5 2z"/><path d="M9 4.5v13M15 6.5v13"/></svg>',
  pessoa: '<svg viewBox="0 0 24 24"><circle cx="12" cy="5.5" r="2.2"/><path d="M12 8.5v6M8.5 11l3.5-2.5 3.5 2.5M9.5 21l2.5-6.5 2.5 6.5"/></svg>',
  chuva: '<svg viewBox="0 0 24 24"><path d="M7 15.5a4.5 4.5 0 0 1 .6-9 5.5 5.5 0 0 1 10.3 1.6A3.7 3.7 0 0 1 17.5 15.5z"/><path d="M8.5 18.5l-1 2M12.5 18.5l-1 2M16.5 18.5l-1 2"/></svg>',
  certo: '<svg viewBox="0 0 24 24"><path d="M5 12.5l4.5 4.5L19 7.5"/></svg>',
  escudo: '<svg viewBox="0 0 24 24"><path d="M12 3l7.5 3v5.5c0 4.6-3.2 8.2-7.5 9.5-4.3-1.3-7.5-4.9-7.5-9.5V6z"/><path d="M12 8v4.5M12 15.5v.5"/></svg>',
  seta: '<svg viewBox="0 0 24 24"><path d="M5 12h14M13 6l6 6-6 6"/></svg>',
  volta: '<svg viewBox="0 0 24 24"><path d="M19 12H5M11 6l-6 6 6 6"/></svg>',
};

const BV_RECURSOS = [
  ["tela", "Tela do caminhão", "Uma tela de verdade no painel da cabine, do seu jeito."],
  ["celular", "Celular no jogo", "Apps, avisos e o caminhão inteiro na palma da mão."],
  ["volante", "Volante pelo celular", "Acelerador e freio na tela do seu próprio celular."],
  ["mapa", "Mapa Vivo", "O GPS lê o mapa do próprio jogo, até o dos mapas pagos."],
  ["pessoa", "Modo Personagem", "Desça da cabine e ande a pé, em primeira ou terceira pessoa."],
  ["chuva", "Sujeira e clima", "O caminhão suja na terra e a chuva lava, como na estrada."],
];

const BV_MARCHAS = ["Partida", "Gratuito", "No caminhão", "Pronto"];

function bvTitulo(linhas) {
  return `<h1 class="bv-titulo">${linhas.map((l, i) => `<span class="bv-linha"><span style="--i:${i}">${l}</span></span>`).join("")}</h1>`;
}

function bvOdometro() {
  // Cada algarismo é uma fita de 0 a 9 duas vezes: rola uma volta e meia e para no zero.
  const fita = Array.from({ length: 20 }, (_, i) => `<b>${i % 10}</b>`).join("");
  const casa = (i) => `<span class="bv-casa" style="--i:${i}"><span class="bv-fita">${fita}</span></span>`;
  return `<div class="bv-odometro" aria-label="R$ 0,00"><em>R$</em>${casa(0)}<i>,</i>${casa(1)}${casa(2)}</div>`;
}

function bvMostrador() {
  let marcas = "";
  for (let i = 0; i <= 24; i++) {
    const a = ((-135 + i * 11.25) * Math.PI) / 180;
    const grande = i % 4 === 0;
    const r1 = grande ? 74 : 80;
    marcas += `<line x1="${(100 + r1 * Math.sin(a)).toFixed(1)}" y1="${(100 - r1 * Math.cos(a)).toFixed(1)}" x2="${(100 + 86 * Math.sin(a)).toFixed(1)}" y2="${(100 - 86 * Math.cos(a)).toFixed(1)}" class="${grande ? "g" : ""}${i >= 20 ? " r" : ""}" />`;
  }
  return `<svg class="bv-mostrador" viewBox="0 0 200 200" aria-hidden="true">
      <defs>
        <linearGradient id="bv-arco" x1="0" y1="1" x2="1" y2="0"><stop offset="0" stop-color="#e2242b"/><stop offset="1" stop-color="#ff7a6e"/></linearGradient>
        <radialGradient id="bv-miolo"><stop offset="0" stop-color="#1b1f26"/><stop offset="1" stop-color="#0a0b0e"/></radialGradient>
      </defs>
      <circle cx="100" cy="100" r="96" class="bv-aro"/>
      <circle cx="100" cy="100" r="90" fill="url(#bv-miolo)"/>
      <circle cx="100" cy="100" r="86" class="bv-trilho"/>
      <circle cx="100" cy="100" r="86" class="bv-cheio"/>
      <g class="bv-marcas">${marcas}</g>
      <text x="100" y="66" class="bv-rotulo">QUANTO CUSTA</text>
      <g class="bv-ponteiro"><path d="M98.4 100 L100 24 L101.6 100 Z"/><circle cx="100" cy="100" r="7"/></g>
    </svg>`;
}

function boasVindasHTML() {
  const recursos = BV_RECURSOS.map(([icone, nome, texto], i) => `
      <div class="bv-recurso" style="--i:${i}">
        <span class="bv-recurso-icone">${BV_ICONES[icone]}</span>
        <strong>${nome}</strong><p>${texto}</p>
      </div>`).join("");
  return `
    <canvas class="bv-canvas" aria-hidden="true"></canvas>
    <div class="bv-faixas" aria-hidden="true"><i></i><i></i><i></i></div>
    <div class="bv-brilho" aria-hidden="true"></div>
    <button type="button" class="bv-pular" data-bv="pular">Pular</button>
    <div class="bv-palco">
      <section class="bv-passo" data-passo="0">
        <div class="bv-chamada"><span class="marca-sinal"></span>Primeira partida</div>
        <div class="bv-logo"><img src="marca/maxdevmod-logo.png" alt="MaxDevMod" /><i class="bv-reflexo"></i></div>
        ${bvTitulo(["Sua estrada", "acabou de ficar maior."])}
        <p class="bv-sub">Tela no painel, celular na mão, Mapa Vivo, personagem a pé e muito mais, dentro do
          Euro Truck Simulator 2 e do American Truck Simulator.</p>
      </section>

      <section class="bv-passo bv-gratis" data-passo="1">
        <div class="bv-painel">
          ${bvMostrador()}
          <div class="bv-leitura">
            ${bvOdometro()}
            <span class="bv-carimbo">Para sempre</span>
          </div>
        </div>
        <div class="bv-texto">
          <div class="bv-chamada"><span class="marca-sinal"></span>Sem letra miúda</div>
          ${bvTitulo(["Gratuito.", "De verdade."])}
          <p class="bv-sub">O MaxDevMod não cobra nada: nem para baixar, nem para atualizar. Feito por quem joga, para
            quem joga.</p>
          <ul class="bv-selos">
            <li style="--i:0">${BV_ICONES.certo}Sem assinatura</li>
            <li style="--i:1">${BV_ICONES.certo}Sem mensalidade</li>
            <li style="--i:2">${BV_ICONES.certo}Atualizações de graça</li>
          </ul>
          <div class="bv-golpe">
            ${BV_ICONES.escudo}
            <div><b>Alguém te cobrou por ele? Foi golpe.</b>
              <span>Baixe só da página oficial do MaxDevMod.</span></div>
            <button type="button" class="botao pequeno" data-link="${RELEASES}">${ICONES.externo}Página oficial</button>
          </div>
        </div>
      </section>

      <section class="bv-passo bv-carga" data-passo="2">
        <div class="bv-chamada"><span class="marca-sinal"></span>O que vem no caminhão</div>
        ${bvTitulo(["Tudo isso, dentro do jogo."])}
        <div class="bv-recursos">${recursos}</div>
      </section>

      <section class="bv-passo bv-final" data-passo="3">
        <div class="bv-chamada"><span class="marca-sinal"></span>Tudo pronto</div>
        ${bvTitulo(["Bora dar a partida?"])}
        <ol class="bv-rota">
          <li style="--i:0"><span>1</span><b>Instale o plugin</b><small>Na tela Instalação, com um clique.</small></li>
          <li style="--i:1"><span>2</span><b>Abra o jogo</b><small>ETS2 ou ATS, como sempre.</small></li>
          <li style="--i:2"><span>3</span><b>Boa viagem</b><small>Tudo aparece dentro do jogo.</small></li>
        </ol>
        <div class="bv-ignicao">
          <button type="button" class="bv-start" data-bv="partida" aria-label="Dar a partida: ir para a Instalação">
            <span class="bv-start-anel"></span>
            <span class="bv-start-miolo"><small>Engine</small><b>Partida</b><small>Start · Stop</small></span>
          </button>
          <button type="button" class="bv-explorar" data-bv="explorar">Só quero explorar o Launcher</button>
        </div>
      </section>
    </div>

    <footer class="bv-rodape">
      <div class="bv-cambio" role="tablist" aria-label="Passos">
        ${BV_MARCHAS.map((m, i) => `<button type="button" role="tab" data-bv-ir="${i}"><span>${i + 1}</span>${m}</button>`).join("")}
      </div>
      <div class="bv-nav">
        <button type="button" class="botao" data-bv="voltar">${BV_ICONES.volta}Voltar</button>
        <button type="button" class="botao principal" data-bv="seguir">Próximo${BV_ICONES.seta}</button>
      </div>
    </footer>`;
}

// O fundo: faixas de luz (lanternas vermelhas, alguns faróis) vindo de um ponto de fuga, que o mouse empurra de leve.
// `turbo` acelera por um instante (a troca de marcha) e volta ao giro de cruzeiro.
function bvEstrada(canvas, calmo) {
  const ctx = canvas.getContext("2d");
  const dpr = Math.min(window.devicePixelRatio || 1, 2);
  let W = 0, H = 0;
  const medir = () => {
    W = canvas.clientWidth; H = canvas.clientHeight;
    canvas.width = Math.round(W * dpr); canvas.height = Math.round(H * dpr);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  };
  medir();
  window.addEventListener("resize", medir);
  const rnd = (a, b) => a + Math.random() * (b - a);
  const CORES = ["255,42,48", "255,42,48", "255,42,48", "255,90,70", "255,244,228", "255,176,70"];
  const nova = (longe) => ({ x: rnd(-6, 6), y: rnd(-3.2, 3.2), z: longe ? rnd(6, 9) : rnd(0.4, 9), cor: CORES[(Math.random() * CORES.length) | 0], w: rnd(0.6, 2.2) });
  const faixas = Array.from({ length: calmo ? 60 : 170 }, () => nova(false));
  let velocidade = calmo ? 0.25 : 1.1, alvo = velocidade, turbo = 0, vivo = true, antes = performance.now();
  let fx = 0, fy = 0, mx = 0, my = 0;
  const mover = (ev) => { mx = (ev.clientX / innerWidth - 0.5) * 2; my = (ev.clientY / innerHeight - 0.5) * 2; };
  window.addEventListener("pointermove", mover);
  const quadro = (agora) => {
    if (!vivo) return;
    const dt = Math.min(0.05, (agora - antes) / 1000);
    antes = agora;
    turbo *= Math.exp(-dt * 2.6);
    velocidade += (alvo - velocidade) * Math.min(1, dt * 3);
    const v = velocidade * (1 + turbo * 7);
    fx += (mx - fx) * Math.min(1, dt * 2); fy += (my - fy) * Math.min(1, dt * 2);
    const cx = W * 0.5 - fx * 40, cy = H * 0.46 - fy * 26, foco = Math.min(W, H) * 0.55;
    ctx.clearRect(0, 0, W, H);
    ctx.globalCompositeOperation = "lighter";
    for (const f of faixas) {
      const z0 = f.z;
      f.z -= v * dt * 2.2;
      if (f.z < 0.25) { Object.assign(f, nova(true)); continue; }
      const cauda = Math.min(9, z0 + 0.12 + v * 0.09);
      const [x1, y1] = [cx + (f.x * foco) / f.z, cy + (f.y * foco) / f.z];
      const [x2, y2] = [cx + (f.x * foco) / cauda, cy + (f.y * foco) / cauda];
      const perto = Math.max(0, 1 - f.z / 9);
      const g = ctx.createLinearGradient(x2, y2, x1, y1);
      g.addColorStop(0, `rgba(${f.cor},0)`);
      g.addColorStop(1, `rgba(${f.cor},${(0.08 + perto * 0.75).toFixed(3)})`);
      ctx.strokeStyle = g;
      ctx.lineWidth = f.w * (0.3 + perto * 1.6);
      ctx.lineCap = "round";
      ctx.beginPath(); ctx.moveTo(x2, y2); ctx.lineTo(x1, y1); ctx.stroke();
    }
    ctx.globalCompositeOperation = "source-over";
    requestAnimationFrame(quadro);
  };
  requestAnimationFrame(quadro);
  return {
    marcha: () => { turbo = calmo ? 0.15 : 1; },
    arrancar: () => { turbo = 1.6; alvo = calmo ? 0.6 : 4; },
    parar: () => { vivo = false; window.removeEventListener("resize", medir); window.removeEventListener("pointermove", mover); },
  };
}

function bvEsperarAbertura() {
  return new Promise((pronto) => {
    const inicio = Date.now();
    const olhar = () => (!document.getElementById("abertura") || Date.now() - inicio > 9000 ? pronto() : setTimeout(olhar, 120));
    olhar();
  });
}

async function boasVindas(forcar) {
  if (document.getElementById("boas-vindas")) return;
  if (!forcar) {
    if (CAPTURA?.has("captura") && !CAPTURA.has("boasvindas")) return;
    const mostrar = await chamar("boas_vindas").catch(() => false);
    if (!mostrar) return;
    await bvEsperarAbertura();
  }
  const calmo = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const el = document.createElement("div");
  el.id = "boas-vindas";
  el.className = calmo ? "bv-calmo" : "";
  el.setAttribute("role", "dialog");
  el.setAttribute("aria-modal", "true");
  el.setAttribute("aria-label", "Boas-vindas ao MaxDevMod");
  el.innerHTML = boasVindasHTML();
  document.body.appendChild(el);
  const estrada = bvEstrada(el.querySelector(".bv-canvas"), calmo);
  const passos = [...el.querySelectorAll(".bv-passo")];
  let atual = -1;

  const ir = (n) => {
    n = Math.max(0, Math.min(passos.length - 1, n));
    if (n === atual) return;
    const indo = n > atual;
    passos.forEach((p, i) => {
      p.classList.toggle("ativo", i === n);
      p.classList.toggle("antes", i < n);
      p.classList.toggle("depois", i > n);
      p.inert = i !== n;
    });
    el.querySelectorAll("[data-bv-ir]").forEach((b, i) => {
      b.classList.toggle("ativo", i === n);
      b.classList.toggle("feito", i < n);
      b.setAttribute("aria-selected", i === n);
    });
    el.style.setProperty("--progresso", n / (passos.length - 1));
    el.querySelector('[data-bv="voltar"]').disabled = n === 0;
    el.querySelector('[data-bv="seguir"]').hidden = n === passos.length - 1;
    el.dataset.passo = n;
    el.classList.toggle("bv-recuando", !indo);
    if (atual >= 0) estrada.marcha();
    atual = n;
  };

  const sair = (tela) => {
    if (el.classList.contains("bv-saindo")) return;
    chamar("boas_vindas_vista").catch(() => {});
    el.classList.add("bv-saindo");
    estrada.arrancar();
    window.removeEventListener("keydown", teclas, true);
    if (tela) document.querySelector(`#menu button[data-tela="${tela}"]`)?.click();
    setTimeout(() => { estrada.parar(); el.remove(); }, calmo ? 250 : 900);
  };

  function teclas(ev) {
    if (ev.key === "ArrowRight" || (ev.key === "Enter" && !ev.target.closest?.("button"))) { ev.preventDefault(); ir(atual + 1); }
    else if (ev.key === "ArrowLeft") { ev.preventDefault(); ir(atual - 1); }
    else if (ev.key === "Escape") { ev.preventDefault(); sair(); }
  }
  window.addEventListener("keydown", teclas, true);

  el.addEventListener("click", (ev) => {
    const b = ev.target.closest("button");
    if (!b) return;
    if (b.dataset.bvIr) ir(Number(b.dataset.bvIr));
    else if (b.dataset.bv === "seguir") ir(atual + 1);
    else if (b.dataset.bv === "voltar") ir(atual - 1);
    else if (b.dataset.bv === "pular" || b.dataset.bv === "explorar") sair();
    else if (b.dataset.bv === "partida") sair("instalacao");
  });

  // O brilho que segue o mouse nos cartões dos recursos.
  el.querySelectorAll(".bv-recurso").forEach((c) => {
    c.addEventListener("pointermove", (ev) => {
      const r = c.getBoundingClientRect();
      const x = (ev.clientX - r.left) / r.width, y = (ev.clientY - r.top) / r.height;
      c.style.setProperty("--mx", `${(x * 100).toFixed(1)}%`);
      c.style.setProperty("--my", `${(y * 100).toFixed(1)}%`);
      c.style.setProperty("--rx", `${((0.5 - y) * 8).toFixed(2)}deg`);
      c.style.setProperty("--ry", `${((x - 0.5) * 10).toFixed(2)}deg`);
    });
    c.addEventListener("pointerleave", () => { c.style.setProperty("--rx", "0deg"); c.style.setProperty("--ry", "0deg"); });
  });

  requestAnimationFrame(() => { el.classList.add("bv-entrando"); ir(0); el.querySelector('[data-bv="seguir"]').focus({ preventScroll: true }); });
}

boasVindas(false);

// MaxDevMod Launcher — Abertura animada (Ignição, Caminhão, Velocímetro).
// Parte de ui/js, carregada em ordem pelo index.html (escopo global comum com as outras partes).

"use strict";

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

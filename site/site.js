// MaxDevMod Launcher — site. Procura nas releases públicas do GitHub o Launcher mais novo (um arquivo .exe com
// "launcher" no nome) e aponta os botões para ele, com versão, data e tamanho. Assim o site se atualiza sozinho quando
// uma versão nova é publicada. Sem rede ou sem Launcher publicado ainda: usa o que estiver em /versao.json.

"use strict";

const REPO = "Mateuslima09/MaxDevMod";
const RELEASES = `https://github.com/${REPO}/releases`;

const mb = (bytes) => `${(bytes / 1048576).toLocaleString("pt-BR", { maximumFractionDigits: 1 })} MB`;
const data = (iso) => new Date(iso).toLocaleDateString("pt-BR", { day: "2-digit", month: "long", year: "numeric" });
const semV = (tag) => String(tag ?? "").replace(/^[^0-9]*/, "");

function preencher(campo, valor) {
  document.querySelectorAll(`[data-ficha="${campo}"]`).forEach((el) => { el.textContent = valor; });
}

function aplicar(info) {
  const estado = document.querySelector("[data-estado-download]");
  const alternativa = document.querySelector("[data-alternativa]");
  if (info.mod) document.querySelectorAll("[data-versao-mod]").forEach((el) => { el.textContent = info.mod; });
  if (info.launcher?.url) {
    preencher("versao", info.launcher.versao);
    preencher("data", info.launcher.data ? data(info.launcher.data) : "—");
    preencher("tamanho", info.launcher.tamanho ? mb(info.launcher.tamanho) : "—");
    document.querySelectorAll("[data-download]").forEach((a) => {
      a.href = info.launcher.url;
      a.setAttribute("download", "");
      const texto = a.querySelector("[data-botao-texto]");
      if (texto) texto.textContent = `Baixar o Launcher ${info.launcher.versao}`;
    });
    const curta = document.querySelector("[data-ficha-curta]");
    if (curta) curta.textContent = `Versão ${info.launcher.versao}${info.launcher.tamanho ? ` · ${mb(info.launcher.tamanho)}` : ""} · Windows 10 e 11, 64 bits`;
    if (estado) estado.textContent = "Pronto para baixar. Ele traz o MaxDevMod mais novo sozinho.";
    return;
  }
  // Ainda sem Launcher publicado: o instalador do MaxDevMod como caminho, e o aviso honesto.
  preencher("versao", info.mod ? `MaxDevMod ${info.mod} (instalador)` : "em breve");
  if (estado) {
    estado.textContent = `O Launcher${info.launcher?.versao ? ` ${info.launcher.versao}` : ""} está chegando. Enquanto isso, baixe o instalador do MaxDevMod; o Launcher reconhece essa instalação quando sair.`;
  }
  if (info.instalador?.url) {
    document.querySelectorAll("[data-download]").forEach((a) => {
      a.href = info.instalador.url;
      const texto = a.querySelector("[data-botao-texto]");
      if (texto) texto.textContent = `Baixar o MaxDevMod ${info.mod ?? ""}`.trim();
    });
    preencher("data", info.instalador.data ? data(info.instalador.data) : "—");
    preencher("tamanho", info.instalador.tamanho ? mb(info.instalador.tamanho) : "—");
    if (alternativa) {
      alternativa.hidden = false;
      alternativa.textContent = "Quando o Launcher sair, este botão passa a baixar ele automaticamente.";
    }
  }
}

async function doGitHub() {
  const resposta = await fetch(`https://api.github.com/repos/${REPO}/releases?per_page=30`, {
    headers: { Accept: "application/vnd.github+json" },
  });
  if (!resposta.ok) throw new Error(`GitHub ${resposta.status}`);
  const releases = (await resposta.json()).filter((r) => !r.draft && !r.prerelease);
  // A mais nova primeiro, pela data de publicação: o GitHub ordena pela data do commit da tag, e as tags do Launcher
  // saem do mesmo commit (2026-12-09: o site ficou na 0.4.1 com a 0.4.3 publicada).
  releases.sort((a, b) => Date.parse(b.published_at) - Date.parse(a.published_at));
  const info = { mod: null, launcher: null, instalador: null };
  for (const r of releases) {
    const launcher = r.assets.find((a) => /launcher/i.test(a.name) && /\.exe$/i.test(a.name));
    if (launcher && !info.launcher) {
      info.launcher = { versao: semV(r.tag_name.replace(/^launcher-?/i, "")), url: launcher.browser_download_url, tamanho: launcher.size, data: r.published_at };
    }
    const instalador = r.assets.find((a) => /setup\.exe$/i.test(a.name) && !/launcher/i.test(a.name));
    if (instalador && !info.instalador) {
      info.mod = semV(r.tag_name);
      info.instalador = { url: instalador.browser_download_url, tamanho: instalador.size, data: r.published_at };
    }
  }
  return info;
}

async function doArquivo() {
  const resposta = await fetch("/versao.json", { cache: "no-cache" });
  if (!resposta.ok) throw new Error("versao.json");
  return resposta.json();
}

(async () => {
  let reserva = null;
  try { reserva = await doArquivo(); } catch {}
  try {
    const gh = await doGitHub();
    // O que o GitHub não disse vem do arquivo do site.
    aplicar({
      mod: gh.mod ?? reserva?.mod,
      launcher: gh.launcher ?? reserva?.launcher,
      instalador: gh.instalador ?? reserva?.instalador,
    });
  } catch {
    if (reserva) aplicar(reserva);
    else document.querySelectorAll("[data-download]").forEach((a) => { a.href = RELEASES; });
  }
})();

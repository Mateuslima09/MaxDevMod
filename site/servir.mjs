// Serve o site localmente para revisar: node site/servir.mjs [porta]   (padrão 5190, só em 127.0.0.1).
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, join, normalize, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const raiz = resolve(fileURLToPath(new URL(".", import.meta.url)));
const porta = Number(process.argv[2] ?? 5190);
const tipos = { ".html": "text/html; charset=utf-8", ".css": "text/css", ".js": "text/javascript", ".json": "application/json", ".png": "image/png", ".woff2": "font/woff2", ".svg": "image/svg+xml" };

createServer(async (req, res) => {
  const caminho = decodeURIComponent(new URL(req.url, "http://x").pathname);
  const arquivo = normalize(join(raiz, caminho === "/" ? "index.html" : extname(caminho) ? caminho : `${caminho}.html`));
  if (!arquivo.startsWith(raiz)) return res.writeHead(403).end();
  try {
    const dados = await readFile(arquivo);
    res.writeHead(200, { "content-type": tipos[extname(arquivo)] ?? "application/octet-stream" }).end(dados);
  } catch {
    res.writeHead(404).end("não encontrado");
  }
}).listen(porta, "127.0.0.1", () => console.log(`site em http://127.0.0.1:${porta}`));

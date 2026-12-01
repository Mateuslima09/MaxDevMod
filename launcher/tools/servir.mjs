// Serve launcher/ui num navegador comum, para revisar a interface em "prévia" (dados simulados).
// Uso: node launcher/tools/servir.mjs [porta]   (padrão 5180). Só escuta em 127.0.0.1.
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, join, normalize, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const raiz = resolve(fileURLToPath(new URL("../ui", import.meta.url)));
const porta = Number(process.argv[2] ?? 5180);
const tipos = { ".html": "text/html", ".css": "text/css", ".js": "text/javascript", ".png": "image/png", ".woff2": "font/woff2", ".svg": "image/svg+xml" };

createServer(async (req, res) => {
  const caminho = decodeURIComponent(new URL(req.url, "http://x").pathname);
  const arquivo = normalize(join(raiz, caminho === "/" ? "index.html" : caminho));
  if (!arquivo.startsWith(raiz)) {
    res.writeHead(403).end();
    return;
  }
  try {
    const dados = await readFile(arquivo);
    res.writeHead(200, { "content-type": tipos[extname(arquivo)] ?? "application/octet-stream", "cache-control": "no-store" }).end(dados);
  } catch {
    res.writeHead(404).end("não encontrado");
  }
}).listen(porta, "127.0.0.1", () => console.log(`Launcher (prévia) em http://127.0.0.1:${porta}`));

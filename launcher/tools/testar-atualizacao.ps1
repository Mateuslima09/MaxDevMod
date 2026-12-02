# Teste de ponta a ponta da atualização, sem tocar na instalação real do MaxDevMod.
#
# Monta numa pasta temporária: uma CÓPIA da pasta do Launcher instalado, uma release 0.4.2 de teste (feita pela
# ferramenta de publicação real), uma chave de teste descartável que assina o manifesto, e um servidor local.
# Roda o fluxo real (tests/ponta_a_ponta.rs) em quatro cenários: sucesso, pacote adulterado, manifesto adulterado
# e MaxDevMod aberto (arquivo em uso). No fim confere que a cópia do app está byte a byte onde devia.
#
# Uso: powershell -ExecutionPolicy Bypass -File launcher\tools\testar-atualizacao.ps1

$ErrorActionPreference = "Stop"
$raiz = Resolve-Path (Join-Path $PSScriptRoot "..\..")
$tmp = Join-Path ([IO.Path]::GetTempPath()) ("maxdev-e2e-" + [guid]::NewGuid().ToString("N").Substring(0, 8))
$porta = 5181
New-Item -ItemType Directory -Force $tmp | Out-Null
Write-Host "Pasta de teste: $tmp"

function Hash-Pasta($pasta) {
  Get-ChildItem $pasta -Recurse -File | Sort-Object FullName | ForEach-Object {
    $_.FullName.Substring($pasta.Length) + "=" + (Get-FileHash $_.FullName -Algorithm SHA256).Hash
  }
}

# 1. Cópia do Launcher instalado (a original nunca é usada). Desde a 0.4.1 a atualização troca o próprio Launcher.
$appReal = Join-Path $env:LOCALAPPDATA "Programs\MaxDevMod"
if (-not (Test-Path (Join-Path $appReal "MaxDevMod.exe"))) { throw "MaxDevMod Launcher não instalado em $appReal" }
$fonte = Join-Path $tmp "fonte-0.4.2"
Copy-Item $appReal $fonte -Recurse
Remove-Item (Join-Path $fonte "uninstall.exe") -ErrorAction SilentlyContinue
# A "versão nova": um arquivo mudado, um arquivo novo e o executável do Launcher diferente (um byte a mais no fim:
# o Windows ignora, o SHA-256 muda, então ele também é trocado, como numa release de verdade).
Set-Content (Join-Path $fonte "THIRD_PARTY_NOTICES.md") -Value "versão de teste 0.4.2" -Encoding utf8
New-Item -ItemType Directory -Force (Join-Path $fonte "ui\teste") | Out-Null
Set-Content (Join-Path $fonte "ui\teste\novo.txt") -Value "arquivo novo da 0.4.2" -Encoding utf8
[IO.File]::AppendAllText((Join-Path $fonte "MaxDevMod.exe"), "0")

# 2. Ferramentas.
Push-Location $raiz
cargo build -p maxdev-launcher --bin maxdev-publicar --quiet
if ($LASTEXITCODE) { throw "build falhou" }
cargo test -p maxdev-launcher --test ponta_a_ponta --no-run --quiet
if ($LASTEXITCODE) { throw "build dos testes falhou" }
Pop-Location
$publicar = Join-Path $raiz "target\debug\maxdev-publicar.exe"

# 3. Release de teste + chave de teste (descartável, só nesta pasta).
$servidor = Join-Path $tmp "servidor"
& $publicar --app $fonte --versao 0.4.2 --data 2026-12-02 --tag launcher-v0.4.2 --saida (Join-Path $servidor "launcher-v0.4.2") --origem "http://127.0.0.1:$porta/" --launcher-minimo 0.4.1 | Out-Null
if ($LASTEXITCODE) { throw "publicação falhou" }
Move-Item (Join-Path $servidor "launcher-v0.4.2\maxdevmod-manifesto.json") (Join-Path $servidor "maxdevmod-manifesto.json")
$chave = Join-Path $tmp "teste.key"
Push-Location $raiz; npx.cmd @tauri-apps/cli signer generate --ci -p "teste" -w $chave -f *> $null; Pop-Location
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = "teste"
Push-Location $raiz; npx.cmd @tauri-apps/cli signer sign -f $chave (Join-Path $servidor "maxdevmod-manifesto.json") *> $null; Pop-Location
Remove-Item Env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD
if (-not (Test-Path (Join-Path $servidor "maxdevmod-manifesto.json.sig"))) { throw "assinatura não foi gerada" }

# 4. Servidor local (só 127.0.0.1).
$servidorJs = Join-Path $tmp "servidor.mjs"
@"
import { createServer } from 'node:http'; import { readFile } from 'node:fs/promises'; import { join, normalize } from 'node:path';
const raiz = process.argv[2];
createServer(async (q, r) => { const f = normalize(join(raiz, decodeURIComponent(new URL(q.url, 'http://x').pathname)));
  if (!f.startsWith(raiz)) { r.writeHead(403).end(); return; }
  try { const d = await readFile(f); r.writeHead(200, { 'content-length': d.length }).end(d); } catch { r.writeHead(404).end(); } }).listen($porta, '127.0.0.1');
"@ | Set-Content $servidorJs -Encoding utf8
$no = Start-Process node -ArgumentList "`"$servidorJs`"", "`"$servidor`"" -PassThru -WindowStyle Hidden
Start-Sleep -Milliseconds 700

$env:MAXDEV_CHAVE_TESTE = (Get-Content "$chave.pub" -Raw).Trim()
$env:MAXDEV_MANIFESTO_TESTE = "http://127.0.0.1:$porta/maxdevmod-manifesto.json"
$env:MAXDEV_ORIGEM_TESTE = "http://127.0.0.1:$porta/"

$falhas = 0
function Cenario($nome, $esperado, [scriptblock]$antes, [scriptblock]$depois) {
  $app = Join-Path $tmp "app-$nome"
  Copy-Item $appReal $app -Recurse
  $env:MAXDEV_PASTA_APP_TESTE = $app
  $env:MAXDEV_DADOS_TESTE = Join-Path $tmp "dados-$nome"
  $env:MAXDEV_ESPERADO = $esperado
  $original = Hash-Pasta $app
  $estado = if ($antes) { & $antes $app } else { $null }
  Push-Location $raiz
  $saida = cargo test -p maxdev-launcher --test ponta_a_ponta --quiet -- --ignored --nocapture 2>&1 | Out-String
  $ok = $LASTEXITCODE -eq 0
  Pop-Location
  if ($depois) { & $depois $estado }
  $final = Hash-Pasta $app
  if ($esperado -eq "sucesso") {
    $alvo = Hash-Pasta $fonte
    $faltando = $alvo | Where-Object { $final -notcontains $_ }
    $intacto = -not $faltando
  } else {
    $intacto = -not (Compare-Object $original $final)
  }
  $linha = ($saida -split "`n" | Where-Object { $_ -match "etapas|falha:" }) -join " | "
  if ($ok -and $intacto) { Write-Host "[OK]    $nome -> $esperado   $linha" -ForegroundColor Green }
  else { Write-Host "[FALHOU] $nome (teste: $ok, pasta certa: $intacto)`n$saida" -ForegroundColor Red; $script:falhas++ }
}

try {
  Cenario "sucesso" "sucesso" $null $null
  # O Launcher rodando (o caso normal: é ele que se atualiza). Um executável em execução pode ser renomeado, mas
  # não sobrescrito; a troca põe o velho de lado (*.maxdev-velho) e o novo no lugar. Para ter um processo de verdade
  # rodando daquele arquivo sem abrir o Launcher, a cópia do MaxDevMod.exe vira o ping do Windows por um minuto.
  Cenario "launcher-rodando" "sucesso" {
    param($app)
    $exe = Join-Path $app "MaxDevMod.exe"
    Copy-Item (Join-Path $env:WINDIR "System32\PING.EXE") $exe -Force
    $p = Start-Process $exe -ArgumentList "-n", "60", "127.0.0.1" -PassThru -WindowStyle Hidden
    Start-Sleep -Milliseconds 300
    $p
  } {
    param($p) Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue; $p.WaitForExit(5000) | Out-Null
    $velho = Join-Path $env:MAXDEV_PASTA_APP_TESTE "MaxDevMod.exe.maxdev-velho"
    if (-not (Test-Path $velho)) { throw "o executável velho não foi posto de lado" }
    Remove-Item $velho
  }
  Cenario "app-aberto" "arquivoEmUso" { param($app) [IO.File]::Open((Join-Path $app "MaxDevMod.exe"), "Open", "Read", "None") } { param($f) $f.Close() }
  # Pacote trocado no servidor depois de publicado: o SHA-256 não bate.
  $zip = Join-Path $servidor "launcher-v0.4.2\maxdevmod-0.4.2.zip"
  Copy-Item $zip "$zip.bom"
  $bytes = [IO.File]::ReadAllBytes($zip); $bytes[$bytes.Length - 100] = $bytes[$bytes.Length - 100] -bxor 0xFF; [IO.File]::WriteAllBytes($zip, $bytes)
  Cenario "pacote-adulterado" "hashIncorreto" $null $null
  Move-Item "$zip.bom" $zip -Force
  # Manifesto alterado depois de assinado: a assinatura não confere.
  $man = Join-Path $servidor "maxdevmod-manifesto.json"
  Copy-Item $man "$man.bom"
  (Get-Content $man -Raw).Replace('"canal": "estavel"', '"canal": "beta"') | Set-Content $man -Encoding utf8 -NoNewline
  Cenario "manifesto-adulterado" "assinaturaInvalida" $null $null
  Move-Item "$man.bom" $man -Force
} finally {
  Stop-Process -Id $no.Id -ErrorAction SilentlyContinue
  foreach ($v in "MAXDEV_CHAVE_TESTE", "MAXDEV_MANIFESTO_TESTE", "MAXDEV_ORIGEM_TESTE", "MAXDEV_PASTA_APP_TESTE", "MAXDEV_DADOS_TESTE", "MAXDEV_ESPERADO") { Remove-Item "Env:$v" -ErrorAction SilentlyContinue }
}
if ($falhas) { Write-Host "$falhas cenário(s) falharam. Pasta mantida: $tmp" -ForegroundColor Red; exit 1 }
Remove-Item $tmp -Recurse -Force
Write-Host "Todos os cenários passaram. Instalação real não foi tocada." -ForegroundColor Green

# Compila o MaxDevMod inteiro, na ordem certa, e confere o resultado (docs/ORGANIZACAO.md, Fase C).
#
#   powershell -ExecutionPolicy Bypass -File tools\compilar.ps1            # tudo
#   powershell -ExecutionPolicy Bypass -File tools\compilar.ps1 -Testes    # roda os testes antes
#   powershell -ExecutionPolicy Bypass -File tools\compilar.ps1 -SoLauncher
#
# Ordem: plugin (westplay.dll) -> páginas da cabine + app antigo (Tauri CLI, que gera ui/dist) -> plugin de novo (o
# Tauri não pode deixar um plugin velho no lugar) -> MaxDevMod Launcher (com o motor e as pessoas dentro).
# No fim, confere que o plugin é mais novo que o código dele e mostra o que foi gerado em target\release.
# Para instalar no PC depois: launcher\tools\etapa.ps1 -Etapa 4 -Acao instalar [-ComPlugin].
param(
    [switch]$Testes,
    [switch]$SoLauncher
)
$ErrorActionPreference = 'Stop'
$raiz = Resolve-Path (Join-Path $PSScriptRoot '..')
Set-Location $raiz

function Passo([string]$nome, [scriptblock]$acao) {
    Write-Host ""
    Write-Host "== $nome" -ForegroundColor Cyan
    $inicio = Get-Date
    & $acao
    if ($LASTEXITCODE -ne 0) { throw "Falhou: $nome (código $LASTEXITCODE)" }
    Write-Host ("   ok em {0:N0} s" -f ((Get-Date) - $inicio).TotalSeconds) -ForegroundColor DarkGray
}

if ($Testes) {
    Passo 'Testes em Rust' { cargo test --workspace }
    Passo 'Testes da interface' { npm.cmd --prefix ui test }
}

if (-not $SoLauncher) {
    Passo 'Plugin (westplay.dll)' { cargo build --release -p westplay-plugin }
    Passo 'Páginas da cabine e app antigo (Tauri)' { npx.cmd @tauri-apps/cli build --no-bundle --config app/tauri.release.conf.json }
    Passo 'Plugin de novo (garante o novo no lugar)' { cargo build --release -p westplay-plugin }
}
Passo 'MaxDevMod Launcher' { cargo build --release -p maxdev-launcher }

# O plugin tem de ser mais novo que o código dele: senão é um plugin velho e o jogo não vê as mudanças.
$dll = Get-Item 'target\release\westplay.dll'
$codigo = Get-ChildItem 'crates\plugin', 'crates\shared' -Recurse -File -Include *.rs, *.txt, *.toml |
    Sort-Object LastWriteTime -Descending | Select-Object -First 1
if ($dll.LastWriteTime -lt $codigo.LastWriteTime) {
    throw "O plugin parece velho: $($codigo.Name) mudou depois de westplay.dll. Rode de novo sem -SoLauncher."
}

Write-Host ""
Write-Host "== Pronto" -ForegroundColor Green
Get-Item 'target\release\westplay.dll', 'target\release\westplay.exe', 'target\release\maxdev-launcher.exe' -ErrorAction SilentlyContinue |
    ForEach-Object { "{0,-22} {1,8:N1} MB  {2:dd/MM HH:mm}" -f $_.Name, ($_.Length / 1MB), $_.LastWriteTime }

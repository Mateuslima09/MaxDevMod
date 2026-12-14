# MAXDEV MOD - Central de rastreamento (fase 1 e 2): testa, compila e instala.
# Rodar com o jogo e o MaxDevMod fechados (o .bat ao lado chama este script). Log: log_central.txt nesta pasta.
$ErrorActionPreference = 'Stop'
$aqui = $PSScriptRoot
$raiz = Resolve-Path (Join-Path $aqui '..\..')            # etapa7
$log = Join-Path $aqui 'log_central.txt'
$clog = Join-Path $aqui 'log_cargo_central.txt'
Start-Transcript -Path $log -Force | Out-Null
function Passo([string]$nome) { Write-Host ""; Write-Host "== $nome  ($(Get-Date -Format HH:mm:ss))" -ForegroundColor Cyan }
try {
    Passo '0. Conferindo se o jogo e o MaxDevMod estao fechados'
    foreach ($p in 'eurotrucks2', 'amtrucks', 'MaxDevMod', 'maxdev-launcher', 'westplay') {
        if (Get-Process -Name $p -ErrorAction SilentlyContinue) { throw "Feche primeiro: $p (inclusive pelo icone perto do relogio)." }
    }
    Set-Location $raiz

    Passo '1. Testes em Rust (ponte, plugin, host)'
    cmd /c "cargo test -p westplay-shared -p westplay-plugin -p westplay-host > `"$clog`" 2>&1"
    if ($LASTEXITCODE -ne 0) { throw "Testes em Rust falharam ($LASTEXITCODE): nada foi instalado. Veja log_cargo_central.txt" }

    Passo '2. Testes da interface (celular e central)'
    cmd /c "npm.cmd --prefix ui test -- src/handset src/shared >> `"$clog`" 2>&1"
    if ($LASTEXITCODE -ne 0) { throw "Testes da interface falharam ($LASTEXITCODE): nada foi instalado. Veja log_cargo_central.txt" }

    Passo '3. Compilar tudo (tools\compilar.ps1)'
    cmd /c "powershell -ExecutionPolicy Bypass -File tools\compilar.ps1 >> `"$clog`" 2>&1"
    if ($LASTEXITCODE -ne 0) { throw "Compilar falhou ($LASTEXITCODE): nada foi instalado. Veja log_cargo_central.txt" }

    Passo '4. Instalar (Etapa 7, com backup em Documents\MaxDevMod-backups)'
    & powershell -ExecutionPolicy Bypass -File (Join-Path $raiz 'launcher\tools\etapa.ps1') -Etapa 7 -Acao instalar
    if ($LASTEXITCODE -ne 0) { throw "Instalar falhou ($LASTEXITCODE)" }

    Write-Host ""
    Write-Host "FIM OK $(Get-Date -Format HH:mm:ss): abra o jogo e teste a Central (docs\central\CENTRAL.md)." -ForegroundColor Green
} catch {
    Write-Host ""
    Write-Host "FIM ERRO: $($_.Exception.Message)" -ForegroundColor Red
} finally {
    Stop-Transcript | Out-Null
}

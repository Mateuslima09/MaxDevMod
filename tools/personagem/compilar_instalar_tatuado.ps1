# MAXDEV MOD - padrao de animacao v1.1, teste no Tatuado: gera o parar novo, converte, testa, compila e instala.
# Rodar com o jogo e o MaxDevMod fechados (o .bat ao lado chama este script). Log: log_tatuado.txt nesta pasta.
param([switch]$SoCodigo)
$ErrorActionPreference = 'Stop'
$aqui = $PSScriptRoot
$raiz = Resolve-Path (Join-Path $aqui '..\..')            # etapa7
$log = Join-Path $aqui 'log_tatuado.txt'
Start-Transcript -Path $log -Force | Out-Null
function Passo([string]$nome) { Write-Host ""; Write-Host "== $nome  ($(Get-Date -Format HH:mm:ss))" -ForegroundColor Cyan }
try {
    Passo '0. Conferindo se o jogo e o MaxDevMod estao fechados'
    foreach ($p in 'eurotrucks2', 'amtrucks', 'MaxDevMod', 'maxdev-launcher', 'westplay') {
        if (Get-Process -Name $p -ErrorAction SilentlyContinue) { throw "Feche primeiro: $p (inclusive pelo icone perto do relogio)." }
    }

    $B = Join-Path $env:LOCALAPPDATA 'Programs\Blender 3.6\blender.exe'
    $T = Join-Path $raiz 'tools\personagem'
    $cena = Join-Path $env:USERPROFILE 'Documents\MaxDevMod\personagem_scs\fonte\Pesonagem novos\pesonagem 4\mixamo\tatuado_animado.blend'
    $conv = Join-Path $env:LOCALAPPDATA 'Programs\SCS Conversion Tools\bin\win_x64\tools'
    $cache = Join-Path $env:LOCALAPPDATA 'Programs\SCS Conversion Tools\rsrc\linked_wp\@cache'
    $inst = Join-Path $env:LOCALAPPDATA 'WestPlay\personagem'
    $bkp = Join-Path $env:USERPROFILE 'Documents\MaxDevMod\personagem_scs\backup-parar-v2'
    foreach ($f in $B, $cena, $conv) { if (-not (Test-Path $f)) { throw "Nao achei: $f" } }

    if (-not $SoCodigo) {
    Passo '1. Copias de seguranca'
    New-Item -ItemType Directory -Force $bkp | Out-Null
    if (-not (Test-Path (Join-Path $bkp 'tatuado_animado.blend'))) { Copy-Item $cena (Join-Path $bkp 'tatuado_animado.blend') }
    $pma = Join-Path $inst 'model\westplay\tatuado\anim\settle.pma'
    if ((Test-Path $pma) -and -not (Test-Path (Join-Path $bkp 'settle.pma'))) { Copy-Item $pma (Join-Path $bkp 'settle.pma') }
    Write-Host "   em $bkp"

    Passo '2. Blender: o parar novo (16 pedacos de 26 quadros)'
    & $B -b $cena --python-exit-code 1 --python (Join-Path $T 'transicao_parar_v2.py') -- ambos 26
    if ($LASTEXITCODE -ne 0) { throw "Blender falhou ($LASTEXITCODE)" }

    Passo '3. Blender: exportar a animacao settle para a SCS'
    & $B -b $cena --python-exit-code 1 --python (Join-Path $T 'exportar_scs.py') -- tatuado tatuado wt_player 'settle:andar_parar'
    if ($LASTEXITCODE -ne 0) { throw "Exportar falhou ($LASTEXITCODE)" }

    Passo '4. Converter (SCS Conversion Tools)'
    Push-Location $conv
    & .\resconvert.exe -update -root linked_wp
    $rc = $LASTEXITCODE
    Pop-Location
    if ($rc -ne 0) { throw "Conversor falhou ($rc)" }

    Passo '5. Copiar para a pasta do WestPlay'
    robocopy $cache $inst /E /R:1 /W:1 /NFL /NDL /NJH /NJS /NP | Out-Null
    if ($LASTEXITCODE -ge 8) { throw "Copia falhou (robocopy $LASTEXITCODE)" }
    $novo = Join-Path $inst 'model\westplay\tatuado\anim\settle.pma'
    Write-Host ("   settle.pma: {0:N0} bytes, {1}" -f (Get-Item $novo).Length, (Get-Item $novo).LastWriteTime)

    }
    Set-Location $raiz
    $clog = Join-Path $aqui 'log_cargo.txt'
    Passo '6. Testes do Modo Personagem (plugin)'
    cmd /c "cargo test -p westplay-plugin --lib character > `"$clog`" 2>&1"
    if ($LASTEXITCODE -ne 0) { throw "Testes falharam ($LASTEXITCODE): nada foi instalado." }

    Passo '7. Compilar tudo (tools\compilar.ps1)'
    cmd /c "powershell -ExecutionPolicy Bypass -File tools\compilar.ps1 >> `"$clog`" 2>&1"
    if ($LASTEXITCODE -ne 0) { throw "Compilar falhou ($LASTEXITCODE): nada foi instalado." }

    Passo '8. Instalar (Etapa 7, com backup em Documents\MaxDevMod-backups)'
    & powershell -ExecutionPolicy Bypass -File (Join-Path $raiz 'launcher\tools\etapa.ps1') -Etapa 7 -Acao instalar
    if ($LASTEXITCODE -ne 0) { throw "Instalar falhou ($LASTEXITCODE)" }

    Write-Host ""
    Write-Host "FIM OK $(Get-Date -Format HH:mm:ss): abra o jogo e teste o Tatuado (docs\personagem\TESTES.md)." -ForegroundColor Green
} catch {
    Write-Host ""
    Write-Host "FIM ERRO: $($_.Exception.Message)" -ForegroundColor Red
} finally {
    Stop-Transcript | Out-Null
}

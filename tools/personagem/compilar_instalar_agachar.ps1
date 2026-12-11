# MAXDEV MOD - padrao de animacao v1.1, Tatuado: gera o PARAR (32 pedacos) e o AGACHAR novos (transicao_parar_v2.py, agachar_v2.py, engatar.py), converte, testa, compila e instala.
# Rodar com o jogo e o MaxDevMod fechados (o .bat ao lado chama este script). Log: log_agachar.txt nesta pasta.
param([switch]$SoCodigo)
$ErrorActionPreference = 'Stop'
$aqui = $PSScriptRoot
$raiz = Resolve-Path (Join-Path $aqui '..\..')            # etapa7
$log = Join-Path $aqui 'log_agachar.txt'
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
    $bkp = Join-Path $env:USERPROFILE 'Documents\MaxDevMod\personagem_scs\backup-agachar-v2'
    foreach ($f in $B, $cena, $conv) { if (-not (Test-Path $f)) { throw "Nao achei: $f" } }

    if (-not $SoCodigo) {
    Passo '1. Copias de seguranca'
    New-Item -ItemType Directory -Force $bkp | Out-Null
    if (-not (Test-Path (Join-Path $bkp 'tatuado_animado.blend'))) { Copy-Item $cena (Join-Path $bkp 'tatuado_animado.blend') }
    $animdir = Join-Path $inst 'model\westplay\tatuado\anim'
    foreach ($n in 'settle', 'crouch', 'cwalk', 'cstart', 'csettle', 'work') {
        $f = Join-Path $animdir "$n.pma"
        if ((Test-Path $f) -and -not (Test-Path (Join-Path $bkp "$n.pma"))) { Copy-Item $f (Join-Path $bkp "$n.pma") }
    }
    Write-Host "   em $bkp"

    Passo '2a. Blender: o parar novo (16 pedacos por passo, andando e correndo)'
    & $B -b $cena --python-exit-code 1 --python (Join-Path $T 'transicao_parar_v2.py') -- ambos 26 16
    if ($LASTEXITCODE -ne 0) { throw "Blender (parar) falhou ($LASTEXITCODE)" }
    Passo '2. Blender: o agachar novo (agachado, agachar, andar agachado e as transicoes)'
    & $B -b $cena --python-exit-code 1 --python (Join-Path $T 'agachar_v2.py')
    if ($LASTEXITCODE -ne 0) { throw "Blender falhou ($LASTEXITCODE)" }
    Passo '2b. Blender: o engatar a partir do agachar novo'
    & $B -b $cena --python-exit-code 1 --python (Join-Path $T 'engatar.py')
    if ($LASTEXITCODE -ne 0) { throw "engatar falhou ($LASTEXITCODE)" }

    Passo '3. Blender: exportar as animacoes para a SCS'
    & $B -b $cena --python-exit-code 1 --python (Join-Path $T 'exportar_scs.py') -- tatuado tatuado wt_player 'settle:andar_parar,crouch:agachar,cwalk:andar_agachado,cstart:agachado_andar,csettle:agachado_parar,work:engatar'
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
    Get-ChildItem (Join-Path $inst 'model\westplay\tatuado\anim') | Where-Object { $_.BaseName -in 'settle','crouch','cwalk','cstart','csettle','work' } |
        ForEach-Object { Write-Host ("   {0}: {1:N0} bytes, {2}" -f $_.Name, $_.Length, $_.LastWriteTime) }

    }
    Set-Location $raiz
    $clog = Join-Path $aqui 'log_cargo_agachar.txt'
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

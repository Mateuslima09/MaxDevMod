# Migração para o Launcher (docs/launcher/MIGRACAO.md): backup, instalação local de uma etapa e volta.
#
#   powershell -ExecutionPolicy Bypass -File launcher\tools\etapa.ps1 -Etapa 1 -Acao instalar
#   powershell -ExecutionPolicy Bypass -File launcher\tools\etapa.ps1 -Etapa 1 -Acao voltar
#   powershell -ExecutionPolicy Bypass -File launcher\tools\etapa.ps1 -Etapa 4 -Acao instalar [-ComPlugin]
#
# Etapa 4: instala o app (por cima do motor) e o MaxDevMod Launcher (com o motor dentro) em
#          %LOCALAPPDATA%\Programs\MaxDevMod, com atalhos; o jogo passa a abrir o Launcher. O plugin no jogo só muda
#          com -ComPlugin. "voltar" devolve o app e faz o jogo abrir o app antigo de novo.
#
# instalar: confere jogo e MaxDevMod fechados, faz o backup geral em Documents\MaxDevMod-backups\<data>-etapa-N
#           (fora das pastas que o MaxDevMod usa e que o Desinstalar apaga) e instala o app + plugin compilados
#           (target\release) no PC: %LOCALAPPDATA%\MaxDevMod e o plugin dos dois jogos.
# voltar:   devolve o app e o plugin do último backup dessa etapa. Os dados (contas, mapas) não são tocados.
param(
    [Parameter(Mandatory)][int]$Etapa,
    [Parameter(Mandatory)][ValidateSet('instalar', 'voltar')][string]$Acao,
    # Etapa 4 em diante: instalar também o plugin compilado (target\release\westplay.dll) nos jogos, quando ele mudou.
    [switch]$ComPlugin
)
$ErrorActionPreference = 'Stop'
$raiz = Resolve-Path (Join-Path $PSScriptRoot '..\..')
$app = Join-Path $env:LOCALAPPDATA 'MaxDevMod'
$docs = [Environment]::GetFolderPath('MyDocuments')
$backups = Join-Path $docs 'MaxDevMod-backups'

function Get-PastasPlugin {
    $pastas = @()
    $steam = (Get-ItemProperty 'HKCU:\Software\Valve\Steam' -ErrorAction SilentlyContinue).SteamPath
    if (-not $steam) { return $pastas }
    $bibliotecas = @($steam.Replace('/', '\'))
    $vdf = Join-Path $steam 'steamapps\libraryfolders.vdf'
    if (Test-Path $vdf) {
        foreach ($linha in Get-Content $vdf) {
            if ($linha -match '"path"\s+"(.+)"') { $bibliotecas += $Matches[1].Replace('\\', '\') }
        }
    }
    # Sort-Object -Unique ignora maiúsculas (o Steam guarda o caminho dele em minúsculas).
    foreach ($b in ($bibliotecas | Sort-Object -Unique)) {
        foreach ($jogo in 'Euro Truck Simulator 2', 'American Truck Simulator') {
            $p = Join-Path $b "steamapps\common\$jogo\bin\win_x64\plugins"
            if (Test-Path (Split-Path $p)) { $pastas += $p }
        }
    }
    return $pastas
}

function Assert-TudoFechado {
    foreach ($p in 'eurotrucks2', 'amtrucks', 'westplay', 'maxdev-launcher') {
        if (Get-Process -Name $p -ErrorAction SilentlyContinue) {
            throw "Feche primeiro: $p (o jogo e o MaxDevMod, inclusive pelo ícone perto do relógio)."
        }
    }
}

Assert-TudoFechado
$plugins = Get-PastasPlugin

if ($Acao -eq 'instalar') {
    $exe = Join-Path $raiz 'target\release\westplay.exe'
    $dll = Join-Path $raiz 'target\release\westplay.dll'
    $ui = Join-Path $raiz 'ui\dist'
    foreach ($f in $exe, $dll, $ui) { if (-not (Test-Path $f)) { throw "Falta compilar: $f" } }

    $destino = Join-Path $backups ("{0}-etapa-{1}" -f (Get-Date -Format 'yyyy-MM-dd-HHmm'), $Etapa)
    New-Item -ItemType Directory -Force $destino | Out-Null
    Write-Host "Backup em $destino ..."
    $copias = @(
        @{ de = $app; para = 'app' },
        @{ de = (Join-Path $env:APPDATA 'app.westplay'); para = 'roaming-app.westplay' },
        @{ de = (Join-Path $env:LOCALAPPDATA 'app.westplay'); para = 'local-app.westplay' },
        @{ de = (Join-Path $docs 'WestPlay'); para = 'Documents-WestPlay' },
        @{ de = (Join-Path $env:LOCALAPPDATA 'WestPlay\personagem'); para = 'personagem' }
    )
    foreach ($c in $copias) {
        if (Test-Path $c.de) {
            # robocopy: cópia inteira, com nomes longos; códigos abaixo de 8 são sucesso.
            robocopy $c.de (Join-Path $destino $c.para) /E /R:1 /W:1 /NFL /NDL /NJH /NJS /NP | Out-Null
            if ($LASTEXITCODE -ge 8) { throw "Backup falhou em $($c.de) (robocopy $LASTEXITCODE). Nada foi instalado." }
        }
    }
    $i = 0
    foreach ($p in $plugins) {
        $i++
        if (Test-Path (Join-Path $p 'westplay.dll')) {
            New-Item -ItemType Directory -Force (Join-Path $destino "plugin-$i") | Out-Null
            Copy-Item (Join-Path $p 'westplay.dll') (Join-Path $destino "plugin-$i\westplay.dll")
            Set-Content (Join-Path $destino "plugin-$i\de.txt") $p -Encoding utf8
        }
    }

    $uiDestino = Join-Path $app 'ui'
    if ($Etapa -lt 4) {
        Write-Host 'Instalando o app e o plugin...'
        Copy-Item $exe (Join-Path $app 'westplay.exe') -Force
        Copy-Item $dll (Join-Path $app 'westplay.dll') -Force
        if (Test-Path $uiDestino) { Remove-Item $uiDestino -Recurse -Force }
        Copy-Item $ui $uiDestino -Recurse
        foreach ($p in $plugins) {
            # Com permissão de administrador se a pasta for protegida (Arquivos de Programas).
            try {
                Copy-Item $dll (Join-Path $p 'westplay.dll') -Force
            } catch {
                Start-Process powershell -Verb RunAs -Wait -ArgumentList '-NoProfile', '-Command', "Copy-Item -LiteralPath '$dll' -Destination '$(Join-Path $p 'westplay.dll')' -Force"
            }
        }
    } else {
        # Etapa 4 em diante: o plugin no jogo não muda (fica o que está lá, igual ao da pasta do app). Só o app (agora
        # por cima do motor) e o Launcher, que leva o motor dentro.
        Write-Host 'Instalando o app (com o motor) e o MaxDevMod Launcher...'
        Copy-Item $exe (Join-Path $app 'westplay.exe') -Force
        if (Test-Path $uiDestino) { Remove-Item $uiDestino -Recurse -Force }
        Copy-Item $ui $uiDestino -Recurse
        $launcherExe = Join-Path $raiz 'target\release\maxdev-launcher.exe'
        if (-not (Test-Path $launcherExe)) { throw "Falta compilar: $launcherExe" }
        $prog = Join-Path $env:LOCALAPPDATA 'Programs\MaxDevMod'
        New-Item -ItemType Directory -Force $prog | Out-Null
        Copy-Item $launcherExe (Join-Path $prog 'maxdev-launcher.exe') -Force
        $progUi = Join-Path $prog 'ui'
        if (Test-Path $progUi) { Remove-Item $progUi -Recurse -Force }
        Copy-Item $ui $progUi -Recurse
        if ($ComPlugin) {
            Write-Host 'Instalando também o plugin novo nos jogos...'
            Copy-Item $dll (Join-Path $app 'westplay.dll') -Force
            foreach ($p in $plugins) {
                try {
                    Copy-Item $dll (Join-Path $p 'westplay.dll') -Force
                } catch {
                    Start-Process powershell -Verb RunAs -Wait -ArgumentList '-NoProfile', '-Command', "Copy-Item -LiteralPath '$dll' -Destination '$(Join-Path $p 'westplay.dll')' -Force"
                }
            }
        }
        # O plugin de referência (o mesmo que está no jogo), para o Launcher instalar e comparar.
        Copy-Item (Join-Path $app 'westplay.dll') (Join-Path $prog 'westplay.dll') -Force
        $sh = New-Object -ComObject WScript.Shell
        foreach ($lnk in (Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\MaxDevMod Launcher.lnk'), (Join-Path ([Environment]::GetFolderPath('Desktop')) 'MaxDevMod Launcher.lnk')) {
            $a = $sh.CreateShortcut($lnk)
            $a.TargetPath = Join-Path $prog 'maxdev-launcher.exe'
            $a.WorkingDirectory = $prog
            $a.Description = 'MaxDevMod Launcher'
            $a.Save()
        }
        # O jogo passa a abrir o Launcher (o motor dele grava o mesmo ao ligar; aqui já fica certo antes).
        $marca = Join-Path $docs 'WestPlay\auto_launch.txt'
        if (Test-Path $marca) { [IO.File]::WriteAllText($marca, (Join-Path $prog 'maxdev-launcher.exe')) }
    }
    Write-Host "Etapa $Etapa instalada. Backup: $destino"
} else {
    $ultimo = Get-ChildItem $backups -Directory -Filter "*-etapa-$Etapa" -ErrorAction SilentlyContinue | Sort-Object Name | Select-Object -Last 1
    if (-not $ultimo) { throw "Nenhum backup da etapa $Etapa em $backups." }
    Write-Host "Voltando do backup $($ultimo.FullName) ..."
    # /MIR: a pasta do app fica igual à do backup (sai o que a etapa acrescentou).
    robocopy (Join-Path $ultimo.FullName 'app') $app /MIR /R:1 /W:1 /NFL /NDL /NJH /NJS /NP | Out-Null
    if ($LASTEXITCODE -ge 8) { throw "Não deu para devolver o app (robocopy $LASTEXITCODE)." }
    foreach ($d in Get-ChildItem $ultimo.FullName -Directory -Filter 'plugin-*') {
        $para = (Get-Content (Join-Path $d.FullName 'de.txt') -Raw).Trim()
        $dll = Join-Path $d.FullName 'westplay.dll'
        try {
            Copy-Item $dll (Join-Path $para 'westplay.dll') -Force
        } catch {
            Start-Process powershell -Verb RunAs -Wait -ArgumentList '-NoProfile', '-Command', "Copy-Item -LiteralPath '$dll' -Destination '$(Join-Path $para 'westplay.dll')' -Force"
        }
    }
    if ($Etapa -ge 4) {
        # O jogo volta a abrir o app antigo (o Launcher continua instalado, sem abrir com o jogo).
        $marca = Join-Path $docs 'WestPlay\auto_launch.txt'
        if (Test-Path $marca) { [IO.File]::WriteAllText($marca, (Join-Path $app 'westplay.exe')) }
        Write-Host 'O jogo volta a abrir o MaxDevMod antigo.'
    }
    Write-Host 'Pronto: app e plugin voltaram como estavam antes da etapa.'
}

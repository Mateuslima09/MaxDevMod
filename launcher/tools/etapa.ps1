# Migração para o Launcher (docs/launcher/MIGRACAO.md): backup, instalação local de uma etapa e volta.
#
#   powershell -ExecutionPolicy Bypass -File launcher\tools\etapa.ps1 -Etapa 1 -Acao instalar
#   powershell -ExecutionPolicy Bypass -File launcher\tools\etapa.ps1 -Etapa 1 -Acao voltar
#   powershell -ExecutionPolicy Bypass -File launcher\tools\etapa.ps1 -Etapa 4 -Acao instalar [-ComPlugin]
#   powershell -ExecutionPolicy Bypass -File launcher\tools\etapa.ps1 -Etapa 5 -Acao instalar [-ComPlugin]
#
# Etapa 4: instala o app (por cima do motor) e o MaxDevMod Launcher (com o motor dentro) em
#          %LOCALAPPDATA%\Programs\MaxDevMod, com atalhos; o jogo passa a abrir o Launcher. O plugin no jogo só muda
#          com -ComPlugin. "voltar" devolve o app e faz o jogo abrir o app antigo de novo.
# Etapa 5: igual à 4, mas o programa passa a se chamar MaxDevMod.exe (o processo no Gerenciador de Tarefas também);
#          o maxdev-launcher.exe antigo sai da pasta. "voltar" devolve também a pasta do Launcher do backup.
# Etapa 6: igual à 5; o Launcher novo copia sozinho, na primeira abertura, %APPDATA%\app.westplay ->
#          %APPDATA%\MaxDevMod e %LOCALAPPDATA%\app.westplay -> %LOCALAPPDATA%\MaxDevMod Dados (sem apagar as antigas).
#          "voltar" tira só a marca "migracao-feita.txt": tudo volta a usar as pastas antigas (as novas ficam, e a
#          próxima abertura do Launcher novo copia de novo por cima delas).
# Etapa 7: igual à 6, e o plugin novo: entra nos dois jogos como maxdevmod.dll (o westplay.dll sai do jogo, guardado
#          ao lado como westplay.dll.antigo, que o jogo não carrega, e no backup); Documents\WestPlay é copiado para
#          Documents\MaxDevMod com os mods renomeados (westplay.scs -> maxdevmod.scs...). "voltar" devolve o
#          westplay.dll, tira o maxdevmod.dll e faz o jogo abrir o app antigo.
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
# O Launcher instalado (Etapa 4 em diante) e o nome do programa dele: MaxDevMod.exe da Etapa 5 em diante.
$prog = Join-Path $env:LOCALAPPDATA 'Programs\MaxDevMod'
$nomeLauncher = if ($Etapa -ge 5) { 'MaxDevMod.exe' } else { 'maxdev-launcher.exe' }
$atalhos = @(
    (Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\MaxDevMod Launcher.lnk'),
    (Join-Path ([Environment]::GetFolderPath('Desktop')) 'MaxDevMod Launcher.lnk')
)

# Os atalhos "MaxDevMod Launcher" (Menu Iniciar e Área de Trabalho) apontando para o programa dado.
function Set-Atalhos([string]$alvo) {
    $sh = New-Object -ComObject WScript.Shell
    foreach ($lnk in $atalhos) {
        $a = $sh.CreateShortcut($lnk)
        $a.TargetPath = $alvo
        $a.WorkingDirectory = Split-Path $alvo
        $a.Description = 'MaxDevMod'
        $a.Save()
    }
}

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
    foreach ($p in 'eurotrucks2', 'amtrucks', 'westplay', 'maxdev-launcher', 'MaxDevMod') {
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
        @{ de = (Join-Path $env:LOCALAPPDATA 'WestPlay\personagem'); para = 'personagem' },
        @{ de = $prog; para = 'launcher' }
    )
    foreach ($c in $copias) {
        if (Test-Path $c.de) {
            # robocopy: cópia inteira, com nomes longos; códigos abaixo de 8 são sucesso.
            # Sem cache do navegador do app nem backups antigos guardados dentro das pastas (cada backup tinha ~2 GB).
            robocopy $c.de (Join-Path $destino $c.para) /E /R:1 /W:1 /NFL /NDL /NJH /NJS /NP `
                /XD 'Cache' 'Code Cache' 'GPUCache' 'DawnCache' 'DawnGraphiteCache' 'DawnWebGPUCache' 'GrShaderCache' 'ShaderCache' 'backup-antes-*' | Out-Null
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
        # O programa antigo (westplay.exe na pasta do app) só é atualizado se ainda existir: em 2026-12-09 ele foi
        # guardado em MaxDevMod-backups\2026-12-09-programa-antigo, e o Launcher já leva o motor dentro.
        if (Test-Path $app) {
            Copy-Item $exe (Join-Path $app 'westplay.exe') -Force
            if (Test-Path $uiDestino) { Remove-Item $uiDestino -Recurse -Force }
            Copy-Item $ui $uiDestino -Recurse
        }
        $launcherExe = Join-Path $raiz 'target\release\maxdev-launcher.exe'
        if (-not (Test-Path $launcherExe)) { throw "Falta compilar: $launcherExe" }
        New-Item -ItemType Directory -Force $prog | Out-Null
        $instalado = Join-Path $prog $nomeLauncher
        Copy-Item $launcherExe $instalado -Force
        if ($Etapa -ge 5) {
            # O nome antigo sai: um programa só, para os atalhos, o jogo e o Gerenciador de Tarefas.
            Remove-Item (Join-Path $prog 'maxdev-launcher.exe') -Force -ErrorAction SilentlyContinue
        }
        $progUi = Join-Path $prog 'ui'
        if (Test-Path $progUi) { Remove-Item $progUi -Recurse -Force }
        Copy-Item $ui $progUi -Recurse
        if ($Etapa -ge 7) {
            # O plugin com o nome novo, nos jogos e ao lado do Launcher (a referência dele); o westplay.dll sai do jogo.
            Write-Host 'Instalando o plugin novo (maxdevmod.dll) nos jogos...'
            Copy-Item $dll (Join-Path $prog 'maxdevmod.dll') -Force
            Remove-Item (Join-Path $prog 'westplay.dll') -Force -ErrorAction SilentlyContinue
            foreach ($p in $plugins) {
                $novo = Join-Path $p 'maxdevmod.dll'
                $velho = Join-Path $p 'westplay.dll'
                $guardado = Join-Path $p 'westplay.dll.antigo'
                $comando = "Copy-Item -LiteralPath '$dll' -Destination '$novo' -Force; if (Test-Path -LiteralPath '$velho') { Move-Item -LiteralPath '$velho' -Destination '$guardado' -Force }"
                try {
                    Invoke-Expression $comando
                } catch {
                    Start-Process powershell -Verb RunAs -Wait -ArgumentList '-NoProfile', '-Command', $comando
                }
            }
            # Documents\WestPlay -> Documents\MaxDevMod (o Launcher faria o mesmo ao abrir; aqui fica pronto antes do jogo).
            $docsNova = Join-Path $docs 'MaxDevMod'
            $docsAntiga = Join-Path $docs 'WestPlay'
            if (-not (Test-Path (Join-Path $docsNova 'migracao-feita.txt'))) {
                if (Test-Path $docsAntiga) {
                    robocopy $docsAntiga $docsNova /E /R:1 /W:1 /NFL /NDL /NJH /NJS /NP | Out-Null
                    if ($LASTEXITCODE -ge 8) { throw "Não deu para copiar $docsAntiga (robocopy $LASTEXITCODE)." }
                }
                New-Item -ItemType Directory -Force $docsNova | Out-Null
                $renomear = @{ 'westplay.scs' = 'maxdevmod.scs'; 'westplay_suspensao.scs' = 'maxdevmod_suspensao.scs';
                    'westplay_suspensao.txt' = 'maxdevmod_suspensao.txt'; 'westplay_farois.scs' = 'maxdevmod_farois.scs';
                    'westplay_farois.txt' = 'maxdevmod_farois.txt' }
                foreach ($dir in @((Get-Item $docsNova)) + @(Get-ChildItem $docsNova -Directory)) {
                    foreach ($de in $renomear.Keys) {
                        $f = Join-Path $dir.FullName $de
                        if (Test-Path $f) { Move-Item $f (Join-Path $dir.FullName $renomear[$de]) -Force }
                    }
                }
                [IO.File]::WriteAllText((Join-Path $docsNova 'migracao-feita.txt'), "Pasta trazida de $docsAntiga.`n")
            }
        } elseif ($ComPlugin) {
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
        if ($Etapa -lt 7) {
            # O plugin de referência (o mesmo que está no jogo), para o Launcher instalar e comparar.
            Copy-Item (Join-Path $app 'westplay.dll') (Join-Path $prog 'westplay.dll') -Force
        }
        Set-Atalhos $instalado
        # O jogo passa a abrir o Launcher (o motor dele grava o mesmo ao ligar; aqui já fica certo antes).
        $pastaDocs = if ($Etapa -ge 7) { 'MaxDevMod' } else { 'WestPlay' }
        $marca = Join-Path $docs "$pastaDocs\auto_launch.txt"
        if (Test-Path $marca) { [IO.File]::WriteAllText($marca, $instalado) }
    }
    # Guarda só os 3 backups mais novos (o dono pediu, 2026-12-03: 29 backups ocupavam 59 GB do SSD).
    # Só os backups deste script (*-etapa-*): os guardados à mão (programa-antigo, antes-do-teste...) ficam.
    Get-ChildItem $backups -Directory -Filter '*-etapa-*' -ErrorAction SilentlyContinue | Sort-Object Name | Select-Object -SkipLast 3 |
        ForEach-Object { Remove-Item $_.FullName -Recurse -Force -ErrorAction SilentlyContinue }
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
    if ($Etapa -ge 7) {
        # O maxdevmod.dll sai dos jogos (o westplay.dll do backup já voltou acima) e o guardado também.
        foreach ($p in $plugins) {
            $comando = "Remove-Item -LiteralPath '$(Join-Path $p 'maxdevmod.dll')', '$(Join-Path $p 'westplay.dll.antigo')' -Force -ErrorAction SilentlyContinue"
            try { Invoke-Expression $comando } catch { Start-Process powershell -Verb RunAs -Wait -ArgumentList '-NoProfile', '-Command', $comando }
        }
        $marcaDocs = Join-Path $docs 'MaxDevMod\migracao-feita.txt'
        if (Test-Path $marcaDocs) { Remove-Item $marcaDocs -Force }
        Write-Host 'O plugin antigo (westplay.dll) voltou aos jogos; Documents\WestPlay volta a valer.'
    }
    if ($Etapa -ge 6) {
        $marcaDados = Join-Path $env:LOCALAPPDATA 'MaxDevMod Dados\migracao-feita.txt'
        if (Test-Path $marcaDados) { Remove-Item $marcaDados -Force }
        Write-Host 'As pastas de dados voltam a ser as antigas (app.westplay).'
    }
    $launcherBackup = Join-Path $ultimo.FullName 'launcher'
    if ($Etapa -ge 5 -and (Test-Path $launcherBackup)) {
        # O Launcher volta como era antes da etapa (com o nome antigo, maxdev-launcher.exe), e os atalhos com ele.
        robocopy $launcherBackup $prog /MIR /R:1 /W:1 /NFL /NDL /NJH /NJS /NP | Out-Null
        if ($LASTEXITCODE -ge 8) { throw "Não deu para devolver o Launcher (robocopy $LASTEXITCODE)." }
        $devolvido = @('MaxDevMod.exe', 'maxdev-launcher.exe') | ForEach-Object { Join-Path $prog $_ } | Where-Object { Test-Path $_ } | Select-Object -First 1
        if ($devolvido) { Set-Atalhos $devolvido }
        Write-Host "O Launcher voltou como era antes da etapa ($devolvido)." 
    }
    if ($Etapa -ge 4) {
        # O jogo volta a abrir o app antigo (o Launcher continua instalado, sem abrir com o jogo).
        $marca = Join-Path $docs 'WestPlay\auto_launch.txt'
        if (Test-Path $marca) { [IO.File]::WriteAllText($marca, (Join-Path $app 'westplay.exe')) }
        Write-Host 'O jogo volta a abrir o MaxDevMod antigo.'
    }
    Write-Host 'Pronto: app e plugin voltaram como estavam antes da etapa.'
}

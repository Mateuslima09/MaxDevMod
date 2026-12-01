# Etapa 8 (docs/launcher/MIGRACAO.md): monta o instalador do MaxDevMod Launcher.
#   powershell -ExecutionPolicy Bypass -File launcher\tools\instalador.ps1
# Compila o plugin (vai como maxdevmod.dll), as telas do motor (ui\dist) e o Launcher (vai como MaxDevMod.exe), e
# sai em target\release\bundle\nsis\MaxDevMod Launcher_<versão>_x64-setup.exe. Não instala nada neste PC e não
# publica nada: release só quando o dono pedir.
$ErrorActionPreference = 'Stop'
$raiz = Resolve-Path (Join-Path $PSScriptRoot '..\..')
Push-Location $raiz
try {
    Write-Host 'Plugin (westplay.dll, instalado como maxdevmod.dll)...'
    cargo build --release -p westplay-plugin
    if ($LASTEXITCODE -ne 0) { throw 'O plugin não compilou.' }

    Write-Host 'Telas do motor (ui\dist)...'
    if (-not (Test-Path 'node_modules')) { npm.cmd ci; if ($LASTEXITCODE -ne 0) { throw 'npm ci falhou.' } }
    npm.cmd --prefix ui run build
    if ($LASTEXITCODE -ne 0) { throw 'As telas (ui) não compilaram.' }

    Write-Host 'Launcher e instalador...'
    Push-Location 'launcher'
    try {
        npx.cmd @tauri-apps/cli build --config tauri.instalador.conf.json
        if ($LASTEXITCODE -ne 0) { throw 'O instalador do Launcher não foi montado.' }
    } finally {
        Pop-Location
    }
    Get-ChildItem (Join-Path $raiz 'target\release\bundle\nsis') -Filter '*.exe' | ForEach-Object { Write-Host "Pronto: $($_.FullName)" }
} finally {
    Pop-Location
}

# Publica uma versão do MaxDevMod Launcher no GitHub (Mateuslima09/MaxDevMod). SÓ quando o dono pedir.
#
#   powershell -ExecutionPolicy Bypass -File launcher\tools\publicar-launcher.ps1 -Notas notas.md
#   powershell -ExecutionPolicy Bypass -File launcher\tools\publicar-launcher.ps1 -Notas notas.md -SoPreparar
#
# 1. Compila tudo e monta o instalador (launcher\tools\instalador.ps1).
# 2. Monta a pasta que o instalador põe em %LOCALAPPDATA%\Programs\MaxDevMod (MaxDevMod.exe, maxdevmod.dll, ui\,
#    licenças) e gera dela o pacote e o manifesto (maxdev-publicar), na tag launcher-v<versão>.
# 3. Assina o manifesto com a chave do MaxDevMod: a ferramenta pede a SENHA, que só o dono digita.
# 4. Pergunta antes de publicar e cria a release como "Latest" com o instalador, o pacote, o manifesto e a assinatura.
#    É a "Latest" que os Launchers instalados consultam e que o site oferece para download.
# Com -SoPreparar para depois do passo 2 (nada é assinado nem publicado).
param(
    [Parameter(Mandatory)] [string] $Notas,
    [string] $LauncherMinimo = '0.4.1',
    [ValidateSet('estavel', 'beta')] [string] $Canal = 'estavel',
    [switch] $SoPreparar
)
$ErrorActionPreference = 'Stop'
$raiz = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$Notas = (Resolve-Path $Notas).Path
$versao = (Select-String -Path (Join-Path $raiz 'launcher\Cargo.toml') -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$tag = "launcher-v$versao"
$repo = 'Mateuslima09/MaxDevMod'
Write-Host "MaxDevMod Launcher $versao (tag $tag, canal $Canal, Launcher mínimo $LauncherMinimo)"

if (-not $SoPreparar) {
    # O "release not found" do gh vai para o stderr: com 'Stop' o PowerShell 5.1 o tomaria por erro e pararia aqui.
    $ErrorActionPreference = 'Continue'
    gh release view $tag -R $repo *> $null
    $existe = $LASTEXITCODE -eq 0
    $ErrorActionPreference = 'Stop'
    if ($existe) { throw "A release $tag já existe. Suba a versão em launcher\Cargo.toml e launcher\tauri.conf.json." }
}

# 1. Compilar e montar o instalador.
& (Join-Path $PSScriptRoot 'instalador.ps1')
$setup = Get-ChildItem (Join-Path $raiz 'target\release\bundle\nsis') -Filter "*_${versao}_x64-setup.exe" | Select-Object -First 1
if (-not $setup) { throw "O instalador da versão $versao não foi encontrado em target\release\bundle\nsis." }

# 2. A pasta do Launcher, como o instalador a deixa (ver launcher\tauri.instalador.conf.json), e o pacote.
$saida = Join-Path $raiz "target\release\publicar\$tag"
if (Test-Path $saida) { Remove-Item $saida -Recurse -Force }
$pasta = Join-Path $saida 'pasta'
New-Item -ItemType Directory -Force $pasta | Out-Null
Copy-Item (Join-Path $raiz 'target\release\MaxDevMod.exe') (Join-Path $pasta 'MaxDevMod.exe')
Copy-Item (Join-Path $raiz 'target\release\westplay.dll') (Join-Path $pasta 'maxdevmod.dll')
Copy-Item (Join-Path $raiz 'ui\dist') (Join-Path $pasta 'ui') -Recurse
Copy-Item (Join-Path $raiz 'LICENSE') (Join-Path $pasta 'LICENSE.txt')
Copy-Item (Join-Path $raiz 'THIRD_PARTY_NOTICES.md'), (Join-Path $raiz 'THIRD_PARTY_LICENSES.md') $pasta

$release = Join-Path $saida 'release'
Push-Location $raiz
try {
    cargo run --release --quiet -p maxdev-launcher --bin maxdev-publicar -- --app $pasta --versao $versao --tag $tag `
        --data (Get-Date -Format 'yyyy-MM-dd') --canal $Canal --launcher-minimo $LauncherMinimo --notas $Notas --saida $release
    if ($LASTEXITCODE -ne 0) { throw 'O pacote e o manifesto não foram gerados.' }
} finally {
    Pop-Location
}
$zip = Join-Path $release "maxdevmod-$versao.zip"
$manifesto = Join-Path $release 'maxdevmod-manifesto.json'
foreach ($f in $zip, $manifesto) { if (-not (Test-Path $f)) { throw "Faltou: $f" } }
Copy-Item $setup.FullName $release
Write-Host "Pronto em $release"
if ($SoPreparar) { return }

# 3. Assinar: a senha é digitada pelo dono, aqui no terminal.
$chave = Join-Path $HOME '.tauri\maxdevmod.key'
if (-not (Test-Path $chave)) { throw "Chave de assinatura não encontrada em $chave." }
Write-Host 'Assinando o manifesto (digite a senha da chave do MaxDevMod)...'
Push-Location $raiz
try {
    npx.cmd @tauri-apps/cli signer sign -f $chave $manifesto
    if ($LASTEXITCODE -ne 0) { throw 'A assinatura falhou.' }
} finally {
    Pop-Location
}
if (-not (Test-Path "$manifesto.sig")) { throw 'A assinatura não foi gerada.' }

# 4. Publicar, depois de confirmar.
$arquivos = @($setup.FullName, $zip, $manifesto, "$manifesto.sig") | ForEach-Object { Join-Path $release (Split-Path $_ -Leaf) }
Write-Host "Vai publicar $tag em $repo como Latest, com:"
$arquivos | ForEach-Object { Write-Host "  $(Split-Path $_ -Leaf)  ($([math]::Round((Get-Item $_).Length / 1MB, 1)) MB)" }
if ((Read-Host 'Publicar agora e avisar no Discord? (s/n)') -ne 's') { Write-Host "Nada publicado. Os arquivos ficam em $release"; return }
gh release create $tag @arquivos -R $repo --title "MaxDevMod Launcher $versao" --notes-file $Notas --latest
if ($LASTEXITCODE -ne 0) { throw 'A release não foi criada.' }
Write-Host "Publicada: https://github.com/$repo/releases/tag/$tag"
# 5. Avisar no Discord (só se o dono guardou o webhook). Uma falha aqui não desfaz a publicação.
& (Join-Path $PSScriptRoot 'avisar-discord.ps1') -Versao $versao -Notas $Notas

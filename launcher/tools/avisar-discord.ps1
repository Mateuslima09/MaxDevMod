# Avisa no Discord do MaxDevMod que saiu uma versão do Launcher: um cartão com as novidades e o botão de baixar.
# Quem chama é a publicação (publicar-launcher.ps1), depois de a release estar no ar.
#
#   avisar-discord.ps1 -Guardar                                      o dono cola o endereço do webhook (uma vez)
#   avisar-discord.ps1 -Versao 0.5.6 -Notas launcher\notas\0.5.6.md -Mostrar     só mostra o que seria enviado
#   avisar-discord.ps1 -Versao 0.5.6 -Notas launcher\notas\0.5.6.md              envia
#
# O endereço do webhook vale como senha (quem o tem escreve no canal): fica cifrado pelo Windows para este usuário, fora
# do projeto, e nunca aparece na tela. Sem ele guardado, nada é enviado.
param([string] $Versao, [string] $Notas, [switch] $Guardar, [switch] $Mostrar)
$ErrorActionPreference = 'Stop'
$guardado = Join-Path $HOME '.tauri\maxdevmod-discord.txt'
$formato = '^https://(?:\w+\.)?discord(?:app)?\.com/api/webhooks/\d+/[\w-]+$'

function Read-Webhook([securestring] $segredo) {
    (New-Object System.Net.NetworkCredential('', $segredo)).Password.Trim()
}

if ($Guardar) {
    $segredo = Read-Host 'Cole o endereço do webhook (não aparece na tela) e aperte Enter' -AsSecureString
    if ((Read-Webhook $segredo) -notmatch $formato) { Write-Host 'Isso não parece um webhook do Discord. Nada foi guardado.'; exit 1 }
    New-Item -ItemType Directory -Force (Split-Path $guardado) | Out-Null
    ConvertFrom-SecureString $segredo | Set-Content $guardado -Encoding ascii
    Write-Host 'WEBHOOK GUARDADO. Nada foi enviado ao Discord.'
    exit
}

if (-not $Versao -or -not $Notas) { throw 'Faltou -Versao ou -Notas.' }
# O Discord aceita até 4096 letras na descrição: corta numa linha inteira, nunca no meio de uma.
$texto = ''
$cortou = $false
foreach ($linha in [IO.File]::ReadAllLines((Resolve-Path $Notas).Path, [Text.Encoding]::UTF8)) {
    if ($texto.Length + $linha.Length + 1 -gt 3900) { $cortou = $true; break }
    $texto += "$linha`n"
}
$pagina = "https://github.com/Mateuslima09/MaxDevMod/releases/tag/launcher-v$Versao"
if ($cortou) { $texto += "`n[Ver todas as novidades]($pagina)" }
$corpo = @{
    username         = 'MaxDevMod'
    avatar_url       = 'https://maxdevmod.com.br/marca/icone-64.png'
    allowed_mentions = @{ parse = @() }
    embeds           = @(@{
        title       = "MaxDevMod Launcher $Versao"
        url         = $pagina
        color       = 0xE2242B
        description = $texto.Trim()
        thumbnail   = @{ url = 'https://maxdevmod.com.br/marca/logo-280.png' }
        fields      = @(
            @{ name = 'Já tem o Launcher?'; value = 'Abra e vá em **Atualizações**.'; inline = $true }
            @{ name = 'Ainda não tem?'; value = '[Baixar no site](https://maxdevmod.com.br)'; inline = $true }
        )
        footer      = @{ text = 'Feche o jogo antes de atualizar.' }
        timestamp   = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
    })
} | ConvertTo-Json -Depth 6
if ($Mostrar) { $corpo; exit }

if (-not (Test-Path $guardado)) { Write-Host 'Discord: nenhum webhook guardado, aviso não enviado.'; exit }
try {
    $webhook = Read-Webhook (Get-Content $guardado -Raw | ForEach-Object Trim | ConvertTo-SecureString)
    if ($webhook -notmatch $formato) { throw 'formato' }
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    Invoke-RestMethod -Method Post -Uri $webhook -ContentType 'application/json; charset=utf-8' -Body ([Text.Encoding]::UTF8.GetBytes($corpo)) | Out-Null
    Write-Host 'Discord: aviso enviado.'
} catch {
    # Sem a mensagem do erro: ela pode trazer o endereço. A release já está no ar de qualquer jeito.
    $codigo = if ($_.Exception.Response) { [int] $_.Exception.Response.StatusCode } else { 'sem resposta' }
    Write-Host "Discord: o aviso NÃO foi enviado ($codigo). A versão foi publicada normalmente."
}

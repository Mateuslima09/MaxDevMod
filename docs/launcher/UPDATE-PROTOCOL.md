# Protocolo de atualização do MaxDevMod Launcher

## Arquivos de cada release (GitHub, `Mateuslima09/MaxDevMod`)

| Arquivo | O que é |
|---|---|
| `MaxDevMod Launcher_<versao>_x64-setup.exe` | O instalador (para quem ainda não tem o Launcher; é o que o site oferece) |
| `maxdevmod-<versao>.zip` | Os arquivos da pasta do Launcher (`%LOCALAPPDATA%\Programs\MaxDevMod`), sem o `uninstall.exe` |
| `maxdevmod-manifesto.json` | O manifesto (abaixo) |
| `maxdevmod-manifesto.json.sig` | Assinatura do manifesto com a chave privada do MaxDevMod (`tauri signer sign`) |

O Launcher lê sempre `releases/latest/download/maxdevmod-manifesto.json` (e o `.sig` ao lado): a release do Launcher
precisa ser a **Latest**. A versão do manifesto é a do Launcher (`launcher/Cargo.toml`), e a tag é `launcher-v<versao>`.

**Desde a 0.4.1 a atualização troca o próprio Launcher** (antes trocava a pasta do app antigo `westplay.exe`, que o
Launcher já substituiu). Só um Launcher instalado se atualiza: o que roda de `%LOCALAPPDATA%\Programs\MaxDevMod` ou de
uma pasta com `uninstall.exe`; uma cópia solta (a compilação em `target\`) mostra "Launcher não instalado". A 0.4.0
não sabe se trocar: as releases levam `launcherMinimo` 0.4.1, e quem está na 0.4.0 vê "baixe o Launcher novo" uma vez.

## Manifesto (formato 1)

```json
{
  "formato": 1,
  "produto": "maxdevmod",
  "versao": "0.4.2",
  "canal": "estavel",
  "data": "2026-12-20",
  "notas": "- O que mudou",
  "launcherMinimo": "0.4.1",
  "jogosTestados": "1.62.*",
  "pacote": { "url": "https://github.com/Mateuslima09/MaxDevMod/releases/download/launcher-v0.4.2/maxdevmod-0.4.2.zip", "tamanho": 38512640, "sha256": "…" },
  "arquivos": [ { "caminho": "MaxDevMod.exe", "tamanho": 123, "sha256": "…" } ]
}
```

Regras que o Launcher exige (`launcher/src/manifesto.rs`), senão recusa sem baixar nada:

- assinatura confere com a chave pública embutida (`launcher/chave.pub`); sem chave, não atualiza;
- `formato` 1, `produto` `maxdevmod`, versões numéricas, canal `estavel` ou `beta`;
- pacote só de `https://github.com/Mateuslima09/MaxDevMod/releases/download/`;
- caminhos relativos, com `/`, sem `..`, sem unidade, sem repetição (sem diferença de maiúsculas), nunca `uninstall.exe`;
- SHA-256 em hex minúsculo.

## Fluxo (8 etapas)

| Etapa | O que faz | Para avançar |
|---|---|---|
| 1 Consultar | Baixa manifesto (até 4 MB) e assinatura (até 16 KB) | Assinatura confere, manifesto válido |
| 2 Comparar | Versão nova > instalada; `launcherMinimo` ≤ este Launcher | Compatível |
| 3 Preparar | Confere espaço, jogo fechado e se cada arquivo pode ser trocado; baixa o .zip para `%LOCALAPPDATA%\MaxDevMod Launcher\preparo` | Tamanho e SHA-256 do pacote conferem |
| 4 Validar | Extrai e confere cada arquivo (tamanho + SHA-256); nada fora do manifesto, nada faltando | Tudo confere |
| 5 Backup | Copia cada arquivo que será substituído para `backups\<versão>-<hora>` e confere o SHA-256 da cópia | Backup íntegro |
| 6 Aplicar | Grava `transacao.json`; troca arquivo por arquivo (escreve ao lado e renomeia por cima) | Todas as trocas feitas |
| 7 Verificar | Confere o SHA-256 de cada arquivo instalado | Tudo confere |
| 8 Confirmar | Apaga a transação e o preparo; mantém os 3 backups mais novos; anota a versão em "Aplicativos instalados" | — |

**Antes de instalar, a tela diz o que muda.** Depois de conferir a assinatura, o Launcher compara cada arquivo do
manifesto com o da pasta (tamanho, depois SHA-256) e mostra: se troca o Launcher, o plugin (aí avisa para instalar o
plugin no jogo pela tela Instalação, com o jogo fechado), quantos arquivos das telas da cabine e outros.

**Instalar sozinho** (Configurações → Atualizações, ligado por padrão; só vale com "Procurar versão nova sozinho"
ligado): na busca ao abrir e a cada 6 horas, achou versão nova, o jogo está fechado e não há atualização interrompida,
o Launcher instala sem perguntar, pelas mesmas 8 etapas, e mostra "instalado sozinho" com o botão de reiniciar (a
versão nova abre também na próxima vez). Jogo aberto ou arquivo em uso: fica a oferta e ele tenta de novo depois.
Desligado, ele só avisa. Preferência `atualizarSozinho` em `config.json` da pasta de dados do Launcher.

**O executável em uso.** O Windows não deixa sobrescrever um `.exe` que está rodando, mas deixa renomeá-lo. Na troca do
`MaxDevMod.exe` (e no rollback), o atual vira `MaxDevMod.exe.maxdev-velho` e o novo entra no lugar; o Launcher que está
aberto continua rodando do arquivo renomeado. No fim, a tela oferece "Reiniciar o Launcher": ele abre o novo com
`--depois-de-atualizar` (que espera até 20 s o velho fechar, em vez de recusar por "já está aberto") e fecha. Ao abrir,
o Launcher apaga os `*.maxdev-velho` da pasta. Com o jogo aberto a atualização nem começa (a ponte está em uso).

Até a etapa 4 dá para cancelar sem efeito nenhum. Falha na 6 ou 7: rollback automático a partir do backup.
Launcher fechado no meio (queda de energia): `transacao.json` fica; a próxima abertura mostra
"Uma atualização foi interrompida" com o botão de restaurar. Nada é reinstalado sozinho. Se a restauração falhar,
o backup e a transação ficam guardados.

O plugin dentro do jogo **não** é trocado pela atualização: ela troca o `maxdevmod.dll` da pasta do Launcher, e a tela
inicial troca sozinha o plugin do jogo que ficou da versão anterior, com o jogo fechado (`launcher/src/plugin_no_jogo.rs`); numa pasta protegida, mostra o botão "Atualizar no jogo". Arquivos antigos que a nova versão não usa ficam na pasta (não são apagados).

## Publicar uma release

Só quando o dono pedir. Suba a versão em `launcher/Cargo.toml`, `launcher/tauri.conf.json` (e na prévia,
`launcher/ui/js/00-base.js`), escreva as notas em `launcher/notas/<versao>.md` e rode, no `main` já enviado:

```powershell
powershell -ExecutionPolicy Bypass -File launcher\tools\publicar-launcher.ps1 -Notas launcher\notas\0.4.2.md
```

O roteiro compila tudo e monta o instalador, monta a pasta do Launcher como o instalador a deixa, gera o pacote e o
manifesto (`maxdev-publicar`, tag `launcher-v<versao>`, `launcherMinimo` 0.4.1), assina (a ferramenta pede a senha
da chave `%USERPROFILE%\.tauri\maxdevmod.key`, que só o dono digita), pergunta e cria a release como **Latest** com os
quatro arquivos. Com `-SoPreparar` ele para antes de assinar (os arquivos ficam em `target\release\publicar\`).

## Testes

- `cargo test -p maxdev-launcher`: manifesto, assinatura, URLs, e a troca de arquivos (sucesso, falha no meio,
  queda no meio + restauração, hash errado, arquivo fora do manifesto/faltando, zip com `../`, arquivo em uso,
  backup adulterado).
- `launcher\tools\testar-atualizacao.ps1`: ponta a ponta com rede, numa cópia do Launcher instalado, com release e
  chave de teste: sucesso, Launcher rodando (um processo de verdade no `MaxDevMod.exe`), arquivo trancado, pacote
  adulterado, manifesto adulterado.

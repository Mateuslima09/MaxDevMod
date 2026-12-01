# Protocolo de atualização do MaxDevMod Launcher

## Arquivos de cada release (GitHub, `Mateuslima09/MaxDevMod`)

| Arquivo | O que é |
|---|---|
| `maxdevmod-<versao>.zip` | Os arquivos da pasta do app (`%LOCALAPPDATA%\MaxDevMod`), sem o `uninstall.exe` |
| `maxdevmod-manifesto.json` | O manifesto (abaixo) |
| `maxdevmod-manifesto.json.sig` | Assinatura do manifesto com a chave privada do MaxDevMod (`tauri signer sign`) |

O Launcher lê sempre `releases/latest/download/maxdevmod-manifesto.json` (e o `.sig` ao lado).

## Manifesto (formato 1)

```json
{
  "formato": 1,
  "produto": "maxdevmod",
  "versao": "2.5.4",
  "canal": "estavel",
  "data": "2026-12-01",
  "notas": "- O que mudou",
  "launcherMinimo": "0.2.0",
  "jogosTestados": "1.62.*",
  "pacote": { "url": "https://github.com/Mateuslima09/MaxDevMod/releases/download/v2.5.4/maxdevmod-2.5.4.zip", "tamanho": 38512640, "sha256": "…" },
  "arquivos": [ { "caminho": "westplay.exe", "tamanho": 123, "sha256": "…" } ]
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
| 3 Preparar | Confere espaço e se o MaxDevMod está fechado; baixa o .zip para `%LOCALAPPDATA%\MaxDevMod Launcher\preparo` | Tamanho e SHA-256 do pacote conferem |
| 4 Validar | Extrai e confere cada arquivo (tamanho + SHA-256); nada fora do manifesto, nada faltando | Tudo confere |
| 5 Backup | Copia cada arquivo que será substituído para `backups\<versão>-<hora>` e confere o SHA-256 da cópia | Backup íntegro |
| 6 Aplicar | Grava `transacao.json`; troca arquivo por arquivo (escreve ao lado e renomeia por cima) | Todas as trocas feitas |
| 7 Verificar | Confere o SHA-256 de cada arquivo instalado | Tudo confere |
| 8 Confirmar | Apaga a transação e o preparo; mantém os 3 backups mais novos | — |

Até a etapa 4 dá para cancelar sem efeito nenhum. Falha na 6 ou 7: rollback automático a partir do backup.
Launcher fechado no meio (queda de energia): `transacao.json` fica; a próxima abertura mostra
"Uma atualização foi interrompida" com o botão de restaurar. Nada é reinstalado sozinho. Se a restauração falhar,
o backup e a transação ficam guardados.

O plugin dentro do jogo **não** é trocado pelo Launcher: o próprio MaxDevMod coloca o plugin novo quando abre
(como já faz hoje). Arquivos antigos que a nova versão não usa ficam na pasta (não são apagados).

## Publicar uma release

1. Montar a pasta do app (o mesmo conteúdo que o instalador põe em `%LOCALAPPDATA%\MaxDevMod`).
2. Gerar pacote e manifesto:
   ```powershell
   cargo run --release -p maxdev-launcher --bin maxdev-publicar -- --app <pasta> --versao 2.5.4 --data 2026-12-01 --notas notas.md --saida release
   ```
3. Assinar (pede a senha da chave):
   ```powershell
   npx.cmd @tauri-apps/cli signer sign -f "$HOME\.tauri\maxdevmod.key" release\maxdevmod-manifesto.json
   ```
4. Subir os três arquivos na release `v2.5.4`.

## Testes

- `cargo test -p maxdev-launcher`: manifesto, assinatura, URLs, e a troca de arquivos (sucesso, falha no meio,
  queda no meio + restauração, hash errado, arquivo fora do manifesto/faltando, zip com `../`, arquivo em uso,
  backup adulterado).
- `launcher\tools\testar-atualizacao.ps1`: ponta a ponta com rede, numa cópia do app instalado, com release e
  chave de teste: sucesso, MaxDevMod aberto, pacote adulterado, manifesto adulterado.

# MAXDEV MOD Launcher — Auditoria inicial (Fases 0 e 1 do plano)

Data: 30/11/2026 · Base auditada: `westplay-base`, branch `arch/maxdev-3.0-prep`, commit `d31958a`, árvore limpa.
Nada no projeto foi alterado por esta auditoria (só este arquivo foi criado).

## 1. O que o plano supõe × o que existe de verdade

| O plano diz | O que encontrei | Consequência |
|---|---|---|
| Plugin na versão 2.5.1 | O app e o plugin estão na **2.5.3** (`app/tauri.conf.json`) | O Launcher parte da 2.5.3 |
| "Instalador atual" com código de terceiros, licença incerta | O projeto inteiro é um **fork do WestPlay** (enes-less) sob **GPL-3.0-or-later** (`LICENSE`) | Ver seção 2: a questão jurídica é mais simples do que o plano supõe |
| Instalador em C#/.NET (pede `.sln`, `.csproj`) | Não há C#. É **Rust + Tauri 2**, instalador **NSIS** gerado pelo Tauri (`app/tauri.release.conf.json`, `app/installer/hooks.nsh`) | A sugestão C#/WPF precisa ser reavaliada (seção 4) |
| Atualização automática não existe | Existe código pronto (`app/src/update.rs`, plugin `tauri-plugin-updater`), mas **desligado** (`RELEASES = false`) | Ver risco 3.1 |
| Instalador instala o plugin | O instalador só copia o app; **quem instala o plugin é o próprio app**, no onboarding (`crates/setup`: `game.rs`, `plugin.rs`, `game_mod.rs`, `uninstall.rs`) | O "Launcher" já existe em parte, dentro do app |

## 2. Situação jurídica (GPL-3.0)

- O WestPlay é software livre GPL-3.0. Você **pode** usar, modificar e distribuir o código dele — já faz isso.
- As condições: o MaxDevMod continua GPL-3.0, com código-fonte disponível, e os avisos de copyright e o crédito ao
  autor original **não podem ser removidos** (o README e `THIRD_PARTY_NOTICES.md` já fazem isso certo).
- Portanto "independência do WestPlay" não significa reescrever tudo do zero por motivo legal. Significa:
  1. **identidade própria** (nome, visual, textos, ícones) — o código pode continuar sendo derivado;
  2. **infraestrutura própria** (releases, chave de assinatura, atualização) — hoje ainda aponta para o WestPlay;
  3. manter o crédito "baseado no WestPlay, de enes-less" num lugar discreto (Sobre/licenças), como a GPL exige.
- Um Launcher escrito do zero por você poderia ter outra licença, **mas** se ele embutir ou distribuir o plugin e
  reusar `crates/setup`, ele é GPL também. Recomendo manter tudo GPL — é o caminho sem risco.
- Recursos de terceiros com licença própria (ex.: modelo "Ipad Air 5 (FREE)" de Art_bor, listados em
  `THIRD_PARTY_NOTICES.md`) continuam exigindo os avisos.

## 3. Riscos encontrados

### 3.1 Atualizador aponta para o projeto original (CRÍTICO se for ligado)
`app/tauri.conf.json` → `plugins.updater`:
- `endpoints`: `https://github.com/enes-less/WestPlay/releases/latest/download/latest.json`
- `pubkey`: chave pública **do WestPlay**.

Se alguém mudar `RELEASES` para `true` sem trocar isso, o MaxDevMod tentaria se "atualizar" para o WestPlay
original (a assinatura deles seria aceita). Antes de qualquer atualização automática: chave própria (minisign),
endpoint em `Mateuslima09/MaxDevMod`, e a chave privada fora do repositório.

### 3.2 Identidade ainda é do WestPlay por baixo
| Onde | Valor atual | Observação |
|---|---|---|
| Identificador do app | `app.westplay` | Define a pasta de config e a entrada de desinstalação. Trocar exige migração |
| Plugin no jogo | `westplay.dll` | Instalações existentes têm esse nome. O novo Launcher precisa reconhecer e substituir |
| Mod de telas | `westplay.scs` | Idem |
| Argumentos internos | `--westplay-install-plugin`, `--westplay-remove-plugin` | Invisíveis ao jogador |
| Crates Rust | `westplay-app`, `westplay-plugin`, `westplay_setup`... | Invisíveis ao jogador; renomear é só faxina |
| Textos da UI | 148 menções a "WestPlay" em `ui/src` | Visíveis em parte; precisam revisão |
| Hooks do instalador | funções `WestPlay*` em `hooks.nsh` | Invisíveis |

### 3.3 Release manual
`.github/workflows/build.yml` compila em tags e guarda o `.exe` como artefato, mas não publica release, não gera
`latest.json`, não calcula SHA-256 nem assina. A publicação hoje é manual (`gh release create`).

### 3.4 Plugin sem manifesto
O app sabe se o plugin no jogo é "igual ao dele" (`plugin::State::Current/Different`), comparando com o arquivo
embutido. Não há manifesto com versão, hash e destino por arquivo — o plano exige isso (seção 6).

### 3.5 Versão "testada" do jogo desatualizada
`crates/setup/src/game.rs` → `TESTED_VERSIONS = "1.61.*"`, mas o README anuncia 1.62 e os jogos deste PC estão na
1.62 (ATS 1.62.2.2, ETS2 1.62.3.3). O app e o Launcher marcam esses jogos como "não testada". Corrigir no app é
uma linha, mas fica para quando você confirmar que a 1.62 foi testada.

## 4. Tecnologia: C#/WPF ou Rust/Tauri?

O plano sugere C#/WPF como "opção inicial, a confirmar após a auditoria". Com o que existe, recomendo **não** usar C#:

- Detecção do jogo (Steam, bibliotecas, `.vdf`), instalação do plugin com elevação só para a cópia, detecção de
  jogo aberto, desinstalação e WebView2 **já estão escritos e testados em campo** em Rust (`crates/setup`, ~500 KB).
  Em C# isso seria reescrito do zero, com os mesmos bugs que já foram corrigidos (ex.: WebView2 "fantasma",
  Program Files exigindo admin).
- Um Launcher separado em Rust pode **reusar** `crates/setup` sem tocar no plugin.
- Para a interface própria há duas opções em Rust:
  - **Tauri + HTML/CSS próprio** (mesma base do app, visual 100% novo — nada do WestPlay na tela);
  - **Rust nativo** (ex.: Slint ou egui) — sem WebView2, exe pequeno, mas mais trabalho de design.

## 5. O que "Launcher" deve ser (proposta)

Um executável **separado e pequeno**, `MaxDevMod Launcher`, que:
1. é o que o jogador baixa e instala (substitui o instalador NSIS genérico do Tauri);
2. detecta ETS2/ATS e a instalação atual (2.5.3, `westplay.dll`) **sem alterar nada**;
3. baixa o pacote oficial do `Mateuslima09/MaxDevMod` com manifesto + SHA-256 + assinatura;
4. instala/atualiza app + plugin com staging, backup e rollback;
5. abre o MaxDevMod (o app de hoje continua igual por dentro até a migração ser aprovada).

Isso respeita a regra central do plano: o plugin não é tocado; o app atual continua funcionando ao lado.

## 6. Decisões do dono (30/11/2026)

- Tecnologia: Rust + Tauri, seguindo o que já existe. Identidade 100% própria, com o WestPlay só como referência.
- Chave de assinatura própria aprovada para o atualizador.
- Licença: o dono não quer trabalho com licença. Mantidos só o `LICENSE` existente e uma linha de crédito em
  Configurações → Sobre, porque o código vem do WestPlay (GPL); nada mais foi adicionado.
- Protótipo 0.1.0 feito: `launcher/` (ver `launcher/README.md` e `docs/launcher/TESTES.md`).

## 7. Próximos passos sugeridos (dependem da sua aprovação)

1. Decidir tecnologia do Launcher (seção 4) e a direção visual.
2. Gerar a chave de assinatura própria (você guarda a privada; eu nunca vejo nem coloco no código).
3. Especificar o manifesto (`docs/launcher/UPDATE-PROTOCOL.md`).
4. Criar o Launcher numa pasta/crate nova (`launcher/`), em branch própria, sem tocar em `app/`, `crates/plugin`.
5. Protótipo de interface com dados simulados (Fase 4 do plano) para você aprovar o visual antes da lógica real.

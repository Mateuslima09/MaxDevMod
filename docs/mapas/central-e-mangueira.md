# Mapa: Central de rastreamento e Mangueira de ar da cabine

Guia para mexer nos dois sistemas quando o PC novo chegar. Feito em 17/12/2026, lendo o GitHub.

## Onde estão

- **Branch:** `mapa/vivo-rapido`
- **Commit:** `4ef5911` – "chore(backup): salva alteracoes locais antes de formatar o PC" (14/12/2026)
- **Não estão no `main`.** O `main` (`b03ac3b`) está inteiro dentro desse branch. Então dá para trazer tudo para o
  `main` sem conflito, quando quiser.
- Esse mesmo commit também trouxe outras coisas que estavam em teste: personagem (parar/agachar v2), assentos,
  telefone e voz do radar. Veja a seção "O que mais veio no backup".

Para começar no PC novo:

```
git clone https://github.com/Mateuslima09/MaxDevMod.git
cd MaxDevMod
git checkout mapa/vivo-rapido
```

---

## 1. Mangueira de ar 3D dentro da cabine

A mangueira azul em espiral com a pistola de ar, presa na cabine. Você escolhe onde fica a base e onde fica o bico.

### Arquivos próprios dela

| Arquivo | O que faz |
|---|---|
| `crates/plugin/src/air_hose.rs` (1985 linhas) | Tudo dentro do jogo: desenho 3D, teclas, sopro, som e leitura do arquivo de ajuste |
| `crates/plugin/src/air_hose_place.rs` | Encosta a base e a pistola no painel e move as duas com o mouse no modo F9 |
| `ui/src/handset/AirHoseApp.tsx` (304) | App "Mangueira" no celular do jogo, para ajustar posição, escala e teclas |
| `tools/configurar_mangueira.py` (348) | Configurador ao vivo no PC (PySide6) |
| `Configurar_Mangueira_3D.bat` | Abre o configurador |
| `Documentos\MaxDevMod\ets2\mangueira-ar.txt` (no PC, fora do Git) | Os ajustes salvos. O jogo relê a cada ~150 ms |

### Onde ela se liga no resto do mod

| Arquivo | Linha (aprox.) | O quê |
|---|---|---|
| `crates/plugin/src/lib.rs` | 7 | `mod air_hose;` |
| `crates/plugin/src/d3d.rs` | 651 | `air_hose::on_present(...)`: desenha a cada quadro |
| `crates/plugin/src/float_screen.rs` | 130 | Pede as matrizes da cabine quando a mangueira está ligada |
| `crates/plugin/src/input.rs` | 692–714, 963–976 | Mouse vai para o bico quando a pistola está na mão |
| `crates/plugin/src/character/prompts.rs` | 109–125 | Dicas na barra: Pegar / Guardar / Assoprar / Mover bico |
| `crates/plugin/src/hints/types.rs` | 61–85 | Ações e textos das dicas (pt, es, en) |
| `crates/plugin/src/hud.rs` | 1102–1110 | Ícone das dicas da mangueira |
| `crates/host/src/protocol.rs` | 426 | Mensagem `AirHose { action, value }` do celular |
| `crates/host/src/lib.rs` | 2297, 3733–3856 | Recebe a mensagem do app e grava o `mangueira-ar.txt` |
| `crates/host/src/remote.rs` | 110 | `"airHose"` na lista de páginas |
| `ui/src/handset/HandsetApp.tsx` | 55, 329 | Abre o `AirHoseApp` no celular |

### Mapa por dentro do `air_hose.rs`

| Linhas | Parte |
|---|---|
| 1–16 | Explicação e teclas padrão (E, botão esquerdo, botão direito, F9, Tab, F10) |
| 50–107 | Estado global e funções públicas (`is_on`, `is_grabbed`, `aim_delta`, `keys_for_hud`...) |
| 109–235 | Formato dos vértices e os shaders HLSL (peças sólidas e jato de ar) |
| 236–258 | Partículas: `AirPuff` (nuvem de ar) e `DustMote` (poeira) |
| 259–546 | `Config` e `State`: ler, salvar e recarregar o `mangueira-ar.txt` |
| 549–809 | `Renderer`: cria shaders, buffers e estados do DirectX 11 |
| 810–885 | Contas de vetor e matriz |
| 886–1027 | Peças básicas: cilindro, elipsoide, cabo da pistola |
| 1028–1087 | Anel de edição e suporte da base |
| 1088–1199 | **A mangueira em espiral** (`build_coiled_hose`) |
| 1200–1374 | **A pistola** (`build_blow_gun`) |
| 1375–1486 | **O jato de ar** (`build_air_jet`) |
| 1487–1498 | Leitura de tecla |
| 1499–1985 | `on_present`: o que roda a cada quadro (teclas, modo F9, som, partículas, desenho) |

### Sugestão para quando for mexer: dividir em pasta

Do mesmo jeito que já foi feito com o `hose_minigame/` e o `brake_smoke/`:

```
crates/plugin/src/air_hose/
  mod.rs       estado global, funções públicas e on_present   (50–107, 1487–1985)
  config.rs    Config, State, mangueira-ar.txt                (259–546)
  shaders.rs   Vertex, constantes e HLSL                       (109–235)
  renderer.rs  Renderer do DirectX                             (549–809)
  math.rs      contas de vetor e matriz                        (810–885)
  mesh.rs      peças, espiral, pistola e jato                  (886–1486)
  effects.rs   AirPuff e DustMote, se o on_present ficar grande (236–258)
```

Fazer **primeiro só a divisão, sem mudar nada**, compilar e testar no jogo. Só depois mexer no comportamento.

---

## 2. Central de rastreamento (+ Telefone)

O documento completo é `docs/central/CENTRAL.md`, com regras, voz, telefone e os 8 testes no jogo.

### Arquivos próprios dela

| Arquivo | O que faz |
|---|---|
| `crates/plugin/src/central.rs` (80) | Bloqueio no jogo: com o caminhão bloqueado, desliga o motor (e desliga de novo se ligarem). Nunca no TruckersMP |
| `ui/src/handset/central/rules.ts` (260) + `rules.test.ts` | Regras: velocidade, parada, carreta, pânico, senhas |
| `ui/src/handset/central/store.ts` (383) | Motor da central, roda a cada 0,25 s (`useCentralEngine`) |
| `ui/src/handset/central/CentralApp.tsx` (322) | App Central no celular |
| `ui/src/handset/central/Keypad.tsx` (804) | Teclado da tela verde |
| `ui/src/handset/central/answers.ts` | Respostas da central (e a falha de comunicação de vez em quando) |
| `ui/src/handset/central/sound.ts`, `falas.ts` + `falas.test.ts` | Toca as falas gravadas |
| `ui/src/handset/central/central.css` | Visual |
| `ui/public/central/voz/*.ogg` | ~90 falas gravadas (Piper, voz `pt_BR-cadu-medium`) |
| `tools/central/gerar_falas.py` / `.bat`, `falas.json` | Gravar as falas de novo (o Piper fica em `Documentos\MaxDevMod\ferramentas\piper`) |
| `tools/central/compilar_instalar_central.ps1` / `.bat` | Compilar e instalar |
| `ui/src/handset/phone/` (PhoneApp, call, lines, tones, store, css) | App Telefone: ligar para a Central MAXDEV (0800 772 0190) |

### Onde ela se liga no resto do mod

| Arquivo | Linha (aprox.) | O quê |
|---|---|---|
| `crates/plugin/src/lib.rs` | 15 | `mod central;` |
| `crates/plugin/src/telemetry.rs` | 916 | `central::on_frame_end(speed, paused)` a cada quadro |
| `crates/shared/src/bridge.rs` | 24, 313 | Campo `central_block`; **Bridge v74** (no `main` está v62) |
| `crates/host/src/protocol.rs` | 119 | Mensagem do celular para bloquear/liberar |
| `crates/host/src/lib.rs` | 1658 | Grava o bloqueio no Bridge |
| `ui/src/shared/host.ts` | 502 | `{ type: 'centralBlock'; on }` |
| `ui/src/handset/HandsetApp.tsx` | 62–65, 147, 278–279 | Liga o motor da central e abre os apps Central e Telefone |
| `ui/src/handset/framework/registry.ts`, `icons.tsx`, `handset.css` | — | Ícone e registro dos apps |
| `ui/src/handset/backpack/items.ts`, `BackpackApp.tsx`, `icons.tsx` | — | Item "Teclado da Central" na mochila |
| `ui/src/cabin/radar/` (falas.ts, sound.ts) | — | O radar usa a mesma voz da central |

---

## 3. O que mais veio no backup (não é central nem mangueira)

- Personagem: parar v2 e agachar v2, abastecer, passos, assentos (`crates/plugin/src/character/*`,
  `crates/shared/src/seats.rs`, `ui/src/handset/seats/`)
- Mudanças em `d3d.rs` (+368 linhas), `mirror.rs`, `flashlight_mode.rs`, `wash_mode.rs` e outros
- `docs/RELATORIO_CONVERSA_2026-12-11.md`

## 4. Lixo para limpar antes de levar ao `main`

- **Cópias `.antes-*`** (`.antes-central`, `.antes-ajuste`, `.antes-parar-v2`, `.antes-mensagens`...): o Git já guarda
  o histórico, elas não precisam ir para o `main`.
- **Logs:** `tools/central/log_cargo_central.txt` (1077 linhas), `tools/central/log_central.txt`,
  `tools/personagem/log_*.txt`.

## 5. Ordem sugerida quando o PC chegar

1. Clonar e entrar no `mapa/vivo-rapido` (comandos lá em cima).
2. Compilar como está e conferir se o backup funciona igual a antes da formatação.
3. Reinstalar o Piper em `Documentos\MaxDevMod\ferramentas\piper`, se for gravar falas novas. As falas já gravadas
   estão no Git.
4. Criar um branch novo para trabalhar (ex.: `mangueira/dividir`) e fazer a divisão do `air_hose.rs`.
5. Quando a central e a mangueira estiverem prontas para o pessoal do Launcher, levar para o `main` sem as cópias
   `.antes-*` e sem os logs.

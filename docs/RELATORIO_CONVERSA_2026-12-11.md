# Relatório da conversa no app Claude (11 e 12/12/2026), para o Claude Code continuar

Escrito pelo Claude do app, que trabalhou nesta pasta (etapa7, branch mapa/vivo-rapido) pelo celular do dono, sem
terminal: só lendo e gravando arquivos e dando dois cliques em .bat. Regras do CLAUDE.md valem sempre (o dono não
programa, release só quando ele pedir, nunca rodar o Desinstalar, TruckersMP intocável, sondas atrás de chave).

## 1. Padrão de animação (feito)

- O dono mandou "Relatorio_Tecnico_MAXDEV_MOD_Animacao_3D.pdf" e pediu que virasse REGRA para toda animação nova e
  para consertar as antigas ("robóticas"). Virou o doc "MAXDEV MOD — Padrão de animação 3D humana v1.1" (Claude Docs).
  Regras principais: não trocar a arquitetura de movers, não renomear ossos, não apagar animações sem autorização,
  backup antes de sobrescrever, IK de perna com soft-IK, foot locking, overlap, momentum.
- Teste num personagem só, o Tatuado (prefixo `wt`), antes de aplicar nos outros.

## 2. Tatuado: parar e agachar (feito e instalado, falta o dono testar no jogo)

- `tools/personagem/transicao_parar_v2.py`: novo `andar_parar` (settle) com 32 pedaços de 26 quadros (16 andando,
  16 correndo). O antigo ficou como `andar_parar_v1`.
- `tools/personagem/agachar_v2.py`: novos `agachado`, `agachar`, `andar_agachado`, `agachado_andar`,
  `agachado_parar`. Antigos com sufixo `_v1`. Depois roda `engatar.py`.
- Plugin (`crates/plugin/src/character/`):
  - `animation.rs`: `Settle { piece, idle, pieces, per_gait }`, `runs()`, `nearest()`; WT_SETTLE 32 pedaços;
    `walk_speed` por perfil (wt = 0.95).
  - `person.rs`: `was_running`, o parar começa do pedaço mais perto, andando ou correndo.
  - `mod.rs`: para na hora em que as teclas de andar são soltas (`by_keys`), `RUN_HOLD` 0,2 s.
  - Backups com final `.antes-parar-v2`, `.antes-agachar-v2`, `.antes-ajuste-jogo`.
- Script: `tools/personagem/compilar_instalar_agachar.bat`. Última instalação: "FIM OK 18:58:13" de 11/12, 75 testes
  passaram.
- Queixas do dono que motivaram: troca de animação visível ao parar, "picozinhos", parar correndo sem frear,
  agachar "toda bugada". Docs: `docs/personagem/TRANSICOES.md` §9 e §10, `docs/personagem/TESTES.md`.
- **Pendente:** o dono testar no jogo. Se aprovar, aplicar o mesmo nos outros personagens.

## 3. Central de rastreamento (código pronto, NÃO instalado)

Detalhes, testes no jogo e como desfazer: `docs/central/CENTRAL.md`. Plano completo: doc "Central de rastreamento
MAXDEV — estrutura" (Claude Docs). Modelo visual do teclado: artifact "Terminal MAXDEV MOD".

O que o dono pediu: central como a de caminhão de verdade, teclado de tela verde com letras pretas (gostou do modelo
estilo Ravex, com a logo do MaxDevMod no lugar), app "Central" no celular com tudo (ligar, desligar, paradas marcadas
no mapa, senhas), item "Teclado da central" na mochila com botão "Usar teclado", bipe quando passa do limite que
escala até bloquear, e voz humanizada sem internet ("Central informa, caminhão será bloqueado em 1 minuto").

Arquivos (cada arquivo mudado tem a cópia antiga ao lado com final `.antes-central`):
- `crates/shared/src/bridge.rs`: `HostBlock::central_block: AtomicU32` no fim; `BRIDGE_VERSION` 72 → 73.
- `crates/host/src/protocol.rs` + `lib.rs`: mensagem `HandsetMessage::CentralBlock { on }` (tipo `centralBlock`).
- `crates/plugin/src/central.rs` (novo) + `lib.rs` (`mod central`) + `telemetry.rs` (chama `central::on_frame_end`):
  bloqueado, aperta `ignitionoff` (250 ms) pelo dispositivo de entrada do plugin sempre que o motor está ligado
  (de novo a cada 1,5 s). Nunca no TruckersMP.
- `ui/src/handset/central/` (novo): `rules.ts` (regras puras) + `rules.test.ts`, `store.ts` (zustand persistido
  `maxdev.central`, `useCentralEngine`), `sound.ts` (bipe, chime, voz), `Keypad.tsx`, `CentralApp.tsx`,
  `central.css`.
- `ui/src/handset/`: `HandsetApp.tsx` (app e motor), `icons.tsx`, `handset.css`, `framework/registry.ts` (+ teste:
  25 apps), `backpack/items.ts` (`tecladoCentral`), `backpack/icons.tsx`, `backpack/BackpackApp.tsx` ("Usar
  teclado"), `backpack/backpack.test.ts`. `ui/src/shared/host.ts`: tipo `centralBlock`.
- `CLAUDE.md`: "Bridge v73".

Estado da verificação:
- UI: `tsc -b` limpo e testes de `src/handset` passando num espelho da pasta (Linux).
- Rust: **não compilado** (só compila no Windows). O central.rs passou num crate de teste com stubs. Conferir no
  primeiro `cargo test`.

Instalação: `tools/central/compilar_instalar_central.ps1` (o .bat ao lado chama). Faz: confere se jogo e MaxDevMod
estão fechados → `cargo test -p westplay-shared -p westplay-plugin -p westplay-host` → `npm --prefix ui test --
src/handset src/shared` → `tools/compilar.ps1` → `launcher/tools/etapa.ps1 -Etapa 7 -Acao instalar`. Logs:
`tools/central/log_central.txt` e `log_cargo_central.txt`.
- Tentativa em 12/12 07:22: parou no passo 0, porque o MaxDevMod estava no ícone perto do relógio. O dono pediu
  para fechar, instalar e depois abrir o MaxDevMod.

## 4. Próximos passos, na ordem

1. Fechar o MaxDevMod (também na bandeja), rodar `compilar_instalar_central.ps1`, corrigir o que falhar, e abrir o
   MaxDevMod de novo.
2. O dono testar a central no jogo (lista em `docs/central/CENTRAL.md`) e o parar/agachar do Tatuado.
3. Falas gravadas offline com Piper em `ui/public/central/voz/<chave>.wav` (chaves: `velocidade_<limite>`,
   `bloqueado`, `desbloqueado`, `cancelado`, `parada_liberada`, `boa_viagem`, `senha_errada`, `panico`, `ativada`).
   O MAXDEV MOD é 100% gratuito e aberto, então só voz pt-BR de licença livre (CC0, CC-BY, MIT; nada "não
   comercial"). Conferir a licença no MODEL_CARD da voz e citar o crédito. Sem a fala gravada, o código usa a voz
   local do Windows.
4. Pontos de parada no Mapa Vivo (hoje marca a posição atual pelo app).
5. Depois de aprovado o Tatuado, aplicar o padrão de animação nos outros personagens.

## 5. Continuação no Claude Code (12/12/2026)

- Central **compilada e instalada**: "FIM OK 07:44:23" (Rust 295 + 265 + 42 testes, interface 69 testes). MaxDevMod
  fechado antes e aberto de novo depois.
- Corrigido antes de instalar:
  - `Keypad.tsx`: o teclado da central não pega mais os números e o Backspace quando se digita num campo (as senhas
    do app Central não deixavam digitar pelo teclado do PC).
  - `docs/GUIA.md` e o cabeçalho de `bridge.rs`: Bridge v73.
- Dois testes antigos (de fora da central) travavam a instalação e foram ajustados, sem mudar o código do jogo:
  - `crates/host/src/camera.rs`: margem do teste da câmera (o jogo manda a posição em f32).
  - `crates/plugin/src/screens.rs`: os dois testes de troca de caminhão rodam um de cada vez (dividiam a mesma
    variável e às vezes falhavam).
- Ainda sem commit (tudo no branch `mapa/vivo-rapido`). Próximo: o dono testar no jogo (passo 2 da seção 4).
- 2ª instalação "FIM OK 08:00:21" (12/12), depois do primeiro teste do dono no jogo:
  - Teclado refeito igual ao modelo "Terminal MAXDEV MOD" (base: foto do Ravex): 1160 px, grades, direcionais
    (volume, brilho, setas), 20 luzes, coluna de carga, macros, mensagens, EXTRA, OUTRAS (lista de paradas).
    Janela da mochila larga (`.bp-doc-stage.is-keypad` sem o max-width de 440 px).
  - Teclas do PC no jogo: o teclado é um campo de digitação do plugin (`useKeyboard`, `ownKeys: true`, sem o teclado
    de letras na tela); só com o caminhão parado (regra de typing.rs). Antes as teclas iam para o jogo.
  - Pedido do dono: depois do aviso "será bloqueado em N segundos", a contagem não volta mais, mesmo baixando a
    velocidade (rules.ts + testes; CENTRAL.md).
  - Backups: `.antes-central-teclas`, `.antes-contagem-firme`.
- Ideia do dono para depois: usar os pontos de passagem do mapa do jogo (até 10; o plugin já lê e escreve em
  navigation.rs) como pontos de parada liberados da central.
- Pedidos do dono (12/12, depois da 2ª instalação):
  - Feito: a central responde cada ação com espera ("ENVIANDO...", "AGUARDANDO CENTRAL", resposta por voz e na tela
    depois de 2,5 a 4,5 s) nas macros e na senha (Keypad.tsx `viaCentral`, `ANSWERS`; sound.ts `resposta`;
    store.ts `setStop(name, answer)`). Backups `.antes-resposta-central`.
  - Feito: ícone novo do app (terminal em miniatura no grafite; icons.tsx, handset.css). Backups
    `.antes-icone-central`.
  - A fazer, "Marcar paradas": no app Central, botão que abre o mapa ("marque as paradas que você deseja fazer");
    limite de paradas pela distância do frete (ideia: 1 a cada 300 km, mín. 1, máx. 10 = limite do jogo); só antes
    de INÍCIO VIAGEM (depois, parada só pelas macros da central); pode pôr as paradas como pontos de passagem do
    GPS do jogo (navigation.rs) e/ou ler os que o jogador marcou no mapa do jogo antes de sair; raio ~150 m.

### 5.x Rodadas de 12/12 (manhã), instaladas até 08:41

- Voz natural (Piper, `pt_BR-cadu-medium`, CC0 em toda a cadeia) em todas as falas da Central e do radar em português; voz do Windows removida da central (o radar em outros idiomas ainda usa a do Windows). Falas em OGG; regravar com `tools/central/gerar_falas.bat`. Piper e voz em `Documents/MaxDevMod/ferramentas/piper`.
- Senha nunca cai na falha aleatória da central.
- App **Telefone** (`ui/src/handset/phone`): teclado, contatos, recentes, ajustes; ligação para a Central MAXDEV (0800 772 0190) com URA (1 desbloquear com os 4 últimos dígitos do RENAVAM e a senha, 2 parada, 3 situação, 9 atendente). Pílula verde no topo durante a ligação.
- **Câmera nos assentos** (app Personagem): altura, frente/trás e lados de cada lugar (motorista, passageiro, cama), ±60 cm, ao vivo. Ponte subiu para **v74** (`HostBlock::seat_nudges`). Campo de visão por lugar: ainda não (precisa achar o FOV na memória do jogo).
- Nada testado no jogo ainda; nada salvo no git.

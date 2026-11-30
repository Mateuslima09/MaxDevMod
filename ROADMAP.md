# MAXDEV MOD 3.0 — Roadmap de Evolução

Plano progressivo de evolução arquitetural e funcional a partir da base estável `v2.5.3`.

## Fase Atual — Preparação Arquitetural 3.0 (Concluída nesta branch `arch/maxdev-3.0-prep`)

- [x] **Etapa 0:** Branch dedicada a partir de `main`/`v2.5.3`, remoção de arquivo órfão (`x.rs`), sincronização de versão em `ui/package.json` e registro do baseline de testes.
- [x] **Etapa 1 (`MAXDEV CORE`):** Modularização de `crates/shared` em 6 módulos de domínio mantendo ABI `Bridge` v60 idêntica bit-a-bit.
- [x] **Etapa 2 (`MAXDEV INTERACTION` / `GAME INTEGRATION`):** Quebra do ciclo `hints` ↔ `hud` via `hints::types` e extração de `brake_smoke/{scene_capture,math,sim,renderer,mod}.rs`.
- [x] **Etapa 3 (`MAXDEV LIFE` / `INTERACTION`):** Extração de `character/{animation,behavior,memory,prompts}.rs` e criação das fachadas `life.rs` e `interaction.rs`, preservando 100% de Movers, relógios individuais e física.
- [x] **Etapa 4 (`MAXDEV CORE` / `SYSTEM`):** Extração de `crates/host/src/{process,protocol,services,system}.rs` reduzindo o monólito `lib.rs`.
- [x] **Etapa 5 (`MAXDEV MOBILE`):** Modularização de `ui/src/shared/host.ts` em `protocol/{vehicle,economy,media,mobile}.ts` e introdução do framework declarativo `AppRegistry` em `ui/src/handset/framework/`.
- [x] **Etapa 6 (Documentação):** Criação de `ARCHITECTURE.md`, `MODULES.md`, `ROADMAP.md`, `DEPENDENCIES.md`, atualização de `CHANGELOG.md` e sincronização do grafo `graphify`.

---

## Próximos Passos — Evolução Funcional MAXDEV MOD 3.0

### Marco 3.0-A — Expansão do MAXDEV LIFE (Multi-Personagem e Animações)
1. **Pool de Movers no `Mover Manager` (`character/person.rs`):** evoluir os 4 slots estáticos atuais (`DRAWN`, `DRAWN_TOO`, `DRAWN_BEFORE`, `DRAWN_OTHER`) para um array atômico fixo (zero alocação no hook `gather`) suportando múltiplos NPCs/personagens simultâneos.
2. **Transições suaves no `Animation Manager` (`character/animation.rs`):** expandir sequências de transição além de `Settle` (ex.: sentar, acenar, inspecionar caminhão, falar) mantendo os relógios individuais (`clock: f32`).
3. **Comportamentos autônomos (`character/behavior.rs`):** migrar gradualmente a máquina de estados do conferente (`freight.rs`) e do frentista (`refuel.rs`) para a trait `Behavior` e habilitar NPCs ambientais em pátios/postos.

### Marco 3.0-B — Expansão do MAXDEV INTERACTION
1. **Detector unificado de interações próximas:** registrar pontos de interesse com prioridade/distância (porta do caminhão, quinta roda, tanque, conferente, frentista, bancos/assentos, inspeção de pneus/motor, diálogo com NPCs).
2. **Novos contextos de interação:** sentar em bancos/cabine, conversar com personagens, inspecionar veículo (freios/pneus/motor/luzes) e menu rápido de emotes/animações.

### Marco 3.0-C — Ecossistema de Apps MAXDEV MOBILE
1. **Fatiamento incremental de `ui/src/handset/handset.css`** (6.554 linhas) em folhas por app/domínio dentro de `ui/src/handset/apps/`.
2. **Novos aplicativos plugados no `AppRegistry`:**
   - **MAX Bank** (evolução sobre `NupayApp`)
   - **MAX Jobs** (hub unificando `JobMarketApp`, `GarageApp` e `FreightApp`)
   - **MAX GPS** (evolução sobre `MapView` com pontos de interesse 3.0)
   - **MAX Music** (hub unificado preservando Spotify, YouTube Music e Apple Music)
   - **MAX Social** e **MAX Chat** (novos módulos plugáveis via `MOBILE_APPS`)

### Marco 3.0-D — Refinamentos de Engenharia (`host`, `mapdata` e Testes)
1. Dividir o loop STA restante em `crates/host/src/lib.rs` (`HostState` + métodos por fase do tick) com testes de regressão dedicados.
2. Atualizar os 4 testes legados de baseline que ficaram desatualizados entre v2.4.8 e v2.5.3 (`shared::screens` `pisc.fh23`, `host` `settings_message`, `plugin::character::steps`, `ui` `prefs`/`store`/`connectHost`).
3. Desacoplar o ciclo interno de `crates/mapdata` (`data` ↔ `sector` ↔ `terrain` ↔ `world`) quando houver evolução do pipeline de mapas.

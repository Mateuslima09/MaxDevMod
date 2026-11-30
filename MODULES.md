# MAXDEV MOD 3.0 — Mapa de Módulos

Referência rápida dos crates, módulos internos e responsabilidades após a preparação arquitetural do 3.0.

## 1. `crates/shared` (`westplay-shared`)

Contrato IPC sem dependências pesadas compartilhado por todos os crates Rust. Todos os símbolos públicos continuam re-exportados em `crates/shared/src/lib.rs`.

| Módulo | Responsabilidade |
|---|---|
| `bridge.rs` | `Bridge` (`#[repr(C)]`, `BRIDGE_MAGIC = "WPB7"`, `BRIDGE_VERSION = 60`), `PluginBlock`, `HostBlock`, `BridgeMapping` |
| `seqlock.rs` | Primitivas lock-free: `SeqLock<T>`, `Plain`, `FixedStr<N>`, `KeyQueue<N>` |
| `screens.rs` | `ScreenLayout`, `screen_layouts.txt`, slots de mod (`mod-1..48`), tablet, dimensões iPhone/iPad (`PHONE_*`, `IPAD_*`), `NOTE_*` |
| `telemetry.rs` | `Telemetry`, `TruckInfo`, `JobInfo`, `Nearby`, `GearboxSnapshot`, empacotamento de câmbio/vidros/faróis/chuva/HUDs |
| `economy.rs` | `FuelBill`, `MoneyEvents`, `RouteBlock`, `JobMarketBlock`, `BankBlock`, `LiveBank`, `FleetBlock` |
| `input.rs` | `PointerBlock`, `TypingBlock`, `Keybind`, `TRUCK_COMMANDS`, defaults de `CHARACTER_*` |
| `cityhash.rs` | Hash 64-bit compatível com SCS HashFS / `tablet_apart.txt` |
| `navigator.rs` | Descritores de versão do navegador interno do jogo |

## 2. `crates/plugin` (`westplay.dll`)

Plugin nativo carregado pelo ETS2/ATS (e TruckersMP).

### Fachadas de Domínio 3.0
- **`core.rs` (MAXDEV CORE):** agrega `bridge`, `hooks` e `log`.
- **`life.rs` (MAXDEV LIFE):** agrega `character`, `character::person` (`mover`), `character::animation`, `character::behavior`, `character::climb`, `character::driver`, `character::steps`.
- **`interaction.rs` (MAXDEV INTERACTION):** agrega `InteractionDomain`, `hints`, `hud`, `character::prompts`, `input`, `keyboard`, `keybinds`, `typing`, `commands`, `character::freight`, `character::refuel`, `wash_mode`, `flashlight_mode`, `brake_hud`, `gear_hud`, `fuel_meter`, `fuel_bubble`, `fade`, `job_transition`.
- **`game.rs` (MAXDEV GAME INTEGRATION):** agrega `scs`, `telemetry`, `d3d`, `screens`, `hires`, `brake_smoke` (`scene_capture`), `dirt`/`dirt_render`, `mirror*`, `rear_camera`, `reversing`, `float_screen`, `handset`, `headlights`, `cab_windows`, `navigation`, `bank`, `fleet`, `job_market`, `money`, `camera`, `ray`, `mod_mount`, `truckersmp`.

### Principais Submódulos Estruturados
- **`character/`**:
  - `mod.rs`: máquina de estados a pé, controle de velocidade/movimentação, câmera 1ª/3ª pessoa e fachada pública.
  - `memory.rs`: pattern scanning ETS2/ATS 1.62, `Placement`, `Physics`, `Game`, `Input`, leituras protegidas (`ReadProcessMemory`).
  - `person.rs`: **Mover Manager** (`Owner`, `SPAWN`, `UPDATE`, hook `gather`, `Person { owner, clock, probe }`, `Body`).
  - `animation.rs`: **Animation Manager** (`Gait`, `Once`, `Crouch`, `Stop`, `Phone`, `Settle`, `CrouchWalk`, `PEOPLE`).
  - `behavior.rs`: **Behavior Manager** (contratos base `NpcRole`, `BehaviorState`, `BehaviorContext`, trait `Behavior`).
  - `prompts.rs`: publicação contextual de atalhos no HUD (`publish_hints`).
  - `freight.rs`, `refuel.rs`, `climb.rs`, `driver.rs`, `steps.rs`, `meter.rs`, `notice.rs`, `probe.rs`.
- **`hints/`**:
  - `types.rs`: tipos puros `Action` (26 ações localizadas em 11 idiomas) e `Hint` (quebra o ciclo `hints` ↔ `hud`).
  - `mod.rs`: cache de textura GPU, controle de visibilidade e upload D3D11.
- **`brake_smoke/`**:
  - `scene_capture.rs`: infraestrutura compartilhada de captura G-buffer/depth/RTs, votação de câmera `(R_view, P)` e lock de matrizes `MV` por unidade de veículo.
  - `math.rs`: matemática 3D pura (`VehiclePose`, `BodyBox`, AABB, projeções, inversão de suspensão de cabine).
  - `sim.rs`: simulação física de fumaça de freio e coleta de emissores das rodas (cavalo + carretas/bitrem/rodotrem).
  - `renderer.rs`: shaders HLSL, renderização instanciada e sonda de modo de profundidade (Reversed-Z / Standard-Z).
  - `mod.rs`: orquestração `on_present` (lanterna PBR Pass 1 → sujeira 3D → lanterna Pass 2 → WAP → fumaça 3D).

## 3. `crates/host` (`westplay-host`)

Runtime STA offscreen que hospeda WebView2, captura GPU, áudio espacial, servidor local e simulações de veículo.

- **`lib.rs`**: entrada `run()`, `Config`, `Status`, `Content`, `AccountRequests`, `OpenRequest`.
- **`protocol.rs` (MAXDEV CORE):** serializadores JSON Host → WebView e decodificadores `PageMessage` / `HandsetMessage`.
- **`process.rs` (MAXDEV SYSTEM):** `Instance` (mutex único), `Liveness`, detecção de janela/elevação/TruckersMP, `game_adapter`, `pump_messages`.
- **`services.rs` (MAXDEV MOBILE):** inicializadores sob demanda de YouTube, YouTube Music, Spotify, Apple Music, TikTok, Handset e `build_pipeline` + fachada de serviços.
- **`system.rs` (MAXDEV SYSTEM):** fachada unificada para `performance`, `gpu`, `capture`, `graphics`, `startup`, `play_log`, `settings`, `customize`, `process`.
- **Simulações & Integrações:** `brake_fade.rs`, `auto_suspension.rs`, `auto_lights.rs`, `speakers.rs`, `alerts.rs`, `wallet.rs`, `weather.rs`, `route.rs`, `planner.rs`, `handover.rs`, `pumps.rs`, `job_market.rs`, `fleet.rs`, `truck_commands.rs`, `remote.rs`, `wheel.rs`.

## 4. `crates/setup`, `crates/mapdata` e `app`

- **`crates/setup`**: descoberta de ETS2/ATS (Steam/VDF/Documents/TruckersMP), geração do `westplay.scs` (telas de mod, tablet, personagens próprios, faróis, lanterna, bico, suspensão), instalação/remoção da DLL.
- **`crates/mapdata`**: parser HashFS/ZIP/SII/saves criptografados (AES-CBC), extração de setores, prefabs, faixas, prédios 3D e exportação de tiles MapLibre.
- **`app` (`westplay.exe`)**: janela Tauri v2, bandeja do sistema, auto-launch `--from-game`, relatório de diagnóstico `.txt`, auto-updater e gerenciamento de mapas/contas/customização.

## 5. `ui/` (`westplay-ui` — React 19 + TypeScript 6 + Vite 8)

- **`ui/src/shared/protocol/`**: tipos de protocolo fatiados por domínio (`vehicle.ts`, `economy.ts`, `media.ts`, `mobile.ts`), todos re-exportados em `ui/src/shared/host.ts`.
- **`ui/src/handset/framework/` (MAXDEV MOBILE)**:
  - `types.ts`: `MobileAppCategory`, `MobileAppChrome`, `MobileAppManifest`, `MobileAppContext`.
  - `registry.ts`: `MOBILE_APPS` (catálogo declarativo dos 21 apps atuais), layouts de dock/páginas iPhone e iPad (`IPHONE_*`, `IPAD_*`) e seletores de chrome (`isCompactApp`, `hasOwnHeader`, `hasCustomChrome`).
- **`ui/src/cabin/`**: painel CarPlay, MapLibre live map, câmera de ré, players de música/vídeo e estado Zustand.
- **`ui/src/companion/`**, **`ui/src/phone/`**, **`ui/src/wheel/`**: app PC, espelhamento no celular real e volante virtual.

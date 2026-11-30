# MAXDEV MOD 3.0 — Dependências e Pontos de Integração

Inventário das dependências externas, relações entre crates internos e pontos críticos de integração com o jogo e sistema operacional.

## 1. Grafo de Dependências Entre Crates Internos (Cargo Workspace)

```mermaid
flowchart BT
    SHARED["westplay-shared (IPC Bridge v60)"]
    MAPDATA["westplay-mapdata (HashFS / SII / Map Tiles)"]
    SETUP["westplay-setup (ETS2/ATS Setup & westplay.scs)"]
    PLUGIN["westplay-plugin (westplay.dll)"]
    HOST["westplay-host (WebView2 STA + GPU + Services)"]
    APP["westplay-app (westplay.exe — Tauri v2)"]

    MAPDATA --> SHARED
    SETUP --> SHARED
    SETUP --> MAPDATA
    PLUGIN --> SHARED
    HOST --> SHARED
    HOST --> MAPDATA
    HOST --> SETUP
    APP --> HOST
    APP --> MAPDATA
    APP --> SETUP
```

- **Sem ciclos entre crates.**
- **Ciclo `hints` ↔ `hud` no `plugin` eliminado** na preparação 3.0 (`hints/mod.rs` → `hud.rs` → `hints/types.rs`).

## 2. Dependências Externas por Camada

### Rust (`Cargo.toml` — Edition 2024, Resolver 3)

| Crate / Biblioteca | Versão | Usado em | Finalidade |
|---|---|---|---|
| `windows` / `windows-core` / `windows-future` / `windows-numerics` | `0.62` / `0.3` | Todos (exceto `mapdata`) | Win32 API, Direct3D 11, DXGI, D3DCompile (FXC), GDI, RawInput/HID, WinRT Composition/Capture, Shared Memory, Mutexes |
| `minhook` | `0.9` | `plugin` | Detours de vtables D3D11/DXGI (`Present`, `OMSetRenderTargets*`, `PSSetShaderResources`, `CreateTexture2D`, `CreateShaderResourceView`) e hooks internos |
| `webview2-com` | `0.39` | `host` | Instâncias offscreen do Microsoft Edge WebView2 (cabine, celular e players ocultos) |
| `tauri` / `tauri-build` / `tauri-plugin-updater` | `2` | `app` | Janela companion desktop, bandeja do sistema (`tray-icon`), empacotamento NSIS e auto-update |
| `serde` / `serde_json` | `1` | `shared` (opt.), `mapdata`, `setup`, `host`, `app` | Serialização JSON do protocolo Host ↔ WebView, arquivos de configuração, snapshots `job_market.json` / `fleet.json` |
| `tungstenite` + `rustls` + `rcgen` + `qrcode` | `0.27` / `0.23` / `0.13` / `0.14` | `host` | Servidor local HTTP/WS/TLS na rede Wi-Fi para espelhamento no celular real e volante virtual via QR Code |
| `image` / `png` / `base64` | `0.25` / `0.18` / `0.22` | `host`, `setup` | Processamento de capas, wallpapers, ícones e texturas do mod |
| `flate2` / `zip` / `aes` / `cbc` | `1` / `4` / `0.8` / `0.1` | `mapdata`, `setup`, `host` | Leitura de arquivos HashFS/ZIP do ETS2/ATS, descriptografia de saves SCS e empacotamento do `westplay.scs` |

### Frontend (`ui/package.json` — Node.js 24)

| Pacote | Versão | Finalidade |
|---|---|---|
| `react` / `react-dom` | `^19.2.8` | UI declarativa das 5 superfícies (`cabin`, `handset`, `phone`, `companion`, `wheel`) |
| `zustand` | `^5.0.15` | Gerenciamento de estado reativo da cabine e do celular |
| `maplibre-gl` | `^5.24.0` | Renderização vetorial/3D do mapa local extraído do jogo |
| `@tauri-apps/api` / `@tauri-apps/cli` | `^2.12` | Ponte IPC do Companion Desktop e build do instalador NSIS |
| `@fontsource-variable/*` | `^5.3.0` | Fontes embutidas offline (`Inter`, `Figtree`, `Instrument Sans`, `Roboto`) |
| `typescript` / `vite` / `vitest` / `oxlint` / `prettier` | devDependencies | Compilação TS 6, bundling Vite 8, testes unitários e lint |

## 3. Pontos Críticos de Integração Externa

| Integração | Onde reside | Observação de Compatibilidade |
|---|---|---|
| **SCS Telemetry & Input SDK 1.15** | `crates/plugin/src/{lib,scs,telemetry,commands}.rs` · `tools/scs_sdk_1_15/` | ABI C `scs_telemetry_init/shutdown`, `scs_input_init/shutdown` |
| **Memória interna ETS2 / ATS 1.62** | `character/{memory,person,driver,notice}.rs`, `navigation.rs`, `job_market.rs`, `bank.rs`, `fleet.rs`, `camera.rs`, `headlights.rs`, `cab_windows.rs`, `mod_mount.rs`, `ray.rs` | Descoberta dinâmica por pattern scanning em tempo de execução; degrada com segurança se um padrão mudar |
| **DirectX 11 / DXGI** | `d3d.rs`, `screens.rs`, `hires.rs`, `brake_smoke/scene_capture.rs`, `dirt_render.rs`, `flashlight_mode.rs`, `wash_mode.rs`, `float_screen.rs`, `handset.rs`, `hud.rs`, `mirror*.rs` | Requer jogo rodando em DX11 no Windows 10/11 64-bit |
| **TruckersMP** | `crates/plugin/src/truckersmp.rs`, `crates/setup/src/truckersmp.rs`, `crates/host/src/process.rs` | Detecta `core_ets2mp.dll` / `core_atsmp.dll` e desativa automaticamente sistemas de escrita em memória |
| **Microsoft Edge WebView2** | `crates/host/src/webview.rs`, `app/` | Necessário no Windows para renderização offscreen e janela companion |
| **Pipeline 3D / Blender** | `tools/personagem/*.py` + repo irmão `personagem_scs` | Scripts offline para preparar rigs Mixamo e exportar modelos/animações `.pmg`/`.pma` para o mod |

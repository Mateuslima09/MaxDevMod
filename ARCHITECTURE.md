# MAXDEV MOD 3.0 — Arquitetura do Sistema

Este documento descreve a arquitetura atual do **MaxDevMod** após a reorganização preparatória para o **MAXDEV MOD 3.0**, preservando 100% das funcionalidades da versão `2.5.3`, a compatibilidade com **ETS2 1.62** e **ATS 1.62**, as proteções de **TruckersMP** e a cadeia de build/release existente.

## 1. Visão Geral dos Processos

O MaxDevMod opera em uma arquitetura de **dois processos no Windows (x64)** conectados por memória compartilhada lock-free (`Bridge` v60) e texturas GPU DirectX 11 compartilhadas por nome com `KeyedMutex`:

```mermaid
flowchart LR
    subgraph GAME["ETS2 / ATS (DirectX 11 + SCS SDK)"]
        DLL["westplay.dll (crates/plugin)"]
        SCS["SCS Telemetry & Input SDK"]
        D3D["Hooks DX11 / DXGI (MinHook)"]
        LIFE["MAXDEV LIFE (character/* + Movers)"]
        INTER["MAXDEV INTERACTION (hints, hud, input, contexts)"]
    end

    subgraph IPC["IPC Local (crates/shared)"]
        SHM["Local\\WestPlay.Bridge.v60 (SeqLock + Atomics)"]
        TEX["Texturas DX11 Compartilhadas (Cabine + Celular/iPad)"]
        DISK["Documents\\WestPlay (job_market.json, fleet.json, mod_screens.txt)"]
    end

    subgraph APP["westplay.exe (Tauri v2 + crates/host)"]
        TAURI["Companion Desktop + Bandeja + Update (app/)"]
        HOST["Host STA Runtime (crates/host)"]
        WV["Offscreen WebView2 (Cabine, Celular, YouTube, Spotify, Apple, YT Music, TikTok)"]
        SRV["Servidor Local HTTP/WS/TLS (QR Code + Volante)"]
    end

    subgraph UI["Frontend React 19 / TypeScript / Vite (ui/)"]
        CAB["CabinApp (Painel CarPlay)"]
        MOB["HandsetApp + AppRegistry (MAXDEV MOBILE)"]
        COMP["Companion UI"]
        REM["Phone / Wheel Remoto"]
    end

    SCS <--> DLL
    D3D <--> DLL
    LIFE <--> DLL
    INTER <--> DLL
    DLL <--> SHM
    DLL <--> TEX
    DLL <--> DISK

    SHM <--> HOST
    TEX <--> HOST
    DISK <--> HOST
    TAURI <--> HOST
    HOST <--> WV
    HOST <--> SRV
    WV --- CAB
    WV --- MOB
    TAURI --- COMP
    SRV --- REM
```

## 2. Os 6 Pilares Lógicos do MAXDEV MOD 3.0

Em vez de fragmentar o projeto em novas DLLs ou binários desnecessários, os 6 pilares do 3.0 vivem como **domínios modulares claros dentro dos 6 crates Cargo e do frontend React existentes**:

| Pilar 3.0 | Localização no Repositório | Responsabilidades |
|---|---|---|
| **MAXDEV CORE** | `crates/shared/src/{bridge,economy,input,screens,seqlock,telemetry}.rs`<br>`crates/plugin/src/{lib,core,hooks,bridge,log}.rs`<br>`crates/host/src/{lib,protocol,log}.rs`<br>`ui/src/shared/{host.ts,protocol/*}` | Inicialização, ciclo de vida, contrato binário `Bridge` v60 (`WPB7`), `SeqLock`, protocolos JSON WebView2, logs, tratamento de erros/panics contidos (`hooks::contained`). |
| **MAXDEV LIFE** | `crates/plugin/src/life.rs`<br>`crates/plugin/src/character/{mod,memory,person,animation,behavior,climb,driver,steps,meter,notice,probe}.rs` | Gerenciamento do personagem a pé, **Mover Manager** (`person.rs`), **Animation Manager** (`animation.rs` com relógios individuais e perfis Mixamo 30 FPS), **Behavior Manager** (`behavior.rs`), física da `walking_camera` e camadas de colisão (`9 / 3 / 22`). |
| **MAXDEV MOBILE** | `ui/src/handset/framework/{types,registry}.ts`<br>`ui/src/handset/*`<br>`crates/plugin/src/handset.rs`<br>`crates/host/src/services.rs` | Framework declarativo de apps (`AppRegistry`), interface iPhone/iPad + QR Code remoto, 21 apps atuais e slots estruturados para **MAX Social, MAX Chat, MAX GPS, MAX Bank, MAX Music e MAX Jobs**. |
| **MAXDEV INTERACTION** | `crates/plugin/src/interaction.rs`<br>`crates/plugin/src/hints/{mod,types}.rs`<br>`crates/plugin/src/{hud,input,keyboard,keybinds,typing,commands,wash_mode,flashlight_mode,brake_hud,gear_hud,speaker_place,fuel_meter,fuel_bubble,fade,job_transition}.rs`<br>`crates/plugin/src/character/{prompts,freight,refuel}.rs` | Detecção de interações, contextos no mundo (porta, conferente/nota fiscal, quinta roda/engate manual, frentista/abastecimento, WAP, lanterna PBR), entrada/atalhos e HUDs Liquid Glass. |
| **MAXDEV SYSTEM** | `crates/host/src/system.rs`<br>`crates/host/src/{process,performance,gpu,capture,graphics,startup,play_log,settings,customize}.rs`<br>`app/src/{main,diagnostics,setup,update,maps,people,customize}.rs` | Estabilidade, controle de instância única (`Instance`), liveness/heartbeat, captura GPU, diagnósticos `.txt`, persistência de configurações, auto-update e bandeja do sistema. |
| **MAXDEV GAME INTEGRATION** | `crates/plugin/src/game.rs`<br>`crates/plugin/src/{scs,telemetry,d3d,screens,hires,mirror*,rear_camera,reversing,float_screen,dirt,dirt_render,headlights,cab_windows,navigation,bank,fleet,job_market,money,ray,mod_mount,truckersmp}.rs`<br>`crates/plugin/src/brake_smoke/{mod,scene_capture,math,sim,renderer}.rs`<br>`crates/setup` · `crates/mapdata` | Integração SCS SDK, leitura/escrita ao vivo em memória ETS2/ATS 1.62, captura compartilhada de G-buffer/depth/MV (`brake_smoke::scene_capture`), geração do `westplay.scs` e extração de mapas HashFS/SII. |

## 3. Invariantes e Regras de Ouro (Preservação Obrigatória)

1. **Contrato binário `Bridge` v60 (`#[repr(C)]`)**: nunca reordenar ou remover campos existentes em `PluginBlock`/`HostBlock` sem incrementar `BRIDGE_VERSION`.
2. **Ordem de renderização em `d3d::on_present`**: manter estritamente a sequência `brake_smoke` (flashlights/dirt/WAP/smoke) → `float_screen` → `handset` → `hints` → `fuel_meter` → `fuel_bubble` → `brake_hud` → `gear_hud` → `speaker_place` → `mirror_probe` → `mirror` → `job_transition` → `hires` → `fade`, preservando guards de reentrância (`hires::in_blit`, `dirt_render::in_draw`, `brake_smoke::renderer::IN_DRAW`).
3. **Movers e relógios individuais**: preservar `Person { owner, clock, probe }`, o hook `gather` na thread do frame e os tempos individuais de `Gait`, `Once`, `Crouch`, `Stop`, `Settle` e `CrouchWalk`.
4. **Camadas de colisão a pé**: preservar `BODY_LAYER = 9` (chão/estático sem dano ao caminhão), `BUMP_LAYER = 3` (colisão com caminhão/carreta sem dano) e `TRAFFIC_LAYER = 22` (colisão com tráfego IA).
5. **Segurança TruckersMP**: operações de escrita em memória, Modo Personagem e Bolsa de Fretes/Garagem/Nupay ao vivo permanecem desativadas automaticamente quando `core_ets2mp.dll` / `core_atsmp.dll` estão carregadas.
6. **Compatibilidade dual ETS2/ATS**: pastas separadas (`Documents\WestPlay\ets2` para `eut2`, raiz `Documents\WestPlay` para `ats`), mantendo nomes de binários e IPC (`westplay.dll`, `westplay.exe`, `westplay.scs`, `Local\WestPlay.*`).

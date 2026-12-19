# Relatório de Handoff — MaxDevMod (19/12/2026)

Documento gerado para passagem de contexto a outra IA, listando tudo o que foi implementado, compilado e instalado nesta sessão, o que ainda falta testar no jogo, códigos temporários que precisam ser limpos antes de commitar/lançar, e melhorias pendentes.

- **Repositório:** `C:\Users\User\OneDrive\Documentos\MaxDevMod-repo` (branch `mapa/vivo-rapido`, alterações ainda **não commitadas**)
- **Pasta de dados / logs:** `C:\Users\User\OneDrive\Documentos\MaxDevMod` (`logs\plugin.log`, `logs\app.log`)
- **Instalação local:**
  - Launcher + plugin: `C:\Users\User\AppData\Local\Programs\MaxDevMod` (`MaxDevMod.exe`, `maxdevmod.dll`, `ui\`)
  - ETS2: `C:\Program Files (x86)\Steam\steamapps\common\Euro Truck Simulator 2\bin\win_x64\plugins\maxdevmod.dll`
- **Ambiente de teste atual do dono:** ETS2 1.62.4.2s com **SnowyMoon Lighting Improvements v2** (`dxgi.dll`, `dinput8.dll`, `nvngx_dlss.dll` em `bin\win_x64\`), RTX 5060 Ti, 24 GB RAM em Dual-Channel Flex Mode (8 GB + 16 GB @ 3200 MHz), `r_buffer_page_size "30"` em `Documents\Euro Truck Simulator 2\config.cfg`.

---

## 1. O que já foi feito, compilado e instalado

### 1.1. Opção "Espelhos virtuais o tempo todo" (conferência da sessão anterior)
- Confirmado que a implementação anterior (`virtualMirrorsAlways`, desligada por padrão para ativar espelhos virtuais apenas na ré) já estava compilada e instalada em `MaxDevMod.exe`, `maxdevmod.dll` e `ui\`.

### 1.2. Tecla de troca de câmera no Modo Personagem + opção no HUD (Launcher → Controles)
- **`crates/shared/src/input.rs` e `crates/shared/src/bridge.rs`:** adicionada constante `CHARACTER_CAMERA_KEY` (`0x56` = `V`), empacotada junto com a tecla de caminhar em `HostBlock::character_key` **sem quebrar o `BRIDGE_VERSION` (74)**; bit 6 de `HostBlock::hints_mask` mapeado para `Camera`.
- **`crates/host/src/settings.rs` e `crates/host/src/lib.rs`:** adicionados `CharacterSettings::camera_key` (`CharacterCameraKey`) e `HintsItems::camera` (bit 6).
- **`crates/plugin/src/character/mod.rs` e `crates/plugin/src/character/prompts.rs`:** leitura da tecla configurada e checagem `show_hint(6)` para `Action::Camera`.
- **`launcher/src/config_app.rs`, `launcher/ui/js/05-controles.js`, `launcher/ui/js/00-base.js`:** campos `"Tecla para trocar de câmera"` e toggle `"Trocar câmera"` na barra do HUD.
- **Status:** compilado, testado (`cargo test` passou) e instalado.

### 1.3. Opção explícita "Iniciar plugin junto com o Euro Truck / ATS" (Sim/Não) no Launcher
- **`launcher/src/deteccao.rs`, `launcher/src/main.rs`, `launcher/ui/js/05-controles.js`, `launcher/ui/js/10-navegacao.js`, `launcher/ui/js/00-base.js`:** botão Sim/Não no topo de Controles que renomeia `maxdevmod.dll` ↔ `maxdevmod.dll.desativado` e exibe `"Plugin desativado"` na tela inicial quando desligado.
- **Status:** compilado e instalado.

### 1.4. Editor de perfil/save no painel Administrador com suporte nativo a saves binários (`BSII`)
- **`crates/mapdata/src/save.rs`:** adicionados `BinaryValue`, `BinaryEdit` e `patch_binary()` para ler e editar saves em formato binário padrão (`BSII`) sem exigir `g_save_format 2`.
- **`launcher/src/admin.rs`:** `resumo()`, `aplicar()` e `perfil_com_xp()` atualizados para suportar `SiiN` (texto) e `BSII` (binário) diretamente ao selecionar o save, mantendo backup automático (dinheiro, nível, habilidades, compra/upgrade de garagens).
- **Status:** 9 testes de `mapdata::save` + 16 testes de `launcher::admin` passaram; compilado e instalado.

### 1.5. Senha do modo Administrador desabilitada temporariamente (pedido do dono)
- **`launcher/src/modo_admin.rs`:** `const SENHA_DESABILITADA: bool = true;`.
- **Status:** compilado e instalado. **Atenção:** o dono pediu "por enquanto" — confirmar se deve reativar antes de publicar a versão `0.4.5`.

### 1.6. Correção de tremida na tela flutuante (TAA jitter)
- **`crates/plugin/src/float_screen.rs`:** zerado sub-pixel jitter do TAA (`projection[0][2]` / `[1][2]` quando `abs() < 0.02`) e chave de votação refinada de 1 cm (`* 100.0`) para 1 mm (`* 1000.0`).
- **Status:** compilado e instalado.

### 1.7. Compatibilidade com SnowyMoon Lighting Improvements v2 (`dxgi.dll`)
Foram descobertos e corrigidos 4 problemas em cadeia causados pelo wrapper/vtable-swap do SnowyMoon no `ID3D11DeviceContext` e `IDXGISwapChain`:
1. **Crash por stack overflow (`0xc0000005` em `__chkstk`) ao abrir o ETS2:**
   - **Causa:** `Twin` em `crates/plugin/src/mirror_camera_probe.rs` usava o mesmo detour para vários slots; quando o SnowyMoon encaminhava da vtable dele para o `d3d11.dll`, entrava em recursão infinita.
   - **Correção:** detours monomorfizados por slot (`fn::<const I: usize>`, `0..4`) + `ReentryGuard` thread-local em `mirror_camera_probe.rs`. **Testado e resolvido.**
2. **Visuais do plugin (HUD, tela flutuante, celular) não apareciam:**
   - **Causa:** o `dxgi.dll` proxy do SnowyMoon chamava o `Present` do Windows diretamente, pulando o vtable hook do plugin.
   - **Correção:** fallback automático `maybe_upgrade_present_to_inline()` em `crates/plugin/src/d3d.rs` que restaura os slots de vtable e instala inline MinHook em `dxgi.dll!Present`/`Present1` após 200 chamadas de `OMSetRenderTargets` sem `Present`. **Testado e resolvido.**
3. **FPS caía para ~20 FPS nos menus:**
   - **Causa:** `float_screen.rs` e `ps_set_shader_resources_hook` rodavam leituras mesmo pausado/em menu.
   - **Correção:** `SKIP_FRAME` + early-stop `FRAME_DONE` + `BEFORE_CAB = 30` + `READS_PER_FRAME = 250` em `float_screen.rs`, e pré-checagens lock-free em `rear_camera.rs` e `d3d.rs`. **Testado: menus subiram de 20 para ~300 FPS.**
4. **FPS caía de ~200 FPS para ~24 FPS em 3D (Câmera 1 e Câmera 2) + céu preto/cores lavadas com sujeira 3D:**
   - **Causa descoberta via profiler e `plugin.log`:** o SnowyMoon substitui a vtable do `ID3D11DeviceContext` real do jogo (`0x21c33400090`) por wrappers próprios (`0x7ffcb0c0...`).
     - As milhares de chamadas `context.Map(WRITE_NO_OVERWRITE)`/`Unmap` em `brake_smoke/scene_capture.rs` (até `MAX_READS = 48000` por quadro, rodando até dentro da cabine onde `DIRT_FROM_CAB = false`) e `float_screen.rs` estavam passando pelo wrapper do SnowyMoon, custando ~40 ms/quadro.
     - Na sujeira 3D (`dirt_render.rs::tag_current_draw_inner`), as trocas temporárias de `OMSetRenderTargets` e o re-draw de marcação no meio do G-buffer também passavam pelo wrapper do SnowyMoon, fazendo o SnowyMoon perder a etapa do céu/iluminação (céu preto no para-brisa enquanto ficava azul nos espelhos).
   - **Correção recém-aplicada e instalada (hash `C263CEDF043DA6793C8EB76DC04BF8F2188DDAAC14CC8C4EAEB0714A20F6D521`):**
     - `crates/plugin/src/d3d.rs`: salvos os ponteiros reais de `d3d11.dll` (`REAL_CONTEXT_MAP` slot 14, `REAL_CONTEXT_UNMAP` slot 15, e `ORIG_OM_SET_RENDER_TARGETS` slot 33) e expostos `call_real_map`, `call_real_unmap` e `call_real_om_set_render_targets`.
     - `crates/plugin/src/brake_smoke/scene_capture.rs` e `crates/plugin/src/float_screen.rs`: passaram a usar `call_real_map` / `call_real_unmap` (bypass total do wrapper do SnowyMoon).
     - `crates/plugin/src/brake_smoke/mod.rs` e `scene_capture.rs`: adicionada flag `NEEDS_VS_CB` desligada em `cab_view` (Câmera 1 dentro da cabine), zerando leituras de constant buffer desnecessárias na cabine.
     - `crates/plugin/src/dirt_render.rs` e `crates/plugin/src/mirror_camera_probe.rs`: sujeira 3D **religada** com SnowyMoon; `tag_current_draw_inner` usa `call_real_map`, `call_real_unmap`, `call_real_om_set_render_targets` e `DRAW_INDEXED.original(0)` / `DRAW_INDEXED_INSTANCED.original(0)` (`d3d11.dll` puro) para ficar invisível ao rastreador de passes do SnowyMoon.

---

## 2. O que ainda FALTA TESTAR no jogo

1. **Teste imediato da última compilação (`maxdevmod.dll` já instalado):**
   - Abrir ETS2 com **plugin + SnowyMoon** ligados.
   - Conferir o **FPS e uso de GPU na Câmera 1 (cabine)** e na **Câmera 2 (externa)** — verificar se saiu dos ~24 FPS e voltou para perto dos ~150–200 FPS.
   - Conferir os números do profiler no `C:\Users\User\OneDrive\Documentos\MaxDevMod\logs\plugin.log` (`perf (ms/frame): om=... ps=... vscb=... draw=... pres_total=...`).
   - Dirigir com o caminhão e confirmar se a **sujeira 3D aparece normalmente** com o SnowyMoon **sem escurecer o céu, sem piscar e sem lavar as cores**.
2. **Validar em jogo sem SnowyMoon** (opcional, antes do release): garantir que nada regrediu na sujeira 3D, tela flutuante, câmera de ré e fumaça de freio sem proxy `dxgi.dll`.
3. **Validar no Launcher:**
   - Painel Administrador editando dinheiro/nível em um save binário (`BSII`) e carregando no ETS2.
   - Opção de tecla de troca de câmera no Modo Personagem + exibição/ocultação na barra do HUD.
   - Botão Sim/Não de iniciar plugin junto com o jogo.

---

## 3. O que ainda pode/precisa ser MELHORADO

1. **Se o `vscb` ainda aparecer alto no `plugin.log` na Câmera 2 (externa):**
   - Em `crates/plugin/src/brake_smoke/scene_capture.rs::on_vs_constant_buffers1` (linhas ~930–1170), a cada draw call do G-buffer ainda ocorrem:
     - `VEHICLE_AXES.lock().clone()` (alocação de `Vec`), `Vec::with_capacity(...)`, e `WHEELS_SNAPSHOT.lock().clone()` (clonagem de 5 `Vec<[f32; 3]>` na heap por draw call!).
     - ~14 travamentos de `Mutex` por draw call.
   - **Melhoria recomendada:** trocar `VEHICLE_AXES` e `WHEELS_SNAPSHOT` por buffers fixos/snapshot de frame sem alocação na heap por draw call e reduzir o número de locks por chamada em `on_vs_constant_buffers1`.
2. **Se a sujeira 3D ainda interferir no céu/iluminação do SnowyMoon:**
   - Em `dirt_render.rs::tag_current_draw_inner`, `OMSetDepthStencilState`, `OMSetBlendState`, `PSSetShader`, `PSSetConstantBuffers` e `RSSetState` ainda passam pela vtable do contexto (`0x21c33400090`). Se o SnowyMoon também rastrear `PSSetShader` ou `OMSetDepthStencilState` no meio do G-buffer, basta expor os ponteiros reais desses slots da vtable de `d3d11.dll` em `d3d.rs` da mesma forma que foi feito para `Map`/`Unmap`/`OMSetRenderTargets`.
3. **Verificar a mangueira (air hose) com SnowyMoon:**
   - O dono mencionou que a mangueira parecia estar bugando durante o bug visual do céu preto; vale confirmar visualmente se ela normalizou junto com a correção do G-buffer.

---

## 4. Limpeza obrigatória ANTES de commitar e gerar a versão `0.4.5`

1. **Remover código temporário de diagnóstico/profiler:**
   - `crates/plugin/src/d3d.rs`: remover todos os `PROF_*` (`PROF_OM_NS`, `PROF_PS_NS`, `PROF_VSCB_NS`, `PROF_DRAW_NS`, `PROF_PRES_*`), `add_prof_vscb_ns`, `add_prof_draw_ns`, o `log!("perf (ms/frame): ...")` a cada 60 quadros, e a linha `log!("diag: ...")` em `on_unload()`.
   - `crates/plugin/src/mirror_camera_probe.rs`: remover as medições `t0 = Instant::now()` + `add_prof_vscb_ns` / `add_prof_draw_ns`.
   - `crates/plugin/src/hints/mod.rs`: remover `DRAWN_FRAMES` / `drawn_frames()` (só existiam para o `diag:`).
2. **Limpar warnings pequenos introduzidos:**
   - `launcher/src/admin.rs:394`: remover `fn texto_do_save` (código morto após `resumo_dos_bytes`).
   - `crates/plugin/src/brake_smoke/scene_capture.rs:15`: remover import não usado `ID3D11Buffer`.
   - `crates/plugin/src/d3d.rs:192`: `has_proxy_dxgi()` ficou sem uso após religar a sujeira 3D (remover ou manter `#[allow(dead_code)]` se for útil).
3. **Confirmar com o dono sobre a senha do Administrador:**
   - Em `launcher/src/modo_admin.rs`, `SENHA_DESABILITADA` está `true` ("por enquanto"). Perguntar ao dono se deve voltar para `false` antes de publicar a `0.4.5`.
4. **Rodar testes completos:** `cargo test --workspace --no-fail-fast`.
5. **Só quando o dono pedir para publicar:**
   - Commitar as alterações, criar `launcher/notas/0.4.5.md`, atualizar a versão para `0.4.5` e rodar o script de release.
   - Nota para o dono sobre o relato de um usuário na `0.4.4`: a opção de trocar a tecla de câmera não apareceu na `0.4.4` porque ela foi criada hoje e ainda não foi publicada; ela entrará na `0.4.5`.

# Guia do projeto MaxDevMod

Documento de entrada para quem vai mexer no projeto: uma pessoa nova ou uma IA (Claude, Codex, etc.). Leia este
arquivo inteiro antes da primeira mudança. Ele explica **o que é**, **como funciona**, **onde fica cada coisa**,
**como compilar, testar e publicar** e **as regras que não podem ser quebradas**.

Atualizado em 09/12/2026 (versão 2.5.3 do app, Launcher 0.4.1, branch de trabalho `mapa/vivo-rapido` na pasta `etapa7`).
Quando algo aqui ficar desatualizado, corrija este arquivo no mesmo commit da mudança.

---

## 0. Antes de tudo: as regras de ouro

1. **O dono não programa.** Fale com ele em português simples, sem jargão; explique o que muda *para ele* (no jogo,
   no Launcher). Ele testa cada mudança dentro do jogo.
2. **Nada de release, push de tag ou publicação sem o dono pedir** ("release", "enviar", "publicar"). Depois de uma
   mudança, instale **localmente** (seção 6.4) e deixe o teste no jogo anotado na lista de testes (seção 6.5).
3. **Nunca rode o "Desinstalar" de verdade** neste PC: ele apaga plugin, contas, mapas e o programa.
4. **Nunca contorne o Smart App Control** do Windows (ele às vezes bloqueia builds sem assinatura). Avise o dono.
5. **TruckersMP:** escrita na memória do jogo, Modo Personagem e Bolsa de Fretes/Garagem/Nupay ao vivo ficam
   **desligados** quando `core_ets2mp.dll` / `core_atsmp.dll` estão carregadas. Não remova essa proteção.
6. **Contrato da ponte (`Bridge`)**: mudou a forma de `PluginBlock`/`HostBlock`, sobe `BRIDGE_VERSION`
   (`crates/shared/src/bridge.rs`, hoje **79**). Plugin e motor só conversam se a versão for igual, e o jogo precisa
   ser reiniciado para carregar o plugin novo.
7. **Licença GPL-3.0-or-later.** O MaxDevMod é um fork do **WestPlay** (de enes-less): o crédito fica em Sobre e no
   `LICENSE`. Não remova.
8. **Segredos fora do Git**: `site/.env.local` (token do Vercel), chaves privadas de assinatura, `.env` de outros
   projetos. Nunca commitar, nunca enviar no deploy.
9. **Vários agentes podem estar trabalhando na mesma pasta** (abas do Claude em paralelo). Commite só os arquivos que
   você mudou; nunca `git stash`, `reset --hard` ou troca de branch sem o dono pedir; não mexa em arquivos que outra
   sessão declarou como dela.
10. **Toda sonda ou diagnóstico nasce atrás de uma chave na tela de administrador do Launcher, desligada por padrão**; nada de teste rodando por padrão no jogo do dono.
    Como: um bit novo em `crates/shared/src/probes.rs` (`Probe`), a mesma linha em `launcher/ui/js/08-admin.js`
    (`SONDAS`) e, no plugin, `crate::probes::on(Probe::…)` antes de qualquer leitura, log ou gancho (gancho só depois
    de ligada, como em `query_probe.rs`). O recurso de verdade que usa o mesmo código (a luz de teto precisa da tela
    flutuante achar a cabine; a sujeira, da tabela de shaders) continua sem chave. Detalhes em `docs/launcher/ADMIN.md`.
11. **Prove antes de dizer que funciona**: testes passando, log, captura de tela da prévia. O que não deu para provar
    (o jogo, um celular de verdade), diga que não foi provado.

---

## 1. O que é o MaxDevMod

Um mod para **Euro Truck Simulator 2** e **American Truck Simulator** (versão 1.62, Windows 10/11 x64) que coloca
dentro da cabine:

- uma **central multimídia estilo CarPlay** na tela do caminhão (mapa ao vivo, YouTube, Spotify, Apple Music,
  YouTube Music, TikTok, câmera de ré), e uma **tela flutuante** para caminhões sem tela;
- um **celular/iPad** interativo (Alt+4) com apps próprios (Nupay, fretes, garagem, notificações…);
- o **celular de verdade** do jogador como controle remoto e como **volante** (QR code, servidor local HTTPS);
- simulações: **fumaça e fadiga de freio**, **suspensão automática**, faróis automáticos, sujeira;
- o **Modo Personagem** (F8): descer do caminhão e andar, conferente com nota fiscal, engate manual, frentista;
- o **Mapa Vivo**: o mapa do jogo lido da própria memória/arquivos do jogo (funciona até com mapas pagos com DRM).

Site de download: **maxdevmod.com.br** (pasta `site/`, hospedado no Vercel). Repositório: **github.com/Mateuslima09/MaxDevMod**.

---

## 2. Tecnologias

| Parte | Tecnologia |
|---|---|
| Código nativo | **Rust 2024** (workspace Cargo, `resolver = "3"`), crate `windows` 0.62, DirectX 11/DXGI, MinHook, SCS SDK 1.15 |
| Janelas do PC | **Tauri 2** (Launcher e app antigo) |
| Páginas dentro do jogo | **React 19 + TypeScript + Vite** (`ui/`), Zustand, MapLibre; desenhadas por **WebView2 offscreen** |
| Interface do Launcher | **HTML, CSS e JavaScript puros**, sem dependências nem build (`launcher/ui/`) |
| Testes | `cargo test` (Rust), **Vitest** (`ui/`), `tsc` para tipos, **clippy** |
| Personagens 3D | Blender 3.6 portátil + SCS Blender Tools 2.4.1 (repositório privado separado `Mateuslima09/WestPlay-personagem`, clonado em `Documentos\personagem_scs`, que ainda tem arquivos sem enviar; o personagem novo está em `novo/` no GitHub: cenas, texturas e convertidos; mudou um personagem, salve lá também) |
| Site | HTML/CSS/JS estáticos no **Vercel** |
| Conferência automática | GitHub Actions (`.github/workflows/conferir.yml` a cada push; `build.yml` em tags `v*`) |

No PC do dono **não há Python**: scripts auxiliares em **Node** ou **PowerShell**. No PowerShell use `npx.cmd`/`npm.cmd`
(o `npx.ps1` é bloqueado pela política de execução).

---

## 3. Mapa do repositório

A pasta do código hoje é **`Documents\MaxDevMod\etapa7`**, branch **`mapa/vivo-rapido`** (06/12/2026). Compile e instale só daqui. `Documents\MaxDevMod\codigo` (`launcher/prototipo`) é uma versão antiga: instalar dela volta o jogo para trás. O aviso para as próximas sessões está em `Documents\MaxDevMod\CLAUDE.md`.

| Caminho | O que é | Tamanho aprox. |
|---|---|---|
| `crates/plugin` | **`maxdevmod.dll`** (o cargo ainda gera `westplay.dll`; o nome novo é dado ao instalar, Etapa 7), o plugin carregado pelo jogo: hooks de DirectX, telemetria SCS, leitura/escrita na memória do jogo, Modo Personagem, HUDs, fumaça de freio, câmera de ré, tela flutuante | 49 mil linhas |
| `crates/shared` | O **contrato** entre plugin e motor: `Bridge` (`#[repr(C)]`, `SeqLock`), telas, telemetria, economia, entrada. Sem dependências pesadas | 2,6 mil |
| `crates/host` | O **motor de verdade** (crate `westplay-host`): WebView2 offscreen, captura GPU, serviços de música/vídeo, servidor do celular/volante, simulações (freio, suspensão, faróis), mensagens com as páginas | 30 mil |
| `crates/motor` | **`maxdev-motor`**: a camada que liga o `host` a uma janela Tauri (lugares das pastas, iniciar/parar, abrir/fechar com o jogo, mapas, personagens, diagnóstico, comandos Tauri). Usado pelo Launcher **e** pelo app antigo | 2,2 mil |
| `crates/setup` | Achar ETS2/ATS (Steam, VDF, Documents), gerar o `westplay.scs`, instalar/remover o plugin | 10 mil |
| `crates/terceiros` | Bibliotecas de fora com uma mudança nossa (cada uma com `MUDANCAS.md`); hoje só a busca do multijogador | 4 mil |
| `crates/mapdata` | Ler arquivos do jogo (HashFS, ZIP, SII, saves criptografados) e gerar o mapa (base do **Mapa Vivo**) | 19 mil |
| `launcher` | **MaxDevMod Launcher** (compila como `maxdev-launcher.exe`, instalado como `MaxDevMod.exe` desde a Etapa 5; Tauri 2): a porta de entrada e, desde a Etapa 4, quem roda o motor | 5 mil Rust + `ui/` |
| `launcher/ui` | Interface do Launcher: `index.html`, `estilo.css`, `mapas.css` e `js/NN-nome.js` (uma parte por arquivo, carregadas em ordem) | — |
| `launcher/tools` | `etapa.ps1` (instalar/voltar com backup), `servir.mjs` (prévia no navegador), `testar-atualizacao.ps1`, `instalador.ps1`, `publicar-launcher.ps1`, `avisar-discord.ps1` (aviso de versão no Discord) | — |
| `app` | **App antigo** `westplay.exe` (janela "companion", bandeja, atualizador). Em saída: hoje só janela + bandeja, o resto está no `motor` | 0,4 mil |
| `ui` | Páginas React desenhadas dentro do jogo: `cabin` (central), `handset` (celular/iPad), `phone` (celular real), `wheel` (volante), `companion` (janela do app antigo, em saída), `shared` (protocolo) | 83 mil |
| `site` | Site maxdevmod.com.br (lê as releases do GitHub para o botão de download) | — |
| `tools` | `compilar.ps1` (compila tudo na ordem certa), SDK da SCS, ferramentas dos personagens | — |
| `assets` | Imagens, ícones, sons de origem | — |
| `docs` | Documentação por recurso (cada pasta com `TESTES.md`), manual, organização, migração | — |
| `graphify-out` | Grafo de conhecimento do código (ver `CLAUDE.md`: use `graphify query` antes de buscar no código) | — |

Documentos na raiz: `README.md` (página do GitHub, para jogadores), `CHANGELOG.md`, `ARCHITECTURE.md` e
`MODULES.md` (detalhe dos módulos internos do plugin, host e ui — ainda descrevem o app antigo como dono do motor),
`ROADMAP.md`, `DEPENDENCIES.md`, `LICENSE`, `THIRD_PARTY_*`.

---

## 4. Como funciona (em tempo de execução)

### 4.1 Os dois processos

```
 ETS2 / ATS (DirectX 11)                          MaxDevMod Launcher (MaxDevMod.exe)
 ┌──────────────────────────────┐                 ┌───────────────────────────────────────────┐
 │maxdevmod.dll (crates/plugin) │                 │ janela + bandeja (launcher/src, ui/)      │
 │  - telemetria SCS            │  memória        │ maxdev-motor (crates/motor)               │
 │  - hooks de Present (D3D11)  │◄─compartilhada─►│  └─ westplay-host (crates/host)           │
 │  - Modo Personagem, HUDs     │  Bridge v89     │      - WebView2 offscreen (ui/dist)       │
 │  - desenha as texturas       │◄─texturas GPU──►│      - YouTube, Spotify, Apple, TikTok    │
 └──────────────────────────────┘  compartilhadas │      - servidor do celular/volante (QR)   │
                                                  └───────────────────────────────────────────┘
```

- O **plugin** vive dentro do jogo. Ele lê a telemetria e a memória do jogo, escreve na ponte e, a cada quadro
  (`d3d::on_present`), desenha na cena as texturas que o motor produziu (tela da cabine, celular, HUDs).
- O **motor** (`crates/host`, ligado por `crates/motor`) roda **fora** do jogo: desenha as páginas React num WebView2
  invisível, copia o resultado para texturas DirectX compartilhadas e responde aos comandos vindos da ponte.
- A ponte é a memória compartilhada `Local\MaxDevMod.Bridge.v89` (lock-free, `SeqLock`; até a Etapa 7 era
  `Local\WestPlay.Bridge.v61`), mais texturas DX11 compartilhadas por nome com `KeyedMutex`, mais alguns arquivos em
  `Documents\MaxDevMod`. Os nomes ficam em `crates/shared/src/names.rs`.
- O mutex `Local\MaxDevMod.Instance` garante **um motor por vez**; o plugin confere esse mutex.

### 4.2 Quem abre quem

1. O jogador abre o jogo. O plugin lê `Documents\MaxDevMod\auto_launch.txt` e, se não houver motor rodando, abre o
   programa indicado com `--from-game`. Hoje esse arquivo aponta para o **Launcher** (Etapa 4 da migração).
2. Com `--from-game`, o Launcher liga o motor e fica **escondido** (só na bandeja). Aberto pelo atalho, mostra a janela;
   se já estava aberto (na bandeja), o segundo clique traz a janela do primeiro (`launcher/src/uma_so.rs`).
3. Fechar pelo **X** esconde a janela quando o motor está ligado. Fechar o jogo fecha o Launcher **só se a janela
   estiver escondida**.
4. Segunda instância: avisa a primeira e sai.

### 4.3 Onde ficam os dados no PC do jogador

| Pasta | O que guarda |
|---|---|
| `%LOCALAPPDATA%\Programs\MaxDevMod` | Launcher instalado (`MaxDevMod.exe` desde a Etapa 5, antes `maxdev-launcher.exe`; `ui/`, `westplay.dll`), atalhos "MaxDevMod Launcher" |
| `%APPDATA%\app.westplay` (depois da Etapa 6: `%APPDATA%\MaxDevMod`) | `settings.json` (preferências), `setup.json` |
| `%LOCALAPPDATA%\app.westplay` (depois da Etapa 6: `%LOCALAPPDATA%\MaxDevMod Dados`) | Mapas gerados, perfis WebView2 (logins das contas), carteira |
| `Documents\MaxDevMod` (antes da Etapa 7: `Documents\WestPlay`, que fica como cópia; + `\ets2` para o ETS2; a raiz é do ATS) | `auto_launch.txt`, `job_market.json`, `fleet.json`, `mod_screens.txt`, `maxdevmod.scs` (telas de mod, tablet, personagens…; o plugin monta sozinho), `maxdevmod_suspensao.scs`, `maxdevmod_farois.scs`, logs do plugin, `fotos\` (a foto de cada caminhão e carreta do jogador, pela placa, escolhida no app Fotos ou em "Trocar foto" na Garagem; `fotos\galeria\`: as fotos do app Câmera do celular, tiradas do jogo pelo plugin em `photo_camera.rs` e reveladas em JPG pelo app em `host/src/gallery.rs`; o app Fotos mostra também as capturas do próprio jogo, `Documents\<jogo>\screenshot`; `fotos\marcas\<marca>.jpg`: a imagem do jogador para uma marca, nos cartões da Garagem sem foto própria, o nome da marca em minúsculas e com hífen, como `mercedes-benz.jpg`; sem ela, o logo da marca (`ui/public/fleet/logos/<marca>-light.png` e `-dark.png`, um para o tema claro e outro para o escuro do celular; as 12 marcas de `LOGOS` em `fleetPhotos.ts`), e para marca sem logo um caminhão desenhado na cor dela, `BrandTruckArt.tsx`). O Desinstalar tira só esses arquivos quando há outras coisas na pasta (no PC do dono, o código do projeto também fica em `Documentos\MaxDevMod`) |
| `%LOCALAPPDATA%\WestPlay\personagem` | Arquivos dos personagens (vêm **embutidos no exe**, compactados, e são extraídos ao abrir se faltarem) |
| `%LOCALAPPDATA%\MaxDevMod Launcher\registro` | Registro de operações do Launcher |
| Pasta do jogo `bin\win_x64\plugins` | `maxdevmod.dll` (o `westplay.dll` antigo fica ao lado como `westplay.dll.antigo`, que o jogo não carrega) |
| `Documents\<jogo>\mod` | Nada nosso hoje. Só o WestPlay 1.2 punha um `westplay.scs` aqui; se ele existir, o plugin não monta o mod (seriam dois) |

Os nomes "westplay" continuam de propósito: mudar pastas e nomes de IPC é a Etapa 5–7 da migração e quebra a
compatibilidade com instalações existentes se feito sem cuidado.

---

## 5. Onde mexer para…

| Quero… | Onde |
|---|---|
| Uma tela nova no Launcher | A função da tela num arquivo `launcher/ui/js/NN-nome.js`, registrada na tabela `TELAS` (`10-navegacao.js`; uma parte posterior pode redefinir uma entrada, como `11-mapas.js` faz com `TELAS.mapas`), a tag `<script>` na ordem certa em `launcher/ui/index.html`, comandos em `launcher/src/*.rs` + `generate_handler!` em `launcher/src/main.rs`. Comando Tauri não pode ser `pub` na raiz de uma lib: ponha num módulo (ex.: `motor::comandos`) |
| Uma configuração que o Launcher muda | `launcher/src/config_app.rs` (lista `PERMITIDAS`); com o motor ligado ela vale na hora por `maxdev_motor::aplicar` |
| O plugin do jogo trocado sozinho depois de uma atualização | `launcher/src/plugin_no_jogo.rs` (chamado por `motor_aqui.rs` ao ligar o motor e quando o jogo fecha); o botão "Atualizar no jogo" da Visão geral em `launcher/ui/js/01-telas.js` |
| O que vai no arquivo de configurações (tela Minhas configurações) | `launcher/src/copia_config.rs` (`DO_PLUGIN`: arquivos que o plugin guarda em Documentos) e `crates/host/src/kept_page.rs` (`KEYS`: o que a tela e o celular guardam no navegador); os comandos em `launcher/src/ajustes.rs`, a tela em `launcher/ui/js/15-minhas-configuracoes.js`. `settings.json` vai inteiro, menos a sala privada e as sondas. Um arquivo ou uma chave nova de ajuste só entra na cópia se for posta nessas listas. Nada de conta, senha ou dado pessoal |
| Um app no celular do jogo | `ui/src/handset/framework/registry.ts` (`MOBILE_APPS`) + a pasta do app em `ui/src/handset/` (o YouTube está em `ui/src/handset/youtube/`: tela, player, listas, CSS próprio; o estado do vídeo é o mesmo da cabine, `ui/src/cabin/apps/youtube/youtube.ts`, e o player de verdade roda no motor, `crates/host/src/youtube.rs` + `youtube.js`) |
| A arrumação dos ícones da tela inicial (segurar até tremer e arrastar; Ajustes > Restaurar arrumação padrão) | `ui/src/handset/homeLayout.ts` (onde cabe cada app, a troca de lugar) + `Home.tsx` (`useArrange`); guardada nas preferências do celular (`homePhone`/`homeIpad`). Um app novo entra sozinho na última tela com espaço |
| O **Rádio PX** da cabine (app Rádio PX no celular; voz entre jogadores por canal, um de cada vez) | `crates/plugin/src/radio_px/`: `state.rs` (canal, botões, teclas, lugar por caminhão), `cord.rs` (física do fio), `lcd.rs` (visor), `draw.rs` (desenho), `mod.rs` (teclas, mouse, microfone; com o Home: botão esquerdo encosta no painel, direito move solto, rodinha dá zoom). O modelo é `crates/plugin/assets/radio_px.bin`, feito por `docs/multiplayer/radio/radio_jogo.py` no Blender. App em `ui/src/handset/RadioPxApp.tsx`, ligado por `crates/host/src/radio_px.rs` com dois arquivos. Os 12 bipes, o som de rádio da voz e a memória que liga o plugin ao Launcher: `crates/shared/src/radio/` (`beeps.rs`, `voice.rs`, `link.rs`); a rede: `crates/host/src/mp.rs` (`Heard::Radio`, `Air`) na pasta do jogo: `radio-px.txt` (o plugin escreve) e `radio-px-app.txt` (os toques do app). "Falar pelo rádio do jogo" (`radio_jogo`, desligado por padrão): o microfone vem com a tecla de falar do jogo (`mpptt` do `controls.sii`), que o jogo também recebe, e o app não manda a voz (`Radio::game`). Desligado por padrão e no TruckersMP |
| O que é desenhado na cabine some atrás do volante (tela flutuante e Rádio PX) | `crates/plugin/src/cab_depth.rs`: lê a profundidade do interior guardada por `brake_smoke` logo depois do G-buffer (`SAVED_CAB_DEPTH`, a mesma da luz de teto; a do fim do quadro vem furada); `Reader` diz a que distância está o que fica sob o mouse |
| A tela flutuante encosta no painel, para não andar com a cabeça | `crates/plugin/src/float_panel.rs` (mede o painel atrás dela com `cab_depth::Reader`) + `float_screen.rs` (`farther`, `put_at_panel`) |
| A mangueira de ar da cabine: base e pistola encostadas no painel, movidas com o mouse (F9 ou "Mover com o mouse" no celular), bico para o vidro | `crates/plugin/src/air_hose.rs` (desenho, teclas, `mangueira-ar.txt`), `air_hose_place.rs` (lugar e mouse), `cab_mouse.rs` (o mouse é do rádio ou da mangueira) |
| O abastecimento a pé: mangueira da bomba, mira, bico no tanque | `crates/plugin/src/character/refuel.rs` (acha a bomba pela profundidade da imagem do jogo, `pump_eye.rs`, com os raios de `ray.rs` só de reserva; ritmo do abastecimento em `Flow`, `PACE_OF_GAMES`/`PACE`; painel em `fuel_meter.rs`; quem liga a bomba do jogo é `character/station.rs`, pelo sinal dela e não pela tecla "ativar", que podia abrir o descanso; som contínuo da bomba em `pump_sound.rs`, pelo FMOD do jogo, só ETS2; teclas: Enter pega e guarda, E mira e tira o bico, botão direito encaixa, esquerdo abastece), `pump_hose.rs` (física da mangueira), `hose_draw.rs` (desenho dela e da mira), `character/hose_end.rs` (onde a mangueira sai do bico na mão), `person.rs` (poses 27 e 28), `crates/setup/src/nozzle.rs` (o bico solto); testes em `docs/abastecimento/TESTES.md` |
| A **conveniência do posto** (balãozinho na construção perto da bomba, E abre a loja, compra vai para a mochila) | `crates/plugin/src/character/shop.rs` (depois que o caminhão para na bomba, raios em volta acham a parede larga mais próxima, `ray::shop_ask`: os que passam por cima dos veículos (4,2 m) dizem onde ela está, mesmo com um ônibus tapando, e parede baixa só vale com mais de 15,5 m; E vale ao longo da parede toda; sem construção, o balãozinho fica perto do caminhão e a busca se repete de onde o jogador anda; desliga no app Abastecimento, `NeedsSettings::shop`), tela pelo mesmo caminho das notas (`NOTE_SHOP`), pagamento em `bank.rs` (`BankAction::Pay`, só com a loja aberta e até `PAY_MOST`), produtos e preços em `ui/src/handset/shop/basket.ts`, tela em `Shop.tsx` (a prateleira e as fotos de todos os itens da mochila, documentos e teclado também, são feitas no Blender por `tools/conveniencia/loja.py`, rótulos em `rotulos.html`; mudou a prateleira, acerte `top` e `rail` em `basket.ts` com o que o script imprime), os itens em `ui/src/handset/backpack/items.ts`; testes em `docs/abastecimento/TESTES.md`. O jogador também marca a loja (Alt+E, `Keybind::Shop`, do próprio plugin): fica em `%LOCALAPPDATA%\\WestPlay\\conveniencias.txt`, uma por linha, e vale mais que a automática; `shop_auto` (app Abastecimento) liga a busca: nasce **desligada** (dono, 30/12/2026: a automática erra o lugar), com aviso ao ligar e o passo a passo no app. Estoque por loja: `crates/plugin/src/character/shop_stock.rs` (`%LOCALAPPDATA%\\WestPlay\\estoques.txt`, volta em `REFILLS` minutos do jogo); peso da mochila: `BACKPACK_MAX_KG` em `backpack/items.ts`, dito ao plugin por `HostBlock::bag_room`. |
| A **bomba marcada pelo jogador** (Alt+B, `Keybind::Pump`, do próprio plugin) | `crates/plugin/src/character/pump_marks.rs`: guardada em `%LOCALAPPDATA%\\WestPlay\\bombas.txt`, uma por linha; a que está ao lado do caminhão vale mais que os raios e a imagem (`refuel.rs`, `marked_spot`). `pump_auto` em `NeedsSettings` liga a busca (nasce desligada). App **Abastecimento** do celular: `ui/src/handset/fuel/FuelApp.tsx` |
| **Acesso rápido da mochila** (Num 2 a 5) | `Keybind::QUICK` (com a tecla segurada marcada no Launcher, é Shift, não a da tela: `keybinds.rs`, `key_counts`); o app manda `quickSlot` à página da mochila, `ui/src/handset/backpack/quick.ts` |
| A **fome, sede, sono, bexiga e estresse** do motorista (anéis na tela, app Motorista do celular, dormir na cama, dormir no volante) | A conta e as opções: `crates/host/src/needs.rs` (cai pelo relógio do jogo; o nível Teste, pelo relógio de verdade; guardada em `needs.json`; desligada por padrão). O que passa pela ponte: `crates/shared/src/needs.rs`. No jogo: `crates/plugin/src/needs.rs` (anéis e pálpebras) e `character/seats.rs` (Enter na cama). No celular: `ui/src/handset/needs/`. Estresse alto treme a câmera da cabine (`seats.rs`, `tremble`) e toca o coração; fome crítica ou aperto não deixam correr a pé. Nada mexe no volante nem no freio, e nada aparece no TruckersMP. **Bêbado** (`/needs/drunk`, ligado por padrão, vale com o modo desligado): a cerveja soma em `needs.rs` do host, `NeedsNow::drunk` leva ao plugin e `crates/plugin/src/drunk.rs` redesenha o quadro pronto balançando, dobrado e embaçado |
| **Fumar e mijar** (gestos 10 e 9; fumaça, cigarro na mão, jato e gotas) | Tempos dos gestos em `character/animation.rs` (`Gesture`); o que se vê em volta do corpo, seu e dos amigos, em `character/habits.rs` (a fumaça da cabine, `InTheCab`, é desenhada por `cab_hands.rs`), desenhado por `hose_draw.rs` (`Thing`); lugares da mão e da boca em `smoke_table.rs`, **gerado** por `tools/personagem/base/fumar/tabela_fumo.js`; sons feitos em código em `character/body_sounds.rs`. O xixi entra pela roleta do G; o cigarro, pela mochila (`needs_had`), e acaba sozinho em quatro tragadas. As animações vêm de `tools/personagem/base/fumar/todos.sh`, que roda **depois** de `cadeira/todos.sh` e muda o número de quadros de `gesture1`/`gesture2` (conferidos em `crates/setup/src/own_character.rs`). **Fumar andando** (`Strolled` com `Gesture::SMOKING`): `fumar/andando.sh`, depois de `todos.sh`, põe os quadros no fim de `gwalk1` a `gwalk3` e faz as tabelas do cigarro (`character/stroll_smoke/*.bin`); uma tragada dura seis passadas, e parar ou sair andando com a mão na boca continua a mesma tragada. O corpo nunca aparece no xixi: as mãos ficam na frente |
| **Comer e beber a pé** (gestos 11 e 12, parado e andando) | Vão no ritmo de fumar (`Gesture::by_breaths` em `character/animation.rs`): duas voltas de 180 quadros. O que está na mão, as mordidas e os sons em `character/meals.rs`, seu e dos amigos; desenhado por `held_draw.rs` com os itens de `cabine/itens.bin`. O amigo recebe o gesto em `doing_word` e o item em `Held::with_meal`. Os lugares da mão (`character/hand_items/*.bin`) e as animações são **gerados** por `tools/personagem/base/comer/todos.sh`, depois dos de fumar; a contagem de quadros também está em `crates/setup/src/own_character.rs` |
| **Loja por dentro** (em teste, sonda `ShopRoom`, desligada por padrão) | `crates/plugin/src/rain.rs` (lá dentro não chove: o próprio "aqui não chove" do jogo e o desenho das gotas, achados pela forma do código; o clima não muda) e `crates/plugin/src/character/room.rs`: com a tela preta, faz a loja 60 m abaixo da porta e mostra o personagem e a câmera lá; o corpo da física do jogo fica parado na porta e quem anda na loja é o plugin. Paredes, móveis, prateleiras, caixa, banheiro e preços em `crates/shared/src/shop_room.rs` (preço igual ao de `basket.ts`: um teste confere). E pega um produto (`PluginBlock::shop_basket`), a atendente (`person::show_clerk`, a mulher do pacote) cobra na maquininha (`FuelBill.tsx` com `sale`, dinheiro do jogo por `payAtShop`), no banheiro, E é o banho (7 s de tela preta com o texto, `fade::say`; conta em `PluginBlock::washed`: bexiga vazia, estresse menor) e Q só usa o banheiro (5 s; `PluginBlock::relieved`). Sair com produto sem pagar pede E de novo para confirmar (`Room::ask_to_leave`). O que ele pega vai numa **cestinha** na mão (`room::carry`; modelo em `tools/conveniencia/cesta.js`, `crates/setup/assets/basket.bin`), com os produtos dentro: a mão e o passo são os do bico da bomba (`fuel`, `nzwalk`; no `wb`, que tem o bico no modelo, os movers `bsk` e `bskwalk`). Nos vidros, um de **quatro postos**, de dia e de noite, sempre o mesmo para cada loja (`shop_room::station`; `tools/conveniencia/fora.py`, com o caminhão em `cavalo.py` e fotos e texturas CC0 do Poly Haven, que não ficam no repositório; figuras 20 a 35 da `sala.bin`). O que está à venda são modelos à parte (`pilhas.bin` e `pilhas.dds`, um por produto e quantidade, `shop_room::run`), para sumir da prateleira ao ser pego. No caixa, a atendente passa cada produto no leitor (`Scan` em `room.rs`; animação `scan.pma` feita por `tools/personagem/base/caixa/passa.py`, seguindo `SCAN`: mudou `SCAN`, `LEAD` ou `PASS`, faça a animação de novo). O monitor virado para o comprador (`MONITOR` em `shop_room.rs`) é pintado por `crates/plugin/src/till_screen.rs` e desenhado por `held_draw.rs`; passou tudo, ele espera, e só E abre a maquininha. Os postes amarelos de fora são de verdade (`patio` em `interior_assa.py`), não da foto. Rótulos dos outros produtos, cartazes e cardápio: `rotulos_loja.html`. Modelo: `tools/conveniencia/interior.py` (com `interior_assa.py`, que assa a luz nas texturas) gera `sala.bin` e `sala_<n>.dds`, que vão no **pacote dos personagens**, pasta `sala/`; `crates/setup/src/room.rs` monta no mod, tudo com luz própria (sem esses arquivos, uma sala simples). Mudou um móvel no Blender, mude em `shop_room.rs` também |
| **Hotel** (em teste, sonda `Hotel`, desligada por padrão) | `crates/plugin/src/character/hotel.rs`: a pé, Alt+H (`Keybind::Hotel`) marca a porta (`%LOCALAPPDATA%\\WestPlay\\hoteis.txt`) e E entra; recepção, corredor, quarto 101 com porta que abre, cama e banheiro ficam 80 m abaixo da porta, como a loja por dentro. O andar e a câmera dos dois são os de `character/indoors.rs`. Paredes, móveis, portas, preço (`NIGHT`) e duração (`STAYS`, minutos do jogo) em `crates/shared/src/hotel_room.rs` (preço igual ao de `ui/src/handset/hotel/night.ts`: um teste confere). A diária é paga na maquininha (`NOTE_HOTEL`, `Desk.tsx`, dinheiro do jogo por `payAtShop`) e fica em `diarias.txt`, por hotel; `PluginBlock::hotel_until` conta ao app **Hotel** (`HotelApp.tsx`). Dormir soma em `PluginBlock::slept` (não adianta o relógio do jogo). Modelo: `tools/hotel/hotel.py` (com `hotel_assa.py`, que assa a luz) gera `hotel.bin` e `hotel_<n>.dds`, que vão no **pacote dos personagens**, pasta `hotel/`; `crates/setup/src/hotel.rs` monta no mod (sem esses arquivos não há hotel, e o jogo avisa). A figura 9 é a folha da porta, com a dobradiça na origem. Mudou um móvel no Blender, mude em `hotel_room.rs` também O **computador do quarto** (31/12/2026) mostra a mesma tela do caminhão: `till_screen` (lugar, uso), `held_draw` (desenho, quadros do app por `FrameSource`), `Stay::go_to_computer` (anda até a cadeira e senta com o gesto 8), `tools/hotel/cadeira_quarto.py` (a cadeira, nas medidas da de praia), `Stay::at_screen` (câmera), `PluginBlock::computer` e `computer_ears` (o app mantém a tela ligada e põe o som ao lado do monitor, `cab_layout::beside_monitor`). |
| **Lojas e hotéis marcados pelos amigos** (multijogador, 31/12/2026) | O plugin diz a loja e o hotel marcados perto do jogador (`character/marked.rs`, `PluginBlock::marked`); o app manda uma vez por segundo (`M`, `crates/host/src/mp_marks.rs`) e devolve os dos amigos (`HostBlock::friends_marked`), guardados por 30 min. O marcado pelo próprio jogador vale mais; o do amigo não vai para o arquivo. Quem está dentro de uma loja ou de um hotel não é mostrado para os outros (`PluginBlock::walker` vazio com `Walking::indoors`). |
| **Mão na cabine** (fumar, beber e comer ao volante) | `crates/plugin/src/cab_hands.rs` desenha por cima da imagem, com profundidade própria; `character/mod.rs` (`cab_hands`) liga à mochila, aos sons (`body_sounds.rs`) e à fumaça. O item vem em `needs_had` (`westplay_shared::needs::had_word`). Uma mão só para todos, com a pele, a tatuagem e a manga de cada um: arquivos em `cabine/` no pacote dos personagens (`WESTPLAY_PERSONAGEM`), **gerados** por `tools/personagem/base/cabine` (`mao.py` forma e movimentos, `pele.py` cada personagem, `itens.py` comidas e bebidas, `todos.sh`). Sem esses arquivos só aparece a fumaça. Nunca no repositório: a mão vem dos personagens. Cópia em `personagem_scs/fonte/mao-cabine-2026-12-29` |
| O nome em cima dos outros jogadores | `crates/plugin/src/name_tags.rs`: na cabine usa a câmera do próprio quadro desenhado (`float_screen::cab_this_frame`), nunca o `g_fov` do jogo (diz 72°, desenha 56°) |
| A luz de teto da cabine (app Faróis > Luz de teto; só com a câmera dentro da cabine) | `crates/plugin/src/cab_light.rs` (lugar, alcance, força, cor; guardado por caminhão em `luz-cabine.txt`) + `flashlight_mode.rs` (`render_lamp_on_present`, a mesma luz da lanterna) + `float_screen.rs` (`cab_this_frame`: onde está a cabine) + `ui/src/handset/CabLightSection.tsx`; os comandos vão pelos mesmos toques da tela flutuante (`CAB_LIGHT_*`) |
| Algo na central da cabine | `ui/src/cabin/` (estado em Zustand) |
| Marcas de pneu na estrada de terra (desligado, para depois) | `crates/plugin/src/tire_tracks.rs`; estudo e testes em `docs/estrada-de-terra/` |
| A sujeira 3D (quanto suja, perfis, lama depois da chuva, texturas) | Simulação em `crates/plugin/src/dirt.rs` (`Rates`, `AfterRain`), desenho em `dirt_render.rs` + `dirt_tex.rs`; as situações e perfis em `crates/shared/src/dirt_rates.rs` (iguais em `ui/src/shared/dirtRates.ts`); a tela no celular, app Caminhão, `ui/src/handset/DirtRates.tsx`; o que muda e como testar em `docs/sujeira/AJUSTES.md` |
| Uma mensagem nova entre motor e página | `crates/host/src/protocol.rs` (Rust) e `ui/src/shared/protocol/*.ts` (TypeScript) |
| Um dado novo do jogo para o motor | Campo em `crates/shared/src/bridge.rs` (**sobe `BRIDGE_VERSION`**), escrita no plugin, leitura no host |
| Desenho novo dentro do jogo (HUD, overlay) | `crates/plugin/src/`, chamado de `d3d::on_present` **respeitando a ordem** descrita em `ARCHITECTURE.md` §3 |
| Uma tela de caminhão de mod | `crates/shared/src/screens.rs` (layouts) + `crates/setup` (gera o `westplay.scs`) |
| Um personagem novo | Siga `docs/personagem/INCLUIR_PERSONAGEM.md` (padrão de 41 ossos, alturas, um Profile por pessoa) |
| O mapa (Mapa Vivo) | `crates/mapdata` + `launcher/src/mapas.rs` + `launcher/ui/js/11-mapas.js`; estudo em `docs/gps/` |
| O aviso de radar | Radares do mapa em `crates/mapdata/src/radars.rs` (vira `radars.json`; nos mapas protegidos, linhas `S` do `mapa_vivo_dump.rs`); aviso, voz e Ajustes › Radar em `ui/src/cabin/radar/`; testes em `docs/radar/TESTES.md` |
| Fiscalização da PRF na balança, mochila, CNH Digital (trabalho do Antigravity) | PRF: `crates/plugin/src/character/inspection.rs` (quando começa, o policial) e `ui/src/handset/Inspection.tsx`; ligar e desligar: a opção `policeInspection` das configurações (`crates/host/src/settings.rs`), a mesma no app CNH › Serviços e no Launcher › Controles; mochila: `ui/src/handset/backpack/` (tecla I, `Keybind::Backpack`); CNH e CRV: `ui/src/handset/cnh/`; revisão em `docs/REVISAO-ANTIGRAVITY.md` |
| Trocar de assento na cabine (motorista, passageiro, cama) e entrar pela porta do passageiro | `crates/plugin/src/character/seats.rs` (move a câmera da cabine por um gancho na atualização dela; explicação no topo), balão em `crates/plugin/src/seat_bubble.rs`, portas em `character/climb.rs` (`Door`); opções em `CharacterSettings` (`seats`, `seatBubble`, `seatKey`, `bed`, `bedBack`, `passengerDoor`) → `HostBlock::cab_seats` (`crates/shared/src/seats.rs`); Launcher: Personagem e Controles; testes em `docs/personagem/TESTES.md` (Assentos na cabine) |
| As gotas de chuva na lataria (quanto chove nelas, quanto tempo levam para secar) | Molhar e secar em `crates/plugin/src/dirt.rs` (`step_rain_drops`), desenho em `dirt_render.rs`; a configuração viaja em `HostBlock::rain_drops_config` (`pack_rain_drops_config` em `crates/shared/src/telemetry.rs`, sem subir a Bridge); o tempo de secar é a opção `rainDropsDryS` (segundos, 0 = 45), a mesma no celular (app Caminhão › Gotas de Água na Lataria, `RainDrySlider` em `ui/src/handset/DirtRates.tsx`) e no Launcher › Controles › Recursos |
| As caixas de som da cabine (som 3D) | Caixas de fábrica em `crates/host/src/speakers.rs`, as do jogador em `crates/host/src/cab_layout.rs` (cortes de frequência) e `cab_placing.rs`; o som em `crates/host/src/cab_sound.js`; a tela do Launcher em `launcher/ui/js/13-som-da-cabine.js`; o modo dentro da cabine em `crates/plugin/src/speaker_place.rs`; testes em `docs/som-da-cabine/TESTES.md` |
| O site | `site/` (ver seção 6.6) |

Para achar código: `graphify query "<pergunta>"` primeiro (regra do `CLAUDE.md`), depois leitura direta.

---

## 6. Compilar, testar, instalar, publicar

### 6.1 Compilar

```powershell
powershell -ExecutionPolicy Bypass -File tools\compilar.ps1            # tudo, na ordem certa
powershell -ExecutionPolicy Bypass -File tools\compilar.ps1 -Testes    # roda os testes antes
powershell -ExecutionPolicy Bypass -File tools\compilar.ps1 -SoLauncher
```

Ordem que o script segue (e que vale se fizer à mão): **plugin** → **páginas `ui/` + app antigo** (Tauri CLI, gera
`ui/dist`) → **plugin de novo** (o Tauri pode deixar um plugin velho no lugar) → **Launcher**. No fim ele confere que o
`westplay.dll` é mais novo que o código do plugin.

Armadilhas:
- **Nunca** `cargo build --release -p westplay-app` puro: gera um exe que tenta `localhost:5173` (bloqueado por
  `compile_error!`). Use `npx.cmd @tauri-apps/cli build --no-bundle --config app/tauri.release.conf.json`.
- O Launcher compila com `cargo build --release -p maxdev-launcher` (a feature `custom-protocol` embute `launcher/ui`).
- Os personagens são empacotados no exe pelo `crates/motor/build.rs`: confira o aviso do build antes de um release.
- `target/` cresce muito: cada compilação deixa cópias novas em `target/debug` e `target/release/build` (62 GB em
  2026-12-24, apagados com o OK do dono). Só essas duas são sobra, refeitas na próxima compilação; `target/release/publicar`
  tem os pacotes já publicados. Medir de vez em quando e perguntar ao dono antes de limpar.

### 6.2 Testar

```powershell
cargo test --workspace --no-fail-fast
cargo clippy --workspace --all-targets
cd ui; npm test; npx.cmd tsc -b --noEmit
```

Hoje: **804 testes Rust** e **567 da interface** passam; clippy sem erros. Testes que precisam de GPU real ou de
elevação pulam quando a variável `CI` existe (GitHub). Mudou comportamento → atualize o teste junto; teste
desatualizado se corrige, não se apaga.

### 6.3 Prévia sem o jogo

- Launcher no navegador: `node launcher/tools/servir.mjs` → `http://127.0.0.1:5180` (dados simulados; `?captura&conectado&tela=X` abre uma tela direto).
- Páginas da cabine: `cd ui; npm run dev` (Vite).

### 6.4 Instalar no PC do dono (sem publicar)

```powershell
powershell -ExecutionPolicy Bypass -File launcher\tools\etapa.ps1 -Etapa 4 -Acao instalar            # Launcher + motor
powershell -ExecutionPolicy Bypass -File launcher\tools\etapa.ps1 -Etapa 4 -Acao instalar -ComPlugin # também o westplay.dll (jogo fechado)
powershell -ExecutionPolicy Bypass -File launcher\tools\etapa.ps1 -Etapa 4 -Acao voltar              # volta para o app antigo
```

Instalador do Launcher (Etapa 8), sem instalar nada: `powershell -ExecutionPolicy Bypass -File launcher\tools\instalador.ps1`
(sai em `target\release\bundle\nsis`; o GitHub também monta, em Actions → "Instalador do Launcher").

O script `etapa.ps1` faz backup em `Documents\MaxDevMod-backups`. O exe em uso não pode ser sobrescrito: feche o Launcher (e o
jogo, se for trocar o plugin). Mudou a ponte → o jogo precisa ser reiniciado.

### 6.5 Registrar o que falta testar

Tudo o que não foi testado no jogo vira item `- [ ]` no `TESTES.md` do recurso (`docs/<recurso>/TESTES.md`) e, se for
essencial, entra no **roteiro rápido** de `docs/TESTES.md`. Diga ao dono, em uma linha, o que ele deve testar.

### 6.6 Publicar (só quando o dono pedir)

- **Release do app**: `npx.cmd @tauri-apps/cli build --config app/tauri.release.conf.json` (ou
  `npm.cmd run build:release`) — sempre com essa config, senão o instalador sai sem `westplay.dll` e sem os hooks.
  Publique em `gh release create … -R Mateuslima09/MaxDevMod --latest=false`, **nunca** no `upstream` (WestPlay).
  A "Latest" fica com o Launcher: uma release do app como Latest deixa os Launchers sem achar o manifesto.
- **Launcher** (desde a 0.4.1 ele se atualiza sozinho): suba a versão, escreva `launcher/notas/<versao>.md` e rode
  `powershell -ExecutionPolicy Bypass -File launcher\tools\publicar-launcher.ps1 -Notas launcher\notas\<versao>.md`.
  No fim ela chama `launcher\tools\avisar-discord.ps1`, que põe as novidades no canal do Discord do dono; quem publicar só com a
  parte de assinar (`assinar-0NN.ps1`) chama o mesmo script no fim. O webhook é segredo: só o dono o cola (`-Guardar`), fica
  cifrado em `%USERPROFILE%\.tauri`, fora do projeto.
  Ele compila, monta instalador + pacote + manifesto, **o dono digita a senha da chave** para assinar, e publica a tag
  `launcher-v<versao>` como **Latest** (é dela que os Launchers instalados leem a atualização e o site tira o
  instalador). Detalhes em `docs/launcher/UPDATE-PROTOCOL.md`.
- **Site**: `cd site; npx.cmd vercel deploy --prod` (projeto Vercel `maxdevmod-launcher`). O `.vercelignore` deixa de
  fora `.env*` e `servir.mjs`.
  O login do Vercel se perdeu na formatação do PC (25/12/2026): rode `npx.cmd vercel login` antes, ou publique pelo
  conector do Vercel no Claude (versão de teste, conferir os arquivos, depois `target: production`).

---

## 7. Convenções

**Rust**
- Edição 2024, `rustfmt.toml`: `max_width = 120`. Rode `cargo fmt` no que mudou.
- Todo bloco `unsafe` tem um comentário `// SAFETY:` dizendo por que é seguro; `unsafe fn` pública tem `# Safety`.
- Clippy sem erros; avisos se limpam aos poucos. `#[allow(...)]` só com um comentário dizendo por que.
- Pânico não pode derrubar o jogo: código chamado pelos hooks passa por `hooks::contained`.
- Comentários e docs dos crates (`crates/*`, `app`) em **inglês**, contando o *porquê*, com a origem da decisão
  quando vier do dono (`owner 2026-10-24: "…"`). O Launcher (`launcher/`) e os documentos em `docs/` em **português**.

**Interface do Launcher (`launcher/ui`)**
- Scripts clássicos (não módulos) carregados em ordem: dividem o escopo global. Parte nova entra na lista do
  `index.html` na posição certa. Nada de dependências ou passo de build.
- Identidade: grafite, vermelho de ação, prata (`estilo.css`).

**Páginas do jogo (`ui/`)**: TypeScript conferido por `tsc -b`, `oxlint`, `prettier`, testes Vitest ao lado do arquivo (`*.test.ts`).

**Tamanho**: arquivo novo passou de ~1.000 linhas, divida por assunto.

**Git**
- Branch de trabalho: **`mapa/vivo-rapido`**, na pasta `etapa7` (06/12/2026). Ele contém todo o `main` e está à frente dele; o `main` só alcança quando o dono pedir (última vez: 0.5.8, 27/12/2026). Não comece trabalho a partir do `main` nem da pasta `codigo`.
- Mensagens em português com prefixo: `feat(área):`, `fix:`, `docs:`, `style:`, `refactor:`, `chore:`, `ci:`.
- Um assunto por commit. Commite só o que é seu. Push só com o dono de acordo; tag/release só quando ele pedir.

---

## 8. Armadilhas conhecidas

- **Plugin velho**: depois de compilar, confira que o `westplay.dll` contém a mudança (o `compilar.ps1` já confere a
  data). Um DLL velho faz o jogo "não ver" a mudança.
- **WebView2 + View Transitions em iframe** derrubava a janela (STATUS_BREAKPOINT); ver `docs/app-janela/TESTES.md`.
- **Mapas pagos (ModFy/DRM, ex. Eldorado)**: o Maps do jogo fica em branco; por isso existe o Mapa Vivo.
- **Esconder o motor** escondia o mapa do jogo na tela do caminhão (resolvido na ponte 53; ver `docs/tela-do-caminhao`).
- **Blender**: fique na 3.6 para exportar com o SCS Blender Tools.
- **Página que muda = imagem nova para o jogo**: o motor só manda um quadro do celular/tela quando a página muda
  (`crates/host/src/capture.rs`). Nada de animação infinita (spinner, brilho em placeholder) nem redesenho à toa
  nas páginas do jogo; num app com dados que chegam toda hora (o player do YouTube manda o estado 1×/s), cada parte
  da tela escuta só o que mostra (seletores do Zustand, `useShallow`, `memo`). Ver `ui/src/handset/youtube/`.
- **CSS do celular**: `.shell button` (`cabin/shell/shell.css`) zera fundo, borda e espaçamento de todo botão e
  ganha de uma classe sozinha (`.minha-classe`). Prefixe as regras do app (ex.: `.yt-app .yt-chip`).
- **Scripts Bash** neste PC: sem Python; cuidado com crases e apóstrofos dentro de heredoc.

---

## 9. Estado atual e próximos passos

- **Migração para o Launcher** (`docs/launcher/MIGRACAO.md`): Etapas 1–4 feitas, instaladas e testadas pelo dono no jogo
  (01/12). Etapa 5 (programa `MaxDevMod.exe`) e 6 (pastas de dados `MaxDevMod` / `MaxDevMod Dados`,
  `launcher/src/dados.rs`) começadas; 7–8 (pastas e plugin com nome MaxDevMod, instalador próprio,
  tirar o app antigo) depois.
- **Organização** (`docs/ORGANIZACAO.md`): Fases A e C feitas. **B** = renomear `ATS-CarPlay` → `MaxDevMod` e
  `westplay-base` → `codigo` com o script `Documents\renomear-para-MaxDevMod.ps1` (Claude fechado). **D** = renomear
  crates `westplay-*` → `maxdev-*` junto da Etapa 7. **E** = dividir arquivos gigantes aos poucos (começada: `mapdata` `area.rs` já dividido). **F** = tirar
  `app/` e `ui/src/companion/` depois da Etapa 8.
- **Testes no jogo pendentes**: `docs/TESTES.md` (roteiro rápido de 18 itens + ~980 itens por recurso).
- **Avisos do clippy restantes**: o plugin (~130, metade é comentário `SAFETY` faltando) e os arquivos do Mapa Vivo.

---

## 10. Documentos de referência

| Documento | Para quê |
|---|---|
| `CLAUDE.md` | Regras curtas para agentes (graphify, build/release) |
| `ARCHITECTURE.md`, `MODULES.md` | Detalhe interno do plugin, host e `ui/` (ordem de desenho, camadas de colisão, Movers) |
| `docs/launcher/MIGRACAO.md` | Plano das 8 etapas app antigo → Launcher |
| `docs/launcher/UPDATE-PROTOCOL.md` | Atualização assinada do Launcher |
| `docs/launcher/ADMIN.md` | Modo administrador do Launcher |
| `docs/ORGANIZACAO.md` | Análise da organização e fases A–F |
| `docs/TESTES.md` | O que falta testar no jogo |
| `docs/personagem/INCLUIR_PERSONAGEM.md` | Como incluir um personagem |
| `docs/gps/` | Estudo e fases do Mapa Vivo |
| `docs/MANUAL.md` | Manual do jogador. Vira a página `site/manual.html` com `node tools/manual-site.mjs` (não edite a página à mão). Mudou uma tecla, tela ou recurso: corrija o manual junto. O `MANUAL.pdf` é da 2.4.2, antigo |
| `CHANGELOG.md`, `ROADMAP.md` | Histórico de versões e planos |

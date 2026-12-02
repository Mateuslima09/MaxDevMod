# Mapa Vivo — fase 2: montar o mapa a partir da memória

Começada em 30/11/2026, depois das sondas 1 a 4 (`SONDA.md`). Branch `gps/mapa-vivo-sonda`, pasta `..\wp-sonda`.
Mesmos cuidados do `ESTUDO.md`: só leitura, só uso local, nunca no TruckersMP, nada de quebrar o ModFy.

## Passos

| # | O quê | Situação |
|---|---|---|
| 1 | O plugin grava o mapa lido da memória em `Documents\WestPlay\mapa-vivo\ultimo.txt` (nós, estradas com o modelo, cruzamentos com o arquivo `.ppd`, cidades, empresas, áreas) | **feito e testado** (Eldorado, 30/11 22:44) |
| 2 | O app guarda esse arquivo por perfil (pelo nome do mapa e pelos mods), para o mapa aparecer de novo sem abrir o jogo | **feito, 30/11 23:24** |
| 3 | O construtor do mapa (`crates/mapdata`) usa o arquivo quando o mapa do perfil é protegido: estradas (faixas pelo modelo do jogo base com o mesmo nome; modelos do mod, pelo nome), cruzamentos do jogo base com as faixas do `.ppd` aberto, cruzamentos do mod ligando os nós, cidades com nome, empresas | **feito, 30/11 23:24** |
| 4 | Maps do app no Eldorado e no MG: ruas, cidades, busca, rota e curva a curva | a fazer, teste do dono |
| 5 | Faixas dos cruzamentos do próprio mod (no Eldorado são muitos) lidas da memória | depois, com outra sonda |

## Teste do passo 1

Igual aos anteriores: abrir o jogo num perfil protegido (Eldorado ou MG), marcar destino, dirigir uns 4 minutos,
fechar e avisar. O plugin grava `mapa-vivo\ultimo.txt` e uma linha `mapa vivo: mapa gravado …` no `plugin.log`
(com quantos nós, estradas, cruzamentos e cidades leu). A sonda continua junto, agora em `mapa-vivo-sonda-5.txt`.

O arquivo do mapa fica só no seu PC. Não deve ser passado adiante: é o mapa do mod.

## Resultado do passo 1 (Eldorado, 30/11/2026 22:44, jogo parado com destino marcado)

Linha do log: `64538 nós, 38849 estradas (254 modelos), 5781 cruzamentos (846 modelos), 471 cidades, 473 empresas,
160 áreas; 0.4 s, 9645 KB`. Conferido no arquivo:

- **tudo se encaixa**: as 77.698 pontas de estrada, os 15.013 nós de cruzamento, as cidades, as empresas e as áreas
  apontam para nós que estão no arquivo (nenhum faltando); rotações dos nós todas válidas;
- cruzamentos: 844 dos 846 modelos trazem o arquivo `.ppd`; variantes lidas (`default`, `sh_a`, `shoulder_a`…);
- cidades com nome (Ubatuba…), empresas com cidade, token e nome ("DISTRIBUIDORA DE COMBUSTIVEL", "BRAS LOG",
  "ELDORADO CONSTRUCOES");
- a tabela de nós muda um pouco de uma sessão para outra (69.550 na sonda 4, 64.538 agora) com o mesmo número de
  estradas e cruzamentos: são nós de outros itens, não faltam nós do mapa.

O que não veio: as **faixas** dos modelos de estrada. No Eldorado, 24.600 das 38.849 estradas usam modelos do
próprio mod ("nbrasc1", "newats", "Estrada de lama 2"…), cujo nome nem sempre diz quantas faixas têm. Primeira
versão: faixas pelo nome quando der (hw, highway, 2 lanes, dupla…), senão uma faixa por lado; ler as faixas da
memória fica junto do passo 5.

O campo `+0x58` do prefab é sempre 1: não é o nó de origem. Na fase 2, a origem sai do próprio `.ppd`.

## Passos 2 e 3 (30/11/2026 23:24, app instalado)

Código (pasta `..\wp-sonda`, nada commitado):

- `crates/mapdata/src/live.rs`: lê o arquivo e monta o mapa. Estradas com o modelo do jogo pelo nome
  (`Definitions::road_look_names`, novo) ou, se for do mod, largura e tipo tirados do nome
  (`look_from_name`). Cruzamentos do jogo base encaixados no modelo pelas posições dos nós (`match_nodes`:
  a memória lista os nós numa ordem própria); os do mod viram estradas curtas ligando as pontas. Cidades com o id
  do jogo (`@@sao_paulo@@` → `sao_paulo`), empresas com nome e o cruzamento mais perto.
- `export.rs`: `Options::live`; quando o mapa do perfil não tem estradas, usa o mapa vivo.
- `setup/src/map.rs`: `LIVE_FILE` (`mapa-vivo.txt` na pasta do mapa do perfil) e `with_live` (um arquivo novo
  monta o mapa de novo).
- `host/src/maps.rs`: `adopt_live_map` move `Documents\WestPlay\mapa-vivo\ultimo.txt` para a pasta do mapa
  do perfil jogado (nunca o do TruckersMP).
- `setup/examples/mapa_vivo.rs`: monta o mapa de um perfil a partir de um arquivo, para testar sem o app.

Resultado no Eldorado (app instalado, log `app.log`): mapa vivo guardado para "Eu PRO", **mapa montado em 16 s**
(46.443 itens, estradas em 144 × 169 km, 41.839 estradas, 7.111 trechos dentro de cruzamentos, 115 nomes de
cidade, 648 destinos, só 3 sem rota). 3.660 dos 5.781 cruzamentos encaixaram no modelo do jogo; os 2.121 do
mod viraram ligações simples. Prévia desenhada do arquivo: São Paulo, Santos, Sorocaba, Curitiba e as rodovias
entre elas no lugar certo.

Testes: mapdata 167 e setup 99 passando (3 novos em `live.rs`).

Backup do app de antes: `Documents\WestPlay\backup-antes-mapa-vivo-2026-11-30` (`westplay.exe` e `ui`).

Falta: o dono ver o Maps no jogo (Eldorado); uma sessão no perfil "Minas gerais" para o MG ganhar o arquivo dele;
áreas do mapa (cor) e fronteiras/fusos (flags dos nós) ainda não vêm; faixas dos cruzamentos e estradas do mod
(passo 5).

## Teste do dono no Eldorado (30/11/2026) e o que mudou

O dono viu no jogo: mapa desenhado, rota (1.607 km), nomes de cidades e empresas ("ELDORADO BANANAS",
"FAZENDA"). **Faltou:** postos (bombas), pontos de descanso, garagens, agências de contratação; parado num posto,
o mapa mostrava só mato. Motivo: esses lugares vêm dos desenhos dos locais (`.ppd`, os do Eldorado são do mod,
criptografados) e dos itens soltos de serviço (761), garagem (104), gatilho de descanso (280) e compostos (974),
que o plugin não gravava.

Instalado em 30/11 (backup em `Documents\WestPlay\backup-antes-mapa-vivo-bruto-2026-11-30`): o plugin grava
também `mapa-vivo\ultimo-bruto.txt` com esses itens crus (`X tipo uid nós hex`) e os modelos de prefab como o jogo
os tem na memória, dois níveis de ponteiro (`Y modelo caminho endereço hex`); o app guarda ao lado do mapa como
`mapa-vivo-bruto.txt`. As linhas `N` ganharam duas colunas (`+0x0C`, `+0x38` em hex), ainda não usadas.
Próximo: o dono joga uma vez no Eldorado; eu decifro serviços, garagens, descanso e os pontos dos prefabs do mod.

## Lugares dos locais do mod (01/12/2026, app instalado 00:00)

Decifrado do arquivo bruto do Eldorado (sessão de 30/11 23:44):

- **itens de serviço (tipo 7, 761)**: são os pontos de serviço de cada prefab. `+0x34` o tipo (0 e 0x4000 posto,
  1 oficina, 2/0x102 concessionária, 0x105 agência, 7 balança, 4 rodoviária), `+0x50` o uid do prefab, nó em `+0x48`;
- **garagens (tipo 22, 104)**: nó, `+0x50` o token da cidade;
- **gatilhos (tipo 34)**: `+0x34` = 0xD são as áreas de descanso (218, ~40 m, em postos e estacionamentos);
  0xF são de pedágios e entradas; os nós deles não estão na tabela, a posição sai da caixa do item;
- **caixa de qualquer item**: mínimo em `+0x0C/+0x10/+0x14`, máximo em `+0x20/+0x24/+0x28` (floats);
- ícones do mapa (tipo 18, 256): no Eldorado todos são placas de rodovia (`+0x50` o token, "br101", "sp280").

`live.rs::add_places` põe um ícone (`gas_ico`, `service_ico`, `garage_ico`, `dealer_ico`, `recruit_ico`,
`weigh_ico`) para cada lugar de prefab que não foi encaixado num modelo do jogo, e uma área de descanso para cada
gatilho 0xD; `area.rs` reconhece esses ícones e os põe na busca. `LIVE_VERSION` 2 remonta só os mapas vivos.

Resultado no Eldorado: lugares de 539 para 1.316 (208 postos, 200 oficinas, 172 descansos, 48 garagens, 18
concessionárias, 11 agências), destinos de 648 para 1.243. O desenho por dentro dos postos do mod continua simples.

## Desenho dos locais do mod pela memória (01/12/2026, instalado 00:16)

Achado no arquivo bruto: o modelo de prefab (`+0x90` do prefab) guarda em **`+0xF0` o próprio arquivo `.ppd`
como o jogo o leu**, já aberto (o do mod também): versão 25, contagens, e as posições das tabelas em
`+0x30`..`+0x5C`. Conferido com `gas_corner_sc.ppd` do jogo base (2 nós, 79 pontos de mapa, 2 vagas, os nós nas
mesmas posições). O que o construtor lê termina na última posição do cabeçalho (o arquivo de 5.740 bytes cortado
em 5.364 dá o mesmo desenho; conferido também em `r1_x_r1_t_tmpl` e `gas_station_truck_01_blke`,
`setup/examples/ppd.rs`).

Agora o plugin grava cada `.ppd` inteiro no arquivo bruto (`D modelo hex`), e o construtor usa essa cópia quando o
arquivo do mod não abre (`Definitions::live_prefabs`, `world::Prefabs::get`, `live::descriptors`). Com ela os
postos, oficinas e cruzamentos do mod são encaixados e desenhados como os do jogo base (pátio, faixas por dentro,
vagas), e os ícones saem do próprio desenho. Falta uma sessão do dono no Eldorado para gravar os `.ppd`.

**A partir de 01/12 o Mapa Vivo mora em `westplay-base` (branch `launcher/prototipo`)**, a pedido do dono: instalar
só por `launcher\tools\etapa.ps1 -Etapa 1 -Acao instalar` (backup em `Documents\MaxDevMod-backups`). Não instalar
mais builds do `wp-sonda`: eles tiram a 3.0 e o Launcher.

## Resultado com os desenhos da memória (Eldorado, 01/12/2026 00:22, mapa montado 00:33)

O plugin gravou os 846 `.ppd` (13 MB de dados crus). Com eles: **5.711 dos 5.781 cruzamentos e locais**
desenhados pelo desenho de verdade (antes 3.660), áreas de pátio de 687 para **2.350**, faixas dentro dos locais
de 7.094 para 10.462, bombas para abastecer de 23 para **344**. Lugares: 225 postos, 199 oficinas, 181 descansos,
48 garagens, 24 balanças, 18 concessionárias, 11 agências, 447 empresas, 115 cidades. Só 84 ícones ainda vêm
do jeito simples. Destinos sem rota: 32 (antes 3), a olhar.

Problema achado: com "abrir junto com o jogo" ligado, o app **fecha sozinho quando o jogo fecha** (`auto-launch:
game closed with launch_with_game enabled`) e a montagem do mapa, que só roda com o jogo fechado, é interrompida.
Desta vez o mapa foi montado abrindo o app à mão.

## Fechar junto com o jogo espera o mapa (01/12/2026, instalado 00:39 pela Etapa 1)

`app/src/main.rs` `watch_game_exit`: com "abrir junto com o jogo" ligado, quando o jogo fecha o app espera
`maps::settled_since` (uma verificação dos mapas depois que o jogo fechou e nenhum mapa sendo montado ou na fila),
no máximo 15 minutos, e só então fecha; se o jogo abrir de novo, fica. `host/src/maps.rs`: `BUSY` e `SETTLED_AT`.
Testes do host (maps) passando. A partir de agora o dono abre o MaxDevMod pelo Launcher.

## Conferência de 01/12/2026 00:47 (foto do dono: "Oficina" e "Local de descanso" sem pátio)

Tudo em uso é de `westplay-base` (app e plugin iguais ao compilado; nada do GitHub nem do `wp-sonda`). O jogo
fechou às 00:46 e o app **ficou aberto e montou o mapa** (13 s, 400 bombas): a espera do fechar automático
funciona. O pátio que falta: as oficinas e postos "invisíveis" do Eldorado (`bras.ppd` 74 usos, `bras1.ppd` 71,
`abastecimento_invisivel.ppd` 56, `oficina_invisivel.ppd` 53, `balanca/prefab.ppd` 25) têm no próprio desenho do
mod só 2 pontos e uma vaga, sem pátio: o autor do mapa marcou o serviço sobre prédios soltos. Os postos e garagens
com pátio desenhado pelo mod (`posto/prefab.ppd` 18 pontos, `garagens/prefab2.ppd` 10) aparecem desenhados.
A conferir com o dono: o mapa do próprio jogo (tecla M) nesse ponto mostra pátio?

## Cara do MaxDevMod e mapa inclinado (01/12/2026, instalado 05:47 pela Etapa 1)

Pedido do dono: "o mapa com a nossa cara, sem o azul" e "uma visão mais panorâmica, como o GPS do Google".

- `ui/src/cabin/maps/style.ts`: paletas novas com as cores do Launcher. Noite: chão grafite `#16191e`, ruas
  `#2b313a`→`#727b88` (mais claras quanto mais rápidas), água petróleo `#0e2433`, parques `#15281f`, rota
  vermelha `#ff3a40`. Dia: chão `#f2f1ef`, ruas brancas, rodovias `#c9ccd2`, água `#a7cde0`, rota `#e2242b`.
- `maps.css`: caminhão (puck) vermelho, botão de voltar ao caminhão vermelho, cartão de orientação em vidro
  grafite com borda vermelha, rota escolhida com borda vermelha. Os pontos dos outros jogadores (TruckersMP)
  ficam azuis, para não confundir com a rota.
- `liveMap.ts`: `PITCH = 50` (câmera atrás do caminhão, olhando a estrada à frente). Prédios continuam planos
  (`RAISED_BUILDINGS = false`), pelo cuidado com a placa de vídeo pedido em 01/11; a inclinação só mostra
  ladrilhos mais longe. "Norte para cima" e a visão geral continuam retas de cima.
- Testes do Maps (98) e tipos passando. **Não visto no jogo ainda**; a prévia no navegador fica sem mapa sem o
  jogo.

**Minas Gerais**: nada a mudar no código; o caminho é o mesmo do Eldorado. Falta uma sessão do dono no perfil
"Minas gerais" (com a marca `Documents\WestPlay\mapa_vivo_sonda.txt`, que continua lá): o plugin grava o mapa,
o app (aberto pelo Launcher) guarda na pasta do MG e monta ao fechar o jogo, esperando terminar antes de fechar.

## Minas Gerais (01/12/2026, sessão do dono 06:30, mapa montado 06:40)

Primeira sessão no MG: o Maps mostrou só a rota, sem estradas (esperado: o mapa do perfil só é montado com o
jogo fechado). O plugin gravou aos 98 s (49.876 nós, 11.370 estradas, 3.632 cruzamentos, 73 cidades, 557
empresas; 9,3 s de leitura), o motor (agora dentro do Launcher) guardou na pasta do MG e montou ao fechar o jogo
em 3 s: 15.660 itens, estradas em 72 × 51 km, 64 cidades, 365 empresas, 100 postos, 74 oficinas, 22 descansos,
19 garagens, 19 balanças, 15 concessionárias, 12 hotéis, 6 agências. Aparece da próxima sessão em diante.

## Pátios invisíveis e descanso no MG (01/12/2026, instalado 08:43 pela Etapa 4)

Foto do dono no Posto Tartária (MG): o jogo mostra pátio, combustível, oficina e 3 camas; o nosso só o nome e
"Oficina". O posto **estava** montado (3.631 de 3.632 locais do MG encaixados no desenho), mas:

- **pátio invisível**: a paleta noturna nova pintava as áreas (`#1d2127`) quase da cor do chão (`#16191e`).
  Agora os pátios e áreas calçadas ficam da cor das ruas (`#2b313a`), como o mapa do jogo pinta; de dia um pouco
  mais escuros que o chão (`style.ts`);
- **descanso**: no MG os gatilhos de descanso têm a marca `0xC` (238, ~40 m, em `posto_pequeno`, oficinas,
  depósitos), não `0xD` como no Eldorado; os pequenos (`0xD` e `0x5` no MG, `0xF` no Eldorado, 6 a 16 m) são de
  ícone e pedágio. Regra nova (`live.rs::add_places`): bit `0x8` ligado, `0x2` desligado, e 20 m ou mais. MG:
  descansos de 22 para 107; o Tartária ganhou o seu. `LIVE_VERSION` 3 remonta os mapas vivos.

## Botão 3D / 2D (2026-12-01 11:32)

Nos Mapas, acima da bússola, um botão redondo mostra a vista que um toque dá: "2D" (mapa plano, de cima, ainda seguindo a direção do caminhão) ou "3D" (inclinado 50°, atrás do caminhão). A escolha fica salva (localStorage `maxdevmod.maps.view`). A bússola continua: norte para cima e plano; a seta volta à vista escolhida. Instalado pela Etapa 4 (backup 2026-12-01-1132-etapa-4), sem testar no jogo.

## Escolha do mapa no Launcher: Mapa do jogo × Mapa Vivo (2026-12-01 13:59)

Tela **Mapas** do Launcher refeita (pedido do dono: "opção de mapa... tipo card, com prévia"):

- Abas com os mapas do PC (Minas Gerais, Eldorado, Europa...), com um ponto verde no do perfil que está sendo jogado.
- Dois cards por mapa: **Mapa do jogo** (arquivos do jogo e dos mods) e **Mapa Vivo** (lido da memória pelo plugin). Cada card tem a prévia desenhada das estradas (rodovias claras; no Mapa Vivo, em vermelho), os números (estradas, cruzamentos, cidades, empresas / cidades, lugares, MB), os lugares (postos, descanso, oficinas, garagens...) e quando foi montado ou lido. Num mapa protegido, o card do jogo mostra um cadeado ("Arquivos protegidos").
- Chave **Automático** (padrão): o mapa do jogo, ou o Mapa Vivo quando os arquivos não têm estradas. Clicar num card escolhe essa fonte; clicar de novo volta ao automático.
- Faixa de status: pronto, montando (com a barra de progresso), falta montar (com o botão "Montar agora"), sem Mapa Vivo, falhou.

Como funciona:
- A escolha fica em `fonte.txt` na pasta do mapa (`auto`/`jogo`/`vivo`; sem arquivo = automático). `setup::map::{MapSource, chosen_source, choose_source}`. `with_live` põe `"fonte"` no source quando não é automático, e assim o mapa é montado de novo.
- `export::Options::live_always` usa o Mapa Vivo mesmo com estradas nos arquivos. O manifesto ganhou `filesRoads`, que diz se os arquivos tinham estradas, ou seja, se o mapa é protegido.
- `host::maps::ProfileMap` ganhou `folder` e `name`, para o Launcher ligar perfil e mapa.
- Launcher: `launcher/src/mapas.rs` traz os comandos `mapas_info`, `escolher_fonte_mapa` e `mapa_previa`. A prévia do mapa montado lê os blocos `.pbf`, num leitor MVT próprio e pequeno, no nível mais detalhado até o 11 com até 1 MB. A do Mapa Vivo vem das linhas N/R/P/C. As duas ficam guardadas pela data do arquivo. Tela: `launcher/ui/js/11-mapas.js` e `launcher/ui/mapas.css`, num arquivo próprio que substitui `TELAS.mapas`.
- Medido com os mapas deste PC: as prévias saem em 15 a 80 ms. MG tem 1.909 linhas no mapa montado e 20.813 no Mapa Vivo; Eldorado tem 5.784 e 53.862; Europa tem 9.547.

Instalado pela Etapa 4 (backup 2026-12-01-1359-etapa-4). Testado na prévia do navegador. Ainda não foi visto na janela real do Launcher nem com o jogo.

## Pátio do Posto Formigão (MG, 02/12/2026)

Foto do dono: o mapa do jogo mostra o pátio do Posto Formigão (BR-354), o nosso só os ícones. Lido do Mapa Vivo do
MG: o posto é o prefab `custom_depot_base_un_1-1.ppd`, cujo desenho tem só um retângulo de 10 m; o pátio
(~100 × 160 m) é uma **área de mapa** (linha `A`, 4 nós) que o autor do mapa desenhou por cima. O MG tem 499 dessas
áreas e o construtor ignorava todas.

- `live.rs::parse`: cada linha `A` com 3 nós ou mais vira uma área de mapa, por baixo das ruas, na cor de chão
  calçado (1), porque a cor ainda não é lida da memória (`AREA_COLOR`). `LIVE_VERSION` 4 remonta os mapas vivos.
- Plugin: as áreas de mapa (tipo 42) também vão cruas para o arquivo bruto (`X 42 …`), para decifrar a cor
  (grama, escura) numa próxima sessão. Até lá, uma área verde do mod aparece como calçada.

## Mapa Vivo na mesma sessão e destinos sem rota (02/12/2026)
Pedido do dono (etapa 6, "os mapas protegidos ficarem completos mais rápido"):
- **Montado com o jogo aberto.** Antes, o mapa de um perfil protegido só era montado com o jogo fechado e aparecia na
  sessão seguinte. Agora o Mapa Vivo de um mapa protegido é montado assim que o plugin grava (uns 30 s depois de
  carregar o jogo), com o jogo aberto, de leve: no máximo 2 núcleos do processador (`mapdata::export::set_gentle`,
  `worker_threads`) e 1 GB livre (`LIVE_MEMORY_NEEDED`; o Eldorado inteiro pegou 0,32 GB, 13 s). O Maps troca para
  o mapa novo sozinho. Só vale para mapa protegido (`setup::map::builds_while_playing`: o último build não achou
  estradas nos arquivos, ou, nunca montado, não é o mapa do jogo base e algum mod do perfil não abre). O mapa do jogo
  base e os mapas de mods abertos continuam esperando o jogo fechar (pegam gigabytes).
- **Mesmo arquivo, nada a montar.** O plugin grava o Mapa Vivo toda sessão; se veio igual ao guardado, é descartado
  (`maps.rs::same_file`).
- **Destinos sem rota.** Os lugares só ligados por estrada de terra (fazendas, madeireiras do mod) não tinham rota:
  só as estradas asfaltadas contavam. Agora, sem asfalto a 500 m, vale estrada de terra que caminhão pode usar; e, por
  último, a estrada mais perto até 3 km (sítios de cruzamentos colados uns nos outros; fazendas no fim de trilhas
  `minim dirt`, onde nenhum veículo anda e por onde a rota não vai). Eldorado: de 40 para **0** sem rota (1.289
  destinos); Minas Gerais: de 29 para **2** (831 destinos; os 2 ficam a mais de 3 km de estrada). `LIVE_VERSION` 6
  remonta os mapas vivos.
## Fazendas e empresas no fim de trilhas (02/12/2026, teste do dono no MG)
No teste, "Faz Pedra Grande", "Faz Boa Vista" e "Extração de Madeira" puseram o pino na estrada asfaltada mais perto
(Mateus Leme, Bambuí), não na fazenda. O mapa do jogo desenha e o GPS do jogo usa as trilhas até elas, mas o modelo
delas (`blkw road 1 minim dirt center`, `balt road 1 dirt minim`, `un 1-1 minim dirt`) tem as faixas
`no_vehicles`, que a rota nunca pegava (decisão de 22/10, para o jogo base).
- Só num Mapa Vivo (`Definitions::tracks_to_places`, ligado por `live::load`): essas trilhas entram na rota como
  **último trecho**, custando 10 vezes o tempo (`routing::TRACK_COST`, `Way::track`, bit 6 do byte do tipo no
  `route-graph.bin`); e os lugares vão para a ponta de trilha mais perto. Uma cidade-fazenda vai à ponta de estrada ou
  trilha mais perto (`places::nearest_of`). O jogo base e mapas de mods abertos seguem como antes.
- MG: sem rota de 2 para **0**. Pedra Grande: pino na fazenda, rota de estrada até ~4 km e trilha no fim; Extração de
  Madeira: trilha só nos 3 km finais (`setup/examples/rota_destino.rs`). `LIVE_VERSION` 7.
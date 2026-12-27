# Sujeira realista: estudo antes de refazer (2026-12-02)

Estudo do sistema de sujeira que já está no plugin e proposta de como refazê-lo para ficar realista, sem bugs e
funcionando em qualquer caminhão/carreta, inclusive mods trancados (criptografados). Nada foi mudado no código ainda.

## 1. Como funciona hoje

| Parte | Onde | O que faz |
|---|---|---|
| Lógica (quanto sujo) | `crates/plugin/src/dirt.rs` | Por unidade (cavalo e 1ª carreta): `dust`, `mud`, `grime`, `wetness`, `tread_clean`. O piso sob cada roda vem do SDK de telemetria (`substances`), classificado por palavra-chave em só 3 tipos: asfalto, poeira, barro. Chuva vem do app (`dirt_config`, bits 8–15 = umidade do clima). Salva em `dirt_state.txt` só cavalo + carreta 0. |
| Lavagem | `dirt.rs` (`WashGrid` 16×12×32) e `wash_mode.rs` | Grade 3D por unidade com "lavado" e "espuma"; sabão e depois enxágue. |
| Reconhecer as peças | `brake_smoke/scene_capture.rs` (~linhas 1005–1206) | Para cada desenho do jogo, adivinha pela **geometria** se é carroceria (orientação parecida com a do caminhão, pivô dentro da caixa da unidade) ou roda (eixo horizontal, |x| ≥ 0,40 m, altura até 1,55 m). |
| Marcar os pixels | `dirt_render.rs` `tag_current_draw` | Redesenha a peça com o shader de vértice do próprio jogo e `DepthFunc = EQUAL`, gravando a posição local da peça e o número da unidade numa textura. Vidro e partículas não gravam profundidade, então ficam de fora sozinhos. |
| Desenhar a sujeira | `dirt_render.rs` `COMPOSITE_SHADER` (~800 linhas HLSL) | No `Present`, por cima da imagem **já iluminada**: ruído procedural (fbm) em faixas de altura (crosta 0,85–1,5 m, respingo lateral, poeira no teto), paleta ocre fixa, luz estimada pelo brilho da imagem, gotas de chuva. |

O que já é bom e fica: a ideia de marcar cada peça na profundidade do jogo (funciona com qualquer modelo, porque usa a
própria geometria que a placa de vídeo recebeu), a lavagem com grade 3D, a física das gotas, e a leitura do piso pelo SDK.

## 2. Por que não fica realista (problemas encontrados no código)

1. **Peças reconhecidas só pela forma.** Não há diferença entre lataria, cromado, plástico, borracha, farol, vidro
   opaco, chassi. Tudo que passa no teste geométrico recebe a mesma sujeira.
2. **Regras fixas de altura.** "Vidro" é decidido por faixa de altura (`glassGuard`), a "cabine sem marca" é uma caixa
   fixa (`cabPaintFallback`), e o corpo da chuva é uma máscara por altura. Num cavalo mais alto/baixo, num mod, num
   bitrem ou numa carreta prancha isso erra: suja vidro, deixa faixa limpa, suja o ar em volta.
3. **Pneu e roda são a mesma coisa.** Não separa banda de rodagem, flanco do pneu, aro, cubo, para-lama.
4. **Sujeira desenhada depois da luz.** É "pintada por cima da foto": não recebe a sombra, o reflexo nem o brilho
   certos. À noite, com farol, em túnel e no pôr do sol a cor fica errada; o verniz brilha por cima do barro.
5. **Textura procedural.** Ruído matemático com paleta fixa: de perto parece mancha, não barro, respingo ou poeira.
6. **Onde suja não vem da física.** Faixas de altura fixas em vez de: jato das rodas, vácuo atrás da carreta, chuva
   lavando o que é de cima, poeira assentando quando parado.
7. **Terreno pobre.** Só 3 classes, mas o jogo tem 20 materiais (tabela em `exe+0x3674630`, ver
   `docs/personagem/INVESTIGACAO.md` §7.7): `road`, `road_smooth`, `road_coarse`, `road_dirt`, `dirt`, `gravel`,
   `grass`, `snow`, `road_snow`, `ice`, `concrete`, `rumble_stripe`... Neve/sal, cascalho e grama sujam muito diferente.
8. **Clima só pela umidade.** Não distingue chuva caindo agora × pista molhada secando × seco; não há secagem
   (barro molhado escuro → crosta clara rachada).
9. **Só o cavalo e a 1ª carreta** são salvos; bitrem/rodotrem perdem a sujeira.

## 3. Proposta

### 3.1 Reconhecer as peças pelo shader do jogo (funciona em mod trancado)

Ponto-chave: **mod de ETS2/ATS não traz shader próprio.** Todo modelo, original ou de mod (trancado ou não), é
desenhado com os efeitos do próprio jogo (`eut2.truckpaint`, `eut2.glass`, `eut2.dif.spec.add.env` para cromado,
`eut2.dif.spec` para plástico/borracha, `eut2.lamp` para luzes...). A criptografia do mod é só no arquivo; na placa de
vídeo tudo chega aberto. Então, olhando **qual shader e quais texturas** cada desenho usa, sabemos o material de
qualquer caminhão, sem abrir o mod.

Como fazer:
- Ganchos novos (mesmo mecanismo `Twin` de `mirror_camera_probe.rs`): `CreatePixelShader` (guarda um hash do
  bytecode de cada shader), `PSSetShader` (sabe o shader do desenho atual). `PSSetShaderResources` e
  `CreateTexture2D` já têm gancho (sabe formato/tamanho das texturas do desenho, ex.: cubemap de reflexo = metal/pintura).
- **Catálogo** `hash do shader → classe`: pintura, cromado/metal polido, plástico, borracha/pneu, chassi/metal fosco,
  vidro, luz/lente, interior, ignorar. Montado numa sessão de sondagem com o jogo (seção 5) e embutido na DLL. Shader
  que não está no catálogo cai na regra geométrica de hoje (nada piora).
- A classe vai junto na marca de cada pixel (hoje vai só o número da unidade: sobra espaço no canal).
- **Pneu × aro × cubo**: dentro da peça "roda", pela distância ao eixo e pela normal: raio externo e superfície
  cilíndrica = banda de rodagem; face lateral perto da borda = flanco; disco interno = aro; centro = cubo. Medido na
  própria peça, então serve para qualquer tamanho de roda.
- Isso elimina a caixa fixa da cabine e o "vidro por altura".

### 3.2 Onde a sujeira cai: física simples por unidade

Trocar as faixas de altura por uma **grade 3D de acúmulo** por unidade (generaliza a `WashGrid` que já existe), com
camadas: poeira fina, barro molhado, crosta seca, sal/neve, umidade, idade. Fontes:
- **Jato das rodas**: cada roda joga material num cone para trás e para os lados, mais forte com velocidade,
  patinagem e pista molhada; para-lama e para-barro seguram parte. A carreta recebe o jato do cavalo na frente.
- **Vácuo traseiro**: a traseira (porta da carreta, para-choque) junta poeira fina em estrada de terra.
- **Assentar**: parado ou devagar em pista poeirenta, poeira cai nas superfícies de cima (teto, capô, para-lamas).
- **Chuva**: lava primeiro o que está para cima e de frente; deixa **escorridos verticais**; barro seco amolece.
- **Secar**: sem chuva, barro molhado vira crosta mais clara; a água deixa marcas de gota secas na poeira.
- **Lavagem**: a de hoje continua, agindo na mesma grade.

A regra é física simples (custo de CPU pequeno), testada com testes automáticos sem o jogo.

### 3.3 Terreno e clima

- Usar todos os materiais do jogo: asfalto/concreto (quase só fuligem e água suja), `road_dirt`/cascalho (muita
  poeira, pedrisco no para-barro), terra (poeira seco, barro molhado), grama (pouca poeira, barro esverdeado, mato),
  neve/`road_snow`/gelo (lama cinza e **sal branco** que seca em manchas).
- Clima pelo app (já lê céu e umidade em `crates/host/src/weather.rs`): separar "chovendo agora", "pista molhada" e
  "seco há X minutos" → molhar, lavar ou secar.
- **Cor do solo da região** (opcional, a confirmar na sondagem): se o jogo tiver a textura de cor do chão separada,
  ler a cor do terreno sob as rodas; a terra da Escandinávia, da Espanha e de um mapa brasileiro sai diferente sozinha,
  inclusive em mapas de mod. Se não der, paleta por país.

### 3.4 Texturas realistas

- Conjunto próprio de texturas que se repetem sem emenda (feitas por nós, sem direitos de terceiros), cada uma com
  cor, relevo e brilho: poeira fina, respingo de barro (gotas e "estrelinhas"), crosta rachada, escorrido de chuva,
  marca de gota seca, sal, barro no pneu. Geradas por uma ferramenta nossa e comprimidas (BC7/BC5) dentro da DLL,
  ~3–6 MB.
- Aplicadas em 3 direções (triplanar) na posição local da peça: não precisa de UV do modelo, por isso vale para mod.
- Por material: pintura e cromado perdem o brilho onde há sujeira; plástico escurece; borracha pega barro na banda e
  poeira clara no flanco; vidro (se marcado) só respingo e escorrido; luz/lente fica embaçada, não opaca.
- Detalhe some de longe de forma suave (já há cuidado com isso no shader atual).

### 3.5 Desenhar antes da luz (o maior ganho de realismo)

O nome `begin_gbuffer_pass` mostra que o plugin já está dentro da fase em que o jogo grava cor/normal/brilho dos
objetos antes de iluminar. A proposta é escrever a sujeira **nessas texturas** (cor, brilho, normal) logo depois de cada
peça do caminhão, em vez de pintar no `Present`. Assim a luz do jogo, sombra, farol, reflexo e neblina tratam a
sujeira como parte do caminhão. Achado depois: a lanterna do Modo Personagem já lê as três texturas dessa fase (cor, normal e brilho:
`SAVED_ALBEDO`, `SAVED_GBUF_NORMAL`, `SAVED_GBUF_SPEC` em `brake_smoke/scene_capture.rs`), então o jogo é mesmo
"deferred" e o caminho existe; a sondagem confirma os formatos.
Se não der, plano B: continuar no fim, mas reiluminar usando a normal do jogo e a classe do material (bem melhor que hoje).

### 3.6 Outras correções

- Salvar e carregar **todas** as carretas (bitrem/rodotrem), pela identificação de cada uma.
- Limitar custo: meta < 0,5 ms por quadro no 1080p; opção "Qualidade" (baixa/média/alta) no celular.
- Modo de depuração no celular: "Ver peças" pinta cada classe de uma cor, para achar erro em mod sem adivinhar.

## 4. Fases

| Fase | O que entrega | Precisa do jogo? |
|---|---|---|
| 0. Sondagem | Registro (sem mudar o visual): hash de shader e texturas de cada peça do caminhão, formato das texturas da fase G-buffer, materiais de piso vistos. | Sim: ~15 min dirigindo 2–3 caminhões, um mod trancado e uma carreta dupla |
| 1. Peças | Catálogo de materiais, pneu/aro/cubo, modo "Ver peças". Fim da caixa fixa e do vidro por altura. | Sim, para conferir |
| 2. Física e clima | Grade de acúmulo com jato das rodas, vácuo, chuva, secagem; 6+ terrenos; todas as carretas salvas. | Não (testes automáticos); conferência no jogo |
| 3. Texturas e desenho | Texturas próprias, triplanar por material, sujeira antes da luz (ou plano B). | Sim |
| 4. Acabamento | Escorridos, gotas secas, sal, lavagem integrada, qualidade, desempenho. | Sim |

Cada fase é instalada localmente e testada antes da próxima; release só quando o dono pedir.

## 5. Teste da fase 0 (o que o dono faz)

1. Ligar "Sondagem da sujeira" (será uma opção temporária do Administrador).
2. Dirigir uns minutos com: um caminhão original, um mod trancado, uma carreta dupla; passar por terra e asfalto.
3. Gerar o relatório para o suporte (já existe) e me mandar o arquivo.

(Na prática a sondagem ficou ligada sempre, por ser leve: não há opção para ligar. Ver a seção 6.)

## 6. Andamento

**Feito em 2026-12-02 (instalado no PC, falta ver no jogo):**
- Fase 2: 6 tipos de chão, cada um sujando do seu jeito e dando a sua cor à poeira/barro; chuva caindo agora
  separada de pista molhada (o app manda o bit 17 do `dirt_config`); sal de inverno; secagem; cada carreta com a sua
  sujeira, pela placa (bitrem incluído). No desenho: onde suja vem dos eixos de verdade (jato atrás das rodas,
  para-lama, frente da carreta), poeira mais para trás e na traseira, chuva lavando o que fica para cima.
- Fase 0: sondagem ligada sempre (leve, sem mudar a imagem): registra no log do plugin (`dirt probe: ...`) os
  shaders de cada peça do caminhão, as texturas deles e os formatos do G-buffer; e os nomes dos pisos
  (`dirt: N substances mapped: ...`).

**Para o dono testar (com a sujeira ligada no celular):**
1. Terra seca: a poeira deve ficar atrás das rodas, nas laterais crescendo para trás e na traseira; menos na frente.
2. Cascalho: poeira mais clara/acinzentada; grama: pouca poeira.
3. Chuva: a poeira de cima (teto, capô) some primeiro e ficam escorridos nas laterais; parado com a pista molhada
   e sem chuva, não deve lavar.
4. Trocar de carreta: a nova começa com a sujeira dela (limpa se nunca usada); voltando para a antiga, a dela volta.
5. Dirigir ~15 min com um caminhão original, um mod trancado e uma carreta dupla, depois gerar o relatório para o
   suporte (Configurações) e me mandar: ele leva as linhas `dirt probe` para a fase 1.

**2026-12-02, teste do dono no mapa brasileiro:** a estrada de barro do mod vem com o piso `snow` (para o caminhão
escorregar), e a sujeira virava neve com sal. Neve desligada por enquanto, a pedido do dono (ele joga nos mapas
brasileiros): `snow`, `road_snow`, `ice` contam como barro. Ainda a fazer: a cor da sujeira vir do chão da imagem
(terra vermelha saiu cinza) e o barro bem mais forte nas rodas, para-lamas e embaixo.
Também visto no teste: a sujeira **some e volta conforme a câmera gira** em volta do caminhão (rodas e parte de baixo
da carreta ora sujas, ora limpas). É o reconhecimento das peças pela forma (§2, item 1) falhando em alguns ângulos; a
fase 1 (peças pelo shader, já com os dados da sondagem no log) é a correção.
E ainda: no Scania de mod os **para-lamas de trás** ficam sem sujeira (o da frente pega), e a sujeira **brilha**: o
reflexo da pintura aparece por cima do barro, porque ela é pintada depois da luz (§2, item 4; correção na fase 3,
§3.5, ou o plano B de tirar o brilho onde há sujeira).
Na chuva em estrada de terra: o barro sai como **manchas cinza-escuras espalhadas por igual** na carreta inteira
(lateral até em cima, porta traseira, tanque), parecendo camuflagem; barro de chuva devia ser marrom (cor do chão),
concentrado embaixo e atrás das rodas, com escorridos. A frente de uma carreta nova pega a sujeira do cavalo (borda
reta onde acaba a caixa do cavalo): unidade decidida pela caixa, não pela peça.
Chuva no asfalto, andando, no modo Teste: a carreta foi de 71 % a 100 % em vez de limpar. Causas no `step`: (1) a
chuva só tira poeira; barro só com chuva forte **e** vento, e parado nunca; (2) o asfalto molhado soma fuligem e barro
multiplicados pela intensidade (Teste = 3×), mas a lavagem da chuva não é multiplicada, então no Teste sujar sempre
ganha. A fazer: a chuva amolece e tira o barro aos poucos (também parado), a lavagem na mesma escala da intensidade,
e a fuligem do asfalto molhado só embaixo e sem segurar o total em 100 %.

**Feito em 2026-12-02 à noite (instalado, falta ver no jogo):** neve = barro; a chuva tira o barro aos poucos (também
parado) no ritmo da intensidade; a poeira e o barro pegam a cor do chão lido na imagem em volta do caminhão (só de
dia; `dirt: ground colour r g b` no log). Próximo: reconhecer as peças pelos dados da sondagem (fase 1).

**2026-12-03, fase 1 com a Scania mod do dono (Shop Pisc) e um Actros original:**
- Reconhecer pelo material funciona em parte: os shaders feitos antes dos ganchos agora contam (pelo endereço do
  objeto), e tanques, luzes e degraus da mod saem roxos no Ver peças. A **pintura da cabine da mod** não passa pelo
  casamento de peças nem pelo material (nada no log a acusa); ela fica com o **recurso pela caixa** (vermelho), que
  agora cobre a cabine até 3,95 m, os retrovisores, a faixa dos para-lamas traseiros (0,30–1,75 m, de 0,35 m do meio
  para fora) e o fim do caminhão (barra das lanternas).
- Ver peças mostra também o que a sujeira **recusa** dentro da caixa do caminhão: branco = peça marcada fora da
  caixa da unidade, laranja = sem marca e fora das caixas do recurso, ciano = chão plano.
- A limpeza da banda do pneu para a 0,56–0,61 m do cubo (para-lama desenhado junto com a roda ficava limpo).
- Frente: poeira de vento nas faces da frente e lama baixa no para-choque.
- Piscada no chão (vídeo do dono): nada plano abaixo de 0,60 m recebe sujeira. O desenho da sujeira da carroceria
  usa o referencial da unidade (da cabine onde ela balança), não o da peça: não pula mais quando a mesma peça é
  reconhecida de outro jeito no quadro seguinte.
- Vidro e interior: o vidro é o que fica marcado; o interior atrás dele não suja. Vidro limpo no alto, poeira leve
  embaixo (regra por altura, mantida).
- Ainda a fazer na fase 1: rodas que somem do casamento por um quadro (no Ver peças ficam vermelhas).

**2026-12-03/04, carreta e rodas (vídeos do dono, Ver peças):**
- Carreta parada atrás sem engatar (app de garagem) e carreta engatada: o referencial da carreta vem do SDK
  (`telemetry::parked_trailer`); o que das caixas do cavalo cai no corpo dela não pega a lama do cavalo. A carreta
  engatada é sempre casada, mesmo limpa.
- Rodas: casadas primeiro pelo cubo (pivô real num cubo do SDK, eixo alinhado), assim a roda girando não vira
  carroceria. O chão é recusado para a roda só fora do círculo do pneu (`outsideTyres`): o fundo do aro suja.
  Pixel de peça tomada por roda mas fora do círculo dos pneus (raio do SDK + 0,12 m) é chassi (`beyondTyres`:
  dolly de rodotrem saía todo azul, 2026-12-04; a regra "peça no meio sem girar" deixava os pneus parados vermelhos).
- Capim junto das rodas não pega sujeira (nada do veículo fica a menos de ~0,22 m do chão sob os pneus).
- Ver peças: rosa = recurso pela caixa para um pixel de peça coberto por algo mais perto.
- Reconhecer pelo material só vale para um desenho cujo pivô está na caixa de uma unidade ou junto dela
  (2026-12-04: carro do trânsito atrás da carreta e moitas ao lado da cabine saíam roxos, com o mesmo shader da mod).
  Vale também para peça com matriz esticada, que o casamento recusa. Desenho com o material mas pivô longe: marca 31,
  aceita só dentro do corpo real de uma unidade na frente e atrás, com a largura normal (para-lamas da carreta mod
  ficaram sem marca, depois piscando). Material dividido entre carroceria e pneu conta (borda de borracha do
  para-lama); só de pneu (mais de 8× os desenhos de carroceria) não. As marcas pelo material vão para alvos
  próprios (`gMatPos`/`gMatDepth`): uma passada seguinte do mesmo pneu não apaga mais a marca de roda (banda do pneu
  preta no Ver peças). O composite prefere a peça da geometria; usa a do material onde não há outra ou ela está coberta.
  Material mais desenhado em rodas casadas que em carrocerias é de pneu: marca 32/33, tratada como roda (a banda do pneu
  que escapava do casamento por um quadro piscava preta; a borda de borracha do para-lama usa o mesmo material e, fora
  do círculo do pneu, vira carroceria).
- Ver peças também nas carretas: peça recusada em branco (roda: branco-azulado), peça coberta por algo mais perto em
  cinza; preto = nunca marcada. O diagnóstico conta, com o Ver peças ligado, como cada desenho junto de um cubo foi
  tomado (`dirt probe: roda`). Em 2026-12-04 as rodas das unidades 0–2 saíam roda quase sempre no casamento: o pisca dos
  pneus da carreta mod nasce depois (no composite). A memória de pivôs de roda, tentada antes, foi retirada.
- 2026-12-05 (vídeo do dono a pé, Ver peças): os pneus da carreta piscavam azul / preto / amarelo, nunca branco nem
  cinza: o composite não os recusava; o desenho é que saía sem marca (preto) ou como carroceria (amarelo). Era nos
  quadros em que a câmera ainda não travou: a posição que o jogo informa atrasa até ~1 m da desenhada quando a câmera
  segue o personagem, e os pivôs dos pneus caíam longe dos cubos. Agora o atraso do último quadro travado
  (`CAM_LAG`, aprendido em `on_present`) corrige a estimativa parado (andando, a fase aprendida já faz isso), e antes
  da trava o pneu alcança seu cubo a até 0,75 m (0,45 m travada).
- Sondas (`crates/plugin/src/dirt_trace.rs`, só com o Ver peças ligado), para achar a causa de um pisca pelo log:
  uma linha por segundo `sonda HH:MM:SS` (hora UTC, a mesma do nome dos vídeos do Windows) com: quadros e em quantos
  a câmera travou (em que desenho), erro da previsão de câmera e atraso do jogo, rodas e peças casadas por quadro e
  unidade (mín-máx) e quadros em que faltou parte delas, pneus não tomados por roda (pretos/amarelos, e se a câmera
  certa os acertaria ou se o pivô da própria peça é que está longe), como cada marca saiu (geometria, material, ou por
  que não), peças casadas sem marca, desenhos sem índice (nunca marcados), teto de leituras, e (consultas de oclusão)
  quantos pixels a marca cobriu do que a peça desenhou. E uma linha `sonda falha` por pneu perdido, com os valores
  dos testes. Para ler: casar a hora do vídeo (nome do arquivo + segundos) com a linha `sonda` daquele segundo.
- Primeira leitura das sondas (2026-12-05, vídeo 01:15): com a câmera travada nenhum pneu de verdade escapa do
  casamento (as "falhas" eram eixos e suspensão, pivô no meio, a 0,8–1,5 m dos cubos). O pisca vinha da marca: a peça
  casada desenhava e a marca (teste de profundidade IGUAL) saía com 0 pixels em 5–10% das rodas, cobrindo ~88% em
  média; o anel vermelho do pneu traseiro do cavalo era isso. Agora uma peça opaca (sem mistura) é marcada na própria
  superfície ou um fio à frente (MAIOR-OU-IGUAL / MENOR-OU-IGUAL conforme o jogo, com o rasterizador do jogo mais um
  viés de ~1e-4 da profundidade); vidro e o que mistura seguem com IGUAL. A sonda agora diz, por jeito que o jogo
  desenhou (teste, escrita, estêncil, mistura, viés), quantas marcas saíram vazias e a cobertura, e conta "piscas de
  1 quadro" (um quadro abaixo dos dois vizinhos), que não confunde com a câmera girando.
- Resultado (vídeo 01:35): rodas sólidas, sem anel vermelho; a sonda deu 0 marcas vazias e ~96% de cobertura nas
  peças opacas (o jogo as desenha com teste MAIOR, escrevendo profundidade, com estêncil). Mas o para-lama da carreta
  mod "sumia" girando a câmera: ele usa o mesmo material do pneu, que nesta sessão contou mais desenhos de roda e
  passou a valer roda; a parte do para-lama junto do pneu ficava azul. Agora um pixel de roda marcado só pelo
  material precisa estar no círculo do pneu (raio do SDK + 1 cm, não + 12 cm) e não além da face de fora do pneu
  (meia bitola de fora + 17 cm); fora disso é carroceria.
- Vídeo 01:57 (Ver peças, recorte): nos pneus o aro sai azul, mas a borracha do cavalo sai vermelha (sem marca) e a
  das carretas amarela (carroceria), parado, de alguns ângulos. A borracha não aparece entre as leituras perto dos
  cubos: suspeita de que é desenhada sem a sua própria matriz (instanciada, ou logo após o aro sem nova leitura do
  b0), e a marca herda a peça do desenho anterior. Sonda nova: "marcas por peca" (por unidade, roda/peça, própria ou
  herdada, instanciada) e leituras ignoradas (b0 fora do slot 0, curtas).

### Desenho instanciado marcado pelo material (2026-12-05)

As sondas "marcas por peca" mostraram desenhos instanciados (`DrawIndexedInstanced` com mais de uma instancia: x3, x4 pneus; x84, x200 objetos da carreta). Cada instancia se posiciona pelos proprios dados de instancia, nao pela matriz que o casamento leu em b0, entao marcar o desenho inteiro com a peca casada errava: a borracha dos pneus saia amarela (corpo da carreta) ou vermelha (sem marca) enquanto o aro ficava azul. Agora o gancho instanciado avisa `set_instanced_draw(instances > 1)` e `tag_current_draw_inner` ignora a peca casada nesses desenhos: eles vao pelo caminho do material (espaco de vista, o composto acha a unidade por pixel).

### Marca com profundidade propria e pneu pelo circulo (2026-12-05)

- A marca de uma peca opaca (passe reversed-Z) agora e desenhada contra um buffer de profundidade proprio das marcas (um para geometria, outro para material), limpo a cada quadro: vence a superficie marcada mais proxima, sem folga. O teste tolerante contra a profundidade do jogo (vies na direcao da camera) deixava uma peca desenhada depois, logo atras, tomar o lugar da da frente: manchas serrilhadas amarelas nos pneus do rodotrem e manchas azuis na carroceria, mudando ao girar a camera. O composto continua conferindo se a marca e o que o jogo mostra no fim (`rawD` contra a profundidade da marca).
- `onTyre(u, p)`: dentro do circulo de um pneu da unidade (cubos, raio e bitola do SDK), entre a face externa e o geminado interno. Pixel sem marca nesse lugar vira roda daquela unidade (Ver pecas: azul-claro), e um pixel marcado como carroceria nesse lugar vira roda. Resolve o anel vermelho no pneu do meio do cavalo (borracha de mod desenhada sem marca).
- Ajuste (mesmo dia, video 12:27): a borracha da ultima carreta alternava amarelo/azul quadro a quadro. Desenhada logo apos a peca de outra unidade, levava a marca dessa unidade, e `onTyre` so olhava a unidade da marca. Agora testa o circulo de todas as unidades (pela posicao de vista) e adota a unidade do pneu. Margem do circulo de 0.01 para 0.04 m. O log grava `dirt: unit N wheels: radius, half track, hub y, axles` quando muda, para conferir os circulos.
- Ajuste (video 12:52): `onTyre` aceita ate `w.y + 0.36` para fora (o cubo do SDK e o meio do par geminado; a face externa do pneu de fora, vista de tras, ficava amarela) e testa cada eixo pela sua propria altura de cubo (`gUnitAxleYA/B`, com o levantamento ao vivo do eixo, `wheel.lift.offset`), com 3 cm de folga de suspensao. Antes, uma altura media para todos os eixos deixava a borracha do pneu do meio do cavalo rosa/laranja.
- Ajuste (video 13:09): o mesmo pneu alternava entre "roda pelo desenho" (padrao no quadro da peca, girando) e "roda pelo circulo" (padrao no quadro do veiculo; e a limpeza da banda de rodagem, que usa `length(sp.yz)`, nao valia). Agora todo pixel de roda dentro de um circulo de pneu usa `tyreLocal`: posicao a partir do cubo do eixo (`tyreAxle`), girada pela rotacao do SDK (`wheel.rotation`, so cavalo e primeira carreta; 0 nas demais). Um padrao so, de qualquer fonte. No Ver pecas, o cinza (peca de carreta coberta) so aparece se o circulo do pneu nao tomar o pixel.
- Ajuste (video 13:24): a lateral do pneu piscava. Seus pixels ficavam na borda da faixa de largura de `tyreAxle` e trocavam entre o padrao do cubo e o da peca. Agora todo pixel de roda pega o padrao pelo cubo mais proximo visto de lado (`wheelAxle`, ate raio + 0.15 m, sem limite de largura). A faixa de `onTyre` (que decide se um pixel sem marca ou de carroceria e pneu) vai ate `w.y + 0.42`.
- Ajuste (video 13:45, dirigindo e camera externa): o padrao pelo cubo, girado pela rotacao do SDK e tirado do quadro da unidade, cintilava com a roda girando e a camera mexendo. Agora a roda usa um padrao que nao depende do angulo: `sp = (|lateral|, distancia ao cubo, 0)`. Pela peca do desenho (`pData`), ou pelo cubo mais proximo (`wheelAxle`/`tyreLocal`) quando veio do circulo ou do material. Anéis concentricos, iguais de qualquer fonte, parados numa roda girando.

### Cabine magenta andando (vídeo 2026-12-05 18:45)

Rodas estáveis andando. A cabine do cavalo saía magenta (marcada pelo material) em alguns quadros por segundo numa estrada
de terra. A sonda mostrou "pecas casadas por quadro: u0 74-135": umas 60 peças da cabine ficavam de fora juntas, com a
câmera travada e as rodas casadas, então câmera e pose estavam certas. O relatório de peças não casadas não mostrava o
motivo: as 40 vagas se enchiam com desenhos do espelho, cada um com sua chave de números. Duas mudanças:

- Memória de peças (`remember_piece` / `recall_piece` em `scene_capture.rs`). Cada peça de carroceria casada com a câmera
  travada fica guardada com sua unidade, seu pivô e seu giro dentro da unidade. Num quadro em que os testes a recusam, um
  desenho com o mesmo pivô (folga de 0,3 m de lado e de altura, 0,6 m no comprimento, pelo atraso do jogo) e o mesmo giro
  (~6°) de uma peça casada nos últimos 2 s é aquela peça. Assim ela segue marcada pela geometria, no mesmo padrão.
  Não renova a si mesma: só um casamento de verdade renova a lembrança.
- O relatório diz qual teste recusou a peça do cavalo: alinhamento, inclinação, cima, fora da caixa pelo giro da peça
  (com o pivô em passos de 0,5 m) ou personagem perto. Diz também quantas peças foram "lembradas". O teto de chaves
  passou de 40 para 120.

### Borda do paralama da carreta (vídeo 2026-12-05 19:16)

A cabine ficou verde o tempo todo: a memória de peças salvou ~3000 desenhos em 90 s ("lembrada" no relatório). O que
sobrou foi a borda preta dos paralamas do rodotrem, sem sujeira: eles são reconhecidos pelo material (magenta) e o
composto escolhe a unidade por pixel só até `halfX` = 0,95 m do meio, então a borda, sobre a face de fora do pneu,
era descartada. Agora, na altura das rodas (até o topo do pneu + 0,4 m), a largura vai até o meio do pneu de fora
+ 0,34 m (face de fora e a aba).

**Desfeito (teste do dono, 2026-12-05 ~17:05):** `onMudguard`, o teste único "fora do pneu", a marca própria para
desenhos com mistura de roda e o padrão de roda sempre pelo cubo pioraram. A textura vazou no asfalto com o caminhão
balançando (provável: um desenho com mistura casado como roda, como a poeira ou a sombra junto ao pneu, marcado na
profundidade própria). As rodas voltaram a piscar, e a aba e a faixa sob o paralama ficaram iguais. O código voltou ao
de ba09e17. Lição: a aba não foi entendida. Antes de outra tentativa é preciso saber, pelo log, que desenho é a aba
(shader, mistura, profundidade, casamento) e por que o composto a perde. Chutar mais uma regra não resolve.

### Piscada sob o paralama andando (pedido do dono, 2026-12-05 ~17:30)

Nos quadros do vídeo 19:50 (Ver peças), sob os paralamas apareciam e sumiam manchas azul-escuro (roda pelo desenho)
onde nos outros quadros havia azul-claro (pelo círculo) ou amarelo. São peças junto do cubo que não são pneu: suporte
do paralama, eixo, suspensão. O pivô delas fica a até 0,45 m do cubo, então num quadro passam no teste de roda e no
outro não. Cada classificação tem seu padrão de sujeira, e a troca pisca. A memória de peças agora guarda também
essas peças, com votos de roda e de carroceria (metade a cada 40, para contar só os últimos segundos). A peça fica com
o que foi mais vezes. Num quadro em que nada a casa, a lembrança devolve a unidade e a classificação. O pneu mesmo
(pivô a menos de 8 cm do cubo) não entra na memória: o casamento dele já é firme e ele gira.

### Piscada amarela na beirada de baixo do paralama (vídeo 2026-12-05 20:46)

Nos quadros com piscada, o pneu de trás estava azul-escuro (casado pelo desenho) e a beirada de baixo do paralama
ficava amarela. Nos outros quadros o pneu estava azul-claro e a beirada magenta. Causa: as marcas de geometria e de
material têm profundidades separadas. O pneu, marcado pela geometria, não é tapado pelo paralama, marcado pelo
material. No composto a geometria ganhava sempre que passava na folga (0,35% da profundidade), e o paralama fica
poucos centímetros na frente do pneu. A beirada virava "pixel do desenho do pneu fora do pneu", ou seja, carroceria
amarela. Agora, quando as duas marcas são vistas, ganha a que está mais na frente (a de material quando passa a de
geometria por mais de 2e-6 em Z invertido; um decalque IGUAL fica empatado e segue com a geometria).

## 7. Fase 3: texturas e desenho

Ordem combinada (o mais seguro primeiro):

1. **3.1 Texturas próprias com relevo** (feito, 2026-12-05). `crates/plugin/src/dirt_tex.rs` desenha quatro
   texturas que se repetem sem emenda (testado: a borda esquerda encontra a direita, a de cima a de baixo). São
   512 px, RGBA8, com todas as mips, cerca de 5,6 MB, geradas quando o efeito começa (o log diz
   `dirt: texturas proprias prontas em N ms`). Não usamos BC7: a ferramenta de compressão seria mais uma
   dependência, e o tamanho já está dentro da meta.
   - 0 poeira: cobertura larga, grão de areia, pintinhas, altura.
   - 1 barro: respingos de borda irregular com gotinhas em volta, rachadura de crosta seca, altura, anel de gota
     seca.
   - 2 escorrido: linhas que descem pela face, detalhe, altura, marca de gota seca.
   - 3 relevo: a inclinação da altura da poeira e da do barro.

   No composto (`dirtTri`, `streakTri` em `dirt_render.rs`) as texturas entram pelos três lados da peça, no
   referencial dela. Cada unidade fica num ponto diferente da textura, e a roda é mapeada pela largura e pelo raio.
   O nível de mip vem do tamanho do pixel na superfície (`meterPerPx`), não de derivada de tela, que salta na borda
   da peça. De longe a GPU lê a mip já média, e nada cintila.
   - As texturas substituem o grão, as pintinhas e os escorridos de ruído.
   - O ruído largo (`broadVar`) ficou para a repetição não aparecer.
   - O relevo clareia o alto da crosta, escurece a parte de baixo e as cavidades onde a camada é grossa.
   - As rachaduras aparecem no barro seco.
2. **3.2 Plano B de brilho:** onde há sujeira, tirar o reflexo da pintura usando a normal e o brilho do G-buffer
   (`SAVED_GBUF_NORMAL`/`SAVED_GBUF_SPEC`).
3. **3.3 Sujeira antes da luz:** estudar escrever no G-buffer.

### Pneu quase limpo no barro (vídeo 2026-12-06 01:29)

O dono reclamou que no barro o pneu quase não suja, e que na vida real ele fica com crosta de lama. Os quadros do
vídeo mostram lataria e aro sujos, mas o flanco do pneu quase preto.

**Causa:** o composto estimava a luz pelo brilho do próprio pixel (`shadowMatch`). Borracha preta parecia sombra, e
o barro sobre ela era escurecido até sumir. O mesmo valia para plástico escuro.

**Correção (3.2):** a luz passa a ser a cor do pixel dividida pela cor da peça antes da luz.
- A cor da peça vem do albedo do G-buffer, `SAVED_ALBEDO`, a mesma textura da lanterna, ligada em `t8`.
- `gWeather.z` diz se o albedo está ligado e se está em linear ou em sRGB.
- A luz é convertida para como apareceria num cinza médio, e o resto da conta segue igual.
- Sem albedo, ou num pixel onde nada foi escrito, vale a estimativa antiga.

Além disso, a roda recebe mais barro, proporcional ao nível de lama da unidade, concentrado nos respingos da
textura.

**Texturas sem travar:** criar as texturas levava ~1 s e travava o primeiro quadro (`texturas proprias prontas em
1062 ms`). Agora são criadas numa thread quando o plugin carrega (`dirt_tex::warm_up`), e o renderer só as envia à
GPU.

### Pneu sem lama com volume na chuva (fotos 2026-12-06 12:26)

Pedido do dono: chovendo, em estrada de terra, o pneu tem que ficar carregado de lama com volume, como na vida real.
As fotos mostram:
- pneus pretos;
- respingos pretos na cabine.

**Causas:**
1. **Barro molhado escuro demais.** O barro molhado era multiplicado por 0,37–0,63 e ainda por 0,68 da luz molhada,
   ficando com cerca de 1/4 da cor. Sobre borracha preta, sumia.
2. **Cobertura limitada.** A camada nunca passava de 86% de cobertura.
3. **Relevo fraco no pneu.**

**Correção:**
- Barro molhado a 0,54–0,78, e luz molhada a 0,80.
- Na roda, o barro soma mais quando a roda está molhada ou a estrada está molhada (`gWeather.y`).
- Cobertura até 98% onde a crosta é grossa.
- Relevo mais forte na roda.
- Brilho úmido no alto dos montinhos de barro.

### Cor da lama não segue a da estrada (dono, 2026-12-06)

**Causas:**
1. **Só o tom era copiado.** `tinted` pegava apenas o tom do chão (`take_hue`) e mantinha o brilho da paleta
   antiga. Na terra vermelha, isso dava um marrom escuro.
2. **Cor do chão iluminada.** A cor era lida da imagem final, já com sol e sombra.
3. **Cor nova lenta.** A lama nova entrava na cor só pela proporção da quantidade. Um caminhão já enlameado
   guardava por muito tempo a cor da estrada anterior.
4. **Fuligem cinza.** A fuligem cinza do asfalto molhado seguia misturada na cor.

**Correção:**
- O `GroundPS` lê o albedo do G-buffer no chão, quando ligado.
- `observe_ground` guarda tom e brilho; o brilho fica limitado a 0,10–0,60.
- `tinted` leva a cor da lama e da poeira até a cor da terra:
  - lama: o solo ×0,82;
  - poeira: um pouco mais clara e mais cinza.
- O que cai agora pesa 3× na cor, porque é a camada de cima.
- Na terra, a lama nova cobre a fuligem.

Teste novo: `mud_on_a_red_earth_road_takes_the_road_colour_not_a_dark_brown`.

### Espuma do sabão realista e escorrendo (dono, 2026-12-06)

Pedido: espuma realista e bonita, e que escorra como na vida real.

**Camada 4 nova em `dirt_tex.rs`:**
- R: bolhas em três tamanhos, em domo, com paredes finas escuras.
- G: grumos de espessura.
- B: filetes verticais.
- A: poros.

**No composto:**
- `foamTri` aplica as bolhas a 2,5 repetições por metro (bolhas de 2 a 11 mm).
- A espuma grossa fica opaca e a fina, um pouco translúcida, azulada.
- O alto das bolhas ganha um brilho úmido.

**Escorrer:**
- `foamAbove` lê a máscara da lavagem 30 cm acima.
- Onde há espuma acima e menos aqui, nas faces laterais, aparecem os filetes de `foamRuns`.
- Os filetes descem com o tempo (~6 cm/s) enquanto houver espuma acima para alimentá-los.
- Dentro da camada, os filetes engrossam a espuma, como se ela estivesse cedendo.

### Segunda rodada de fotos (dono, 2026-12-06 12:08–12:39)

**1. Sujeira cinza.**
- A cor do chão estava sendo lida certa (log: `ground colour 0.51 0.30 0.19`).
- Mas a cor final era a média das camadas, e a lama velha cinza e a fuligem pesavam igual à poeira nova.
- Agora as camadas entram na ordem em que estão no caminhão: fuligem, lama, poeira por cima (peso 1,6), sal.
- Na terra, a poeira também cobre a fuligem.

**2. Lateral menos suja em velocidade.**
- A câmera se afasta, a mip da textura vira a média dela, e a média entrava direto na conta de quanto sujar.
- Agora as pintinhas e escorridos entram em volta do valor de longe que o ruído antigo tinha (0,32).
- A textura só soma o desvio da média dela, e o relevo fica centrado na altura média.
- As médias são medidas pelo teste `dirt_tex::tests::means`.

**3. Sujeira brilhando na gaveta.**
- Em peça preta e brilhante, a razão cena/albedo disparava.
- Agora a luz fica limitada a 0,40, o equivalente a sol pleno no cinza.

**4. Pneu sem lama grudada.**
- Na roda, a textura é 1,7× maior: torrões, não pintinhas.
- O alto do torrão fica mais claro (até 1,18×) e o vão mais escuro (0,62×).
- A borda de cada torrão ganha sombra.

**5. Sabão parecendo pedrinhas e parado.**
- O dono mandou uma foto de referência.
- A camada 4 foi refeita a partir das características dela, sem copiar a imagem:
  - montes cremosos;
  - dedos que pingam da beirada de baixo de cada monte, com seção redonda, afinando e terminando em gota;
  - bolhas soltas com borda clara e meio translúcido.
- No composto, a quantidade de espuma baixa o limiar sobre a altura: os montes crescem e se juntam.
- A camada desce ~1 cm/s, e a luz de cima vem da diferença de altura 1,2 cm acima.
- Sob a espuma, o que escorre (os próprios montes e dedos, a ~5 cm/s) desce enquanto há espuma acima.
- Entre um e outro fica a película molhada com as bolhas.
- A prévia foi feita fora do jogo com `scratchpad/foam_preview.py`.

### Texturas de foto no lugar das desenhadas (dono, 2026-12-06 noite)

O dono achou as texturas desenhadas por fórmula "muito fake". Prévias fora do jogo (lataria verde, sem instalar) com
fotos reais aprovadas por ele para a lama; para a espuma, nenhuma biblioteca livre tem espuma escorrendo, e ele liberou
a imagem que ele mesmo gerou (espuma branca escorrendo em lataria verde) para ir no plugin.

- Fontes: Poly Haven `brown_mud_02` (deslocamento e cor) e `mud_cracked_dry_03` (deslocamento), CC0; a imagem de
  espuma do dono. `tools/sujeira/fazer_texturas.py` tira o verde da espuma (alfa), emenda as bordas para repetir na
  horizontal e grava `crates/plugin/assets/dirt/{foam,mud}.rgba` (512², RGBA8), que o plugin carrega no lugar das
  camadas 1 e 4 (`dirt_tex.rs`).
- Lama (camada 1): R respingos e torrões, G rachaduras da crosta, B altura (R e B nas médias de antes, 0,153 e 0,208,
  para o resto da composição não mudar), A a variação de cor da foto, que multiplica a cor da lama (média 0,5 = 1).
- Espuma (camada 4): R,G a placa (alfa, brilho; a faixa de cima da imagem espelhada para repetir para baixo, 31,6 cm),
  B,A a cortina de escorridos (57,7 cm, não repete). A imagem tem 60 cm de largura. Onde a máscara de lavagem tem
  espuma (≥ 0,10), a placa, descendo 4 mm/s; abaixo da borda, a cortina pendurada na borda, a distância medida subindo
  a máscara (passos de 5 cm e quatro meias); abaixo das raízes os escorridos continuam descendo (~7 mm/s, duas cópias
  meio período defasadas, truque de flow map).
- Próximo, se o dono aprovar no jogo: poeira com as imagens dele (a 1ª, véu fino, e a 3ª, poeira grossa; apagar os
  riscos retos em diagonal, que parecem arranhão).

Teste do dono (vídeos 2026-12-06 03:38 e 03:46) e correções:
- A placa de espuma subia enquanto os escorridos desciam: o sinal do deslize estava trocado (o `v` da imagem cresce
  para baixo). Corrigido. A placa feita da faixa de cima da imagem espelhada mostrava o espelho (desenho de
  caleidoscópio): trocada pela foto Foam001 (ambientCG, CC0), que repete sozinha, 45 cm, um pouco mais clara.
- Pneu sem barro: nessa sessão o G-buffer não foi achado (log: só `0:1920x1080` nos alvos), sem albedo; a luz do
  pixel voltou a ser o brilho da borracha preta e apagou o barro. Sem albedo, a roda supõe borracha (albedo ~0,035).
  Também sem albedo não houve cor do chão (nenhum `ground colour` no log): a poeira ficou na cor padrão. Falta achar
  por que o G-buffer não apareceu nessa sessão.
- Lama fraca: o tempo estava seco no começo (poeira 1,00) e na chuva a lama subiu 0,30 em 2 min. Lama na terra
  molhada 2,7x mais rápida (cascalho 0,008 → 0,022, terra 0,014 → 0,030, grama 0,012 → 0,020) e a poeira vira lama
  2,5x mais rápido.

#### Poeira das imagens do dono (2026-12-06)

O dono mandou 3 imagens de poeira sobre pintura verde (feitas por ele num gerador de imagens) e pediu para usar. A camada
0 (poeira) deixou de ser desenhada pelo código e virou figura (`assets/dirt/dust.rgba`, de `fazer_texturas.py`):
- R (a camada de pó): a imagem "Envelhecida com Poeira" — o quanto cada pixel está longe do verde na direção da cor
  do pó, com a variação da moldura inteira (mais pó nas bordas e no alto) tirada, porque quem decide onde o pó é
  grosso é o shader; a figura só dá as nuvens e as escorridas verticais;
- G (grão), B (pontinhos e torrões), A (altura): a imagem "Verde Escura com Lama e Poeira";
- a imagem "Metal Verde Desgastado" ficou de fora: tem riscos diagonais que não são de pó.
As médias ficaram iguais às da camada desenhada (0,502 / 0,502 / 0,094 / 0,369), então de longe nada muda. No shader
a figura passou a mandar no `coat` (0,90 em vez de 0,30; o ruído largo de 0,40 para 0,30).

#### Sonda da cor do chão (2026-12-06)

Na sessão de teste do dono a poeira ficou cinza na terra vermelha e o registro não teve nenhuma linha `dirt: ground
colour`. A albedo do G-buffer só é copiada com a lanterna ligada (`scene_capture.rs`), então de dia a leitura do chão usa
a cor da imagem; ela é pulada com `daylight < 0.55` e só conta amostras que passam em `soil_hue`. Para saber qual dos
três falha, `dirt.rs` escreve a cada 30 s `dirt sonda chao: luz .. albedo .. | escuro N sem ponto N leituras N | chao N
cor r g b | terra N`.

#### Teste do dono com a poeira nova e a espuma (2026-12-06 manhã)

- **Cor:** a sonda mostrou a cor do chão lida (0,65 0,41 0,29) duas vezes no primeiro minuto e depois nunca mais
  ("chao 0": os pontos à frente fora da vista ou fora do plano na estrada em subida). O caminhão já estava 100 % de
  lama de uma estrada de cascalho cinza (`dirt_state.txt`: 0,40 0,36 0,30) e a cor só mudava com sujeira nova, que
  com 100 % quase não entra. Correções: a cor do chão vale por 5 min (era 5 s); com o chão visto, a camada de cima
  renova a cor andando (~1,5 min); a estrada classificada como cascalho pega 0,85 da cor do chão (era 0,70); a poeira
  seca menos cinza (0,88·solo + 0,18·luz); dois pontos de leitura do lado dos eixos de trás; tolerância de
  profundidade 15 % (era 6 %); leituras com números absurdos descartadas.
- **Espuma:** o dono quer em tudo o jeito que ela escorre no chassi (a cortina da imagem dele), não a placa de foto
  ("textura estranha"). A placa agora é a própria cortina, repetindo para baixo, cada escorrido deslocado na vertical
  (cortes só nos vãos) para as pontas não formarem fileiras. E ela começa grossa e opaca e afina sozinha: a espuma
  da máscara cai de 255 até 110 em ~25 s (`WashGrid::age_foam`), e o shader passa de opaca (máscara cheia) para os
  escorridos (máscara baixa), descendo ~1 cm/s.
- **Espuma fresca** (dono: "a transição ficou excelente", mas fresca "muito brilhante ... tem que ficar mais
  opaco"): fresca ela cobre quase tudo (alfa 0,95–1, composição até 0,99 em vez de 0,91), fica fosca (brilho
  0,66–0,79 em vez de 0,86–0,98) e o desenho dos escorridos não aparece nela, só uma variação larga (`fbm3`).

#### Lama preta, chuva lavando demais, lama rala, carreta limpa (dono, 2026-12-06 12:43)

- A poeira passou a pegar a cor certa; a lama não. Numa simulação (lama 100 % cinza, chuva, cascalho, chão vermelho
  visto) a cor da lama vai para 0,46 0,28 0,18, então o preto vinha do shader: lama molhada multiplicada por
  0,54–0,78 e mais 0,80 da umidade. Agora 0,74–0,95 e 0,90. A sonda passa a mostrar a cor guardada do chão e as
  cores da sujeira do caminhão.
- Chuva com o caminhão parado deixa 85 % da lama (`RAIN_LEAVES_MUD_PARKED`; era 50 %), e 85 % do pó que ela tira
  vira lama (era 60 %). Andando no asfalto na chuva continua lavando como antes.
- Lama mais grossa: `mudAmt` x1,30 com uma base que o `coat` só varia (0,45 + 0,40·coat + 0,45·detalhe), e a
  crosta cobre até 0,95 da pintura (era 0,86).
- Carreta: os lados guardam 0,60 do gradiente antigo de altura (era 0,35), a caçamba alta sobre as rodas ficava
  quase limpa.

#### Saia lateral some andando, toletes no pneu, linha na quina, chuva tira o sabão (dono, 2026-12-06 13:00)

- **Saia lateral limpa andando, suja parando:** o "véu da nuvem de poeira" (`dustVeil`, ligado por
  `gSceneMeta.y` = poeira da estrada ativa ao andar em terra) deixava a sujeira na altura das rodas até 90 %
  transparente, e a pintura verde-oliva passava por nuvem de poeira. Desligado (fator 0).
- **Lama no pneu só pintada:** agora há toletes. A foto de lama é posta em volta do pneu (ângulo no próprio quadro
  da roda, 4 repetições por volta, e distância do cubo), os montes altos dela viram toletes sólidos, mais na
  beirada de fora do pneu (raio 0,42–0,54 m); entre eles só uma película fina. Topo do tolete claro, borda e
  borracha em volta na sombra.
- **Linha na quina da frente da cabine:** a regra do para-brisa (limpa acima de 1,55 m em faces de frente) pegava
  as quinas e trocava de regra com |n.z| > 0,55, uma linha. Agora só no meio da frente (|x| < ~0,9 m) e com
  transição suave pela direção da face.
- **Chuva tira o sabão:** chovendo, a espuma escorre e some em ~30 s e a sujeira por baixo sai até onde estava
  ensaboada, como o enxágue da lança (`WashGrid::age_foam`).

#### Cor some depois do 1º minuto; poeira brilhando na sombra (dono, 2026-12-06 13:10)

- A sonda nas duas sessões: leitura do chão só no primeiro minuto, depois 18 min com "chao 0"; passados 5 min a cor
  guardada caía e a sujeira voltava ao cinza do cascalho (`po 0,62 0,58 0,50`). Agora a cor vale 30 min (uma
  leitura nova substitui). O `GroundPS` devolve, quando nenhum ponto bate, o erro relativo de profundidade mais
  próximo (alfa = -1 - erro) ou -100 quando tudo era o caminhão; a sonda escreve "sem chao: so caminhao N erro de
  distancia 10%/mediana/90%" e, sem nenhum exato, aceita os quase (erro < 60 %) que passam no filtro de terra.
- Poeira brilhando do lado da sombra: o reflexo do céu na pintura, forte na sombra, aparecia através da poeira
  meio transparente. Poeira pesa 0,82 no alfa (era 0,72), a sujeira grossa cobre até 0,96 (era 0,86 para o pó), e o
  pó ficou um tom abaixo da cor do chão (0,72–0,98 em vez de 0,84–1,16).
- **Sombra do caminhão** (ideia do dono): os pontos ao lado das rodas e atrás ficam na sombra e, na média, deixavam
  a cor lida com metade do brilho (0,27 0,17 0,12 contra 0,57 0,33 0,20 no sol). Agora só contam as amostras com
  pelo menos 60 % do brilho da mais clara, e quando todas estão na sombra a cor guardada mantém o brilho já
  conhecido (só o tom conta).

## Pneu em lama e pedaço lavado (teste do dono, 2026-12-06)

- **Pneu "estranho"**: no pneu as texturas eram postas só pela distância ao cubo (`sp = (lado, raio, 0)`), o que
  desenhava anéis em volta do cubo e riscos no aro; os toletes, pela volta e pelo raio, viravam manchas lisas tipo
  camuflagem, escuras. Agora tudo vai plano na face do pneu, no próprio giro dele (`wheelFace`), os toletes com borda
  macia e luz de cima (o topo claro, a parte de baixo na sombra, medidos a 3,5 cm acima na face: `wheelUp`), e o
  filme entre eles um pouco mais grosso.
- **Pedaço lavado ficava limpo para sempre**: a máscara de lavagem só voltava a sujar quando o total do caminhão
  crescia, e num caminhão já em 100 % não cresce. `step_on` agora devolve o que a estrada jogou e é isso que suja de
  volta o pedaço lavado (na terra molhada, uns 30 s).

## Cor presa no vermelho (sonda, 2026-12-06)

- A sonda mostrou: depois do primeiro minuto, **chao 0** e "so caminhao" 500–1 200 por intervalo. Todos os pixels
  dos pontos de chão vinham marcados como peça do caminhão, e eram jogados fora. Agora um pixel marcado que está
  exatamente na distância do chão (±4 %) conta como chão: os pontos ficam a 1,2 m dos lados, e o caminhão está bem
  mais perto da câmera que isso.
- `soil_hue` recusava terra cinza (exigia saturação > 0,12 e vermelho 12 % acima do azul): na estrada cinza a cor
  nunca mudava. Agora o cinza vale; só cinza azulado ou esverdeado (céu, grama) fica de fora.

## Cor nova aos poucos, pneu mais suave (teste do dono, 2026-12-06)

- A cor trocava no caminhão inteiro de uma vez. Agora cada unidade tem a cor de baixo (`base_dust_rgb`,
  `base_mud_rgb`) e quanto a nova já cobriu (`cover`, uns 90 s a 80 km/h). No shader a nova aparece primeiro embaixo,
  perto das rodas e no spray, em manchas (`spreadField`), e vai tomando o resto. Quando cobre tudo, vira a de baixo.
- Pneu: menos contraste (torrões e filme quase da mesma cor, só luz e sombra), o aro com menos torrões, sem a largura
  no aro (fazia redemoinhos), metade das manchas da foto da lama.
- Lama dentro do farol: o vidro do farol não grava profundidade, então a sujeira cai nas peças de dentro. Não dá para
  separar com segurança sem saber onde fica o farol de cada caminhão; ficou como está.
- Lama molhada mais viva (Scania 143 na terra vermelha, 2026-12-06): a cor da lama molhada empurrada 20% para longe do cinza dela, em vez de só escurecer.
- Sonda do chão desligada (só o registro a cada 30 s; a leitura do chão continua): `GROUND_PROBE_LOG`.
- Banda do pneu da carreta suja no asfalto: o chão da unidade era o da roda mais suja, e o eixo suspenso (que não toca nada) guardava a terra. Agora vale o chão da maioria das rodas (`most_wheels_on`).
- Sujeira dentro da cabine (vista pelo vidro): a caixa de dentro da cabine (|x| < ~1 m, 1,45–2,75 m de altura, do eixo dianteiro −0,55 a +2,2 m) fica sem sujeira, menos o topo de um capô (143), um teto baixo e a parede de trás olhando para trás (`cabHollow`).
- Cabine por dentro, 2ª: a caixa vai até as paredes (|x| < ~1,2 m) e até 3,5 m; a parede virada para fora (normal para fora) e a frente do capô/para-brisa de bicudo (virada para a frente sobre o eixo) continuam sujando.
- Sujeira vista de dentro da cabine (câmera interna, cabeça para fora da janela): antes o passe inteiro era pulado com a câmera na cabine. Agora só a fumaça é (`DIRT_FROM_CAB`); a caixa de dentro da cabine começa 1,4 m à frente do eixo dianteiro, para o painel de um cara-chata.
- Câmera de dentro: desligada de novo (`DIRT_FROM_CAB = false`). No teste do dono, a sujeira caiu no painel, no volante e no espelho: o interior desenhado na câmera de dentro não cai na caixa da cabine.
- Cabeça para fora da janela: com a câmera de dentro mais de 1,22 m para o lado do meio do caminhão (`LEANING_OUT_X`), ela já está fora da cabine; aí a sujeira é desenhada como na câmera de fora. Dentro da cabine continua sem sujeira.
- Pingos na lataria ficavam muito depois da chuva: seguiam o molhado da estrada (os dois números do host são esse), que demora a secar. Agora só molham com o céu chovendo (`drops_rain`) e secam em ~45 s parado, ~15 s na estrada.
- Parte lavada voltando a sujar devagar demais (teste do dono, 143 na terra vermelha): com 1,4 por sujeira jogada, ~5 min de terra seca a 50 km/h, e parecia limpa quase até o fim. Agora `RESOIL` = 4,5: ~1,5 min na terra seca, menos de 1 min na lama; asfalto seco quase não joga nada e mantém limpo.
- Banda do pneu preta na terra (estrada de terra do Paraná): as vagas de roda que o veículo não tem valiam 0, o índice do `static` (asfalto), e as dez vagas vazias de um 6x2 venciam as seis rodas na terra em `most_wheels_on`. Agora a vaga vazia é `NO_WHEEL` e não conta, e zera ao trocar de caminhão ou de carreta.
- A sujeira que volta na parte lavada já segue o modo escolhido (Leve, Realista, Intenso, Teste): vem do que a estrada joga, já multiplicado pelo modo. Na terra seca a 50 km/h: ~3,5 min no Leve, ~1,5 min no Realista, ~40 s no Intenso, ~8 s no Teste.
- Sujeira brilhante demais (Scania 143 na chuva, 2026-12-06, "as texturas de sujeira tá muito brilhante"): a cor do chão é lida da imagem já com sol, e o desenho põe a luz de novo, então a lama saía ~1/3 mais clara que a estrada. Lama seca 0,80..1,21 → 0,64..0,94 da cor do chão; molhada 0,74..0,95 → 0,58..0,80 (e a cor 20% → 12% longe do cinza); brilho de molhado nos torrões 0,09 → 0,035 (pneu 0,16 → 0,06); a lama cobre mais o reflexo da pintura (0,86..0,96 → 0,92..0,985).
- Poeira em cima da carreta (2026-12-06, "só poeira, não lama ... em cima da carreta; quando chove sai"): o termo de cima (`topDust`) sumia acima de 3,2 m, e a lona fica mais alta. Agora `roofDust`: na carreta, tudo que é virado para cima ganha uma película de poeira (0,5 da poeira), em qualquer altura; a lama tirada dessas faces acima de ~3 m. A chuva tira como tira o resto (`raining`, no desenho, e a própria poeira em `dirt.rs`).
- Brilho mais forte no escuro, na sombra e na chuva (2026-12-06): a pintura molhada na sombra espelha o céu, e o desenho tomava esse reflexo por luz caindo nela. O teto da luz lida (0,40) cai com menos dia (até 55%) e na chuva (até 65%); a "luz extra" para faróis e lanterna (`effDay` até 1,05) só vale de noite; as gotas de chuva não se formam sobre a lama e a poeira (85% menos onde há sujeira).
- Ainda brilhando na sombra, o tanque mais (2026-12-06, prints do 143H): a luz era lida como o brilho da imagem sobre a cor da peça, e pintura e cromado na sombra refletem o céu. Agora: (1) o mais escuro entre o ponto e 4 vizinhos da mesma cor de peça (o reflexo faz faixas e pontos, a sombra é lisa); (2) na pintura com cor, a imagem separada em "cor da peça × luz" + "cinza" (o reflexo do céu quase não tem cor), por mínimos quadrados nos 3 canais, e só a luz conta.

## Peso das gotas na chuva (dono, 2026-12-24)

Visto de fora na chuva, com as gotas em Realista: 31 a 66 fps; com elas desligadas e a mesma chuva: 146 a 154. Dentro da
cabine nada disso roda. A placa de vídeo fica em ~50%: o limite é o processador. As gotas ligam o mesmo caminho da sujeira
(`has_visible_surface_fx`), então um caminhão sujo deve pesar igual no seco.

- Saber de quem é cada peça: 0,81 ms por quadro (1240 desenhos, no banco `the_drops_cost`), 0,50 sem os textos do Ver peças. Não é o
  grosso da queda (10 ms ou mais).
- Medido no jogo (15:01, `dirt cost:`; os valores daquela versão são por meio quadro): ler os blocos 15 a 30 ms por quadro, 1200 a
  2400 leituras de ~12 µs; desenhar cada peça de novo 0,2 a 0,6 ms; composição 0,04. O bloco (128 bytes) fica na memória da placa de vídeo.
- Correção: o bloco é lido no desenho (`before_draw`), por linhas inteiras (`read_block`, 2 idas à placa em vez de 8), e as malhas que por
  3 quadros foram do mundo só são relidas a cada ~24 quadros (`Meshes`). As do caminhão, sempre. Ver peças lê tudo, como antes.
- Medidor `dirt_cost.rs`, atrás da chave "Sujeira" do administrador: linha `dirt cost:` no `plugin.log` a cada 3 s.
- Teste do dono (15:22): 1000 a 1500 desenhos olhados por quadro viram 110 a 420 lidos, e o quadro com gotas cai de 11 a 19 (meio quadro no
  medidor antigo) para 8 a 17 ms inteiros; fps 70 a 140. Cada leitura ficou em ~22 µs (antes ~12): as que sobram são quase todas do caminhão e perto.
- **A causa, provada (teste das 15:36):** abrir, copiar e fechar o bloco custam 0,2 µs; as contas, 10 µs. A cada peça o mod perguntava duas vezes
  se havia sujeira (`has_visible_surface_fx`), e com o caminhão limpo isso varria as cinco grades de espuma inteiras (30 mil casas). A placa de
  vídeo não tinha culpa: o que está dito acima sobre a memória dela estava errado, e a leitura por linhas saiu.
- Correção: a pergunta é feita uma vez por quadro (`dirt::frame_begins`), e os desenhos leem a resposta (`shows_to_draws`, `foam_to_draws`).
  No teste de medida, com a sujeira ligada e o caminhão limpo: 11,42 ms → 0,55 ms por quadro, com as mesmas peças reconhecidas.
- Para as próximas: nada que varra as grades pode ser chamado por desenho.
- [ ] Ensaboar e enxaguar com as gotas ligadas: a espuma aparece e some como antes.
- [ ] Chave Sujeira ligada, chuva, câmera 2 por 20 s com as gotas ligadas: fps e `dirt cost:` contra os de cima.
- [ ] Gotas e sujeira iguais às de antes, sem piscar: parado, andando, girando a câmera, a pé, em todas as peças e rodas.
- [ ] Engatar outra carreta: ela pega as gotas em seguida.
- [ ] Lanterna e luz de teto como antes.

## Carreta de mod com a caçamba limpa (25/12/2026) — novo, falta ver no jogo

- O que o dono viu: numa caçamba de mod protegido, com "Ver peças", chassi e rodas coloridos e a caçamba sem cor nenhuma.
- O mod reconhece cada peça pelo desenho dela; a caçamba não foi reconhecida. O motivo ainda não é conhecido, nem por que antes pegava.
- Agora o que fica dentro do corpo da carreta (até 1,33 m para cada lado, de 0,80 ou 1,30 m a 4,40 m do chão, até a traseira medida)
  conta como carreta mesmo sem ser reconhecido (`dirt_render.rs`, `CompPS`; traseira em `real_rear`, `brake_smoke/mod.rs`).
- Com a chave Sujeira ligada, o registro diz também as peças de carreta não reconhecidas (`u1`, `u2`…; `u0` é o caminhão).
- Teste: `per_piece_dirt_stains_tagged_truck_only_and_never_curb_on_warp` (corpo sujo, o que está ao lado e atrás limpo).
- [ ] A caçamba do mod suja por inteiro, dos lados, na frente e atrás?
- [ ] Nada fora da carreta fica sujo: rampa, parede de doca, pessoa ou carro encostado?

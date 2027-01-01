# Transições de animação e pés deslizando: diagnóstico e plano (2026-11-06)

Resposta à etapa 1 do pedido do dono (`prompt_transicoes_animacoes_ets2_ats.pdf`). Tudo aqui foi conferido no
código e medido no Blender; o que não foi confirmado está marcado como hipótese.

## 1. Como funciona hoje

**Carregar e escolher a animação.** Cada animação é um `mover_model` no mod
(`def/world/mover.westplay_player.sii`, gerado por `crates/setup/src/own_character.rs`): um modelo (`.pmd/.pmg`) e
**uma** animação (`anim/<nome>.pma`). O plugin cria uma "pessoa do jogo" para cada uma (9 por personagem), todas
posicionadas a cada quadro. **Só uma é desenhada** (`DRAWN`, `crates/plugin/src/character/person.rs`).

**Movimento.** Quem anda é a cápsula de física da câmera de andar do jogo. O plugin só lê a velocidade dela e
limita a velocidade (`limit_speed`): **1,6 m/s andando, 3,2 correndo, 0,9 agachado**, iguais para todos
(`crates/plugin/src/character.rs`). O corpo vira para onde a cápsula foi, a 10 rad/s (`TURN_SPEED`).

**Troca de animação.** É **instantânea**: a pessoa desenhada passa a ser outra (`place`, o `role`). A de antes
fica 2 quadros a mais para não piscar (`DRAWN_BEFORE`). Cada pessoa tem o **próprio relógio**: o do parado anda
sempre, o do andar só anda andando, o da corrida anda sempre.

**Esqueleto e arquivos.** Um esqueleto por personagem (`xx_player.pis`), o mesmo para o corpo sem cabeça e o com
celular (a marca de 8 bytes no `.pmg`/`.pma` igual). Fonte: `.pim/.pis/.pia/.pit` (SCS Blender Tools); jogo:
`.pmd/.pmg/.pma/.dds` (o conversor da SCS).

**O que o motor permite, confirmado:**
- tocar uma animação por pessoa, em laço, e **andar o relógio dela quanto quisermos a cada quadro** (é assim que
  o pulo e o agachar começam no quadro certo e esperam);
- portanto, **a velocidade de cada animação pode ser ajustada**, quadro a quadro (o relógio anda `segundos × fator`).

**O que não foi encontrado (não existe no caminho que usamos):** misturar duas animações na mesma pessoa
(*blend*), interpolar entre elas, ou deixar uma pessoa meio transparente para fazer um *crossfade*. O jogo tem os
pedestres dele, mas não achamos como ele mistura animações, nem se mistura. **Toda transição precisa ser uma
animação pronta, feita no Blender.**

## 2. A causa da troca brusca para o parado

Soltando o W, o andar some e aparece o parado **na pose em que o relógio dele estiver**, que não tem relação com
a pose do andar naquele momento: os braços pulam do meio do passo para o lado do corpo. Na mulher e no tatuado,
o "parar" (o fim do *Female Stop Walking*) melhora um pouco, mas também começa sempre do mesmo quadro (31),
qualquer que seja o passo em que você soltou. Por isso ainda dá um tranco no começo, e outro pequeno no fim (o
quadril sobe 2 cm até o parado). Da corrida para o andar acontece o mesmo: os dois relógios não estão sincronizados.

## 3. Pés deslizando: medido

As animações são todas *in place* (o quadril não sai do lugar: o conferidor mede). Então, para os pés não
escorregarem, a cápsula tem de andar na **mesma velocidade em que o pé apoiado vai para trás** na animação.
Medido no Blender (a velocidade do pé no chão, mediana dos quadros de apoio):

| Personagem | Animação | Pé no chão (m/s) | Cápsula hoje (m/s) | Diferença |
|---|---|---|---|---|
| Mulher | andar | 1,49 | 1,6 | o corpo 7% mais rápido que os pés |
| Mulher | correr | 3,27 | 3,2 | certo |
| Mulher | andar com celular | **1,10** | 1,6 | **o corpo 45% mais rápido: escorrega** |
| Tatuado | andar (o do primeiro homem) | 1,52 | 1,6 | 5% |
| Tatuado | correr (o do primeiro homem) | ~4,2 | 3,2 | **os pés 30% mais rápidos: "patina no gelo"** |
| Tatuado | andar com celular | 1,08 | 1,6 | **45%** |
| (primeiro homem) | andar / correr | 1,73 / 4,49 | 1,6 / 3,2 | 8% / 40% |

O parado é estável (o pé fica parado: 0 m/s). Agachado não há animação de andar agachado: andando a 0,9 m/s, a
pose fica parada e desliza (é o que existe hoje, não é defeito de sincronia). Ao parar ou arrancar a cápsula
acelera e freia, mas a animação anda sempre na velocidade cheia: nesse meio segundo os pés escorregam.

**Curvas:** o corpo vira para onde a cápsula vai, rápido (10 rad/s), sem animação de virar. Numa curva fechada
parada (só virando) os pés giram no lugar. É uma hipótese, não medida no jogo, que isso pareça "patinar de lado".

## 4. A solução, dentro do que o motor deixa

**Pés (etapa 3), no plugin, sem mudar animação nenhuma:**
1. Cada perfil ganha a velocidade natural de cada passo (a tabela acima), e o limite da cápsula passa a ser
   ela. Para a mulher, o andar com celular passa para 1,1 m/s. Para o tatuado, a corrida passa de 3,2 para
   perto da natural, até um teto que o dono aprovar.
2. A animação de andar ou correr passa a tocar na **velocidade real da cápsula** (fator = velocidade ÷ natural,
   entre 0,6 e 1,3). Assim, arrancando e freando, os passos acompanham e os pés não escorregam.

**Transições (etapas 2 e 4), animações novas geradas no Blender a partir das que já existem:**
- **Andar → parado:** 4 animações curtas (~0,5 s), cada uma começando num quarto do ciclo do andar e terminando
  exatamente no primeiro quadro do parado. Elas são feitas misturando, quadro a quadro, o andar (continuando do
  ponto onde parou) com o parado, com o pé no chão. Ao soltar o W, o plugin espera o próximo quarto do ciclo
  (no máximo 0,26 s, em média 0,13 s), toca a transição dele e começa o parado **do quadro 1**. Assim nenhuma
  troca tem pose diferente. Se você andar de novo no meio, o andar volta no ponto do ciclo em que a transição
  começou mais o tempo que passou (sem recomeçar o passo).
- **Correr → parado:** o mesmo, com a corrida.
- **Andar ↔ correr:** sem animação nova: os dois relógios passam a andar juntos, na mesma fração do ciclo (os
  dois têm 2 passos por ciclo). A troca cai no mesmo pé.
- **Parado → andar:** o andar começa do quadro em que o pé de trás vai sair do chão, em vez de onde o relógio
  estiver.
- O pulo (subir, cair, pousar, voltar a andar) já é assim, com tempos medidos.

Custo: 8 animações a mais por personagem (4 do andar, 4 da corrida), mais as 8 do corpo sem cabeça. São mais 16
pessoas posicionadas a cada quadro, mas só uma é desenhada. Isso **precisa ser medido** no notebook (RTX 2050) antes de
seguir para a corrida: o protótipo começa só com o andar → parado.

## 5. Arquivos que vão mudar

- `tools/personagem/transicao_parar.py` (novo): gera a transição (`settle`, 8 pedaços de 0,3 s a partir da pose do andar congelada) a partir de `andar` e `parado`. A 1ª versão (4 transições em que o andar continuava) deixou o personagem dando passos parado.
- `crates/setup/src/own_character.rs`: os nomes novos (`w2i0`…`w2i3`, depois `r2i0`…`r2i3`).
- `crates/plugin/src/character/person.rs`: o perfil com as velocidades naturais e as transições; a escolha do
  quarto do ciclo; o parado do quadro 1; a velocidade da animação pela da cápsula.
- `crates/plugin/src/character.rs`: o limite de velocidade por perfil e por passo.
- Cópias de segurança: `.antes-transicao` nos arquivos instalados, e a cena `_animada` copiada antes.

## 6. Como testar (cada etapa)

- Etapa 2: andando, soltar o W em vários momentos do passo, olhando os braços: a parada é contínua, sem tranco?
  Apertar W de novo no meio da parada. Subir e descer do caminhão.
- Etapa 3: andar e correr retos olhando os pés no chão (3ª pessoa, de lado); arrancar e frear; andar com o
  celular; fazer curvas.
- O log do plugin mostra cada troca (`shown ...`). Os números ficam no `TESTES.md`.

---

# 7. Revisão técnica do plano (2026-11-06, pedida pelo dono)

Pedido: questionar o plano acima antes de autorizar o resto. Nesta revisão **nada foi implementado**. Tudo o que
segue foi conferido no código (`crates/plugin/src/character.rs`, `character/person.rs`) ou medido no Blender nas
cenas da mulher (`mulher_animada.blend`) e do tatuado (`tatuado_animado.blend`).

**Antes de tudo, uma correção de rota.** A etapa 2 já foi implementada duas vezes antes desta revisão:
- **1ª versão (19:15):** as 4 transições em que o andar continuava, esperando o próximo quarto do ciclo. No teste
  do dono ficou **pior**: "faz duas, três animações já parado, como se escorregasse". Até ~0,9 s de passos com o
  corpo parado (0,15 s de confirmação + até 0,26 s de espera + 0,5 s de transição).
- **2ª versão (19:25, instalada, ainda não testada):** uma animação `settle` com 8 pedaços de 0,3 s, cada um da
  pose do andar **congelada** até o primeiro quadro do parado, tocada na hora.

Por isso as seções 4 e 5 acima descrevem a 1ª versão, já descartada. Esta revisão avalia o plano original, a 2ª
versão e o que falta.

## 7.1 Sincronizar a animação com a velocidade real da cápsula

**Como a velocidade é lida hoje:** pela diferença de posição da cápsula entre dois quadros (`went`,
`character.rs:1175`), sem filtro. Nos quadros em que a física do jogo não roda, o deslocamento é zero. É por isso
que já existe a confirmação de 0,08 s para "andando" e 0,15 s para "parado" (`MOVING_AFTER`, `STILL_AFTER`).

**Usar essa velocidade como relógio da animação (fator = velocidade ÷ velocidade natural) é o caminho certo para
os pés não escorregarem**, porque o motor deixa andar o relógio de cada pessoa quanto quisermos. Mas, do jeito que
estava no plano, tem problemas:

1. **A velocidade crua oscila.** Um quadro sem física dá fator 0, e o próximo dá o dobro: as pernas "tremem".
   É preciso **filtrar** a velocidade (média dos últimos ~0,1–0,15 s) antes de usar como fator.
2. **Desacelerando, as pernas quase congelam.** Com a cápsula a 0,3 m/s e a velocidade natural de 1,5 m/s, o
   fator dá 0,2: uma pose quase parada, como a "estátua" de antes. Precisa de um **piso** (≈0,5). Abaixo dele, o
   personagem já deve estar entrando no parado (a transição), não andando devagar.
3. **Acelerando, o contrário:** nos primeiros décimos de segundo o fator é baixo e o primeiro passo sai "em câmera
   lenta". Isso é aceitável e até natural, mas **precisa ser medido**: não sabemos quanto tempo a câmera de andar
   do jogo leva para chegar a 1,6 m/s. Antes de mexer, registrar no log a velocidade quadro a quadro ao apertar e
   ao soltar o W.
4. **Um teto também é preciso (≈1,3).** Com o celular, a mulher anda a 1,6 m/s, mas a animação foi feita para
   1,1: o fator daria 1,45, passos apressados e artificiais. **Para essa animação o certo é limitar a cápsula a
   1,1 m/s com o celular aberto**, e não acelerar as pernas.
5. **Cada animação de cada personagem tem a sua velocidade natural**, e as medidas atuais não são todas
   confiáveis:
   - a mulher andando (1,49), correndo (3,27) e andando com o celular (1,10): boas, com 11 a 99 amostras;
   - a corrida do tatuado: **~4,2 m/s com só 2 amostras**. Não serve: é preciso medir de outro jeito, pelo
     comprimento do passo (a distância entre os pés em cada pisada × passos por segundo) e conferir com a
     velocidade do pé apoiado.

   A corrida do tatuado (a do primeiro homem) é longa: ~4,2 m/s, contra 3,2 m/s da cápsula. Ou se aceita fator
   ~0,75 (as pernas visivelmente lentas), ou se sobe a corrida dele para ~3,8 m/s (fator ~0,9), ou se troca a
   animação por uma corrida mais curta. **É uma decisão do dono**, não técnica.

**Mudança de direção:** o corpo vira 10 rad/s para onde a cápsula vai (`TURN_SPEED`), e a velocidade usada é o
módulo, então virar não muda o fator. Em curva aberta não há problema. Virando muito (para trás com o S, ou um
"L" fechado), o corpo gira ~180° em ~0,3 s com os pés no ritmo da caminhada: um giro "patinado" curto. Não há
animação de virar. Isso só se resolve com animações de giro do Mixamo (*Left/Right Turn*), e fica para depois.

**Os passos (som) acompanham sozinhos**, porque usam o mesmo relógio (`Body::steps`).

## 7.2 Andar → parado (o que foi testado e o que deve ficar)

| Pergunta | Conclusão |
|---|---|
| 4 transições, cada uma começando num quarto do ciclo, bastam? | **Não.** Esperar o próximo quarto dá até 0,26 s de passos com o corpo já parado, e a 1ª versão provou que isso aparece. Com **8 pedaços tocados na hora** (2ª versão), a pose do andar e o começo do pedaço ficam a no máximo 1/16 do ciclo (~0,06 s de movimento). Não há espera. |
| A transição de ~0,5 s é adequada? | **Não, se o andar continuar dentro dela** (foi o erro da 1ª versão). Com a pose congelada, **0,3 s** fecha os pés sem passo a mais. Pode até ser curto demais para um passo natural: só o teste dirá. É um número fácil de mudar. |
| Como garantir que o fim é igual ao 1º quadro do parado? | No Blender, o último quadro de cada pedaço é **o próprio quadro 1 do parado** (a mistura com peso 1). O "pé no chão" depois desloca o quadril em milímetros nesse quadro, porque o parado já tem o pé no chão. No plugin, o relógio do parado é levado ao 0 no mesmo quadro em que a transição acaba (`stand_by`). Garantido por construção, **mas falta conferir no jogo** (a 2ª versão ainda não foi testada). |
| Voltar a andar no meio da transição | O andar volta da fase em que estava ao soltar o W. O corpo, porém, já foi um pouco em direção ao parado (até 0,3 s de mistura), então pode haver um pequeno salto de volta. É menor que o salto original e **aceitável no 1º protótipo**. A solução completa seria tocar o pedaço "de trás para frente", mas o relógio do motor só anda para frente (`update(instance, seconds)` com `seconds ≥ 0`). |

**O que a 2ª versão ainda não resolve:** os 0,15 s de confirmação de parada (`STILL_AFTER`). Neles o andar continua
na velocidade cheia com a cápsula freando, e os pés escorregam um pouco. A sincronia da 7.1 resolve isso junto: as
pernas desaceleram com a cápsula.

**Os pés durante a transição:** misturar rotações move os dois pés ao mesmo tempo. O pé que estava apoiado
desliza até a posição do parado (até ~15–30 cm em 0,3 s, conforme o pedaço). O "pé no chão" só corrige a altura,
não o deslizar no chão. Para um pé ficar fixo de verdade seria preciso IK no Blender (prender o pé de apoio e
deixar o outro fazer o passo). É mais trabalho; vale **só se o teste da 2ª versão mostrar o pé deslizando**.

## 7.3 Andar ↔ correr

**A ideia do plano ("os relógios na mesma fração do ciclo") está errada para o tatuado.** Medido no Blender
(pisada = o pé chega ao ponto mais baixo):

| | Andar: pisadas (fração do ciclo) | Correr: pisadas | Diferença |
|---|---|---|---|
| Mulher | esquerdo 0,28, direito 0,79 | esquerdo 0,33, direito 0,86 | +0,06 (mesma ordem: dá certo) |
| Tatuado (as do primeiro homem) | direito 0,03, esquerdo 0,55 | esquerdo 0,38, direito 0,86 | **+0,83** (na mesma fração, cairia o **pé trocado**) |

Portanto a troca precisa de **um deslocamento de fase por personagem** (correr = andar + d), medido no Blender e
guardado no perfil. Mesmo assim, as poses no mesmo pé não são iguais (a corrida é mais aberta e o tronco mais
inclinado), então sobra um pequeno salto de pose. Ainda assim é bem menor que hoje, porque hoje o relógio da
corrida anda sozinho e a troca cai em qualquer ponto.

**Atenção:** os tempos de passo do som do tatuado (`MAN_WALK.steps = [0,31; 0,84]`, ou 0,30 e 0,81 do ciclo) **não
batem** com a pisada medida agora (0,03 e 0,55). Foram medidos por métodos diferentes (a ponta do pé tocando o
chão, contra o tornozelo no ponto mais baixo). Antes de usar as fases, **é preciso conferir visualmente** qual das
duas medidas está certa. Se for a nova, o som do passo do tatuado está fora do tempo hoje.

## 7.4 Desempenho: quantas pessoas, e quanto custam

**O que acontece com cada pessoa a cada quadro (`place_one`):** o `set_world` do jogo (mover o nó) e o `update`
da instância (andar a animação), **mesmo escondida e mesmo com 0 segundos**. O desenho é que é limitado: o gancho
(`gather`) desenha só a pessoa mostrada, mais a de antes por 2 quadros. Então:
- **placa de vídeo:** escondidas não custam (não são desenhadas);
- **processador:** cada pessoa custa um `set_world` e um `update` por quadro, e **isso não foi medido**;
- **memória:** o modelo e as animações são carregados uma vez por arquivo, e cada pessoa guarda a própria pose
  (41 ossos) e o próprio estado. Deve ser pouco, mas também não foi medido.

**Quantas são hoje:** por personagem ativo, 10 (parado, andar, correr, pulo, pulo correndo, agachar, parar,
celular, celular andando e a transição `settle`). As "16 a mais" do plano original eram da 1ª versão; a 2ª pôs só
**1**. Em 1ª pessoa é o mesmo número, com o corpo sem cabeça (é um `Body` por vez, não os dois).

**Dá para reduzir sem perder nada:**
1. **Atualizar só quem é desenhado.** Cada pessoa guarda o tempo que deixou de andar (o relógio "devido"). Ao ser
   mostrada, recebe o `set_world` e o `update` com esse tempo acumulado antes de ser desenhada. O custo por quadro
   cai de 10 pessoas para 1–2, seja qual for o total. **Risco:** a piscada de antes era o primeiro quadro da pessoa
   trocada sendo desenhado errado. Com instâncias "frias" esse risco aumenta, e precisa de teste (a sobreposição
   de 2 quadros deve cobrir).
2. **Juntar animações curtas numa só, como foi feito com o `settle`:** o parar, o pulo e o pulo correndo
   poderiam ser uma pessoa só, tocada por trechos. Isso tira 2–3 pessoas.
3. **Criar só na hora que precisa:** não convém. Criar uma pessoa leva tempo (o modelo precisa estar pronto), e o
   primeiro quadro sairia errado ou atrasado.

**Como medir (antes de decidir):**
- **No plugin:** cronometrar `person::place` (QueryPerformanceCounter) e escrever no log, a cada 10 s, a média e
  o pior quadro em microssegundos. Isso dá o custo direto das pessoas.
- **No jogo:** a pé, parado no mesmo lugar e na mesma hora, 1 minuto com as 10 pessoas e 1 minuto com só andar e
  parado (por uma chave de teste no plugin). Comparar os fps do app (`performance` no `app.log`) e a placa
  (nvidia-smi). Fazer depois que o notebook esfriar: ele baixa a frequência sozinho a 87 °C, e isso estraga a
  comparação.

## 7.5 Casos que o plano não tratava

| Caso | O que acontece | O que fazer |
|---|---|---|
| Apertar e soltar o W rápido (menos de 0,15 s) | A confirmação ignora: continua andando. | Nada. |
| Parar e voltar a andar logo | Transição cortada; o andar volta da fase de onde saiu, com um pequeno salto (7.2). | Aceitável no protótipo. |
| Correr e parar | A transição só vale para o andar. Da corrida continua o "parar" antigo, com o salto de pose antigo. | Etapa 4: um `settle` da corrida, do mesmo jeito. |
| Shift (correr) durante a transição | Mover de novo corta a transição e mostra a corrida, com o relógio dela onde estiver: salto. | Resolvido junto com a 7.3 (a fase da corrida tirada da do andar). |
| Agachado andando | Não há animação de andar agachado: a pose de agachado desliza a 0,9 m/s. Não é a transição. | Uma animação "Crouch Walk" do Mixamo, se o dono quiser. |
| Pulo ou celular durante a transição | Cancelam a transição (já tratado). | Nada. |
| Entrar e sair do caminhão | O `Body` inteiro é solto ao subir (`hide`) e criado de novo ao descer. A transição não sobrevive à troca. | Nada; testar mesmo assim. |
| Mudar de personagem | Cada personagem tem o próprio `settle` e as próprias medidas (o tatuado é diferente da mulher). | Fases e velocidades sempre por perfil. |
| Modelo, animação e cápsula | O modelo é colocado no pé da cápsula a cada quadro (`on_feet`). A animação é *in place*. A cápsula manda na posição. Não há como o modelo "andar mais" que a cápsula, só as pernas. | É exatamente por isso que a sincronia (7.1) é o que resolve o escorregar. |

## 7.6 As transições no Blender

- **O rig:** as transições usam os mesmos ossos e o mesmo esqueleto do personagem: a marca do esqueleto (8 bytes)
  é igual em todos os arquivos, conferida a cada exportação. Rotação por quaternion (slerp, pelo caminho mais
  curto) e posição linear: é a forma correta de misturar poses.
- **A continuidade:** o primeiro quadro de cada pedaço é a pose exata do andar naquele oitavo do ciclo (avaliada
  nas curvas, inclusive entre quadros), e o último é o quadro 1 do parado. A suavização (*smoothstep*) começa e
  termina sem tranco.
- **Os pontos escolhidos:** com 8 pedaços a cada 1/8 do ciclo, o pedaço mais perto está sempre a 1/16 ou menos.
  Não precisa coincidir com uma pisada, porque a pose é congelada no ponto exato. Escolher só as pisadas (2 por
  ciclo) forçaria esperar, e foi isso que deu errado.
- **Os pés:** a altura é garantida, com o pé mais baixo no chão em todos os quadros. O deslize horizontal durante
  a mistura não é (7.2). A forma de conferir é renderizar cada pedaço de lado com uma grade no chão, ou medir
  quanto o pé apoiado anda em cada pedaço, pelo mesmo cálculo da velocidade do pé.

## 7.7 Proposta revisada

**Pode ficar:**
- o diagnóstico (seções 1 a 3): o motor não mistura animações; transição só como animação pronta; relógio
  controlável por pessoa;
- a 2ª versão da transição andar → parado (pose congelada, 8 pedaços, uma pessoa só), **se passar no teste do
  dono**;
- a sincronia pela velocidade da cápsula, **com as mudanças abaixo**.

**Precisa mudar:**
1. A sincronia: velocidade **filtrada**, fator com **piso (~0,5) e teto (~1,3)**, e velocidade natural **por
   animação e por personagem**. Com o celular, limitar a cápsula a 1,1 m/s em vez de acelerar as pernas.
2. Andar ↔ correr: **deslocamento de fase por personagem** (+0,06 a mulher, +0,83 o tatuado), depois de conferir
   as pisadas visualmente.
3. Medir a corrida do tatuado de novo (pelo comprimento do passo), e o dono decidir entre pernas mais lentas,
   correr mais rápido ou outra animação.
4. O desempenho medido antes de pôr mais pessoas, e "atualizar só quem é desenhado" como a forma de crescer sem
   custo.

**Riscos:**
- a pose congelada em 0,3 s pode parecer "robótica": é só o teste que diz;
- o pé apoiado desliza durante a transição (sem IK);
- as duas medidas de pisada do tatuado discordam (som e fase podem estar errados);
- a aceleração da câmera de andar não foi medida;
- atualizar só quem é desenhado pode trazer a piscada de volta.

**Mais simples ou mais eficiente?** A transição como pedaços numa só animação é a forma mais barata possível
dentro do motor: uma pessoa e uma animação por personagem. Para os pés, não há nada mais simples que a sincronia
de velocidade, porque o motor não tem *root motion* nem IK em tempo real que possamos usar. A única "solução mais
simples" seria aceitar o escorregar, que é o problema a resolver.

**Testes pequenos, um por vez (cada um com a chave para voltar):**

| # | Teste | Mexe em | Como saber se passou |
|---|---|---|---|
| A | A 2ª versão do andar → parado, que já está instalada | nada novo | O dono: para sem passo a mais e sem pulo de pose? |
| B | Medir: a velocidade da cápsula quadro a quadro (apertar e soltar o W) e o custo de `place` | só logs no plugin | Números no `plugin.log` |
| C | Celular: cápsula a 1,1 m/s com o celular aberto | um limite no perfil | Os pés não escorregam andando com o celular |
| D | Sincronia só do andar (fator filtrado, piso e teto) | relógio do andar | Pés parados no chão andando, arrancando e freando |
| E | A mesma sincronia na corrida, com a decisão da 7.1 | relógio da corrida | Igual, correndo |
| F | Andar ↔ correr com a fase por personagem | relógio da corrida na troca | A troca cai no mesmo pé, sem salto |
| G | Correr → parado (um `settle` da corrida) | animação nova + plugin | Igual ao A, correndo |
| H | Atualizar só quem é desenhado (se B mostrar custo) | `place` | O custo cai e não volta a piscar |

**Primeiro protótipo recomendado:** **A** (é só o dono testar o que já está instalado), junto com **B** (só logs,
sem mudar nenhum comportamento). Depois, **C**: é o caso mais grave medido (o corpo 45% mais rápido que os pés
com o celular), e a mudança é a menor de todas (um número). Com os números de B, a **D** fica com piso e teto
decididos por medida, não por palpite.

## 7.8 Resultado do teste B (2026-11-06, 19:44–19:47, ETS2, a mulher)

Os registros `measure:` do `plugin.log` (`crates/plugin/src/character/meter.rs`), a pé, com a mulher. O tatuado não
entrou neste teste. Foram 28 paradas, ~25 arrancadas e 2.776 quadros andando.

**1. O custo das pessoas é desprezível.** 10 pessoas criadas: **23 µs por quadro em média** (0,14% de um quadro
de 16,7 ms), pior quadro entre 50 e 317 µs, estável em 21 janelas de 10 s. **O teste H (atualizar só quem é
desenhado) não é necessário.** Dá para ter mais pessoas, desde que se continue medindo.

**2. A cápsula anda mais rápido que o limite.** A física diz 1,6 m/s, que é o nosso limite (`WALK_SPEED`), mas a
posição avança **~2,15 m/s** (2,1–2,2 em 1.564 quadros). Correndo, a física diz 3,2 e a posição avança **~3,78**.
A diferença é quase a mesma nos dois casos (+0,55 e +0,58 m/s), como se o próprio jogo somasse um movimento além
da velocidade da física. **A causa não foi encontrada:** pode ser a câmera de andar movendo o próprio nó, ou a ordem
em que o limite é aplicado. **É o que o corpo visível faz** (o modelo é posto na posição da cápsula a cada quadro).
Então a tabela da seção 3 estava errada para baixo. O correto é:

| Mulher | Pé no chão (animação) | Corpo de verdade | Diferença |
|---|---|---|---|
| andar | 1,49 m/s | **2,15** | o corpo **44%** mais rápido |
| correr | 3,27 | **3,78** | 16% |
| andar com celular | 1,10 | **2,15** | **95%** (quase o dobro) |

Isso explica o escorregar ao andar melhor que qualquer outra hipótese.

**3. Arrancar e parar são quase instantâneos.**
- **Arrancando**, a velocidade chega ao máximo em **0,07 s** (4 quadros) andando e em 0,10 s correndo.
- **Parando, a cápsula para em 1 quadro** (0,016 s): a física vai a 0 no mesmo quadro, sem frear.
- O personagem só passa a contar como "parado" **0,15–0,17 s depois** (`STILL_AFTER`). Nesse tempo o andar
  continua dando passos com o corpo já parado: é o escorregar ao parar, e ele atrasa a transição pelo mesmo tempo.

**4. Não há quadros "sem física" andando.** Dos 2.776 quadros andando, os 78 com velocidade zero estão todos dentro
desses 0,15 s depois de soltar a tecla. Andando de verdade, a velocidade não cai a zero. A razão da espera de 0,15 s
(a piscada de antes, com a velocidade oscilando ao parar) **não aparece mais nas medidas**. Aparecem ainda picos de
40–75 m/s: são saltos de posição, como descer do caminhão, e precisam ser ignorados por qualquer uso futuro.

### O que muda no plano

- **7.1 (sincronia pela velocidade):** como a velocidade é praticamente "zero ou cheia", não vale a pena um relógio
  que acompanha a aceleração (filtro, piso, teto). **O que resolve é casar a velocidade cheia de cada animação com
  a do corpo.** Há dois jeitos:
  - **(a) baixar o corpo até a velocidade da animação.** O limite passa a ser regulado pela velocidade medida de
    verdade, e não pela da física (que mente). A mulher andaria a 1,49 m/s, correria a 3,27 e andaria com o celular
    a 1,10: os pés ficam exatos, mas ela fica **mais lenta** que hoje (andar de 2,15 para 1,49);
  - **(b) acelerar a animação até o corpo.** O andar tocaria 1,44× (passos visivelmente apressados) e o celular
    1,95× (inaceitável).
  - O recomendado é **(a) para andar e para o celular, e (b) só na corrida** (1,16×, imperceptível). **A velocidade
    é decisão do dono**: o andar ficaria ~30% mais lento que o atual.
- **7.2 (parar):** baixar `STILL_AFTER` de 0,15 para ~0,05 s (3 quadros). A transição começa quase junto com o corpo
  e sobram no máximo 3 quadros de passo. É um número, e se a piscada voltar, volta-se o número.
- **7.4 (desempenho):** resolvido. Não há custo que justifique economia de pessoas.

### Próximos testes revisados

| # | Teste | Mexe em | Decisão do dono antes |
|---|---|---|---|
| A | A 2ª versão do parar (instalada) | nada | — |
| C' | Parar mais cedo: `STILL_AFTER` 0,15 → 0,05 s | um número | — |
| D' | Celular: o corpo a 1,1 m/s de verdade, com o celular aberto | o limite, medido pela posição | — |
| E' | Andar: o corpo na velocidade da animação (1,49 a mulher) | o mesmo limite | sim: andar mais devagar |
| F' | Correr: a animação 1,16× (a mulher) | o relógio da corrida | — |
| G | Andar ↔ correr com a fase por personagem (7.3) | relógio da corrida | — |
| — | Repetir B com o tatuado (as velocidades dele são outras) | nada | — |

O primeiro recomendado agora é o **C'**: é o que mais aparece ao parar e é o menor possível. Depois o **D'**,
porque com o celular o corpo vai a quase o dobro da velocidade dos pés.

## 7.9 Hipótese: cada animação começa num ponto aleatório (2026-11-06, depois do C')

O dono, depois do C': "quando ela para ainda dá um passinho para frente" e, no pulo parado, "o cilindro pula, aí
ela abaixa, o cilindro volta, e aí ela faz a animação". O log da mesma sessão mostra o plugin certo: Espaço às
91,62 s, a física saiu do chão 0,47 s depois (a decolagem da animação no relógio do plugin) e ficou 0,65 s no ar.
Então **o que o jogo desenha não está no ponto que o plugin pensa**.

O plugin conta o tempo de cada pessoa a partir de 0 quando a cria (`Person::clock`). Para mandar uma animação a um
quadro (a decolagem, o pedaço do `settle`, o quadro 1 do parado), ele soma o tempo que acha que falta. Se o jogo
começa a animação de cada *mover* num ponto próprio (é comum, para uma multidão não andar em passo), toda conta
erra por um valor diferente em cada pessoa. Isso explica o pulo atrasado e o passo ao parar: o `settle` tocaria
um trecho que atravessa de um pedaço para a pose do andar do seguinte. E explica também por que o pulo nunca
sincronizou, apesar de todas as correções.

**Teste (só log):** `crates/plugin/src/character/probe.rs` lê a memória da instância do parado e da corrida nos 16
primeiros quadros e escreve no log (`probe:`) os valores que avançam exatamente com o tempo mandado, e de onde
começaram. Se começarem longe de 0, a hipótese está confirmada, e a correção é ler (ou escrever) esse tempo em vez
de confiar na conta do plugin.

## 7.10 O que os vídeos do dono mostram (2026-11-06, 20:16–20:22)

Analisados quadro a quadro (30 fps) no Blender: `Gravando ets animação 2026-11-06 .mp4` (107 s) e `Gravando animação
agachado 2026-11-06.mp4` (68 s), em Downloads. O `plugin.log` é da mesma sessão. O 1º pulo parado (Espaço às 252,62 s
no log) começa no quadro 870 do vídeo, e a física ficou no ar entre os quadros 884 e 904.

- **Pulo parado:** a animação toca inteira e em ordem: agacha (quadros 872–891), estica com os braços para cima
  (893–910), pousa e volta. **Mas entre os quadros 884 e 904, quando o log diz que a física estava no ar, nem os
  pés nem a câmera de 3ª pessoa sobem: o chão fica parado na imagem.** Antes do pulo (820–870) também nada se mexe.
  Então, na 3ª pessoa, o corpo não acompanha a altura do pulo. Não é atraso da animação: falta subir o corpo junto.
  Como o "pé no chão" (`pe_no_chao.py`) tirou a subida da própria animação, o pulo parece "no lugar".
  Hipótese: a posição da câmera de andar (`PLACEMENT`), de onde o corpo é posto, não sobe com a cápsula no pulo. A
  confirmar com um log por quadro da altura dela e da velocidade vertical durante um pulo.
- **Agachado andando:** fica na pose de baixo do "Air Squat Bent Arms" e desliza (não há animação de andar
  agachado). **Os braços abertos são dessa animação**, um exercício de agachamento com os braços à frente. Em 1ª
  pessoa as mãos ficam abertas nos dois cantos da tela. Precisa de animações de agachar de verdade (Mixamo):
  *Crouch Idle* (parada agachada), *Crouched Walking* (andar agachado, In Place) e, se der, *Standing To Crouched* e
  *Crouch To Standing*.
- **Parado e andando:** os braços do parado estão normais (ao lado do corpo).

## 7.11 A altura do pulo, medida (2026-11-06, 21:00)

`measure: jump height` (plugin, `meter.rs`): em 4 pulos parados, a posição de onde o corpo é posto (a câmera de
andar, `PLACEMENT`) **sobe 0,434 m e volta em 0,60 s**, uma parábola perfeita, igual nos 4. A velocidade vertical
vai de +3,0 a −2,7 m/s. Então a física pula, e a posição que o plugin usa para o corpo sobe junto.

O vídeo das 20:16 (mesmo código do pulo) mostrava o corpo e a câmera de 3ª pessoa parados durante o pulo. As duas
coisas só se explicam se **o jogo prende a pessoa (o *mover*) ao chão**, qualquer que seja a altura que o plugin dá
ao nó dela, ou se a gravação foi de um momento diferente do que alinhei com o log. Falta ver um pulo gravado com o
plugin atual: se ela não subir na imagem, é o jogo prendendo a pessoa ao chão, e a correção é achar como ele faz
isso.

## 7.12 A causa do pulo atrasado, pela descrição do dono (2026-11-06, 21:05)

O dono descreveu: "aperto pra pular, ela sobe [dura]; desce; aí ela faz a animação de agachar um pouquinho e o pulo
de novo, levantando as mãos". No pulo correndo, não: "quando aperto, ela já faz a animação". A diferença entre os
dois: o pulo correndo começa do quadro 1 da animação (o plugin quase não a avança), e o parado começa do quadro
15. Para isso o plugin manda **0,47 s de uma vez** à animação. Se o jogo só aceita parte de uma atualização longa,
a animação começa do quadro 1 (ainda em pé), e o corpo sobe "duro" na hora em que o plugin acha que ela já agachou.
Depois a animação chega ao agachar e ao pulo, "o pulo de novo". O mesmo explica o passinho ao parar: a transição
também é mandada de uma vez para o pedaço certo.

**Mudança:** `place_one` (`person.rs`) manda toda atualização maior que 1/30 s em **pedaços de 1/30 s**, quantos
forem precisos, no mesmo quadro (`STEP`). A atualização normal de cada quadro continua inteira. O teste dos gêmeos
(`probe::Twins`) ainda manda 1 s inteiro a um deles, de propósito, para confirmar no log.

## 7.13 Por que o pulo parecia "falso": a câmera subia junto (2026-11-06, 21:32)

A gravação do dono (`Gravando 2026-11-06 213240.mp4`, Downloads), pulo parado com o "Jump" cortado sem o agachar do
começo, analisada quadro a quadro, com a borda entre a grama e a estrada medida em cada quadro: ela desce alguns
pixels e volta entre os quadros 428 e 444. Ou seja, **a câmera de 3ª pessoa sobe e desce junto com o pulo**. Na
tela, a personagem fica no mesmo lugar e só o mundo mexe um pouco. As pernas encolhidas no ar parecem um agachar no
chão, e logo depois vem o agachar do pouso: as "duas animações" que o dono via. O pulo acontecia (a física sobe 43 cm,
7.11), só não aparecia.

**Mudança:** na 3ª pessoa a câmera fica na altura de onde ela saiu do chão enquanto está no ar (`jump_ground` em
`character.rs`), descendo junto só se ela cair mais baixo (de um degrau). Assim, ela sobe na tela. Na 1ª pessoa a
vista continua subindo com o pulo.

Ainda a ver: no fim do pulo, a troca para o parado mostrou a personagem dobrada por 2 quadros (agachada e de pé).
É a sobreposição de 2 quadros (`DRAWN_BEFORE`) com poses muito diferentes, e indica que a animação do pulo ainda
estava agachada quando o plugin achou que tinha acabado (~0,3 s de diferença).

## 7.14 O "pulinho" no fim do pulo (2026-11-06, 22:00)

O dono: no fim do pulo, já no chão, "ela dá um pulinho pra cima no último frame", "como se resetasse a animação:
abre os braços e volta pro parado". Duas causas, as duas corrigidas:
1. **A animação dava a volta.** No último quadro, o plugin mandava o pulo um pouco além do fim. O jogo repete a
   animação em laço, então ela voltava ao quadro 1 (o impulso, de braços abertos), e a sobreposição de 2 quadros da
   troca (`DRAWN_BEFORE`) desenhava essa pose. Agora o pulo nunca passa do fim (`END_MARGIN`).
2. **O fim não era o parado.** O pulo terminava meio dobrado e o parado entrava em pé, no ponto em que o relógio
   dele estivesse. Agora o pulo vai até o fim original (quadro 79, já de pé), e 8 quadros novos levam essa pose ao
   quadro 1 do parado (`tools/personagem/emendar_no_parado.py`). Quando o pulo acaba (parado, não andando), o parado
   começa do quadro 1 (`stand_by`).

## 8. Virada natural e andar ↔ correr no mesmo pé (2026-12-06)

O dono: a animação "está muito robótica". Feitos os itens 1 e 3 da conversa daquele dia (o 2, os pés no chão, espera
a decisão de andar ~30% mais devagar; o 4, correr → parar suave, precisa de animações novas no Blender).

**Pisadas medidas de novo** (`pisadas2.py`, de passagem: o ponto mais à frente de cada calcanhar, `LeftFoot`/`RightFoot`,
nas cenas `tatuado_animado.blend` e `mulher_animada.blend`):

| | Andar: esquerdo, direito | Correr: esquerdo, direito | Correr = andar + |
|---|---|---|---|
| Homem (todos os homens) | 0,226, 0,710 | 0,238, 0,762 | **0,03** |
| Mulher (as duas) | 0,241, 0,690 | 0,286, 0,762 | **0,06** |

A mesma ordem dos pés nos dois. **O +0,83 da seção 7.3 para o homem estava errado**: aquela medida (o tornozelo no
ponto mais baixo) achou o pé errado no andar dele. Com ele, a troca cairia no pé trocado.

**O que mudou no plugin:**
- `person::place`: o relógio da animação que não aparece segue o da que aparece, no mesmo pé (`to_phase`,
  `Profile::run_phase`). Antes, o da corrida andava sozinho e a troca caía em qualquer ponto do passo. Ao parar
  depois de correr, o "parar suave" também escolhe o pedaço certo, porque o relógio do andar acompanhou.
- `mod.rs`: o corpo vira com aceleração e freio (`ease_turn`: a velocidade de girar é o que falta × 9/s, no máximo
  7,5 rad/s andando e 6,5 correndo, alcançada em ~0,1 s). Antes eram 10 rad/s do começo ao fim. Meia-volta em ~0,5 s.
  Na 3ª pessoa, o corpo inclina para dentro da curva (`leaning`): até ~2° andando e ~6° correndo.
- **A confirmar no jogo:** o lado da inclinação. Se o corpo deitar para fora da curva, o modelo olha para +z e o sinal
  de `lean` se inverte.
- **Teste do dono (vídeo, 2026-12-06 21:14): "muito escorregadia".** A virada a 9/s (no máximo 7,5 rad/s) deixava o corpo
  atrasado em relação a para onde ele ia: por um instante andava de lado. Voltou a ser quase tão rápida quanto antes
  (16/s, no máximo 12 andando e 11 correndo, alcançada em ~0,03 s), suave só no começo e no fim. O resto do escorregar
  é o da seção 7.8 (o corpo 44% mais rápido que os passos): o item 2, que espera a decisão do dono.


---
## 9. Parar com freada natural e o corpo no passo dos pés (2026-12-11, padrão de animação v1.1)

O dono: ao parar, "fica esquisita, como se estivesse fazendo vários frames, eu consigo ver a troca"; ao parar de correr,
"para do nada, não tem aquela freada natural". Teste só com o Tatuado (`wt`); dando certo, vai para os outros.

**Auditoria (medido no Blender, `tatuado_animado.blend`):** os clipes do Mixamo estão dentro do padrão (quadril sobe e
desce 6,4 cm, gira ±6°, ombros em contra-rotação ±12°, braços ±21°, emenda do ciclo 0°). O robótico vem de duas coisas:
1. **O corpo mais rápido que os pés:** os pés do andar do Tatuado vão a 1,45–1,52 m/s; o corpo no jogo, a ~2,15 (§7.8).
2. **O "settle" antigo:** a pose do andar congelada e misturada em 0,3 s até o parado (dá para ver a troca), e da
   corrida nenhum: o `stop` (fim do Female Stop Walking) começa sempre da mesma pose.

**O que mudou:**
- `tools/personagem/transicao_parar_v2.py`: o `settle` (action `andar_parar`) agora tem 16 pedaços de 26 quadros
  (0,83 s): 0–7 andando, 8–15 correndo. Em cada um o corpo segue com o embalo e freia, o pé apoiado fica preso no chão
  (IK), o outro dá um passo em arco até o lugar dele no parado (e o apoiado dá um passinho de ajuste se precisar),
  o quadril amortece, o tronco faz o follow-through (correndo: inclina para trás freando), e o overlap deixa
  braços, mãos e cabeça chegarem depois. O 1º quadro é o do andar/corrida; o último, o quadro 1 do parado.
  Medido: escorregar do pé no chão 0–4 cm por quadro (o antigo: até 7,7), sem saltos nas pontas. A antiga fica como
  `andar_parar_v1` na cena.
- `animation.rs`: `Settle.pieces` (8, ou 16 com a corrida); `WT_SETTLE` (26 quadros, 16 pedaços); `Profile.walk_speed`
  e `WT_WALK_SPEED = 0.95` (o corpo a ~1,5 m/s, o passo dos pés). Os outros personagens não mudam.
- `person.rs`: `was_running`; parando de uma corrida, toca o pedaço 8 + o oitavo mais perto da corrida.
- `mod.rs`: o limite da cápsula andando vem do perfil, se houver.
- Vídeo antes/depois renderizado no Blender: `tatuado_parar_antes_depois.mp4` (na conversa com o Claude).


## 10. Agachar natural (2026-12-11, padrão v1.1, Tatuado)

O dono: "a animação de agachar é horrível, toda bugada"; e pediu o andar agachado casando com o agachado.
**Medido antes:** descendo, os pés davam um passo para trás e para o lado (até 15 cm por quadro); os braços abriam;
no fundo, o corpo ficava curvado com as mãos perto do chão e os pés 15–25 cm atrás de onde estavam em pé; no andar
agachado, o dedo do pé esquerdo virava num quadro (28).

`tools/personagem/agachar_v2.py` (as antigas ficam com `_v1` na cena):
- `agachado`: a pose do fundo com os pés onde estão no parado (sem passo), joelhos para fora, calcanhar um pouco
  erguido, tronco menos curvado, cabeça olhando à frente, antebraços sobre os joelhos;
- `agachar` (40 quadros, fundo no 20): pernas e quadril primeiro, tronco, cabeça e braços depois; ao subir, o peito
  vai à frente antes do corpo subir; pés presos no chão (escorregar 1,3 cm por quadro, antes 15);
- `andar_agachado`: o mesmo andar 6 cm mais baixo, tronco e cabeça na metade do caminho para o agachado, pés nos
  mesmos lugares (a mesma velocidade, 1,24 m/s), sem o dedo virado;
- `agachado_andar` (10 quadros) e `agachado_parar` (8 pedaços de **16** quadros: `WT_CROUCH_WALKING` em `animation.rs`).
Depois o `engatar.py` refaz o `engatar` a partir do agachar novo. Vídeo: `tatuado_agachar_antes_depois.mp4`.


## 11. O "recomeço" no fim da parada e a mão que pulava (2026-12-11, noite)

O dono, em vídeo: às vezes freia certo, às vezes errado, e no fim "começa a animação de novo por alguns segundos";
ao parar dá um "pulinho para frente"; no agachar, a troca é seca. Medido com `tools/personagem/medir_parar.py` (mede
cada pedaço na cena do Blender, sem mudar nada):

1. **Fim de cada pedaço = começo do seguinte.** No `settle` os pedaços ficavam colados: o último quadro de um (o
   parado) e logo depois o 1º do próximo (o andar). Se o jogo desenhar a pessoa um pouco adiantada em relação à conta
   do plugin, o fim mostra o começo do pedaço seguinte: o passo de novo. **Correção:** cada pedaço agora tem 6 quadros
   antes (o seu 1º quadro parado) e 12 depois (o quadro 1 do parado), que o plugin pula (`Settle { lead, tail }`,
   `MARGIN_BEFORE`, `MARGIN_AFTER`). Até 0,4 s de adiantamento mostra o parado imóvel. O mesmo no `csettle`.
2. **A mão direita virada 21°.** O parado, o andar e a corrida não têm chave nas mãos (nem nas pontas): o .pia deles não
   tem esses canais, e o jogo mostra a mão na pose de descanso. Os scripts liam a pose dessas animações no Blender, e
   os ossos sem chave ficavam como a última animação avaliada os deixou: a mão direita girada 21° em todo pedaço da
   parada, no agachar e no engatar. Na troca para o parado (e no começo da parada, vindo do andar), a mão pulava
   (0,88 cm de média em todas as juntas). **Correção:** os scripts põem esses ossos em descanso antes de ler a pose.
3. **O pé de apoio escorregava no começo.** O IK que prende o pé entrava em 3 quadros, e nesses quadros o andar (que
   continua e freia) levava o pé para trás até 20 cm com o corpo já parado: o "pulinho para frente". Também: correndo,
   o pé que empurra (calcanhar erguido) girava em volta do tornozelo, e os dedos escorregavam. **Correção:** o pé fica
   preso desde o 2º quadro; com o calcanhar erguido, gira em volta da bola do pé; o pé que vai dar o passo parte do giro
   que tinha. No agachado parar, o passinho de ajuste do pé de apoio parte de onde ele está (antes pulava 16 cm num
   quadro) e sobe 7 cm (antes raspava no chão).

| medido (pior pedaço) | antes | depois |
|---|---|---|
| fim da parada x quadro 1 do parado (média das juntas) | 0,88 cm | 0,00 |
| pé no chão escorregando, parar (andando e correndo) | 20,5 cm | 4,8 cm |
| pé no chão escorregando, agachado parar | 24,4 cm | 0,0 |
| agachar: 1º e último quadro x parado | 0,88 cm | 0,00 |

**Ainda não resolvido (precisa de animação nova):** soltar o Ctrl andando agachado (ou no começo do andar agachado)
troca na hora para o andar em pé, sem transição. O plugin não tem como fazer essa passagem sem uma animação "levantar
andando". E a causa do adiantamento não está confirmada: as sondas de animação (`probe:`) nunca foram ligadas. Com a
sonda Animation ligada, o log agora diz qual pedaço cada parada tocou e o relógio da pessoa (`settling piece …`).


## 12. A parada que teleportava: animações antigas com o plugin novo (2026-12-21)

O dono: "como se estivesse parando aquelas paradas secas, teleportando a animação". Depois da formatação do PC (19/12) a
pasta `%LOCALAPPDATA%\WestPlay\personagem` ficou com o `settle` antigo do Tatuado (80 quadros), e o plugin já contava
os tempos do novo (32 pedaços de 44 quadros, 1408): cada parada ia para um ponto que não existe no arquivo, e aparecia
uma pose qualquer. O mesmo no `csettle` (80 no lugar de 272). Também estavam antigos `crouch`, `cstart`, `cwalk` e `work`.

- Os personagens vão **embutidos no Launcher** (`crates/motor/build.rs` empacota essa pasta ao compilar, e `people.rs`
  regrava ao abrir todo arquivo de tamanho diferente). Trocar só a pasta não basta: **compile o Launcher de novo**.
  Mudando uma animação, atualize também `personagem_scs\convertido`.
- Trava nova (`own_character.rs`, `TATTOOED_PIECES`): `settle` ou `csettle` do Tatuado com outro número de quadros fica fora
  do mod, e ele para sem a transição, em vez de teleportar. Mudando `WT_SETTLE` no plugin, mude lá também.
- A cena certa do Blender e os `.pia` voltaram do `Backup_MaxDevMod_2026-12-14`; os antigos estão em
  `personagem_scs\backup-instalado-2026-12-21`. Medido de novo na cena certa: fim da parada x parado 0,00 cm, pé no
  chão escorregando no máximo 4,8 cm.
- Só o Tatuado tem a parada nova; os outros seguem com a de 0,3 s.

## 13. Parada para todos, agachar v3 e a passagem entre correr e andar (2026-12-22)

Pedidos do dono: a parada do Tatuado "ficou excelente, aplique aos demais"; o agachar dele "muito esquisito, nada
natural"; e "quando eu tô correndo e solto, e continuo andando, a animação dá aquela paralisada".

- **Parada v2 para todos** (`transicao_parar_v2.py`): 32 pedaços (16 andando, 16 correndo), 1408 quadros, em cada um dos
  sete. No plugin, `MAN_SETTLE` e `WOMAN_SETTLE`. Pé preso escorrega de 4 a 6 cm; o fim é o parado (0,00 cm).
- **Agachar v3 do Tatuado** (`agachar_v3.py`): ajoelha no joelho direito, tronco reto, mão no joelho. O andar agachado é o
  andar dele mais baixo, no mesmo ponto do passo. `cstart` 12 quadros; `csettle` 8 pedaços de 22 (320 quadros com as
  margens). Medidas: `medir_agachar.py`. Depois dele, rode `engatar.py` de novo (parte do `agachar`).
  Os olhos na 1ª pessoa agora são de cada personagem (`CrouchedEyes`): os outros ficam com os números de antes.
- **Passagem entre os passos** (`passo_v3.py`, animação `shift`, no plugin `Shift`): 16 pedaços por sentido, um por 1/16
  do ciclo: correr→andar, andar→correr e, no Tatuado, andar→agachado e agachado→andar. Bloco de 28 quadros: 4 antes, 14
  da passagem (0,43 s), 10 depois. Os dois passos andam na mesma fase; a cadência vai de uma à outra e o plugin faz a
  mesma conta (`Shifting::phase`) para o passo seguinte continuar do ponto certo. A velocidade do corpo muda junto
  (`PACE_EASE`), e a espera de soltar o Shift caiu de 0,2 para 0,1 s (`RUN_HOLD`; voltou a 0,2 no §14).
- **Ctrl andando** (só o Tatuado): entra direto no andar agachado, sem ajoelhar deslizando.
- **Velocidade do andar** pelo pé de cada um: homens 0,95 m/s, mulher 0,8, engenheira 0,9.
- **Converter sem as SCS Conversion Tools** (sumiram com a formatação do PC; de volta em 2026-12-25, `INCLUIR_PERSONAGEM.md` 6): `exportar_anim.py` escreve o `.pia` da cena e
  `pia_para_pma.js` faz o `.pma`. Conferido contra os arquivos antigos: 104 de 117 iguais; os 13 diferentes eram só
  paradas antigas. Serve só para animações: o modelo (`.pmg`) ainda precisa das ferramentas da SCS.
- **Cenas de trabalho**: `personagem_scs\fonte\cenas-2026-12-22` (as sete, com as ações novas). Cópia do que havia antes:
  `personagem_scs\backup-2026-12-22`.
- **Atualização**: o Launcher com um pacote de personagens novo troca também os arquivos do mesmo tamanho (`people.rs`).

## 14. As piscadas que voltaram com o §13 (2026-12-22)

O dono: "continua a dar aquelas piscadas de novo, como se estivesse trocando de animação", em todos os personagens.

- **Causa (pela leitura do código; falta o dono confirmar no jogo):** o §13 passou a deixar a parada (`settle`) e a passagem (`shift`)
  esperando no ponto da próxima, mandadas até lá um pouco por quadro. Só que a animação que acabou de tocar ainda é
  desenhada por cima da seguinte por uns quadros (`OVERLAP`), e já era mandada embora nesses quadros: aparecia noutra pose.
  Acontecia no fim de toda troca de passo e ao voltar a andar no meio da parada.
- **Correção:** só vai para o ponto de espera quem já saiu da tela (`person::out_of_sight`).
- **`RUN_HOLD` de volta a 0,2 s:** com 0,1 s, soltar o Shift e o W quase juntos começava uma troca de passo que a parada
  cortava em 0,1 s (visto duas vezes no log).
- **Continua sem animação própria:** parado → andar, e voltar a andar no meio da parada (troca direta, como sempre foi).

## 15. A causa do adiantamento: o jogo começa cada animação num ponto sorteado (2026-12-22)

O dono, depois do §14: "faz a animação de parada, só que não está suave igual estava". O `settle` do Tatuado é o mesmo aprovado
(tempos iguais, diferença de até 0,4 mm). Lido no `eurotrucks2.exe` (desmontado com o `dumpbin`):

- Na primeira atualização com o modelo pronto (`+0x158`, bit 8, ainda apagado), o jogo adianta a animação num tempo sorteado
  de **0 a 60 s** (gerador em `+0x15c`, semeado por pessoa), para os passageiros não se mexerem iguais. Num certo estado da
  sessão ele usa 0 (parece ser o multijogador; não confirmado).
- O plugin contava do 0. Cada `settle`, `shift`, `crouch`, `run`… ficava deslocado por um tempo próprio, sorteado cada vez que a
  pessoa era feita (trocar de câmera, descer do caminhão): às vezes certo, às vezes errado. É o "adiantamento" do §11.
- A volta do laço está certa: o jogo guarda o resto do tempo, sem perder nada.
- **Correção:** `person::start_at_zero` faz essa primeira atualização com o gerador zerado (o sorteio dá 0) e devolve os números
  depois. Enquanto o modelo não está pronto, o relógio do plugin também não anda. Se o jogo mudar esse trecho, o plugin avisa
  no log e não mexe (`isn't as known`).
- **Confirmado pelo dono no jogo (2026-12-22):** a parada ficou boa de novo.

## 16. A saída suave (pedido do dono, 2026-12-22): feita no Tatuado, falta ele testar

"Coloque nos planos pra gente fazer animação de sair, para deixar suave também": sair do parado para andar ou correr. Depois:
"vamos fazendo um tatuado e se der certo a gente passa para os demais".

- **Animação** (`tools/personagem/sair_e_guardar.py`, `wt_go`, 2752 quadros): 32 pontos do parado x andar e correr. O pé de
  apoio fica preso e o outro dá o 1º passo (14 quadros, 0,43 s). Cada pedaço vem seguido dele mesmo de trás para a frente.
- **Plugin** (`animation.rs`: `Go`, `Going`; `person.rs`: papel 15): começa no ponto do parado mais perto e termina no quadro
  certo do ciclo. Tecla solta nos primeiros 8 quadros: o pé volta pelo mesmo caminho. Depois disso, termina o passo e para.
- **Andar de novo no meio da parada**: o andar entra no quadro com as pernas mais parecidas (`WALK_AGAIN`, medido no
  Blender); perto do fim da parada, sai do parado.
- **Velocidade do corpo** (`mod.rs`: `WALK_OFF_AT`, `RUN_OFF_AT`, `SET_OFF_RATE`): cresce junto com o 1º passo. Só para quem
  tem a saída.

- **1º teste do dono**: andando (só W), às vezes deslizava com os pés juntos antes do 1º passo; correndo, não. O corpo
  ficava preso a 0,2 m/s até ser visto andando, e isso só acontece acima de 0,3 (`TURNS_ABOVE`). Agora a velocidade cresce
  desde a tecla e começa acima de 0,3. Aprovado pelo dono no jogo (2026-12-22).

## 17. Guardar o celular sem corte seco (pedido do dono, 2026-12-22): feito no Tatuado, falta ele testar

- **Animação** (mesmo script): `wt_putin` (1120 quadros, o modelo com o celular), a mão até o bolso; `wt_putout` (1000, o
  modelo sem ele), do bolso ao parado ou ao andar. Um segundo ao todo; o aparelho some dentro do bolso. 28 pontos parado
  com o celular e 12 andando.
- **Plugin** (`Putting`, papéis 16 e 17): sair andando no meio passa para o mesmo momento do gesto andando. Correr
  parado corta para a saída; correr andando espera a mão chegar ao bolso.
- **Digitando**: o ciclo agora volta no quadro 524 (`Phone::end`, todos os personagens). Do 526 em diante a animação da
  Mixamo abaixa o celular sozinha: um pulo de 59 cm a cada ~17 s.
- Pegar o celular: §18.

Aprovado, passar aos outros seis: rodar o script em cada cena e preencher `go` e `puts_away` no `Profile`.

## 18. Pegar o celular sem corte seco (pedido do dono, 2026-12-23): feito no Tatuado, falta ele testar

"O de pegar também tá com aquele corte. Quando eu puxo o telefone, dá aquele corte da animação."

- **Animação** (`tools/personagem/pegar_celular.py`, o caminho contrário do guardar): `wt_take` (1344 quadros, sem o celular), a
  mão até o bolso; `wt_raise` (1200, o modelo com ele), do bolso ao digitando ou ao andar com ele. Um segundo ao todo. 32 pontos
  do parado e 16 do andar.
- **Plugin** (`Taking`, papéis 18 e 19): parar ou sair andando no meio passa para o mesmo momento do outro gesto. Fechar o
  celular no meio volta a mão do mesmo ponto, e abrir de novo enquanto guarda também (`turned`). Correndo não há gesto.
- **Emendas medidas nos arquivos do jogo**: do parado, 0,8° no pior osso (antes, 35°); andando, 9° (o próprio andar: 25°).
- Usa a mesma chave do guardar (`puts_away`): ao passar para os outros, rodar os dois scripts.

## 19. Sair, guardar e pegar o celular nos outros seis (pedido do dono, 2026-12-23): falta ele testar

"Já aplica as demais animações nos outros personagens. O tatuado ficou bom."

- Os mesmos scripts (`sair_e_guardar.py`, depois `pegar_celular.py`) na cena de cada um: fase da corrida 0,03 nos homens e 0,06 nas
  mulheres. As fases que eles imprimem estão em `Go` no perfil de cada um (`animation.rs`); `puts_away` ligado em todos.
- **Cuidado com a passada:** o andar com o celular são três passadas que não são iguais. Com a fase em 0,9839 (chapéu, gordinho,
  MaxDevMod), o pegar acabava uma passada inteira antes: salto de 72° num osso. O script usa agora a fase com sinal (-0,0161).
- **Emendas medidas nos arquivos do jogo**, pior osso: parado, até 1°; sair andando, 1,8°; sair correndo, 6,8° (a corrida: 30°);
  guardar e andar, 9,8°; pegar andando, 20° (o próprio andar: 25°).

## 20. Girar a manivela dos pés da carreta (pedido do dono, 2026-12-24): no jogo (0.5.6), falta o teste do dono

- **Do vídeo dele**: em pé, pés parados, cabeça baixa, as duas mãos juntas na manivela; uma volta em ~3 s.
- **Animação** (`tools/personagem/girar_manivela.py`): `manivela_1` (pegar e soltar), `manivela_sobe`, `manivela_desce` (uma volta) e
  `manivela_previa` (pegar, três voltas, soltar), só para mostrar. O polegar dá a volta na barra (1ª prévia: apontava para a frente). Medido:
  0,02 cm ao sair do parado, a volta fecha em 0°, no máximo 4,3 cm por quadro ao pegar e soltar.
- **No jogo** (`person.rs`, `Crank`; arquivos `crank`, `crup`, `crdown`): pega de um dos 32 pontos do parado e solta num dos 16 da volta.
  O minijogo (`FifthWheel.tsx`, `LegCrank`) manda o quanto girou (`crankTurned` → `note_done` com `NOTE_TURNED`), e `freight.rs`
  (`Cranking`) leva o personagem atrás: 10 voltas do dono = as da manivela (5, em
  algumas 10), de 0,5 a 0,9 por segundo; sem manivela conhecida, 3. As mãos e o pé seguem esse valor.
- **Grudado na manivela da carreta** (24/12: "a manivela roda para um lado e o personagem para o outro"): a animação foi refeita no
  tamanho da manivela da carreta de cortina da SCS (eixo a 1,02 m, raio 0,237 m, 0,381 m à frente dos pés, a mão exata no cabo). A 0,291 m os braços
  entravam até 9 cm na barriga (vídeo do dono, 24/12): o corpo foi para trás, recua quando o cabo vem e avança quando ele vai.
  `cranks_table.rs` tem a manivela de 70 modelos de pé (262 de 295 carretas do jogo; as outras não têm manivela ou não foram lidas):
  eixo, raio e o ângulo do cabo em cada quadro, medidos nos arquivos do jogo. `cranks.rs` diz, para cada volta, a posição do pé, onde o
  corpo fica e o sentido. O modelo do pé vem de `[carreta+0x200]+0x318` (`legs.rs`). O jogador anda até lá (`WALK_TO_CRANK`) e o corpo
  completa o que faltar (`to_crank`). Em manivela de outro raio o corpo vai junto uns centímetros; na altura, corrige até 6 cm.
- **Os sete personagens** (24/12, `Profile::cranks`). A manivela é a mesma para todos (0,42 à frente, 1,02 m, 0,237 de raio: não mudar por
  personagem); o corpo é que se ajusta em `girar_manivela.py`: `EXTRA` inclina quem tem braço curto até a mão chegar (achado sozinho: 0 a
  24 cm), `BACK` e `ELBOWS` recuam o Gordinho e a moça da obra e abrem os cotovelos. A mão fica a até 0,4 cm do cabo; no Gordinho, 1,6 cm, e o
  antebraço dele ainda encosta até 8 cm na barriga quando o cabo passa perto.

### O pé da carreta no ETS2 1.62 (lido no programa do jogo, nada testado no jogo)

Endereços com a base 0x140000000; no mod, achar por padrão de bytes, como em `memory.rs`. No ATS não foi olhado.

- A carreta guarda o movimento do pé: `+0x1230` o modelo animado (só existe durante o movimento), `+0x123C` o destino,
  `+0x1240` a posição (0 a 1), `+0x1244` a velocidade por segundo (o jogo usa 1/3: 3 s).
- `0x14062BF20(carreta, para_zero, velocidade)` começa. A cada quadro (`0x14062CCDE`) a posição vai ao destino; ao chegar a 0
  ou 1 o jogo troca pelo modelo parado (`vtable+0x328`). O estado do multijogador escreve a posição direto (`0x14062E3C0`).
- Engate: `[0x143717168]+0x31B0` = o controle; `+0x18` o caminhão, `+0xC8` a carreta. `caminhão+0x14B8`: 0 solta, 3 engatada
  esperando o pé, 4 com o pé começado por `0x1405DC2E0`. No estado 0 o código também usa `+0xC8`: parece ser a carreta por perto.
- **Feito como teste** (`character/legs.rs`, chave 19 **Pés da carreta de verdade**): começar pela função do jogo e, a cada quadro, escrever destino = posição = quanto girou (0,001 a 0,999); no fim,
  0 ou 1, e o jogo termina sozinho.
- **A provar no jogo**, com chave no administrador e fora do TruckersMP: `+0xC8` com a carreta solta; se o quadro da carreta
  solta roda; qual ponta (0 ou 1) é o pé no chão; o que o jogo faz ao engatar com o pé já levantado; carretas sem
  `trailer_brace_anim` (nelas o pé só troca, sem meio do caminho).

**Teste do dono (25/12/2026):** os pés de uma carreta de mod só mudaram ao desengatar. A chave dela estava ligada, mas a geral das
sondas não, então o movimento nem rodou (nenhuma linha `legs:` no registro). Com a geral ligada, o registro diz `moving model: true`
(dá para mover) ou `false` (a carreta só troca um modelo parado por outro).

- [ ] Chave geral e "Pés da carreta de verdade" ligadas, carreta de mod: os pés acompanham a manivela?

## 21. Os gestos e a roleta (2026-12-24, os sete personagens)

O dono escolheu na prévia (`previa-roleta.html`) a roleta pequena ao lado do personagem. **G** segurado abre, o mouse escolhe, soltar faz;
no meio ou com Esc cancela; um toque rápido repete o último, ou encerra o que está sendo feito. A câmera fica parada com ela aberta. O G do jogo (garagem) fica bloqueado a pé, com qualquer personagem.
A tecla muda no Launcher, em Controles > Modo Personagem (`/character/gestureKey`, nos bits 16 a 24 de `character_key` na Bridge); com outra tecla, o G continua sem abrir a garagem a pé.

- Gestos, na ordem da roleta: acenar, joinha, vem cá, bater palma, continência, rendido, mãos na cabeça, encostar (braços cruzados, pé na parede).
  A mão do Tatuado só tem o polegar separado: não dá para fazer o V nem apontar.
- Desde 27/12/2026 há um nono, sentar, no fim dos dois arquivos (§23): refez com `gestos.py`, rode `cadeira/todos.sh` depois.
- `gestos.py` faz os dois arquivos. `gesture1` (2384 quadros): 32 entradas a partir do parado (20 cada) e, para cada gesto, 8 saídas
  (uma por oitavo da volta). `gesture2` (716): cada gesto subindo, a volta de 64 quadros e 2 de sobra. A ordem e as durações estão também em
  `Gesture` (`animation.rs`): mudou num, muda no outro (há teste do tamanho).
- Continência, rendido, mãos na cabeça e encostar ficam até tocar o G; os outros acabam sozinhos. Andar com eles: §22. Só o encostar acaba ao andar.
- Em primeira pessoa a câmera vai para a terceira durante o gesto e volta.
- Braços cruzados: `cruzar_busca.py` mede na malha quanto um braço entra no outro e procura a pose (no fim, até 1,1 cm). Cada personagem tem a sua (`CROSSED`, em `gestos.py`).
- Também por personagem em `gestos.py` (`WHO`, o nome do arquivo da cena): o punho do joinha, até onde vai a mão na continência e as mãos na cabeça
  (embaixo da aba no Cowboy e no de chapéu).
- Desenho e escolha: `gesture_wheel.rs`; tecla: `gesture_frame` (`character/mod.rs`); animação: `person.rs`.
- **Encostar não procura parede**: o jogador se põe de costas para ela. Os outros jogadores veem os gestos desde a 0.5.10.

## 22. Os gestos andando (pedido do dono, 2026-12-24): feito nos sete personagens, falta ele testar

"Dá pra fazer algumas dessas animações andando? Ficar com a mão na cabeça andando, o joinha andando." Todos menos o encostar.

- **Animação** (`tools/personagem/gestos_andando.py`): pernas do andar, braços do gesto amarrados ao ciclo do passo (31 quadros; 29 nas mulheres, `Strolled::cycle`), então
  a fase do passo diz o corpo inteiro. `gwalk1` (3296 quadros): levantar e depois abaixar, um pedaço por oitavo do passo.
  `gwalk2` (448): duas passadas com cada gesto. `gwalk3` (5198): sair do gesto parado e parar com ele (16 pontos do passo).
  Fumar andando (29/12/2026, `base/fumar/fuma_andando.py`) vem depois, no fim de cada um: 3824, 640 e 8302 quadros ao todo.
  Comer e beber (29/12/2026, `base/comer/come_bebe.py`) vêm depois de fumar: `gesture1` 2560, `gesture2` 2774, `gwalk1` 4880, `gwalk2` 1024 e `gwalk3` 14510 quadros ao todo. A mão fecha em volta do item de verdade por `base/comer/pega.py`; a palma vem dos ossos (`palma_dos_ossos`), e nos que têm uma cadeia só para os quatro dedos (obra, tatuado, woman) vale a palma medida na malha.
  Usa `sair` e `andar_parar` da cena: refeitos esses, refazer este (e o de fumar). As durações estão também em `Strolled` (`animation.rs`).
- **Plugin** (`Strolled`, papéis 24 a 26; `GESTURE_GO`, `GESTURE_STROLLS`, `GESTURE_CARRIES` em `mod.rs`): só no passo normal, com Shift
  segurado também. Apertar Shift no meio, pular ou agachar baixa os braços. Tecla solta com o braço a caminho: o passo termina
  (o plugin leva o corpo, até 0,8 s). Os que ficam continuam ao parar; os outros duram duas passadas.
- **Conferido** na ordem em que o plugin toca (`conferir_gestos_andando.py`, lista do teste `the_walked_gestures_frames`): passagens até 16 cm
  num quadro, na ponta do pé; o próprio andar faz 13.

## 23. Sentar na cadeira de praia (pedido do dono, 2026-12-27): feito nos oito, falta ele testar

O nono gesto da roleta do G ("Sentar"). A cadeira aparece atrás, a pessoa senta e fica até soltar o gesto (toque no G ou tecla de andar); levanta e a cadeira some.

- **Cadeira:** `tools/personagem/base/cadeira/cadeira.py` (54,5 × 53 × 72,5 cm, das fotos do dono), `modelo.py` escreve `crates/setup/assets/chair.bin` e `chair.dds`; `crates/setup/src/chair.rs` põe no mod (`mover.wp_chair`), como o bico da bomba.
- **Animação:** `senta_todos.py` (`todos.sh` faz os oito) calcula a pose por pessoa, encostando a malha no tecido, e escreve direto nos `.pma`, no fim dos dois arquivos dos gestos: `gesture2` 716 → 834 quadros (52 sentando + 64 respirando + 2) e `gesture1` 2384 → 2434 (uma volta só, 44 + 6; gesto mantido só sai pela primeira). Arquivo de antes não ganha mover (`own_character::pieces`).
- **Fumar, comer e beber sentado** (pedido do dono, 31/12/2026; `base/sentado/fuma_come_sentado.py`, roda depois de `comer/todos.sh`): corpo no quadro sentado do próprio arquivo, só o braço direito muda. Levantar a mão e continuar vai no fim de `gesture1` (2560 → 4108 quadros), porque sentado toca o `gesture2`; abaixar vai no fim de `gesture2` (2774 → 2870), e ele continua sentado ali. No plugin: `Gesturing::With` e `Without`, `SEAT_ASKED`; lugares do item em `hand_items/*_seat_*.bin` e `stroll_smoke/*_seat.bin`; para os amigos, `seated_word` nos bits livres do sentar.
- **Onde a cadeira fica** e quanto a cabeça desce, por pessoa: `animation::chair`, medido pelo mesmo script.
- **Primeira pessoa:** o corpo fica onde sentou (`Walking::seat`), a vista gira solta e os olhos descem.
- **Multijogador:** `doing_word` manda o 8 no bit 16; versão antiga lê "nenhum gesto" e mostra a pessoa em pé.
- A cadeira não tem colisão: não confere parede atrás.

## 24. O amigo piscava ao trocar de animação (2026-12-29)

O dono: "os personagens do meu amigo ficam piscando de vez em quando, acho que quando troca a animação".

- **Causa (pela leitura do código; falta o dono confirmar no jogo):** cada animação é uma pessoa, e a recém-trocada sai errada no primeiro
  quadro. O personagem do jogador já fica com a anterior desenhada por cima por `OVERLAP` quadros; o dos amigos não ficava.
- **Correção:** `person::draw_remote` guarda a anterior em `REMOTE_BEFORE` pelo mesmo tempo. Enquanto está na tela ela não é mandada para o
  ponto de espera nem apagada (`person::still_drawn`).

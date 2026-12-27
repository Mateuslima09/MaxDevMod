# Personagem base com roupas trocáveis (começado em 2026-12-25)

Pedido do dono: usar um dos nossos como base, "remodelar para ficar limpo", e fazer as peças por cima: chapéu, óculos,
pulseira, blusa, camisa, camisa de frio, calça, calção, chinelo, sapato.

**Recomendado: o MaxDevMod (`wx`)**, cena `cenas-2026-12-22/maxdevmod.blend` (malha `maxdevmod`, 13647 triângulos, 49
ossos). Já vem em peças: camiseta com a cabeça, calça, braço esquerdo, braço direito, bota esquerda, bota direita. Tem olhos
modelados, mãos com mais dedos no esqueleto e pele sem tatuagem. Calça e botas dele já servem de primeiras roupas.
A fazer: tronco sem camisa (a cabeça e a camiseta são uma peça só), alto da cabeça (o boné é da mesma peça), pernas e pés.
**O dono escolheu este (2026-12-25)**, sem a calça, de short ou cueca; pediu também: mais definido e bonito, corpo bem
natural ("ser humano mesmo") e a textura reorganizada para ser fácil pintar outra.

- Tentativa 1, corpo feito à mão (`tools/personagem/base/corpo_feito_a_mao.py`): tronco do Tatuado, pernas e pés nossos,
  cabeça e braços do `wx`. Fecha, mas parece boneco (cintura e pés), e o rosto fica furado (a malha do `wx` é aberta).
- **O que vale (tentativa 2, 2026-12-25)**: corpo e rosto do MakeHuman (CC0; o dono aprovou baixar e dispensou o rosto do
  `wx`), no esqueleto do `wx` (49 ossos), com as animações dele. Tudo em `personagem_scs/fonte/base-2026-12-25`
  (`base.blend`, texturas, os 6 arquivos originais). Scripts, em ordem: `tools/personagem/base/1_` a `5_` (corpo) e `6_` a `11_` (peças).
- Peças: `corpo` (cueca boxer e cabelo máquina 1 pintados na pele) e `olhos`. O cabelo é rente a pedido do dono: com volume,
  atravessaria o chapéu.
- Pedidos do dono para as peças: vários níveis de **barba**; vários **cabelos** com volume no mesmo lugar do **chapéu** (escolher
  um tira o outro).
- Movimento: o elástico da cueca segue só o quadril (pedido do dono); o pano abaixo acompanha a coxa. O ombro é moldado na pose
  parada (braços para baixo), não no T.
- Peito: o do MakeHuman parecia caído. O `2_ligar_esqueleto.py` troca por costela lisa + músculo em placa (cheio no meio, borda
  de baixo quase reta, mamilos para fora), pelas fotos de referência do dono. Volume: `PEC` (0,028 m). Barriga: só sombra leve.
- Textura do corpo 2048 em áreas (tronco e pernas, cabeça, mãos, pés): `4_pintar.py` pinta por posição no corpo.
- **Peças feitas (2026-12-25, o dono aprovou as camisas; barbas refeitas a pedido dele e aprovadas; o resto foi corrigido a pedido dele, sem nova queixa)**, em `base-2026-12-25/pecas` (um `.blend` e um `.png` cada):
  `camiseta`, `comprida`, `cavada` (regata), `calca`, `bermuda`, `chapeu`, `oculos`, `relogio`, `cabelo`, `chinelo`, `sapato`, `barba_rala`, `barba_curta`, `barba_cheia`,
  `cavanhaque`, `bigode`. Todas no esqueleto do corpo.
  - Roupa (`6_roupa.py`): recorta o corpo pela barra (`campos.py`), simula o pano numa pose relaxada e soma dobras na axila,
    cotovelo, cintura, joelho e tornozelo. Usa o mesmo desenho de textura do corpo: pintar outra é só mudar `7_pintar_roupa.py`.
  - Costura: segue a distância até a borda real do pano (canais guardados na textura `_dist`), senão sai tremida.
  - Pedidos do dono: camisa reta atrás, sem entrar na bunda; barra da camisa não atravessa a calça andando (perto da barra os
    pesos vêm do corpo ao lado); dobra do cotovelo natural; costuras discretas; nuca do cabelo cheia.
  - Camisas: a lateral afinava demais na cintura; reta de todo ficou larga demais para o dono. Vale o meio-termo (`.48` em `6_roupa.py`).
  - Barba (`11_barba.py`): cada pelo é desenhado numa casca fina sobre a pele (transparência suave). Rala e curta são só isso
    (~1,4 mil triângulos); bigode, cavanhaque e cheia somam fios em tiras (4, 9 e 15 mil). Todas no lugar `rosto`: uma ou nenhuma.
    O dono achou estranhos os pelos da primeira versão (sombra lisa na rala, tufos no bigode): fio curto demais em tira vira pontinho,
    então só entra tira acima de ~6 mm; no bigode os fios saem do meio para os lados, alinhados.
  - Versão leve para o jogo (`12_leve.py`; cabelo e barbas com `LEVE=1` em `9_cabelo.py` e `11_barba.py`), guardada em
    `base-2026-12-25/leve/`; a detalhada continua em `pecas/`. Vestido e já sem o corpo escondido: 21 a 29 mil triângulos
    (manga comprida, calça, cabelo e sapato: 73.842 -> 24.408). Ainda passa do padrão de 6 a 12 mil: medir o FPS no jogo antes de
    reduzir mais; o que mais pesa é corpo (~9 mil), cabelo (6,8 mil) e barba cheia (5 mil).
    Cuidados: pontos na emenda da textura não podem sair (senão a roupa parece rasgada nas costas); o script conta os triângulos
    com a textura fora do lugar; chapéu, chinelo, óculos e relógio ficam como estão, pois já são leves.
  - Convertido para o jogo (2026-12-25, ainda não instalado): `13_vestir_para_o_jogo.py` veste e junta, `../exportar_scs.py` exporta
    (prefixo `wb`, pasta `base`), o conversor faz os arquivos, `14_conferir_convertido.py` mostra as imagens convertidas nele. Conjunto de
    teste (camiseta, calça, cabelo, sapato, barba rala): 25.211 triângulos, 9 materiais; esqueleto do modelo igual ao das animações.
    Efeitos: opaco `eut2.dif.spec`, fios `eut2.dif.spec.a`, barba `eut2.dif.spec.over`. O esqueleto não é o do `wx`: exportar as
    animações dele também. Guardado em `base-2026-12-25/jogo-teste/`. O MaxDevMod atual, que roda no jogo, tem 13.647 triângulos.
  - Bermuda: reta de frente e de trás, sem afinar no joelho; **de lado fica como o pano caiu** (o dono pediu folga só na
    largura); bolso medido em volta da perna. Agachando, a barra dobra como um anel só e a pele só é escondida bem para dentro
    (7,5 cm), senão aparece um recorte no joelho.
  - Calçado (`10_calcado.py`): moldado no pé do corpo; o chinelo prende no vão do dedão; o sapato esconde o pé e, com `calca`,
    o cano some dentro da barra.
  - Cabelo: fios em tiras com transparência, sobre uma capa fina que tapa os vãos.
- **Regras de troca** (`regras.json`; o jogo e o Launcher devem seguir as mesmas): uma peça por lugar; chapéu e cabelo dividem o
  lugar da cabeça; com `comprida` o relógio sai sozinho (pedido do dono).
- `vestir_previa.py` veste e fotografa: a pele bem dentro da roupa e o cós sob a camisa são escondidos; o jogo vai precisar disso.
- Triângulos hoje: corpo ~27 mil, camisas ~10 a 20 mil, cabelo ~23 mil, sapato ~5 mil, chinelo ~2 mil. É demais para o jogo (padrão: 6 a 12 mil no total).
- Falta: outros cabelos; unhas; pulseira e camisa de frio; a troca de peças no jogo; a
  conversão do modelo.

**Segundo: o Tatuado (`wt`)**, cena `personagem_scs/fonte/cenas-2026-12-22/tatuado.blend` (malha `tatuado`, 5922
triângulos, 41 ossos). Já está sem camisa e as animações nasceram nele.

- **Saem limpos** (peças soltas da malha): óculos, colar e pingente, relógio/pulseira, corrente da calça. Por baixo
  dos óculos **não há olhos pintados** (manchas pretas na textura): teriam de ser feitos.
- **Precisam ser feitos** (tudo na mesma malha do corpo): alto da cabeça (hoje é o cabelo), pernas (hoje é a calça) e pés
  (hoje é o tênis).
- **Pintura**: tirar as tatuagens da pele (peito, costas, braços, pescoço): a textura é
  toda em pedacinhos, quase toda a pele teria de ser refeita.
- A mão tem polegar e indicador; os outros dedos vão juntos.

Falta: fazer o corpo limpo (de cueca boxer ou short), mostrar a prévia ao dono, definir como o jogo troca as peças e
colocar no jogo (a conversão foi resolvida em 2026-12-25). Nada foi mudado no jogo.

## No mod, como personagem de teste (25/12/2026)

É o oitavo da lista (`wb`, "Novo (teste)"), com uma roupa só: camiseta, calça, cabelo, sapato e barba rala.

- O esqueleto é o do MaxDevMod (`wx`), osso por osso: só muda a marca de 8 bytes, tirada do nome. As 28 animações são as dele,
  copiadas por `tools/personagem/base/15_reusar_animacoes.js` (as 4 convertidas de verdade saíram idênticas).
- Celular e bico: `13_vestir_para_o_jogo.py` com `MAO=<cena do wx segurando>|<textura>` (`wx_phone.blend|phone_tex`,
  `wx_nzbody.blend|nozzle_tex`).
- Sem cabeça (primeira pessoa): a pele por baixo da roupa não existe, então `exportar_scs.py` fecha o pescoço.
- Cenas e arquivos do jogo: `personagem_scs/fonte/base-2026-12-25/jogo-teste/`.
- Falta: trocar as roupas no Launcher e no jogo.

### Correções depois do primeiro teste no jogo (25/12/2026)

- Manga curta: a pele agora vai 11 cm para dentro da manga; com 6 cm, o corte dela aparecia em dentes com o braço dobrado.
- Braços cruzados e mãos na manivela têm pose própria dele (`gestos.py` e `girar_manivela.py`, cena com o nome `base`).
  Por isso `gesto_1`, `gesto_2` e as três da manivela deixam de ser cópias do MaxDevMod e precisam ser convertidas para ele.
- Calça refeita pela foto que o dono mandou: gancho baixo, V fino entre as pernas. A primeira, justa, o dono achou feia ("despegada"): ficou solta, larga até a barra, com dobras (`vinco` em `campos.py`). A barra segue a canela e não o pé.
  `6b_folga_calca.py` parte da calça como o pano caiu (`calca_como_caiu.blend`) e dá a largura de cada altura; `7_pintar_roupa.py` pinta o jeans.

## O modelo do dono (25/12/2026) — é este que vale agora

O dono fez um modelo no Hyper3D e pediu para usar ele no lugar do corpo anterior ("esse modelo esquece ele"). O `wb` do
mod passou a ser este. Fonte: `personagem_scs/fonte/modelo-dono-2026-12-25/`; para ver, `personagem_vestido_7.blend`.

- **Escolhas**, no objeto `OPCOES` da cena: cabeca (0 careca, 1 máquina 1, 2 cabelo, 3 chapéu, 4 chapéu de palha), barba (0 a 5),
  oculos, camisa, relogio, calca e tenis (0 tira; sem calça fica de cueca boxer). Regras: chapéu tira o cabelo e deixa a máquina 1; manga comprida tira o relógio.
- **Scripts** (`tools/personagem/base/modelo_dono/`), nesta ordem: `veste1.py` (roupas no corpo), `pele.py` (cor da pele),
  `cabeca.py` (cabelo e barbas de `pelos.py`, chapéus, relógio e as escolhas; o de palha é `palha.py`, com os desenhos de
  `palha_desenho.ps1`), `jogo1.py` (vai para o esqueleto do jogo e fica com 30 mil triângulos), `mao.py` (celular e bico).
- **Camisa em um pano só** (`pano.py`): vinha em três peças soltas (corpo e duas mangas), e a emenda abria com o braço no alto.
  As peças são cortadas e costuradas com os braços abertos a 55 graus e voltam ao lugar de braço abaixado. Quanto cada ponto segue o
  braço é gravado antes da redução: um grupo auxiliar entra na conta dos ossos e corta o movimento pela metade.
- **Sovaco:** a lateral do corpo da camisa fica presa ao tronco; só os últimos centímetros da cava seguem o braço.
- **Manchas azuis e ombro** (prints do dono): `tom.py` iguala a cor do pano, que vinha com sombra pintada na textura. O alto do
  ombro segue o ombro e só depois da junta gira com o braço (`pano.py`): antes afundava ao lado da gola nos dois gestos de braço no alto. O dono quer a altura do ombro igual com o braço abaixado:
  depois de `jogo1.py` (salvo como `teste_v4.blend`), `suave.py -- 45 <saida> .22 .02` suaviza o alto do ombro e prende a pala da camisa ao pano,
  e `trava.py` põe cada ponto onde estava em `teste_v3.blend`, na pose parada. Para ver: `animacao_bracos_no_alto_3.blend` (`ver.py`, `tocar.py`).
- **Ombro que parecia deslocado com os braços no alto:** a animação do Mixamo não sobe o osso do ombro, e o braço saía de baixo.
  `ombro_sobe.py` sobe o ombro até 18 graus conforme o braço levanta (com 28 aparece degrau). Roda em todos os quadros de
  `gandar_1` a `3`, `gesto_1` e `gesto_2`; `polegar.py`, em seguida, abre o dedão para o lado da palma (apontava para a frente).
- **Morrinho debaixo da axila** com os braços no alto: a cava ficava presa ao tronco e pendia. `axila.py -- <teste2> <previa18> <saida> 55`
  faz 55% dela subir com o osso do ombro (com 100 a lateral estufa), igual com o braço abaixado. O dono aprovou: não mexer mais.
  Dar mais ou menos braço a esses pontos piorou em todas as tentativas. Tudo junto e no pacote do jogo: `gestos_jogo.sh`.
- **Chapéu de palha:** o cordão segue o print do dono: quase um V, curva mínima, sem balanço.
- **No jogo** está com uma roupa só: cabelo, barba rala, Juliet, camisa, jeans e tênis. Os cinco modelos passam pelo conversor da
  SCS. `gesture1`, `gesture2`, `gwalk1` a `gwalk3`, `crank`, `crup` e `crdown` são próprios dele; as outras animações são as do `wx`.
- **Personalizar** (pedido do dono, 25/12/2026), só para ele (`CHARACTER_DRESSED`), em Personagem, no Launcher: pele, cabelo, chapéu e boné,
  barba, óculos, camisa, calça e calção, calçado, relógio e corrente, com cores na pele, no chapéu, na camisa longa, na calça e no calção. O chapéu esconde o cabelo e a manga longa, o relógio (`CharacterOutfit::worn`).
  - O modelo tem todas as peças (`pecas.py`, `junta.py`, `pele_axila.py` 6 0 1, `fecha.py`, `converte.sh`), e o `.pmd` tem 65.472 variantes mais a
    `default` (346 nos modelos sem cabeça) e 65.520 looks (13.230 nos sem cabeça, que não têm cabelo). Os dois têm de ficar abaixo de 65.536 (suposição,
    16 bits; o script recusa mais), e **não cabe mais nada**: peça ou cor nova pede tirar outra combinação ou passar a cor para outro lugar. Por isso a
    botina não aparece só com a cueca, o moletom não tem corrente nem vai sem calça, e falta uma mistura de cores (`Outfit::look`: grisalho, Juliet
    de armação dourada e a 3ª cor do chapéu usam a 1ª do chapéu). Peça = variante; cor = look: `16_aparencias.js` faz de cada peça uma parte do modelo (`.pmg`) e cada variante liga só as que ele veste. **Rodar depois de
    todo `converte.sh`**, para os cinco modelos (grava o `.pmd` e o `.pmg`). A primeira versão usava looks com um material transparente
    nas peças tiradas, e no jogo ficava uma sombra do outro chapéu.
  - A variante é `p` + cabeça, barba, óculos, camisa com relógio, calça, calçado e corrente, um dígito cada, depois do 9 uma letra (`Outfit::variant`); o look é `c` +
    pele, cor da camisa, da calça, do chapéu, do calçado, da Juliet e do cabelo (`Outfit::look`). O jogo pergunta os dois ao dono do boneco por funções virtuais
    (a 7 é a variante, a 6 o look); o plugin responde por elas só enquanto o cria
    (`person.rs`, `given_look`) e refaz o boneco quando a escolha muda. O campo `+0x100` do dono é o nível de detalhe, não o look
    (a primeira versão errou aí e ficava sempre a roupa padrão).
  - A escolha tem 28 bits: vai nos bits 8 em diante de `character_person`, nos 4 a 6 e, o último, no número da pessoa (`person_word`). No Convoy,
    os mesmos 4 bytes no pacote `A`. Os dois jogadores precisam da mesma versão para ver a roupa certa.
  - **Moletom e cor de cabelo e barba** (26/12/2026, aprovados pelo dono): moletom com o capuz abaixado ou na cabeça (no lugar do chapéu), em preto com
    vermelho, cinza, azul-marinho e verde com laranja; cabelo e barba castanho, preto, loiro, ruivo ou grisalho (`_2` a `_5` das texturas). A pele
    escura não escolhe mais o cabelo preto sozinha. Scripts: `moletom.py`, `desenha8.ps1`, `png_tga.ps1`, `pelo_cor.ps1`, `moletom_jogo.py`
    (cena para o conversor) e `miniaturas.py` (fotos do Launcher; `SO="shirt_4 shirt_5"` faz só essas).
  - **Acessórios de 26/12/2026** (fotos do dono; marcas trocadas por desenhos nossos, porque o mod é público): bonés caminhoneiro e bege, chapéu de
    aba larga `#NO12`, óculos de metal e quadrado, camisas Brasil e Florida, calção (liso e quatro jeans), botina marrom e caramelo, chinelo,
    relógio de aço e correntes. Scripts em `personagem_scs/fonte/modelo-dono-2026-12-25/personalizar/oficina`.
  - A botina segue a forma da ficha do dono, não o pé: meio com uns 85% da largura do peito do pé, bico alongado. O pé some dentro dela.
  - No Blender, osso que a animação não mexe fica como a última deixou (a mão direita aparecia torcida); no jogo ele volta ao repouso.
    Zerar a pose antes de trocar de ação.
- **Braços no alto refeitos (26/12/2026, aprovado e instalado; falta o teste no jogo).** O esqueleto só do base tem agora 63 ossos: os 49 e
  14 auxiliares (`l_`/`r_` axila, meio, braco, cotovelo, om1 a om3; o cotovelo é filho do braço, os outros do ombro). O osso do braço
  também sai até 7 cm quando ele levanta. O repouso do modelo passou a ser **de braços abaixados** (quadro 60 do parado), então toda
  animação `.pma` dele precisa dar a posição de todos os ossos. Scripts em `tools/personagem/base/bracos/`: `ajusta.py` (pesos),
  `normais.py` (luz), `mao.py` (celular e bico no repouso novo), `anim_bracos.py` (passa as 28 animações), `do_arquivo.py` e `ve4.py`
  (foto lida do próprio arquivo do jogo). Os outros personagens não mudaram. Cópia das animações, da cena final (`bracos_final.blend`):
  `personagem_scs/fonte/modelo-dono-2026-12-25/personalizar`.

## Bico da bomba (26/12/2026)

- Modelo próprio feito pelas fotos do dono, com a marca MAX DEV; scripts em `tools/personagem/base/bico/`.
- `wb_nozzle` (corpo com cabeça) e `wb_nzbody` (primeira pessoa) seguram o bico; animações `fuel` (parado) e `nzwalk` (andando).
- `tabela.py` calcula onde a mangueira sai do bico em cada quadro: o resultado está em `crates/plugin/src/character/hose_end.rs`. Mudou o bico ou uma das duas animações, refaça a tabela.
- **Os outros sete personagens (27/12/2026)** seguram o bico solto (`mover.wp_nozzle`), que o plugin põe na mão pela mesma tabela de `hose_end.rs`. `outros.py` faz o `fuel` e o `nzwalk` de cada um, com a mão direita levada até esse ponto; `outros.sh` roda os sete e `ve_outros.py` tira as fotos. Os `xx_nzbody` antigos não são mais usados. Mudou a tabela, refaça os sete. Cópias em `personagem_scs/fonte/bico-outros-2026-12-27`.
- `bico_bin.py` gera `crates/setup/assets/nozzle.bin`, o bico solto (no tanque).
- O jogo só desenha a frente de cada face: uma peça com o lado de fora virado para dentro some no jogo, embora apareça no Blender. Confira com `use_backface_culling` nos materiais. No moletom, `vira.py` virou a barra, os punhos, a bandeira e o capuz abaixado; `avesso.py` deu avesso preto ao capuz e aos punhos.
- Textura `.tga` sem compressão tem o tipo 2 no byte 2 do cabeçalho; com 10 (RLE) e dados crus o conversor embaralha tudo.

# Sujeira: ajuste por situação, perfis e lama só com chuva (09/12/2026)

## O que o dono vê

No celular do jogo, app **Caminhão**, seção **Sujeira & Lavagem 3D**:

- **Perfis**: Off, Leve, Realista, Intenso, Teste e **Pers.** (Personalizado). Escolher um perfil muda todos os
  controles; mexer em qualquer controle passa para Personalizado, guardando os valores. Os perfis Leve, Intenso e
  Teste sujam no mesmo ritmo dos níveis antigos.
- **Velocidade da sujeira**: um controle por situação, de "Mais devagar" a "Mais rápido". Cada 5 passos dobram
  (ou cortam pela metade) a velocidade; vai de ×0,25 a ×12 do Realista.
- **Lama depois que a chuva para**: de 0 (seca na hora) a 10 horas do relógio do jogo.

## As situações e a velocidade de cada uma (no perfil Realista)

O número é o quanto da camada (0 a 100 %) entra por segundo a ~80 km/h no Realista; parado não suja.

| Situação | O que acontece | Velocidade |
|---|---|---|
| Asfalto seco | Poeira fina e fuligem | muito lenta (~0,005 %/s de poeira, ~0,003 %/s de fuligem: horas) |
| Asfalto molhado | Respingo cinza de água com fuligem (textura nova) e pouca lama | ~0,06 %/s de fuligem (~25 min até cobrir) |
| Terra, cascalho e grama secos | Só poeira (antes também um pouco de lama) | terra ~0,3 %/s, cascalho ~0,34 %/s, grama ~0,08 %/s |
| Terra, cascalho e grama molhados | Lama; a poeira que já estava vira lama | terra ~0,8 %/s, cascalho ~0,6 %/s, grama ~0,6 %/s (×1,4 com chuva forte) |
| Estrada de lama molhada | Lama pesada (os mapas brasileiros marcam essas estradas como "neve") | ~0,6 %/s |
| Chuva limpando | Tira a poeira, amolece a lama (fica pelo menos metade), um pouco da fuligem | poeira ~0,7 %/s com chuva forte a 80 km/h |
| Lavagem no posto | Pelo botão, parado no posto | ~35 %/s: alguns segundos |
| Secagem da sujeira | A lama molhada secando | ~1 a 3 %/s de umidade (mais rápido andando) |

A lavagem com a WAP (a pé) e o "voltar a sujar" da parte lavada não têm controle próprio.

## Lama só quando faz sentido

Antes, numa estrada de terra **sem chuva** o caminhão às vezes ficava cheio de lama. Duas causas, achadas no código:

1. Os mapas brasileiros dão às estradas de lama o material **"snow"** (para o caminhão escorregar), e o MaxDevMod trata
   "snow" como lama **sempre**, molhado ou seco.
2. Terra, cascalho e grama secos também juntavam um pouco de lama (em ~35 minutos de estrada de terra seca, lama cheia).

Agora: no seco, terra, cascalho, grama e estrada de lama dão **só poeira**. Lama só com o chão molhado: chovendo agora,
ou pelo tempo de "Lama depois que a chuva para" depois que a chuva para (Leve 45 min, Realista 1 h 30, Intenso 3 h,
Teste 10 min de jogo).

**Por que minutos do relógio do jogo, e não reais:** a chuva do jogo é marcada pelo relógio dele (o tempo até mudar o
tempo, a umidade da estrada), e dormir ou pular horas tem que secar o chão. Na estrada o relógio do jogo anda bem mais
rápido que o real, então 1 h 30 de jogo são poucos minutos reais; nas cidades ele anda mais devagar. A umidade da
estrada que o jogo dá continua alta muito tempo depois da chuva, por isso ela não decide mais sozinha: se o jogo abre
com a estrada molhada (um save feito na chuva), conta como se a chuva tivesse acabado de parar.

## Textura nova: respingo de asfalto molhado

Das imagens do dono em `Documents\MaxDevModeferencias\sujeira-asfalto` (1 leve e 2 média; a 3 é lama de terra e
ficou de fora), pelo script `tools/sujeira/fazer_respingo.py`: 6ª camada das texturas (`assets/dirt/spray.rgba`,
512 px, repete nos dois sentidos, de cima para baixo como os escorridos). No caminhão, a fuligem do asfalto molhado
começa com os pingos finos e, conforme junta, vira o respingo que escorre em filetes, cinza e um pouco quente,
mais escuro molhado.

## O que falta testar no jogo

- [ ] Estrada de terra (ou de lama de mapa brasileiro) **sem chuva**, alguns minutos: só poeira, nenhuma lama.
- [ ] A mesma estrada **com chuva**: vira lama. Depois que a chuva para, continua sujando de lama pelo tempo escolhido e
      depois volta a dar só poeira.
- [ ] Asfalto com chuva: aparecem os pingos cinza finos embaixo, e com o tempo os filetes escorrendo.
- [ ] Trocar o perfil (Leve → Intenso): os controles mudam juntos. Mexer num controle: o perfil vira "Pers.". Fechar
      e abrir o jogo: Personalizado continua com os mesmos valores.
- [ ] Teste: sujar bem rápido e lavar no posto bem rápido.

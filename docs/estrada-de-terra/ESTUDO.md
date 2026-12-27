# Estrada de terra realista: estudo (2026-12-25)

Pedido do dono: terra realista, pneu afundando, barro quando chove, caminhão atolando (afunda mais) e marca do pneu
depois que passa. **Só estudo: nada foi mudado no código nem testado no jogo.**

## O que já existe no mod

- Tipo de chão sob cada roda (`truck/trailer.wheel.substance`), posição das rodas, giro, suspensão, até 4 carretas.
- Chuva e chão molhado, com secagem em minutos do jogo (`dirt.rs`, `AfterRain`).
- As texturas do jogo de antes da luz (`SAVED_ALBEDO`, `SAVED_GBUF_NORMAL`, `SAVED_GBUF_SPEC`), a profundidade e a
  marca de quais pixels são roda (`dirt_render.rs`).
- Cor da terra lida da imagem (`ground colour`), para o barro combinar com cada lugar.

## O que o jogo tem (`material/material.db`, lido do jogo instalado)

| Chão | Aderência parado / patinando | Resistência ao rolar (`pt_crr`) |
|---|---|---|
| road (asfalto) | padrão do jogo | 0,02 |
| road_dirt | 0,65 / 0,55 | 0,05 |
| dirt | 0,55 / 0,45 | 0,05 |
| grass, gravel | 0,50 / 0,40 e 0,55 / 0,45 | 0,15 |
| snow | 0,20 / 0,15 | 0,037 |
| ice | 0,10 / 0,07 | 0,008 |

O arquivo não tem valor separado para terra molhada. A tabela viva foi achada antes em `exe+0x3674630`
(`docs/personagem/INVESTIGACAO.md` §7.7; endereço daquela versão, a reencontrar pelo formato). Nenhum mod da pasta do
dono mostrou um `material.db` próprio pela nossa leitura (um pacote trancado pode não ter aberto).

## Parte por parte

| Parte | Dá? | Como | Risco |
|---|---|---|---|
| Marcas de pneu | Sim | Guardar o rastro de cada roda na terra e desenhar o sulco (cor e relevo) antes da luz | FPS; o SnowyMoon também redesenha a estrada |
| Barro na chuva | Sim | Escurecer, alisar e dar brilho de molhado só onde o chão é terra, pela chuva e secagem que já temos | Separar terra de asfalto na imagem, longe das rodas |
| Pneu afundando | Só visual | Barro cobrindo a parte de baixo do pneu e borda no sulco | O chão do jogo é rígido: a roda não desce de verdade |
| Atolar | Provável, falta provar | Na chuva, baixar a aderência e subir a resistência da terra na tabela viva; devolver ao secar e ao sair | Mexe na física: vale também para o trânsito; pode prender o caminhão |

Atolar: nunca no TruckersMP; no Convoy, estudar antes. Precisa de intensidade no Launcher e de um jeito de sair
(reboque do jogo, ou a aderência voltar aos poucos). A sonda nasce atrás de chave no administrador.

## Ordem proposta

1. (Feito em 2026-12-25 e desligado: o dono deixou a estrada de terra para depois. `TESTES.md`.) Marcas de pneu do caminhão e das carretas, com limite de distância e de quantidade; medir o FPS.
2. Barro na chuva e barro subindo no pneu.
3. Sonda, atrás de chave: achar a tabela, só ler e comparar com os valores acima. Depois, mudar um valor e devolver.
4. Atolar, só se a etapa 3 funcionar bem.

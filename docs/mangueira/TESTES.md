# Mangueira de ar: o que testar no jogo

## Presa no lugar e bico para o vidro (2026-12-23)

Pedido do dono: presa no lugar como a tela e o rádio, e o bico para o vidro, um pouco de lado.

O que mudou: a base e a pistola são levadas, na linha do olhar, até encostar no que a cabine tem atrás delas (o que fica
solto no ar parece andar quando o jogo inclina a cabeça do motorista). A medida só acontece com a peça à vista na tela.
O bico salvo antes (inclinado 85° para cima) é virado uma vez: 15° para a esquerda, sem inclinação. A pistola guardada
não balança mais de lugar, só inclina um pouco com o caminhão.

- [ ] Bico guardado: aponta para o vidro, um pouco de lado.
- [ ] Bico na mão: aponta para a frente, e o ar sai por ele.
- [ ] Olhar para a base e para a pistola uma vez: cada uma encosta no painel.
- [ ] Depois, virar a câmera e trocar de banco: as duas ficam no lugar.
- [ ] F9 (ou "Mover com o mouse" no celular): botão esquerdo põe no painel, direito move solto, rodinha gira o bico; F9 ou Esc salva.
- [ ] "Encostar no painel" no celular; "Trás" e "Frente" deixam onde a pessoa colocou.
- [ ] Fechar e abrir o jogo: tudo no mesmo lugar.
- [ ] O rádio PX continua funcionando com o mouse (tecla Home).

## O bico parecia virado para o motorista (2026-12-24, foto do dono)

A direção já era para a frente, mas o desenho comparava a profundidade ao contrário da do jogo (lá, o perto vale mais): o bico, na ponta
de longe, era pintado por cima da pistola. Corrigido em `air_hose.rs` (teste `the_hose_is_drawn`). A tecla Menu também aparecia como "0x5D".

- [ ] Bico na mão: vejo as costas da pistola (o botão prateado) e o bico aponta para longe de mim, um pouco para a esquerda.
- [ ] As voltas da mangueira não parecem mais do avesso.
- [ ] A lista de teclas mostra "Menu" para guardar a mangueira.

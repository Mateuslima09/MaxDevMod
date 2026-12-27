# Marcas de pneu na terra: testes

**Guardado para depois (pedido do dono, 2026-12-25): desligado no código.** Para religar: `ENABLED` em `tire_tracks.rs`
e a linha nas notas da versão.

Código: `crates/plugin/src/tire_tracks.rs`. Um mapa do relevo do chão (102 m de lado, células de 5 cm) acompanha o
caminhão; cada roda em terra, cascalho, grama, neve ou barro aperta o sulco nele, e uma passada no fim do quadro o
desenha sobre a imagem, pela profundidade. Só aparece com a sujeira ligada, visto de fora da cabine, e só para o caminhão e
as carretas do jogador. Desligado no TruckersMP. Não muda o chão nem a direção.

No computador (2026-12-25): sulco no lugar certo e em mais nenhum, 2ª passada mais funda, mapa que anda e esquece, nada
quando o que se vê está 1 m acima ou abaixo da marca. Desenho: 0,032 ms por quadro em 1920x1080 na placa do dono (sem o jogo;
não inclui o processador). Prévia: teste `tyre_tracks_picture`.

## No jogo (dono)

- [ ] Estrada de terra seca, câmera de fora: marcas leves atrás das rodas, grudadas no chão ao girar a câmera.
- [ ] Na chuva: marcas mais fundas e escuras.
- [ ] Passar de novo no mesmo lugar: afunda mais.
- [ ] Asfalto: nenhuma marca.
- [ ] Marcas não aparecem por cima do caminhão, das rodas nem do personagem a pé.
- [ ] À noite e com o SnowyMoon: sem piscar nem mancha estranha.
- [ ] FPS igual ao de antes (com a chave da sujeira ligada, `dirt cost` no log mostra `tyre tracks`).

## Limites

- De dentro da cabine e nos espelhos não aparecem ainda.
- Somem quando o caminhão se afasta (~50 m) e ao fechar o jogo.
- As marcas dos outros jogadores e do trânsito não são feitas.

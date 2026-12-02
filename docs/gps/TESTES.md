# GPS do Maps (rota do jogo): o que falta testar

Atualizado em 02/12/2026.

## Rota fora da estrada (02/12/2026)

Antes, ao sair um pouco da estrada (pátio, acostamento largo, atalho pela grama), a rota sumia do Maps. Agora o Maps
segura a rota enquanto o jogo ainda estiver navegando (distância até o destino maior que zero), por até 90 segundos
sem conseguir lê-la, e aceita a "perninha" que o jogo desenha entre o caminhão fora da estrada e a estrada.

- [ ] 1. Com uma rota (frete ou ponto marcado no mapa), sair da estrada para um pátio ou gramado e parar: a rota
      **continua** no Maps.
- [ ] 2. Voltar para a estrada: a rota segue normal (a seta e a próxima manobra voltam a andar).
- [ ] 3. Começar um frete com o caminhão parado dentro de um pátio de empresa: a rota aparece no Maps antes de sair do
      pátio.
- [ ] 4. Cancelar a rota no GPS do jogo: ela **some** do Maps na hora (não fica presa).
- [ ] 5. Se a rota ainda sumir fora da estrada: mandar o `app.log` do MaxDevMod (pasta de logs em Documentos) (procurar a linha
      `route: the game's route doesn't read`, ela diz o que o jogo guardou na rota).

## Estradas cinzas tortas no Mapa Vivo (02/12/2026)

No mapa de Minas Gerais (Mapa Vivo), as estradas cinzas cruzavam a rota vermelha nas curvas (perto do Posto Xavante):
o arquivo lido do jogo lista as estradas de trás para frente, e a curva saía para o lado errado. Agora cada estrada é
virada para o lado que os nós dela apontam. O Mapa Vivo é montado de novo sozinho na primeira vez (versão 5).

- [ ] 6. No Maps em MG, perto do Posto Xavante (MG-050): as estradas cinzas ficam **por baixo** da linha vermelha nas
      curvas, sem cruzar nem sair para o lado.
- [ ] 7. Olhar outras estradas de MG longe da rota: as curvas seguem o desenho do mapa do jogo.

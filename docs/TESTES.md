# O que falta testar no jogo

Índice de todas as listas de teste (01/12/2026). Cada recurso tem a lista completa na pasta dele; aqui fica o que
importa primeiro.

**Como usar:** faça o **roteiro rápido** numa sessão normal de jogo (uns 30 minutos). Marque `[x]` no que funcionou. O
que falhar, anote o que aconteceu (ou mande um print) e diga o número do item. Depois, se quiser ir mais fundo, cada
recurso tem a sua lista na tabela do fim.

---

## Roteiro rápido (uma sessão de jogo)

Antes de abrir o jogo:
- [ ] 1. Abrir o **MaxDevMod Launcher** pelo atalho: a Visão geral diz "Tela do caminhão: Ligada — Rodando dentro do Launcher".
- [ ] 2. **Celular e volante**: a câmera do celular lê os 3 códigos QR (com o logo no meio).
- [ ] 3. Fechar o Launcher pelo **X**: ele vai para perto do relógio, não fecha.

Jogando (ETS2, Eldorado):
- [ ] 4. Abrir o jogo **sem abrir nada antes**: o Launcher abre sozinho, escondido; no Gerenciador de Tarefas aparece
      `MaxDevMod.exe` (antes da Etapa 5, `maxdev-launcher.exe`) e **não** `westplay.exe`.
- [ ] 5. **Tela do caminhão** liga; tocar uma música no **YouTube** e no **Spotify**.
- [ ] 6. **Maps** mostra o mapa do Eldorado (Mapa Vivo), com a inclinação e as cores novas.
- [ ] 6b. **GPS fora da estrada**: com uma rota, sair um pouco da estrada (pátio, gramado): a rota continua no Maps.
- [ ] 7. **Celular do jogo** (Alt+4) abre; chega uma **notificação** (Nupay, frete ou caminhão).
- [ ] 7b. **YouTube no celular** (Alt+4): tocar um vídeo, rolar a lista e trocar Ajustes › Aparência entre claro e escuro; o jogo não deve perder FPS com o vídeo tocando.
- [ ] 8. No Launcher, com o jogo aberto: **trocar o papel de parede** (Multimídia) muda a tela na hora; **Contas** deixa
      entrar e sair sem fechar nada.
- [ ] 9. **Modo Personagem** (F8): descer do caminhão, andar, voltar.
- [ ] 9b. **Trocar de assento** (câmera 1, caminhão parado): olhar para o banco do passageiro, aparece o balão "E · Ir
      para o banco do passageiro"; apertar E leva a câmera até lá. Depois a cama e de volta ao motorista. A pé, entrar
      pela porta do passageiro senta no banco do passageiro ([lista completa](personagem/TESTES.md#assentos-na-cabine)).
- [ ] 10. **Frete**: pegar a nota fiscal com o conferente; **engate manual** (quinta roda e pés de apoio).
- [ ] 11. **Abastecimento** a pé na bomba e pagar o frentista.
- [ ] 12. **Câmera de ré** ao dar ré com a carreta.
- [ ] 12b. **Câmera de ré na Scania mod (TCD Scania S)**: dar ré e ver se a imagem acompanha sem travar. Se travar, mandar o `Documents\WestPlay\logs\plugin.log` (as linhas `camera frame` dizem de que espelho veio a imagem).
- [ ] 13. **Tela flutuante** na cabine.
- [ ] 14. **Suspensão automática** numa estrada ruim; **fadiga de freio** numa descida longa (som e aviso).
- [ ] 14b. **Aviso de radar**: perto de um radar, bipe + voz "Radar de 60 quilômetros por hora à frente" e o cartão em cima da tela (Ajustes › Radar).
- [ ] 15. **Volante pelo celular** (código QR do Volante).
- [ ] 15b. **Caixas de som da cabine**: no Launcher, **Som da cabine**, arrastar uma bolinha e ouvir a música do
      YouTube mudar de lugar; no jogo, Ajustes › Som › Posicionar alto-falantes na cabine, pôr uma com 1/2/3 e Enter.
- [ ] 16. Fechar o jogo: o Launcher fecha junto (se a janela estava escondida).

No ATS:
- [ ] 17. Abrir o ATS: tela do caminhão e Maps funcionam.

Só se quiser testar de verdade (apaga tudo):
- [ ] 18. **Desinstalar** no Launcher: some plugin, contas, mapas e o programa; o jogo abre normal. Depois reinstalar.

Novos (01/12/2026, tarde):
- [ ] 19. **Abertura da tela do caminhão**: ao ligar o caminhão, a tela toca a mesma abertura escolhida no Launcher
      (Configurações → Abertura), sem o logo da marca antes. Trocar no Launcher (Ignição, Caminhão, Velocímetro,
      Desligada) e ligar o caminhão de novo: muda junto. Desligada: a tela liga direto.
- [ ] 20. **Travadinhas ao entrar**: no OK do aviso de mods e no **Dirigir**. Na **primeira** vez depois desta versão ainda
      pode travar um pouco (o plugin prepara os desenhos e guarda); da **segunda** vez em diante não deve travar. A pasta
      `Documentos\WestPlay\shaders` aparece com uns arquivos `.cso`.
- [ ] 21. **Mapas** no Launcher: cada aba mostra o mapa e, embaixo, o perfil ("Perfil …").

Novos (09/12/2026):
- [ ] 22. **Sondas desligadas**: com tudo desligado no Launcher (Administrador › Sondas e diagnósticos), andar numa
      cidade grande: o jogo deve estar bem mais leve que antes. O `plugin.log` não deve mais ter linhas `dirt probe:`,
      `brake smoke:`, `brake fade:`, `new texture` nem `luz da cabine: 10 s` a toda hora.
- [ ] 23. **Ligar uma sonda**: na mesma tela, ligar a chave geral e "Freio": com o jogo aberto, as linhas `brake fade:`
      voltam ao log em segundos (sem reiniciar). Desligar: param. O log diz `probes: on brakes` / `probes: all off`.

- [ ] 24. **Sujeira sem lama no seco**: estrada de terra sem chuva dá só poeira; com chuva, lama (e pelo tempo escolhido
      depois). Celular › Caminhão › Sujeira: perfis e controles por situação. Detalhes em `docs/sujeira/AJUSTES.md`.
- [ ] 25. **Zoom a pé**: em terceira pessoa (V), a rodinha do mouse para a frente aproxima a câmera e para trás afasta
      (de 2,3 m, do peito para cima, a 8 m), sem trancos. Perto de uma parede a câmera continua chegando mais perto sozinha. Com o celular
      aberto, a rodinha rola o celular e não mexe no zoom. Sair e voltar a pé mantém a distância escolhida.
- [ ] 26. **Mapa Vivo com as sondas desligadas**: depois de uns 30 s dirigindo, o `plugin.log` tem
      `mapa vivo: mapa gravado em ...` mesmo com a chave "Mapa Vivo" desligada (só o relatório `mapa-vivo-sonda-5.txt`
      precisa dela).
- [ ] 27. **PRF na balança**: parar numa balança e ver o aviso do jogo: o motor trava, o policial aparece; descer (F8),
      chegar perto e apertar E abre a fiscalização; ao liberar, ele vai embora. Num posto ou com a nota fiscal na
      tela **não** deve aparecer. Testar pelo celular (CNH › Serviços) e reabrir o jogo: o policial **não** volta sozinho.
      Desligar a PRF no celular e reabrir o jogo: continua desligada.
- [ ] 28. **Mochila**: tecla I abre e fecha a mochila (a pé à direita; na cabine com o porta-luvas). CNH e CRV tirados
      no app CNH Digital aparecem nela. Controles do Launcher: escolher o que aparece na barra de dicas do jogo.
- [ ] 29. **Engate**: continua como antes (sem o minigame das mangueiras, que ficou para depois).

Se o item 4 falhar (o jogo abrir o app antigo ou nada), volte para o app antigo com:
`powershell -ExecutionPolicy Bypass -File launcher\tools\etapa.ps1 -Etapa 4 -Acao voltar`

---

## Listas completas por recurso

| Recurso | Falta testar | Lista |
|---|---|---|
| Launcher, migração, Desinstalar, Celular e volante | 63 | [launcher/TESTES.md](launcher/TESTES.md) |
| Personagem (andar, interagir, pessoas) | 287 | [personagem/TESTES.md](personagem/TESTES.md) |
| Abastecimento | 95 | [abastecimento/TESTES.md](abastecimento/TESTES.md) |
| Câmera de ré | 88 | [camera-de-re/TESTES.md](camera-de-re/TESTES.md) |
| Frete (nota fiscal, engate) | 83 | [frete/TESTES.md](frete/TESTES.md) |
| Tela flutuante | 77 | [tela-flutuante/TESTES.md](tela-flutuante/TESTES.md) |
| Suspensão e fadiga de freio | 67 | [suspensao/TESTES.md](suspensao/TESTES.md) (fadiga de freio na seção D) |
| Aviso de radar | 16 | [radar/TESTES.md](radar/TESTES.md) |
| Caixas de som da cabine | 16 | [som-da-cabine/TESTES.md](som-da-cabine/TESTES.md) |
| Volante pelo celular | 49 | [volante/TESTES.md](volante/TESTES.md) |
| TikTok e LIVE | 37 | [tiktok/TESTES.md](tiktok/TESTES.md) |
| YouTube no celular/iPad (refeito em 06/12: mais leve, tema claro) | 19 | [youtube-celular/TESTES.md](youtube-celular/TESTES.md) |
| Notificações no celular do jogo | 24 | [notificacoes/TESTES.md](notificacoes/TESTES.md) |
| Tela do caminhão (mapa escondido) | 6 | [tela-do-caminhao/TESTES.md](tela-do-caminhao/TESTES.md) |
| GPS do Maps (rota fora da estrada, estradas do Mapa Vivo) | 7 | [gps/TESTES.md](gps/TESTES.md) |
| Janela do app antigo (Contas/Mapa) | 5 | [app-janela/TESTES.md](app-janela/TESTES.md) — deixa de importar quando o app antigo sair |
| GPS do jogo no Mapas | — | [gps-mods-pagos/TESTES.md](gps-mods-pagos/TESTES.md) — recurso retirado em 12/11 (o Mapa Vivo ocupa o lugar) |
| Fadiga de freio (detalhado) | — | [fadiga-freio/TESTES.md](fadiga-freio/TESTES.md) — testes numerados (A1, A2…), sem caixinhas |

Total: cerca de 980 itens. Ninguém precisa testar todos: o roteiro rápido cobre o essencial; as listas servem para
quando um recurso der problema ou for mexido de novo.

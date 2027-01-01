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

## Fome, sede, sono, bexiga e estresse (28/12/2026, falta ver no jogo)

- [ ] No celular, app Motorista: vem Desligado, sem anéis no jogo. Escolher Teste mostra os cinco anéis; fome, sede e sono caem em minutos, bexiga e estresse (só dirigindo) sobem.
- [ ] Os anéis ficam nítidos, acima do HUD de freio; tamanho, opacidade e lugar mudam na hora; Alt+8 esconde e mostra.
- [ ] Os anéis somem no menu e com o jogo pausado, e aparecem na cabine e a pé.
- [ ] Comer e beber pela mochila sobe o anel certo; café e energético sobem um pouco o sono.
- [ ] Sono abaixo de 25, andando: os olhos pesam de vez em quando. Abaixo de 10: fecham uns 2 segundos (1,2 acima de 60 km/h).
- [ ] Na cama, parado: aparece "Enter, Deitar e dormir". Enter não faz mais nada no jogo; a tela escurece, o sono enche e o motorista volta ao banco.
- [ ] Olhando para outro banco a partir da cama, o E continua trocando de assento.
- [ ] Dormir pelo descanso do próprio jogo também enche o sono.
- [ ] Fechar e abrir o jogo mantém os níveis.
- [ ] Mão na cabine (29/12/2026: antes o passo dela só rodava a pé e ela nunca aparecia): sentado, escolher cigarro, bebida e comida na mochila e guardar o celular; a mão aparece, com som e fumaça. O log diz `cab hands: <item>`.
- [ ] Som de fumar, a pé e na cabine: baixo (29/12/2026).
- [ ] Conveniência com ônibus ou caminhão parado na outra bomba (29/12/2026): o balãozinho fica no prédio, nunca no ônibus, e E funciona ao longo da parede toda. Se começar perto do caminhão, ele vai para o prédio enquanto você anda. Logo depois de uma atualização do mod ele pode levar uns 20 s a pé para aparecer.
- [ ] Fumar andando (29/12/2026): acenda o cigarro e ande, pare e ande de novo, também com a mão na boca: o cigarro não cai, a fumaça fica para trás e não há tranco. O amigo vê igual no comboio.
- [ ] Som de comer e de beber (29/12/2026): mordida e mastigação abafadas, sem batida de máquina; goles com o líquido descendo.
- [ ] Anéis coloridos (29/12/2026): cada um com a sua cor, vermelho piscando no crítico; no app Motorista, Cor em Brancos volta ao branco.
- [ ] Marcar a loja (29/12/2026): a pé na porta, Alt+E: aviso e balãozinho na hora, E abre; Alt+E em outra porta do posto muda, em cima da marca apaga; fechar e abrir o jogo mantém. No app Motorista, Eu marco para a busca automática, e a letra escolhida em Tecla para marcar vale na hora.
- [ ] Acesso rápido (29/12/2026): Num 2 a 5, a pé e dirigindo, com o Num Lock ligado e desligado: usa o item sem abrir a mochila e a câmera não muda; um documento abre na tela; nos menus do jogo os números são do jogo.
- [ ] Comer, beber e fumar pela mochila (29/12/2026): ela fecha sozinha e a animação começa.
- [ ] Comer e beber a pé (29/12/2026), com cada personagem: o item certo na mão, os dedos por cima dele, o pulso reto, a comida diminui a cada mordida e some no fim. Parado, andando e parando no meio, sem tranco.
- [ ] No multijogador, o personagem do amigo não pisca ao trocar de animação (29/12/2026): parar, andar, correr, agachar, pular, pegar o celular, gestos, bico da bomba.
- [x] Loja por dentro, sala simples (29/12/2026): entrar, andar, balcão e sair confirmados pelo dono, de dia.
- [ ] Loja por dentro, a de verdade (29/12/2026): no administrador do Launcher, Chave geral e "Loja por dentro (em teste)". E na porta da conveniência: aparece a loja inteira, com luz igual de dia e de noite e sem chuva. Ande por tudo: sem escorregar, sem atravessar móvel.
- [ ] Pegar produtos: olhe para a geladeira, prateleira, estufa ou café; o balãozinho mostra nome e preço, e E pega (até 10 de cada). O número na mão sobe.
- [ ] Pagar: E com a atendente abre a maquininha com o total; senha do cartão Nupay, aprovado, o dinheiro do jogo baixa e tudo está na mochila (I). Recusar com ×: os produtos continuam na mão. Sair sem pagar: não leva nada.
- [ ] Atendente: uma mulher atrás do balcão, com frases que mudam no balãozinho e um agradecimento depois de pagar.
- [ ] Banheiro: E na porta, tela preta com "Tomando banho..." e som de chuveiro por uns 7 s; na volta, bexiga vazia e estresse menor.
- [ ] Hotel, entrar (31/12/2026): no administrador do Launcher, Chave geral e "Hotel (em teste)"; Modo Personagem ligado. A pé na porta de um hotel, Alt+H: aviso e balãozinho; E entra na recepção. Alt+H em cima apaga; fechar e abrir o jogo mantém.
- [ ] Hotel, alugar: E no balcão abre a maquininha com a diária; aprovado, o dinheiro do jogo baixa e o balão da porta 101 diz "Seu por mais 24 h". Recusar com × não cobra. Sem alugar, a 101 está trancada; 102 e 103 sempre.
- [ ] Hotel, porta do quarto: E abre e fecha, com som; não atravessa a pessoa; parado no vão ela não fecha.
- [ ] Hotel, quarto: na cama, E escurece com "Dormindo..." uns 9 s e o anel do sono enche. No banheiro, E toma banho e Q usa o vaso.
- [ ] Hotel, computador (31/12/2026): no quarto 101 o monitor mostra a tela do caminhão, mesmo com o caminhão desligado. Ao lado da cadeira, E: o personagem dá a volta, senta (sem cadeira de praia aparecendo) e a câmera entra em primeira pessoa na tela; o mouse move a seta e clica.
- [ ] Hotel, computador: pesquisar no YouTube digitando no teclado (a letra E escreve, não sai); fora do campo de texto, E sai: a câmera volta, ele levanta, sai de perto da cadeira e volta a andar. E no meio do caminho também desiste.
- [ ] Hotel, som do computador: vem do lado do monitor e muda ao girar e se afastar no quarto; fora do quarto, com o caminhão desligado, para. De volta à cabine, o som do caminhão como antes.
- [ ] Hotel, caixinhas de som (31/12/2026): uma de cada lado do monitor, com luz de verdade; a música parece sair delas.
- [ ] Hotel, andar e câmera: passar pelas portas sem prender; girar no corredor e no banheiro sem a câmera sair da parede nem entrar na cabeça; sem chuva dentro.
- [ ] App Hotel no celular: quarto, tempo que falta, tecla para marcar e passo a passo; com o teste desligado, diz como ligar.
- [ ] Multijogador, com os dois na mesma versão (31/12/2026): um marca a loja (Alt+E) ou o hotel (Alt+H, os dois com o teste ligado) e o amigo vê o balãozinho no mesmo lugar em 1 ou 2 s, e entra com E. Apagada a marca, some para os dois; o dono indo embora, continua para o amigo.
- [ ] Multijogador, três jogadores (31/12/2026): dois entram na loja e somem da porta para quem ficou fora, com o nome; ao sair, aparecem de novo na porta. O mesmo no hotel. Quem está dentro não ouve de perto quem está fora, nem o contrário (o Rádio PX funciona).
- [ ] Loja por dentro depois de dividir o andar e a câmera com o hotel (31/12/2026): tudo como antes.
- [ ] Tela flutuante com espessura (30/12/2026): vista de lado tem lateral e quinas arredondadas; por trás, fundo escuro; encostada
  no painel e atrás do volante continua certa; de noite a lateral escurece com a cabine.
- [ ] Loja por dentro, chuva (30/12/2026): chovendo lá fora, dentro da loja não cai gota nem se ouve a chuva; ao sair volta a
  chover como antes. No `plugin.log`, "hooked rain's drops" e "hooked rain's dry places".
- [ ] Loja por dentro, câmera de 3ª pessoa (30/12/2026): andar entre as prateleiras, encostar na parede e girar: a câmera não dá
  tranco nem entra no personagem; de costas para a parede ela vai para o ombro; no caixa continua como era.
- [ ] Tela do caixa (30/12/2026): fica presa no monitor, sem tremer nem piscar, girando a câmera depressa e andando, com a loja vazia e com ela passando os produtos.
- [ ] Maquininha (30/12/2026): do tamanho de uma de verdade, sem sombra quadrada em volta, na loja e no frentista; a dica na loja diz "Pagar", e some com a maquininha aberta.
- [ ] Marcar a bomba (30/12/2026): parado na bomba, a pé, olhando para ela, Alt+B: aviso e balãozinho ali na hora, Enter pega a mangueira e ela sai dali. Alt+B em cima apaga; a até 4 m, muda de lugar. Longe da bomba, avisa para parar nela. Fechar e abrir o jogo mantém.
- [ ] App Abastecimento no celular: Lugar da bomba em "Eu marco" só usa as marcadas e avisa como marcar; trocar a tecla vale na hora.
- [ ] Item na mão (30/12/2026): a pé, comer, beber e fumar girando a câmera em volta, perto de prédio e longe do caminhão: ele fica na mão de todos os lados.
- [ ] Vidros da loja (30/12/2026): pelas janelas e pela porta se vê um posto, de dia e de noite conforme a hora do jogo; outra loja pode ter outro dos quatro, e a mesma loja tem sempre o mesmo.
- [ ] Interior novo (30/12/2026): produtos, tapete, mesa, revistas, freezer e frutas aparecem inteiros, sem piscar, com FPS bom; ninguém atravessa os móveis novos.
- [ ] Prateleira (30/12/2026): cada produto pego some do lugar; acabou, fica vazio e o balãozinho diz. Pago, continua vazio ao voltar; depois de 6 horas do jogo, cheio de novo. Sair sem pagar devolve tudo. Outra loja tem o seu estoque.
- [ ] Atendente passando os produtos (30/12/2026): E no caixa, a cestinha vai para o balcão, ela passa cada um no leitor com bip e a telinha soma; depois abre a maquininha com o mesmo total.
- [ ] Personagem no caixa (30/12/2026): não pisca quando a atendente passa cada produto, nem ao pegar produto da prateleira; o que fica na cestinha não muda de lugar.
- [ ] Som do vídeo (30/12/2026): YouTube tocando com o jogo pesado (cidade, andando rápido, fazendo live): o som não falha nem abaixa e volta; a boca de quem fala continua junto com a voz. No `app.log`, "the sound first" aparece uns 10 s depois de o vídeo tocar. Confirmar também no PC do amigo que reclamou.
- [ ] Caixa novo (30/12/2026): a câmera chega perto do balcão; a atendente passa com calma, sem tranco; o monitor mostra cada produto com o preço e, no fim, o total e "AGUARDANDO PAGAMENTO". A maquininha só abre com E. Fechar sem pagar: continua esperando. Andar por meio segundo: os produtos voltam para a cestinha.
- [ ] Sair sem pagar (30/12/2026): E na porta pergunta "SAIR SEM PAGAR?"; E de novo sai sem os produtos; afastar-se cancela.
- [ ] Banheiro (30/12/2026): E toma banho, com som de água; Q só usa o banheiro, uns 5 s, sem som de água e com a descarga no fim, e só a bexiga esvazia.
- [ ] Maquininha (30/12/2026): E no caixa abre direto a maquininha, sem o celular aparecer antes; o mesmo na bomba, na nota fiscal e na mochila.
- [ ] Loja (30/12/2026): os postes amarelos de fora ficam firmes ao girar a câmera; as revistas aparecem por trás; a cafeteira não pisca.
- [ ] Cervejas (30/12/2026): lata e garrafa na última porta da geladeira; pegar, pagar, beber a pé e na cabine, com a certa na mão.
- [ ] Bêbado (30/12/2026): depois de duas ou três cervejas a visão balança devagar, dobra e embaça, sem tremer, a pé e na cabine; passa em uns minutos, com banho ou dormindo. Desligar no Launcher e no app Motorista para na hora. FPS bom.
- [ ] Jogar fora e acesso rápido (30/12/2026): Jogar fora na mochila e no porta-luvas; Num 2 a 5 com CNH, CRV e teclado da central abre cada um, a pé e dirigindo.
- [ ] Mochila de 6 kg (30/12/2026): perto do limite, a loja avisa e não deixa pegar mais; no caminhão, passar para o porta-luvas libera.
- [ ] Manual por padrão (30/12/2026): sem marcar, não aparece balão de bomba nem de loja; no app Abastecimento, ligar Automático mostra o aviso de que pode errar, e os dois passo a passo aparecem.
- [ ] Cestinha (30/12/2026): ao pegar o primeiro produto ela aparece na mão, com os produtos dentro, parado e andando, sem entrar na perna; some ao pagar e ao sair. Com o celular ou um gesto, fica no chão ao lado. Nos oito personagens.
- [ ] Mãos (29/12/2026): cigarro, garrafa, lata e comida dentro da mão, sem atravessar os dedos, nos oito personagens.
- [ ] A mesma sala de dia, à noite e na chuva: ela aparece inteira? As paredes e os móveis ficam claros ou escuros? Chove dentro?
- [ ] Na sala, segurar F8 2 segundos volta para a cabine; com a chave desligada, E abre o menu de compras de antes.
- [ ] O amigo vê você comendo e bebendo, com o mesmo item, e você vê o dele (os dois na mesma versão).
- [ ] Instalação nova: HUD do freio e HUD do câmbio vêm desligados; quem já usa continua com os seus.
- [ ] Desligar a conveniência (29/12/2026): celular, Vida do Motorista, Conveniência em Não: o balãozinho some; em Sim, volta.
- [ ] Cigarro: compra na conveniência, Fumar na mochila. A pé, o personagem acende, traga quatro vezes, solta fumaça pela boca e larga o cigarro; o estresse baixa.
- [ ] Cigarro na cabine: som do isqueiro, a mão com o cigarro indo à boca, fumaça saindo da ponta e a soprada na frente, sem atrapalhar a visão.
- [ ] Comer e beber na cabine: a mão só começa depois de guardar o celular; o item é o escolhido, a comida diminui a cada mordida; sons de lata, gole, mordida e mastigada.
- [ ] A mão na cabine tem a pele, a tatuagem e a manga do personagem escolhido (testar pelo menos três, e o base de manga longa e de moletom).
- [ ] A mão some na câmera de fora e no menu, e não aparece com o personagem a pé. À noite ela escurece.
- [ ] Mijar (G): jato forte no começo, mais fraco conforme o anel esvazia, gotas no fim e mancha no chão; termina sozinho. Nada do corpo aparece.
- [ ] Com o anel da bexiga quase vazio, só saem gotas.
- [ ] Um amigo no multijogador (os dois com a versão nova) vê a fumaça, o cigarro e o jato.
- [ ] Estresse crítico: a visão treme na cabine e o coração bate; fome crítica ou aperto: não corre; sede: bordas escuras. Cada um desliga no app.
- [ ] Sons: isqueiro, tragada, sopro, zíper, jato, gotas, bocejo, barriga e coração, em volume bom.

## Sons do banheiro — gravações de verdade (31/12/2026)

- [ ] Loja e hotel, **Q** no banheiro: descarga com o botão, a água descendo e o gorgolejo no fim.
- [ ] **E** no banheiro: o registro abre e o chuveiro cai até o fim do banho, sem parecer só chiado e sem recomeçar.

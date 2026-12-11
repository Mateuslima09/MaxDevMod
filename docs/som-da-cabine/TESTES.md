# Caixas de som da cabine: o que falta testar

Feito em 10–11/12/2026 (pedido do dono: "colocar o alto-falante onde eu quiser na cabine e adicionar mais: grave
bolinha azul, médio verde, agudo/tweeter vermelho", olhando dentro da cabine com o mouse e também por uma tela no
app). Ainda **não foi testado no jogo**: os testes automáticos passam e a tela do Launcher funciona na prévia do
navegador, mas o modo dentro da cabine (desenho, mouse, teclas) e o som mudando só se provam jogando.

Precisa de: **plugin novo** (DLL) e **Launcher novo** juntos (a ponte mudou de versão), e o jogo reaberto.

## Como funciona (resumo)

- Cada **modelo de caminhão** guarda a sua lista de caixas (nas configurações, `cabSpeakers`). Sem lista, valem as de
  fábrica que o MaxDevMod já conhecia (ou, num caminhão sem caixas conhecidas, uma sugestão: portas, colunas e teto).
- **Grave** (azul) toca abaixo de 80 Hz, os dois lados juntos. **Médio** (verde) de 80 Hz a 3 kHz. **Agudo**
  (vermelho) acima de 3 kHz. Médio e agudo tocam o lado da cabine em que estão (no meio, os dois). Sem agudo num lado,
  o médio desse lado toca até o fim; sem grave nenhum, os médios tocam desde o fundo.
- Vale para a música dos apps da tela do caminhão (YouTube, Spotify, Apple Music, YT Music), não para o rádio do jogo.

## Tela "Som da cabine" no Launcher

- [ ] S1. O menu tem **Som da cabine**. Com o jogo fechado: "Entre num caminhão".
- [ ] S2. Sentado no caminhão: aparecem o nome dele e as bolinhas de fábrica nas três vistas (de cima, de lado, de
      frente), com a sua cabeça e o volante.
- [ ] S3. **Arrastar** uma bolinha numa vista: ela anda nas outras duas junto. Soltou: fica salvo (fechar e abrir o
      Launcher, continua lá).
- [ ] S4. **Grave / Médio / Agudo** põem bolinhas novas (até 16). Clicar numa: muda o tipo, o volume, **Tirar**
      (ou a tecla Delete).
- [ ] S5. **Ouvir todas** (de fone): a batida soa vinda de onde estão as bolinhas; arrastando enquanto toca, o som
      anda junto. **Ouvir só esta**: um chiado vindo daquela caixa.
- [ ] S6. Com uma música tocando na tela do caminhão: mudar uma caixa muda o som no jogo em até um segundo.
- [ ] S7. **Voltar ao de fábrica**: as caixas voltam às de antes. Outro caminhão: a lista dele é outra.

## Dentro da cabine

- [ ] C1. Na tela da cabine: **Ajustes › Som › Posicionar alto-falantes na cabine**. As bolinhas aparecem no lugar delas na
      cabine, com um painel de vidro escuro em cima (título, quantos graves/médios/agudos, teclas desenhadas: PÔR,
      MEXER, AJUSTAR, Enter vermelho) e um ponto branco no meio da tela (para onde você olha). A etiqueta da bolinha
      mirada mostra o tipo, o lado, o volume e o que o clique faz.
- [ ] C2. Olhar em volta com o mouse funciona normal; as bolinhas ficam paradas no lugar da cabine.
- [ ] C3. **1**, **2** e **3** põem grave, médio e agudo onde você olha (a bolinha vai junto com o olhar); **clique**
      solta ali. Sem nenhuma bolinha na mira, embaixo do ponto branco aparece "Aperte 1, 2 ou 3 para pôr uma caixa aqui".
- [ ] C4. Mirando perto de uma bolinha (não precisa ser em cima): ela ganha um anel; **clique** pega, ela continua
      onde estava e anda junto com o olhar; **rodinha** aproxima ou afasta; clique de novo solta.
- [ ] C4b. Bolinha que a câmera não alcança (grave no teto): **Tab** escolhe uma por vez (fica com o anel; fora da
      vista, o nome aparece no meio da tela). As **setas** sobem, descem e vão para os lados, **PgUp/PgDn** para frente
      e para trás, pegando ou não.
- [ ] C5. Com o anel numa bolinha, sem pegar: **rodinha** muda o volume (aparece em dB embaixo); **botão direito**
      troca o tipo (cor); **Delete** tira.
- [ ] C6. Enquanto posiciona, 1/2/3, Tab, setas, PgUp/PgDn, clique, rodinha, Delete e Enter **não** vão para o jogo (não troca câmera, não
      buzina, não muda marcha).
- [ ] C7. **Enter** termina: o painel some e o Launcher (Som da cabine) mostra as caixas novas. A música soa do novo
      lugar.
- [ ] C8. Sair da cabine (Modo Personagem, outra câmera) esconde as bolinhas; voltar mostra de novo.
- [ ] C8b. **Trocar de assento** (passageiro, cama) com o modo ligado: as bolinhas ficam paradas no lugar da cabine
      (não vão junto), e a música passa a soar de onde você sentou.
- [ ] C8c. **A pé fora do caminhão** com a música tocando: de costas para o caminhão, a música vem de trás; com o
      caminhão à direita, vem da direita; girando a câmera, o lado acompanha. Numa câmera de fora (2, 3...), a música
      vem da frente (do caminhão). Dentro da cabine continua como antes.
- [ ] C9. Trocar de caminhão no meio: o modo termina sozinho e guarda o que foi feito.

## Limites conhecidos

- A posição das bolinhas na tela não acompanha a câmera girando junto com o volante nem o balanço da cabine: numa
  curva ou buraco podem sair um pouco do lugar. Posicione parado.
- Grave muda pouco de lugar ao ouvido (é assim no carro também): o que mais se nota é médio e agudo.

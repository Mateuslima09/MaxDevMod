# YouTube no celular e no iPad do jogo — o que testar (para o dono)

Atualização de 06/12/2026: o app YouTube do celular/iPad (Alt+4) foi refeito para ficar **mais leve, mais suave e
com cara de YouTube**, no tema claro e no escuro. Só mudou a tela do celular (a página), não o plugin: não precisa
reiniciar o jogo por causa dela, só o Launcher instalado de novo. Nada foi para o GitHub.

## O que mudou (resumo)

- **Mais leve**: antes, enquanto um vídeo tocava, o app redesenhava a tela inteira e todos os vídeos da lista uma vez
  por segundo (medido: 12 de 12 cartões por segundo numa página de 12). Agora só a barra de tempo se mexe, e só
  enquanto os controles estão na tela. Com os controles escondidos a página não muda nada (medido: 0 mudanças em 10
  segundos), então o jogo não recebe imagem nova do celular à toa.
- **Miniaturas 6× menores**: o YouTube mandava a miniatura grande (~65 KB); o celular usa a de 320 px (~10 KB), que é
  o tamanho que cabe no cartão.
- **Rolagem infinita**: ao chegar perto do fim da lista, os próximos vídeos vêm sozinhos (o botão "Carregar mais"
  continua lá se precisar).
- **Visual novo**: barra de chips no topo (Tudo, Inscrições, A seguir, Histórico + temas), cartões com a foto do canal,
  "Tocando" no vídeo atual, botões do player desenhados (sem emoji), barra de tempo que dá para arrastar, painel de
  volume e saída de som (Cabine/Celular) embaixo do vídeo, placeholders cinza enquanto carrega.
- **Tema claro e escuro**: segue Ajustes › Aparência do celular.

## 1. Abrir e navegar

- [ ] Alt+4 › YouTube abre rápido, sem travadinha no jogo.
- [ ] Os chips do topo (Tudo, Inscrições, Histórico, Música, Jogos…) trocam a lista; a lista nova aparece com um fade
      curto e começa do topo.
- [ ] Rolar a lista com a rodinha é liso; perto do fim, mais vídeos aparecem sozinhos.
- [ ] As miniaturas aparecem nítidas (não borradas) no iPhone e no iPad.
- [ ] Pesquisar: aparecem sugestões e alguns vídeos enquanto digita; Enter/Buscar mostra os resultados.
- [ ] Tocar num canal (nos resultados) abre a página do canal; "Início" ou a seta volta.

## 2. Vídeo tocando

- [ ] Tocar um vídeo: ele aparece no topo, no lugar certo (sem faixa preta/branca em volta).
- [ ] Os controles somem sozinhos em ~3 s; um clique no vídeo traz de volta.
- [ ] Play/pausa, -10 s, +10 s, próximo e fechar (X) funcionam.
- [ ] Arrastar a barra vermelha muda o ponto do vídeo.
- [ ] Qualidade (o botão "720p"/"Auto") abre o menu e troca.
- [ ] Embaixo do vídeo: volume (–, barra, +, mudo) e o botão **Cabine/Celular** funcionam.
- [ ] Com o vídeo tocando e os controles escondidos, o FPS do jogo fica igual ao de antes (ou melhor).

## 3. Tema e telas

- [ ] Ajustes › Aparência **Claro**: o YouTube fica branco, com textos escuros e a barra de status branca.
- [ ] **Escuro**: igual ao YouTube escuro.
- [ ] iPad (Ajustes › Dispositivo): dois vídeos por linha, logo "YouTube" no topo.
- [ ] Sem conta: aparece o cartão "Entrar", os temas rápidos e "Continuar assistindo" com a barrinha de quanto já viu.
- [ ] Histórico: lista com o quanto já viu de cada um; "Limpar" apaga o histórico.

## 4. Celular de verdade (QR code)

- [ ] Abrir o YouTube pelo celular de verdade: a busca usa o teclado do próprio celular e a lista aparece igual
      (as miniaturas são as de 480 px, para a tela mais nítida do celular). Não foi testado pelo Claude.

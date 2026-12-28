# Modo multiplayer — estudo (2026-12-20)

O que o dono quer:
1. Ver o **personagem** dos outros jogadores (o do Modo Personagem) andando no mapa.
2. **Voz por proximidade**: ouvir quem está perto, mais alto quanto mais perto.
3. Só juntar quem está **na mesma sessão**. Ninguém conversa com quem não consegue ver.

**Decisão do dono (2026-12-20): só no Convoy**, o multiplayer do próprio jogo (a sessão que um jogador cria e
os outros entram, até 8). **No TruckersMP, não.** Lá o MaxDevMod continua como hoje, sem mexer na memória do jogo.

Não existia relatório de multiplayer no repositório nem nas pastas de backup. Este é o primeiro.

---

## 1. O que já existe no código

| Peça | Onde | O que serve para o Convoy |
|---|---|---|
| Saber que é Convoy | `crates/plugin/src/telemetry.rs` (`multiplayer`, a partir do `multiplayer.time.offset` do SDK da SCS) | O plugin já sabe que está numa sessão de Convoy. O SDK **não diz qual** sessão, nem onde estão os outros jogadores. |
| Posição do próprio caminhão | telemetria do SDK | Cada jogador manda a sua posição, e o nosso servidor repassa para os outros. |
| Modo Personagem | `crates/plugin/src/character/` | Hoje se **recusa a rodar no Convoy** (`character/mod.rs`, `MULTIPLAYER`), por precaução. Ele cria a pessoa dentro do jogo e escreve na memória dele. |
| Celular → PC | `crates/host/src/remote.rs`, `ui/src/phone/socket.ts` | WebSocket só na rede de casa. Não há servidor na internet. |
| SDK do TruckersMP | `crates/plugin/src/truckersmp.rs` | Não serve para isto (fica só para o mapa do GPS no TruckersMP). |

---

## 2. Como saber que dois jogadores estão na mesma sessão

**Atenção (dono, 2026-12-20):** quase sempre o dono entra no servidor de **outra pessoa**, um servidor dedicado
como o do RBR, digitando o nome e a senha. Quem criou esse servidor **não tem o MaxDevMod**. Então a sala não pode
depender de quem criou a sessão: os jogadores com MaxDevMod precisam se achar **sozinhos**, sem código.

Caminho automático, sem código:
- **O identificador da sessão no log do jogo.** O `game.log.txt` e o `net.log` (em `Documentos\Euro Truck
  Simulator 2`) talvez registrem o nome ou o número do servidor em que o jogador entrou. Ler um arquivo de log não
  mexe no jogo. O log desta máquina ainda não tem uma entrada no Convoy, então falta um teste: o dono entra num
  servidor de Convoy por um minuto, e depois os dois arquivos são lidos.
- **Se o log não tiver o identificador:** jogadores com MaxDevMod no mesmo jogo e mapa, no Convoy, com o **mesmo
  relógio de sessão** e **perto** um do outro são, na prática, da mesma sessão. É o que o servidor confere.

### Resultado do teste no Convoy (servidor do RBR, 2026-12-20)

O `net.log` não registrou nada da sessão. O `game.log.txt` registrou:

```
[MP] Session started.
[MP] Game server joined.
[MP] QRA. FELIPE (FONTANELLA) connected, client_id = 144     ← todos que já estavam, de uma vez
[MP] MarcosAP connected, client_id = 76
...
[MP] Diego LnL connected, client_id = 108                    ← quem entra depois
[MP] MarcosAP disconnected, client_id = 76                   ← quem sai
```

- **Não aparece o nome nem o número do servidor.** Então não dá para fazer a sala da DHT a partir dele.
- **Aparece a lista de quem está na sessão**, com o nome de cada jogador e o número dele naquela sessão
  (`client_id`), atualizada a cada entrada e saída. Na sessão do teste foram 107 entradas e saídas em 8 minutos.
- O limite da sessão neste servidor é `g_max_convoy_size "128"`, bem acima dos 8 do Convoy comum. O limite de 10
  pessoas visíveis do MaxDevMod passa a ser **as 10 mais perto**, e não as 10 primeiras.

**Como fica a busca automática:** todos com a chave Multijogador ligada se anunciam numa sala comum da DHT por jogo
(ETS2 ou ATS). Ao se acharem, dois PCs trocam o nome de jogador e o `client_id` de cada um e conferem na própria
lista do log: se o nome e o número do outro estão na minha lista, e o meu na dele, estamos na mesma sessão. Se não
estiverem, a ligação é desfeita na hora. O `client_id` é dado pelo servidor do Convoy, então dois jogadores com o
mesmo nome em servidores diferentes não se confundem. Ler o log não mexe no jogo.

Falta descobrir como o MaxDevMod sabe o **próprio** nome e `client_id` (o log lista os outros, não o jogador). O
nome do perfil pode servir. O `client_id` próprio talvez não apareça, e aí a conferência fica só com os nomes, de
um lado para o outro.

**Quem abre o Convoy no próprio PC (teste com o amigo, 2026-12-23):** o log dele não tem `Game server joined`, e sim
`[MP] Lobby created.`, e o próprio nome vem com `client_id = 1 [you]`. O mod achava que o anfitrião estava fora da sessão
(`na sessão=false`) e nem procurava ninguém, com ou sem sala. Corrigido em `convoy.rs` (0.5.2).

**Quem entra no Convoy aberto por um amigo (relatório do amigo, 2026-12-23):** o jogo escreve `[MP] Lobby joined.` (o texto está no
`eurotrucks2.exe`), que o mod também não conhecia: até a 0.5.4 o PC do convidado **nunca começou a procurar**. No relatório dele a
sessão acaba (`na sessão=false`) sem o "saiu da sala" que a busca sempre escreve ao parar. Num servidor dedicado (`Game server
joined`) os dois já eram reconhecidos. Corrigido na 0.5.5 (`Lobby joined`, e `Session running` vale sozinho). Os testes com o GitHub
não pegaram isso porque não passam pelo jogo.

- [ ] No jogo: o dono abre o Convoy, o amigo (0.5.5) entra, e os dois se ligam.

**Sala por código direto (dono, 2026-12-24: "quando eu criar a sala que for pelo código, já tentar forçar"):** com um código, a
busca começa com o jogo aberto, sem esperar o log dizer que há um Convoy (`Roster::name_in`, 0.5.5). Sem código, segue esperando a
sessão. Fora de um Convoy os dois também se ligam: cada um no seu mundo, veem o personagem e ouvem a voz do outro se estiverem no
mesmo lugar do mapa. Quem está claramente em outro servidor (listas de 4 nomes ou mais, nenhum em comum) segue de fora.

### Quantas pessoas (2026-12-21, beta)

O jogador escolhe na tela Multijogador: 5, **10** (padrão), 15 ou 20, as mais perto, tanto para a voz como para os
personagens (`MultiplayerSettings::nearest`). O teto é `MOST_TALKERS` (20), que faz parte da ponte: por isso a Bridge foi
para a **v78**. A voz vai em separado para cada pessoa, então agora só é mandada a quem está a até 70 m (ela some aos 45 m).
O peso de 15 ou 20 pessoas no jogo ainda não foi medido.

### Voz em Opus, botão do volante e aviso de outro servidor (2026-12-21)

- **Voz:** agora em **Opus** (48 kHz, 32 kbit/s, crate `unsafe-libopus`, BSD), no lugar do µ-law de 16 kHz: som mais limpo
  com um quarto da internet. Cada quadro é numerado (datagrama `O`): até 3 perdidos seguidos são preenchidos, e os
  atrasados são descartados. Versões antigas de teste não ouvem as novas: todos precisam da mesma versão.
- **Apertar para falar:** além da tecla e do mouse, um botão do volante ou controle (`voice.pad`), opcional. O jogo
  continua recebendo esse botão.
- **Aviso na sala privada:** quem tem o código certo mas está em outro servidor de Convoy aparece na tela Multijogador
  (`room_elsewhere`). Só dá para saber com pelo menos 4 nomes na lista de cada um.

### Sala privada por código (decisão do dono, 2026-12-20)

Na aba **Multijogador** do Launcher há dois jeitos de entrar:
- **Automático:** a sala é o servidor de Convoy em que o jogador está, e todos com a chave ligada nesse servidor se
  acham.
- **Por código:** o Launcher mostra um código da sala, com um botão de copiar. O jogador manda o código para um amigo,
  e o amigo cola na mesma aba. Serve para dois casos:
  - a detecção automática não funcionou;
  - o jogador quer jogar **só com os amigos**, sem aparecer para os outros com MaxDevMod no mesmo servidor.

  O código é aleatório e difícil de adivinhar. A sala na DHT sai dele, então quem não tem o código não acha
  ninguém. Mesmo com o código, o Launcher ainda confere se os dois estão no Convoy, com o mesmo relógio de sessão,
  e avisa se parecerem estar em servidores diferentes.

**Feito em 2026-12-21** (`mp.rs`, `settings.rs`, `launcher/ui/js/14-multijogador.js`). Na tela Multijogador, o cartão
Sala privada cria a sala, copia o código, entra com o código de um amigo e sai da sala. Vale na hora, sem o Salvar, e
liga o multijogador.
- O código tem 10 letras e números (sem 0/O e 1/I/L), mostrado como `ABCDE-23456`. A **senha é opcional**.
- O nome da sala na DHT e o segredo dela saem do código **com** a senha: com um dos dois errado, não se acha ninguém, e
  o Launcher não tem como saber que foi a senha. Por isso a tela só pede para conferir os dois.
- Na sala, só quem está nela se vê e se ouve. O nome não precisa estar na lista da sessão (caso em que a detecção
  automática falhou), mas o jogador ainda precisa estar num Convoy.
- Em vez do relógio de sessão, a conferência de servidor usa a lista de jogadores, trocada como resumos (hash): com 4
  nomes ou mais de cada lado e nenhum em comum, são servidores diferentes, e o outro fica de fora (só no registro).
- O jogador de teste entra na mesma sala. Testado na rede de verdade: os dois se ligaram em 16 s.
- Falta: avisar na tela quando o amigo está em outro servidor; testar com dois PCs.

O jogo não diz ao plugin o nome nem o número da sessão de Convoy. Proposta anterior, em duas camadas:

1. **Código da sala:** quem cria a sessão no jogo também cria uma sala no Launcher e passa o código aos amigos,
   como já passa a senha da sessão. Só entra na sala quem digitar o código.
2. **Conferência automática, para ninguém falar com quem não vê:** o servidor só liga a voz e mostra o personagem
   entre jogadores da mesma sala que:
   - estejam **no Convoy agora** (`multiplayer` verdadeiro);
   - tenham o **mesmo relógio da sessão**. No Convoy, o relógio do jogo de todos é o mesmo (`game_time +
     multiplayer_time_offset`), então dois jogadores em sessões diferentes quase nunca batem;
   - estejam **no mesmo jogo e mapa** (ETS2 ou ATS);
   - e estejam **perto** um do outro, pela posição que cada um manda.

   Se alguém da sala está em outra sessão, fica de fora e o Launcher avisa.

Mais tarde, dá para estudar se o nome da sessão pode ser **lido** da memória do jogo (sem escrever nada), para
dispensar o código. Isso fica para depois.

---

## 3. Como as peças funcionariam

```
 PC do jogador A                      Servidor MaxDevMod (internet)          PC do jogador B
 plugin: posição, relógio,   ──────►  sala pelo código, confere sessão  ◄──── o mesmo
 a pé ou no caminhão                  e distância, repassa as posições
 app: microfone (voz)        ◄──────► voz direta entre os dois (WebRTC) ◄───► app: alto-falante
                                      volume pela distância
 plugin: desenha o boneco de B na posição recebida
```

- **Voz por proximidade:** a voz vai **direto de um PC para o outro** (WebRTC, a mesma tecnologia do Discord). O
  servidor só apresenta os dois. O volume cai com a distância, o som vem do lado em que a pessoa está, e fica
  abafado com a pessoa dentro da cabine. O app (webview) já tem isso embutido.
- **Personagem dos outros:** cada um manda se está a pé, onde está e para onde olha, algumas vezes por segundo. O
  plugin do outro desenha o boneco ali. Existem dois jeitos:
  - (a) **Criar a pessoa dentro do jogo**, como o Modo Personagem já faz consigo mesmo. Fica com a luz e a sombra
    do jogo, mas escreve na memória. Antes, é preciso testar se isso atrapalha a sincronização do Convoy.
  - (b) **Desenhar pelo próprio plugin**, com a placa de vídeo, como a sujeira e a fumaça. É mais seguro, mas dá
    mais trabalho: modelo, animação e luz.
- **Servidor:** uma conexão sempre aberta (WebSocket) para as salas e as posições, e um TURN para a voz quando a
  rede de um dos dois não deixa a ligação direta. Para ninguém se passar por outro, o app usa a conta MaxDevMod.

---

### Achar os outros pela rede pública do BitTorrent, sem servidor nosso (decisão do dono, 2026-12-20)

Entra no lugar do Supabase. Se o Supabase chegasse ao limite sem ninguém perceber, o multijogador pararia para todos.
A **DHT mainline**, a rede pública que o BitTorrent usa para achar quem tem um arquivo, é gratuita, não tem dono e
não tem limite de conexões.

- **A sessão do Convoy vira a "sala"** na DHT: cada PC com a chave ligada calcula uma chave a partir da
  identificação do servidor (`hash` de jogo + servidor) e se anuncia nela. Quem estiver no mesmo servidor calcula a
  mesma chave e acha os outros. Quem estiver em outro servidor nunca cai na mesma sala.
- **Isso depende do identificador da sessão.** Sem um nome ou número estável do servidor (do log do jogo, ver
  acima), não há chave em comum para a sala. Por isso o teste do log no Convoy vem antes de tudo.
- **Depois de se acharem, a DHT sai de cena.** A ligação fica direta entre os PCs, com o atraso da internet entre
  eles, parecido com uma chamada no Discord.
- **Tempo para se acharem:** a estimativa é de alguns segundos a perto de um minuto, mas só testando para saber.
- **Bibliotecas Rust a avaliar:** `mainline` (só a DHT), ou o `iroh`, que junta DHT, ligação direta atravessando o
  roteador de casa e repasse quando a ligação direta falha. Se usar o repasse público do `iroh`, conferir os termos e
  os limites. Também falta decidir se a voz vai por WebRTC no app ou pelo próprio canal do `iroh`, com o codec Opus.

### Plano B quando a ligação direta é bloqueada (decisão do dono, 2026-12-20)

Com o `iroh`, os PCs tentam primeiro a ligação direta. Se a rede de casa de alguém bloquear, os dados passam por um
**servidor de repasse** (relay) e seguem criptografados, sem que o relay entenda a voz.
- **Relays públicos da n0** (os autores do `iroh`): gratuitos e indicados para desenvolvimento, testes e uso hobby. Não têm garantia de funcionamento, e o tráfego tem um limite por conexão que a n0 não publica. A
  documentação atual não recomenda esses relays para uso em produção. Servem para começar: o MaxDevMod é gratuito, e a voz em Opus é leve,
  na casa de dezenas de kbit/s por pessoa.
- **Se um dia não bastar:** o relay do `iroh` é aberto e qualquer um pode rodar o seu sem pedir licença, por exemplo
  num servidor gratuito ou barato. O Launcher só troca o endereço.
- O Launcher mostra se cada pessoa está ligada **direto** ou **por repasse**, para o dono acompanhar no teste.

Fontes: docs.iroh.computer/iroh-services/relays/public, docs.iroh.computer/relays/rate-limiting, docs.iroh.computer/about/faq.

### Testar sem outro computador (decisão do dono, 2026-12-20)

O dono só tem um PC. Para isso existe um **jogador de teste**: um programinha que roda no mesmo PC, entra na mesma
sala como se fosse outra pessoa, anda em volta do caminhão e toca um som de teste no lugar da voz. Com ele dá para ver
o personagem e ouvir a voz caindo com a distância sem ninguém do outro lado. Ele fica atrás de uma chave na tela de
administrador, desligada por padrão. O teste final é com um amigo de verdade, cada um no seu PC.

### Nome e ícone de fala (decisão do dono, 2026-12-20)

- O **nome do jogador** aparece em cima do personagem (e do caminhão), o mesmo nome da lista do Convoy.
- Um **ícone de fala** aparece ao lado do nome enquanto a pessoa está falando.

### Só para quem tem MaxDevMod, e só se ligar (decisão do dono, 2026-12-20)

- Uma chave **"Multijogador"** no Launcher, **desligada por padrão**. Só com ela ligada o MaxDevMod procura outros
  jogadores e aparece para eles.
- Quem não tem o MaxDevMod, ou tem com a chave desligada, não vê nada e não é visto. O jogo dele não muda.

### Posição e voz direto entre os PCs (2026-12-20)

O serviço gratuito de salas tem limite de mensagens por mês. Mandar as posições por ele, várias vezes por segundo
para até 10 pessoas, gastaria esse limite em poucas horas de jogo (os números exatos do plano precisam ser
conferidos). Por isso:
- O serviço de salas entra **só no começo**, para os jogadores com a chave ligada se acharem e trocarem os dados da
  ligação.
- Depois disso, **posição e voz vão na mesma ligação direta entre os PCs** (WebRTC: canal de áudio e canal de
  dados). Cada PC fica ligado aos outros, no máximo 9, e o serviço não recebe mais nada.

### No máximo 10 pessoas por sala (decisão do dono, 2026-12-20)

Até 10 jogadores visíveis numa sala. A voz direta entre todos os pares fica leve com esse número: no máximo 9
conexões por PC, e só com quem está perto. O próprio Convoy limita quantos jogadores entram na sessão; conferir esse
número na versão atual do jogo.

### Tudo de graça (decisão do dono, 2026-12-20)

O recurso é gratuito para o jogador e não pode depender de serviço pago:
- **A voz vai direto entre os PCs (WebRTC) e não custa nada.** Para os PCs se acharem, usamos servidores STUN
  públicos e gratuitos.
- **Sem TURN pago.** Quando a rede de casa de alguém bloquear a ligação direta, que é minoria, a voz daquele par não
  conecta e o Launcher avisa. Mais tarde dá para estudar uma alternativa gratuita.
- **Achar os outros pela DHT do BitTorrent**, sem servidor nosso (ver mais acima). O Realtime do Supabase foi
  descartado por causa do limite do plano gratuito.

### Ideia para o futuro: rádio na cabine (dono, 2026-12-20)

Ainda não é para programar, só anotado.

- **Um rádio que fica na cabine**, posicionado pelo jogador como a tela flutuante e a mangueira de ar.
- **Ajuste como num rádio de verdade:** botões analógicos que giram, com a frequência escolhida neles. A frequência
  funciona como a sala, então quem estiver na mesma frequência se ouve, a **qualquer distância**. Também dá para
  ajustar o chiado e o retorno do rádio.
- **Realismo:** apertar para falar, chiado ao abrir, bipe quando a pessoa solta o botão, e **uma pessoa falando por
  vez**, como no rádio de verdade.
- **Até 10 pessoas** na mesma frequência, o mesmo limite do multijogador.
- **Botão de falar configurado no Launcher.** Ao apertar, o personagem pega o rádio, que vem até perto da boca, numa
  animação como a da mangueira de ar. Enquanto o botão está apertado, a voz vai pelo rádio.
- **Convive com a voz por proximidade:** perto, fala normal; longe, pelo rádio.
- **Referência do dono:** um rádio PX compacto, de painel, com microfone de mão num fio enrolado
  ([referencias/radio-px.png](referencias/radio-px.png)). O corpo do rádio fica preso na cabine, e o personagem pega
  **só o microfone** e leva até a boca, puxando o fio enrolado. O fio pode usar a mesma lógica do cabo da mangueira de
  ar. No lugar da marca da foto vai a **marca MaxDevMod** (decisão do dono, 2026-12-20). O rádio tem que parecer real,
  com o mesmo nível de detalhe das fotos: plástico preto fosco, grade de ventilação, parafusos, visor aceso, botões com
  relevo e o fio enrolado de verdade. Nada com cara de desenho ou de brinquedo.
- **Segunda referência:** um PX maior, com visor vermelho grande, vários botões e dois botões de girar
  ([referencias/radio-px-2.png](referencias/radio-px-2.png)). Tem mais cara de rádio de caminhoneiro e o visor aceso
  aparece bem na cabine à noite. Proposta: o tamanho e o microfone da primeira, com o visor aceso e os dois botões de
  girar da segunda (um para volume, outro para chiado).
- **Prévia em 3D (2026-12-21, aprovada pelo dono em 2026-12-22; primeira versão no jogo em `crates/plugin/src/radio_px`; a voz por canal, uma pessoa por vez, em `crates/host/src/mp.rs`):** [de dia](radio/radio-dia.png) e
  [à noite](radio/radio-noite.png), feitas no Blender 3.6 por `radio/radio.py`
  (`blender -b --factory-startup --python radio.py -- saida.png 48 [noite]`; a placa trava ao carregar o OptiX, use a CPU).
  É só a imagem: para o jogo o modelo precisa ser simplificado e convertido.
- **Botões pequenos (ideia do dono, 2026-12-20):** um deles troca o **bipe de fim de fala** (o "roger beep"), o
  barulhinho que toca quando a pessoa solta o botão, entre alguns modelos, como nos rádios PX de verdade. O bipe
  escolhido é o que os outros ouvem quando **você** termina de falar. **Cerca de 10 variantes.** Os bipes são tons
  simples (um ou mais apitos curtos, subindo ou descendo), então o MaxDevMod gera os sons no próprio programa, sem
  baixar arquivos de terceiros e sem problema de licença. Sons de sites gratuitos só entram se a licença for livre
  (CC0) e estiver anotada.
- **Brilho do visor (dono, 2026-12-20):** outro botão pequeno aumenta e diminui o brilho do visor, para não ofuscar
  à noite.
- **Sugestões para os outros botões:** "scan", que pula sozinho de canal em canal e para onde alguém está falando;
  e "mudo", que silencia o rádio sem mudar de canal. O volume continua no botão de girar.
- Os botões da frente do rádio da foto (squelch, volume, canal para cima e para baixo, visor com o canal) servem de
  modelo para os ajustes: o volume e o chiado no botão de girar, e o canal, que é a frequência/sala, nas setas.

## 4. Feito

- **2026-12-20 — leitura da lista do Convoy:** `crates/host/src/convoy.rs` lê o `game.log.txt` a cada 2 s (só o
  que foi acrescentado) e monta a lista de quem está na sessão. Por enquanto, só a sonda **Multijogador (Convoy)** da
  tela de administrador a usa, escrevendo a lista no log do Launcher quando ela muda. **Testado no servidor do RBR:**
  a lista bateu, com 78 a 81 jogadores, atualizada a cada entrada.
- **2026-12-20 — travas do Convoy tiradas (pedido do dono):** o Modo Personagem (descer do caminhão), a troca de
  banco, o abastecimento e a carga a pé agora funcionam no Convoy. Só o TruckersMP continua recusado. Banco, frota e
  mercado de fretes (que mexem no dinheiro e no salvamento) foram destravados **para teste** (`if false && …` em
  `bank.rs`, `fleet.rs` e `job_market.rs`): se o dono aprovar, tirar a condição de vez; se der problema, voltar.
  **Testado no servidor do RBR:** descer do caminhão, banco, cargas e garagem funcionaram, sem queda.
- **2026-12-20 — o próprio nome:** o Convoy mostra o **nome da Steam** do jogador, não o do perfil (teste do dono).
  O MaxDevMod lê esse nome de `Steam\config\loginusers.vdf` no próprio PC (a conta mais recente). O `game.log.txt`
  **não lista o próprio jogador**, só os outros (78 na lista, sem "Motorista"). Então o próprio número não é
  conhecido, e a confirmação de mesma sessão é cruzada: cada PC anuncia o seu nome da Steam, e o outro confere se esse
  nome está na lista dele. Os dois lados precisam achar o nome do outro.
- Visto no mesmo teste: o **menu do próprio jogo pisca** ao voltar para ele no Convoy. Ainda não se sabe se vem do
  plugin (no Convoy o jogo não pausa, então o que o plugin desenha continua rodando atrás do menu) ou do SnowyMoon.

- **2026-12-20 — biblioteca escolhida: iroh.** `iroh` 1.7 (estável desde a 1.0: ligação direta entre PCs pela chave
  pública, com os relays gratuitos da n0 como plano B), `iroh-gossip` 0.103 (as mensagens de uma sala) e
  `distributed-topic-tracker` 0.3.8 (MIT: acha os outros de uma sala pela DHT do BitTorrent, sem servidor nosso).
  **Teste fora do Launcher**, dois programas no mesmo PC (projeto descartável no scratchpad): os dois entraram na
  mesma sala e se acharam em **cerca de 12 s**, e trocaram mensagens a cada 3 s (17 e 18 de 19). Mensagens iguais são
  descartadas pela própria rede, então cada uma leva um número. Falta: o teste entre dois PCs em casas diferentes, e
  ver quantas vezes a ligação cai no relay.
- **2026-12-20 — a busca no Launcher:** `crates/host/src/mp.rs`. Com a sonda **Multijogador (Convoy)** ligada e o
  jogador numa sessão, o Launcher entra na sala `maxdevmod-convoy-ets2-v1` e diz "olá" com o nome da Steam a cada
  3 s. Quem ouve um nome confere na lista da sessão e escreve no log "achou X, que está na mesma sessão" ou "…que não
  está na lista desta sessão: ignorado". A sonda **Jogador de teste** cria, no mesmo Launcher, um jogador falso com o
  nome de um jogador de verdade da sessão, para o dono testar sozinho. Ainda sem posição, voz nem personagem.
  **Testado no servidor do RBR:** os dois entraram na sala em 10 a 14 s, e o Launcher achou o jogador de teste e
  confirmou que ele estava na mesma sessão. Quando o jogador emprestado saiu do servidor, o de teste trocou de nome e
  foi achado de novo; ao sair da sessão, o nome deixou de valer ("ignorado"), como devia. Há também um teste no código
  (`mp::tests`, ignorado por padrão por usar a rede de verdade): os dois se acham em cerca de 15 s.

- **2026-12-21 — posição e som (etapa 3):** `mp.rs` e `voice.rs`. Dois jogadores da mesma sessão se ligam
  direto (iroh; o de chave menor liga) e mandam, em datagramas, onde estão (10 vezes por segundo: a câmera, senão o
  caminhão) e o som (16 kHz, µ-law, 20 ms por pacote). O Launcher toca cada um num som estéreo próprio (`waveOut`),
  cheio até 2 m, caindo com a distância, mudo depois de 45 m, do lado em que o jogador está, só os 10 mais perto. O
  jogador de teste anda em volta, a 8 m, e apita duas vezes a cada 1,2 s no lugar da voz. Ainda sem microfone nem
  personagem. Teste no código pela rede de verdade (`mp::tests`, ignorado por padrão): acharam, ligaram e trocaram
  posição em 14 s.

- **2026-12-21 — menus do jogo no Convoy:** no Convoy o jogo não pausa nos menus (o SDK só avisa a pausa ao sair
  da sessão), e o HUD e o telefone do MaxDevMod ficavam por cima deles. Os sinais do Windows não servem: o jogo
  desenha o próprio cursor e deixa o do Windows escondido e preso no meio o tempo todo. A sonda "Menu do jogo"
  mostrou o sinal: com um menu de tela cheia aberto (Esc, mapa) o jogo para de desenhar o mundo, de cerca de 5.200
  desenhos por quadro para cerca de 900 (o F1 não muda nada). `plugin/src/game_menu.rs`: no Convoy, menos de 1.500
  desenhos do jogo em 10 quadros seguidos é menu aberto, e `telemetry::paused()` responde como pausado até o mundo
  voltar.

- **2026-12-23 — personagem congelado ao descer no Convoy:** a pé, num lugar vazio, o próprio mundo dá de 780 a 1.400
  desenhos por quadro, e o mod achava que era menu: a descida parava (21 s numa delas) e só soltava apertando a tecla de
  novo. Agora o menu também exige que o mundo 3D tenha sumido (menos de 30 desenhos na passada dele). Conferido no registro
  do teste do dono no mesmo dia: desceu em 1,8 s, nenhum menu falso, e o Esc deu 0 desenhos do mundo. Falta o mapa.

- **2026-12-21 — voz pelo microfone (etapa 4):** `mic.rs`. Com a sonda Multijogador ligada e o jogador numa
  sessão, o Launcher abre o microfone padrão do Windows (`waveIn`, 16 kHz) e manda a voz só enquanto a pessoa fala:
  um filtro de nível abre na fala (acima de 700 de 32.768; o ruído da sala do dono dá 67) e fica aberto 300 ms
  depois, levando junto os 60 ms antes da fala. O jogador de teste guarda o que ouve e, 0,7 s depois que a pessoa
  para, repete do lugar dele (até 10 s); sem voz, volta a apitar. **Testado no servidor do RBR:** a voz voltou do
  jogador de teste, só que baixa; o volume passou a ser 2,2 vezes maior (com um limitador para não estourar) e cheio
  até 3 m.

- **2026-12-21 — tecla de falar e ícone de quem fala (etapa 5):** nos Controles do Launcher, "Voz no multijogador
  (Convoy)": **Apertar para falar** (desligado por padrão: o microfone abre sozinho) e a **tecla para falar** (Caps
  Lock por padrão; vale botão lateral do mouse). O Launcher lê a tecla direto do Windows, com qualquer janela na
  frente, e segura a voz 100 ms depois de soltar. Quem fala vai para o plugin pela ponte (`HostBlock::talkers`, a
  ponte passou para a v75), e `plugin/src/voice_hud.rs` desenha um cartão à esquerda da tela: "Você" com o
  microfone vermelho, os outros em verde com a distância, até 5 linhas (o resto vira "+N falando"). Some nos menus
  do jogo. O balão em cima da cabeça de cada um fica para a etapa do personagem. Botão do volante para falar: depois,
  pelo mesmo caminho dos atalhos do plugin. **Testado:** a tecla funcionou; o cartão não apareceu porque o Launcher
  calculava quem falava e não passava adiante (faltava uma linha). Corrigido.

- **2026-12-21 — o personagem dos outros (etapa 6, primeira versão), pelo jeito (a):** o plugin diz onde estão os
  pés do jogador a pé, para onde o corpo vira e qual pessoa ele escolheu (`PluginBlock::walker`). O Launcher manda
  isso aos outros 10 vezes por segundo (datagrama `A`; `A` com 0 quando volta para a cabine) e passa ao plugin os
  10 mais perto que estão a pé (`HostBlock::avatars`; a ponte passou para a **v76**). `plugin/src/character/remote.rs`
  põe uma pessoa do próprio jogo para cada um, do mesmo jeito que o carregador do lado da carreta
  (`person::show_remote`, cada um num lugar próprio da lista que o jogo desenha), com a pessoa que o outro escolheu
  (senão o homem do jogo). Ela vai suave até o lugar recebido, vira para onde anda e anda (a animação corre) enquanto
  se move. Some quando o outro volta para a cabine, sai ou fica 2 s sem notícia. O jogador de teste agora aparece
  como uma pessoa andando no círculo, no chão onde você desceu. **Parado (pedido do dono, mesmo dia):** cada um tem
  duas pessoas do jogo, a que anda (`<pessoa>_walk`) e a parada (`<pessoa>_idle`, senão as do homem do jogo,
  `m_idle01`…), as duas sempre no lugar; desenha-se a que anda acima de 0,45 m/s e a parada abaixo de 0,25 m/s (a
  folga evita piscar entre as duas). O passo acompanha a velocidade (0,6 a 2,2 vezes o normal). Falta: o nome em
  cima da cabeça e o balão de quem fala.

- **2026-12-21 — tela Multijogador no Launcher (pedido do dono):** logo abaixo de Controles
  (`launcher/ui/js/14-multijogador.js`). Liga/desliga de verdade (`multiplayer.enabled`, desligado por padrão; a
  sonda 13 do Administrador continua ligando o mesmo, para teste), apertar para falar e a tecla (saíram de
  Controles), volume das vozes (`multiplayer.voiceVolume`, 25 a 200%), mostrar ou não o cartão de quem fala
  (`multiplayer.voiceCard`) e o **tamanho do Convoy** 8 ou 128 (`uset g_max_convoy_size` no `config.cfg`, só
  com o jogo fechado: `crates/setup/src/convoy_size.rs`). O jogador de teste fica no Administrador.

### A hora da internet, não a do PC (dono, 2026-12-23, na 0.5.4)

A busca (`distributed-topic-tracker`) procura pelo **minuto** em que se está: lê o minuto atual e o anterior. Medido entre
dois programas, na rede de verdade: 1 minuto de diferença, acham-se em 26 s; **10 minutos, não se acham**; 10 minutos com
a hora da internet, em 17 s. O motor pergunta a hora (`crates/host/src/clock.rs`, SNTP: Cloudflare, pool.ntp.org, Microsoft;
nada do jogador vai junto) e conta dali em diante sem o relógio do PC; sem resposta, usa o do PC. O `app.log` diz quanto o
relógio do PC está errado. A biblioteca é uma cópia nossa em `crates/terceiros`, com `set_time` a mais. Os **dois** precisam
da 0.5.4. Que era essa a causa no PC do amigo **não está confirmado**. Teste: `meets_a_player_on_another_pc`.

### Testado com outro PC, no GitHub (2026-12-23, 23:22; ideia do dono: testar sem depender do amigo)

O PC do dono e um Windows do GitHub Actions (outra internet), sala inventada, o teste `meets_a_player_on_another_pc` nos dois
(`MAXDEV_SALA` igual, `MAXDEV_NOME` diferente, `MAXDEV_ESPERA` em segundos). Ramo temporário só com o `.exe` do teste e o
workflow, apagado no fim. No GitHub, mudar o relógio do Windows não vale (ele se acerta sozinho): use `MAXDEV_ATRASO`.

| O PC de lá | Resultado |
|---|---|
| Normal | ligados em 12 s |
| Firewall do Windows bloqueando a **entrada** | ligados em 12 s: não atrapalha |
| Relógio 10 min atrasado, como até a 0.5.3 | **não se acham** (200 s) |
| Relógio 10 min atrasado, com a hora da internet (0.5.4) | ligados em 11 s |
| **Saída UDP** bloqueada (firewall, antivírus ou rede que barra) | **não se acham** (200 s) |

- No relatório de quem tem o UDP bloqueado aparece "sem a hora da internet, usando a do PC": é o sinal desse caso.
- O segundo caminho, sem UDP, está em teste (abaixo).

### Teste: se acharem por site, sem UDP (2026-12-23, pedido do dono: "só um teste", só o personagem, sem voz)

`host/web_find.rs`, atrás da chave "Conexão por site (Convoy)" (`Probe::WebPath`, 18), desligada; **os dois** precisam ligar.
Cada jogador deixa o endereço do seu nó num bilhete assinado no serviço público da n0 (`dns.iroh.link`, HTTPS, de graça, sem
servidor nosso), sob uma chave feita do segredo da sala e do seu nome no Convoy. Quem está na mesma sala, com esse nome na lista da
sessão, faz a mesma chave e lê. A ligação vai pelo relay da n0, também por HTTPS. Quem foi achado só assim não recebe nem toca voz;
quando a busca normal também o acha, a voz volta. A busca normal segue igual, ao mesmo tempo.

No PC do dono, dois processos, `meets_a_player_on_another_pc` com `MAXDEV_SITE` e `MAXDEV_OUTRO` (nome do outro); confere o
personagem que chega (lugar e pessoa):

| Caso | Resultado |
|---|---|
| Só por site, sem a busca normal (`MAXDEV_SEM_BUSCA`) | ligados em 3 s, com o personagem |
| Um lado sem nenhum UDP (`MAXDEV_SEM_UDP`), chave ligada | ligados em 4 s, com o personagem |
| O mesmo, chave desligada | não se acham (55 s) |
| Chave desligada, rede normal | como antes: 16 s |

- [ ] No GitHub, com a saída UDP bloqueada de verdade pelo firewall (o caso que falhou na 0.5.4).
- [ ] No jogo, com o amigo: a chave ligada nos dois, um vê o personagem do outro a pé.
- O serviço e os relays da n0 são gratuitos, com limite de uso e sem garantia: dá para um grupo pequeno.

### Ideia do dono: ver quem está conectado (2026-12-23, para mais adiante, depois do teste com o amigo)

"Pra saber quem tá conectado na sala junto, que o plugin consegue identificar que conectou junto."

- **Feito em 2026-12-23 (depois da 0.5.2)**: na tela Multijogador do Launcher, o cartão "Quem está na sala" ("Quem está
  conectado" sem sala) lista cada pessoa ligada, a pé ou no caminhão, e a distância, a cada 2 s (`room_status`,
  `sala_situacao`, `14-multijogador.js`). Conferido na prévia e na rede de verdade com o jogador de teste; falta no jogo.
- **Feito em 2026-12-23 (depois da 0.5.2)**: no cartão de voz do jogo, por 5 s cada, "Multijogador procurando amigos",
  "Fulano conectou" e "Fulano saiu" (`mp_notice.rs`, `voice_hud.rs`). Vai no último lugar de `Talkers`, que ninguém lia:
  a ponte continua na v78. Só sai como "saiu" depois de 8 s sem ligação. Visto em imagem; falta no jogo.
- **Falta**: a mesma lista no celular.
- **Mudou em 2026-12-24 (0.5.5, dono: "um HUDzinho lá no topo da tela")**: o aviso saiu do cartão de voz para um cartão próprio, maior, no meio
  do topo: "Procurando jogadores…" enquanto procura, até 30 s; "Jogador encontrado" em verde, com o nome, 6 s; ou "Não foi possível
  encontrar nenhum jogador", 6 s. A busca continua depois disso, e quem chegar mais tarde aparece em verde. "Procurar de novo" na
  tela Multijogador (só com ninguém achado) recomeça a busca e o aviso (`mp::search_again`, `mp_notice.rs`, `voice_hud.rs`).
- O aviso e o personagem dos outros não dependem mais de o jogo dizer ao plugin que está num Convoy (`multiplayer_time_offset`):
  quem decide é só o app.
- [ ] No jogo: o aviso no topo nos três casos, sem tapar nada do jogo; o botão.

### Ideia do dono: tamanho do Convoy (2026-12-20)

Servidores grandes, como o do RBR, só aparecem na lista do jogo quando `config.cfg` (pasta do jogo em Documentos)
tem `uset g_max_convoy_size "128"`. O padrão do jogo é 8. Proposta: na aba **Multijogador** do Launcher, uma opção
"Tamanho do Convoy: 8 ou 128" que grava essa linha, com o jogo fechado (o jogo regrava o `config.cfg` ao sair). Neste
PC já está em 128.

## 5. Ordem proposta, cada etapa testada no jogo antes da próxima

1. **Liberar o Modo Personagem no Convoy, só para o próprio jogador**, e testar com um amigo se a sessão continua
   estável. Se não continuar, o personagem dos outros vai pelo jeito (b).
2. **Servidor de salas e voz por proximidade**, pela distância entre os caminhões e entre os personagens.
3. **Personagem dos outros**: primeiro um boneco parado no lugar certo, depois andando.

Toda sonda e todo teste desse trabalho ficam atrás de uma chave na tela de administrador do Launcher, desligada
por padrão (regra do projeto).

## Nome e alto-falante em cima da cabeça; o jogador de teste no chão (2026-12-21)

- `plugin/src/name_tags.rs`: em cima da cabeça de cada jogador a pé, o nome e, enquanto ele fala, um alto-falante
  verde. Some depois de 45 m e diminui com a distância. A chave "Nome em cima da cabeça" (tela Multijogador,
  `multiplayer.nameTags`) desliga só o nome. O nome e "falando agora" vão em `Avatar` (a ponte passou para a **v77**).
- O jogador de teste anda num círculo plano e flutuava onde o terreno sobe ou desce. Agora ele vem marcado
  (`AVATAR_FINDS_GROUND`) e o plugin acha o chão embaixo dele com um raio (`ray::ground_ask`). Um jogador de verdade
  manda a altura dos próprios pés: nada muda para ele.
- A busca só roda com o jogo aberto, numa sessão de Convoy e fora do TruckersMP. Antes, um jogo que fechasse mal
  deixava a sessão como aberta no `game.log.txt` e a busca seguia sem ele.
- O jogador de teste não solta mais o bipe (dono, 2026-12-21): só repete o que ele fala.

## Antes do primeiro teste com dois PCs (2026-12-22)

Corrigido, com um teste na rede de verdade (`two_friends_meet_in_a_private_room_and_again_after_one_leaves`: dois
jogadores numa sala privada, um sai e volta; ligados em 17 s, religados em 13 s, no mesmo PC):

- Uma ligação que caía e voltava era apagada pelo fim da antiga: um ouvia e o outro não. Vale a mais nova.
- Quem falhava ao entrar na sala não tentava de novo. Agora tenta depois de 15 s.
- O jogador de teste sai quando um jogador de verdade se liga, e os outros Launchers da sala o ignoram.
- Quem volta com a chave nova não aparece duas vezes. O rádio junta 160 ms antes de tocar (oscilação da internet).

Roteiro: `TESTE_COM_AMIGO.md`. Entre duas casas ainda não foi testado.

## Automático sem o log do jogo, altura e animações do G (2026-12-27)

Primeiro teste com três jogadores de verdade, numa sala privada: todos se viram e se ouviram. O que apareceu:

- **O automático não começava.** Com muitos mods, o jogo enche o `game.log.txt` de avisos e para de escrever
  ("The log file exceeded its limit size, truncated.") antes de o jogador entrar no Convoy. Agora o
  `multiplayer.time.offset` do SDK diz que é Convoy, e o relógio da sessão (`game_time` mais ele) vai no "hello" da
  sala de todos (`c`). Sem lista no log, dois jogadores com o mesmo relógio (até 5 minutos do jogo; 240 depois de
  ligados) são da mesma sessão (`mp::same_clock`). Com lista no log, vale a lista, como antes.
  Teste na rede: `two_friends_without_a_log_meet_by_the_convoys_clock` (ligados em 14 s; um terceiro, com outro
  relógio, ficou de fora). Precisa da versão nova nos dois PCs.
- **"Jogador 676" em vez do nome:** o nome da Steam só chegava quando o log mudava a sessão. Agora vai desde o começo.
- **Personagem acima do chão:** o plugin mandava os pés pela altura dos olhos do personagem (1,56 a 1,64 m), mas a
  câmera do jogo fica a 1,80 m (`feet_under`). A diferença, 16 a 24 cm, era o quanto flutuava. Quem **manda** a altura
  é o PC de cada um: um amigo na versão antiga continua flutuando para os outros.
- **Animações do G:** `Walker::doing` e `Avatar::doing` (no lugar do campo livre: a ponte não mudou de tamanho nem de
  versão) dizem qual gesto; um byte a mais no fim do datagrama `A`, que a versão antiga ignora. Do outro lado,
  `remote.rs` (`Acting`) levanta, mantém, anda com ele e abaixa, com as mesmas animações do próprio jogador.

### Depois da 0.5.10: um dos dois não procurava (2026-12-27)

O dono procurava e o amigo, ao sair da sala privada dentro do Convoy, não: no `app.log` dele, nenhum "procurando a
sala" depois de "saiu da sala". O `multiplayer.time.offset` é 0 fora do Convoy, e também quando o relógio da sessão é o
do próprio jogador (provável: quem abriu o Convoy). Agora, com o log do jogo cheio, vale o relógio que houver, com ou sem
diferença (`convoy::clock`), e o `app.log` diz qual ("relógio da sessão"). Com o log inteiro, a diferença 0 continua
querendo dizer "fora do Convoy", se o log também não mostra a sessão. **Falta confirmar no jogo com os dois.**

### Correr, sentar e agachar dos outros (2026-12-27, ainda não lançado)

- **Correr:** só havia a pessoa andando, acelerada. `remote.rs` tem agora também a `<prefixo>_run`: corre acima de 2,9 m/s e volta a andar abaixo de 2,45.
- **Sentar:** o gesto 8 vai no bit 16 do `doing` (`doing_word`); a cadeira é desenhada por quem vê.
- **Agachar:** `DOING_CROUCHED` (bit 32 do `doing`), ligado com o Ctrl segurado e os pés no chão. Quem vê repete as mesmas quatro animações do jogador
  (`Lows::after`: ajoelhar, começar a andar, andar agachado, voltar ao joelho).
- **Pular** (`DOING_JUMPING`): o arco é calculado por quem vê (`remote_doing::Jump`); dez posições por segundo cortavam o pulo.
- **Manivela** (`DOING_CRANKING` e `Held::turned`): as animações `crank`, `crup` e `crdown`. Na manivela, no tanque e sentado, os pés enviados são os do corpo
  (`Walking::apart`), não os da câmera.
- **Celular** (`Held::PHONE`): pegar, digitar, andar com ele e guardar, com `Taking` e `Putting`, os mesmos do jogador.
- **Bico e mangueira** (`Held`): vão a posição da bomba, o lado do caminhão, a altura do chão e o bico no tanque; a mangueira em si é simulada por quem vê
  (`hose_shape`). Só é desenhada com quem vê a pé: na cabine, a profundidade da imagem não tem o painel e ela sairia por cima dele.
- **Ponte v79** (`Walker` e `Avatar` ganharam `Held`): Launcher e plugin têm que ser da mesma versão, e o jogo reiniciado.
- **Datagrama `A`**: mais 96 bytes no fim, só com algo na mão. Versão antiga ignora e mostra a pessoa em pé ou andando.

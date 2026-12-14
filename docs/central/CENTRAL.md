# Central de rastreamento (fases 1 e 2)

Pedido do dono (2026-12-11): uma central de rastreamento como a de caminhão de verdade, com regras de bloqueio e
desbloqueio, teclado com tela verde, app no celular, item na mochila e voz da central. Plano completo no doc
"Central de rastreamento MAXDEV — estrutura".

## Como funciona

- **Regras** (ui/src/handset/central/rules.ts, testadas em rules.test.ts): rodam no celular do jogo a cada 0,25 s
  (store.ts, `useCentralEngine`), com a telemetria.
  - Velocidade: passou do limite, bipe (cada vez mais rápido). Continuou acima pela tolerância, a voz avisa
    "caminhão será bloqueado em N segundos". Ao fim da contagem, bloqueia. Voltou abaixo do limite por 3 s antes
    desse aviso, os bipes param; depois do aviso não tem volta: a contagem vai até o bloqueio (pedido do dono 12/12).
  - Parada (desligada por padrão): parado mais que o permitido fora de parada informada no teclado ou de ponto
    marcado no app, aviso de 1 minuto e bloqueio.
  - Carreta (desligada por padrão): desengatou fora de parada ou ponto marcado, aviso de 1 minuto e bloqueio.
  - Pânico: segurar o botão PÂNICO do teclado por 2 s bloqueia.
  - Desbloqueio: senha do motorista no teclado (padrão 1234). A senha de coação (padrão 9234) também desbloqueia,
    mas fica no histórico como coação. 3 senhas erradas travam o teclado por 60 s.
- **Bloqueio** (crates/plugin/src/central.rs): o celular manda `centralBlock` ao host
  (`HostBlock::central_block`, Bridge v73). Bloqueado, o plugin dá `ignitionoff` pelo dispositivo de entrada do
  plugin: o motor morre, o caminhão perde força e vai parando (freio e direção continuam com o jogador). Se o
  motor ligar de novo, é desligado de novo em 1,5 s. Nunca no TruckersMP.
- **Teclado** (Keypad.tsx): na mochila, item "Teclado da Central" com o botão "Usar teclado" (aparece sozinho com a
  central ligada), e dentro do app Central. Aceita clique e também os números, Enter e Backspace do teclado do PC.
- **App Central** (CentralApp.tsx): liga e desliga, regras, pontos de parada (marca onde o caminhão está), voz,
  senhas, teste de bloqueio e histórico. Com a central ligada, mudar as regras pede a senha.
- **Voz, sem internet** (sound.ts): toda fala é gravada (pedido do dono 12/12: "só a voz natural, nada do
  Windows"), em `ui/public/central/voz/<clip>.ogg`, com o Piper e a voz `pt_BR-cadu-medium` (CC0 em toda a cadeia:
  dataset CC0, base rdh CC0; `CREDITOS.txt` e `VOZ_MODEL_CARD.txt` na pasta). A lista de todas as falas (limites de
  30 a 150, contagens de 15 a 120 s, respostas da central) é `ui/src/handset/central/falas.ts`, escrita em
  `tools/central/falas.json` (o teste `falas.test.ts` confere; `FALAS_WRITE=1` para reescrever). O radar em português usa a mesma voz: `ui/src/cabin/radar/falas.ts` → `tools/central/falas_radar.json` → `ui/public/radar/voz` (outros idiomas seguem com a voz do Windows). Gravar:
  `tools/central/gerar_falas.bat` (só grava o que mudou). O Piper e a voz ficam fora do repositório, em
  `Documents/MaxDevMod/ferramentas/piper`. Faltando um clip: só o sinal sonoro e o texto na tela.
- **A central responde** (Keypad.tsx, answers.ts): macro, senha, mensagem e agendamento mostram "ENVIANDO...",
  "AGUARDANDO CENTRAL" e a resposta por voz e na tela em 2,5 a 4,5 s. De vez em quando (1 em 12, nunca duas
  seguidas, nunca na senha) a central não responde: "FALHA NA COMUNICAÇÃO".

## Testes no jogo

1. Abrir o app Central no celular e ligar. Deve falar "Central de rastreamento ativada".
2. Abrir a mochila: o item Teclado da Central aparece. "Usar teclado" abre o teclado com a tela verde.
3. Passar de 90 km/h: bipe e aviso por voz. Ficar acima: depois de 30 s, contagem de 30 s e bloqueio.
4. Bloqueado: o motor desliga e não fica ligado. No log do plugin: "central: BLOQUEIO".
5. Digitar 1234 e Enter no teclado: desbloqueia, voz "caminhão desbloqueado". Motor liga normal.
6. Macro REFEIÇÃO, OK: voz "parada liberada". Andar mais de 10 km/h por 10 s encerra a parada sozinho.
7. Senha errada 3 vezes: teclado travado 60 s.
8. Desligar a central no app (pede a senha): nada mais bloqueia.

## Desfazer

Cada arquivo mudado tem a cópia antiga ao lado com final `.antes-central`.

## Telefone (app Telefone, 12/12)

Plano B quando a central falha (pedido do dono): app **Telefone** no celular (`ui/src/handset/phone`), igual ao de um
iPhone: teclado de discagem com tons DTMF, contatos (a Central MAXDEV fixa, `0800 772 0190`, e os do jogador),
recentes e ajustes (volume, sons do teclado; mostra a placa do caminhão). Ligar para a central: chama "tu... tu..."
(tom de chamada brasileiro, 425 Hz) por uns 7 a 10 s e a URA atende com a voz natural (`lines.ts`, clipes
`tel_*.ogg`): 1 desbloquear (pede os **4 últimos dígitos do RENAVAM**, o mesmo do CRV do app CNH, e depois a
senha, seguidas de #), 2 informar parada, 3 situação do veículo, 9 atendente (sempre ocupado), 0 repetir; * volta.
Sem tecla por 8 s repete; na segunda vez se despede e desliga. Cada consulta tem "aguarde enquanto verificamos" e uma
pausa de 1,5 a 3 s. O telefone nunca falha (é o plano B) e respeita a trava das 3 senhas. Outro número: "o número
chamado não existe". As teclas do PC (números, * #, Backspace, Enter liga) funcionam com o caminhão parado. Saindo do app durante a ligação, a hora no topo vira uma pílula verde com o tempo da chamada; tocar nela volta para a ligação.

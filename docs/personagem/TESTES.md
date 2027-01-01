# Modo Personagem — relatório de teste (para o dono)

O que já está instalado no PC e ainda não foi testado no jogo. Testar no **single player, com o jogo salvo**,
com o **app WestPlay aberto** (sem o app, a tecla de descer não faz nada: o log diz "the WestPlay app isn't open").
Marque cada item e anote o que achou; a versão anterior de cada mudança está guardada (ver "Voltar atrás").

Instalado em 2026-11-05 (app, página do app e plugin, ETS2 e ATS). Nada foi para o GitHub.


## MaxDevMod base: moletom e cor do cabelo (26/12, **reinicie o jogo**)

- [ ] Moletom nas 4 cores, com o capuz abaixado e na cabeça, parado, andando, correndo e com os braços no alto.
- [ ] Com o capuz, o chapéu some; tirando o capuz, o chapéu volta.
- [ ] Em primeira pessoa com o moletom: nada do capuz na frente da câmera.
- [ ] Cabelo e barba nas 5 cores, também com boné e na máquina 1.
- [ ] O jogo aceita as 65.472 combinações de peças e 65.520 de cores: nenhum "Unknown variant name" nem "Unknown look name" no `game.log.txt`, e sair do caminhão sem travada nova (o arquivo dobrou de tamanho).
- [ ] Convoy: o amigo, na mesma versão, vê o moletom e a cor do cabelo.

## MaxDevMod base: braços novos (26/12, instalado; **reinicie o jogo**)

- [ ] Sem camisa, parado: igual a antes.
- [ ] Sem camisa, gesto de braços no alto (roda do G): sem a "asa" debaixo do braço, de frente e de costas.
- [ ] O mesmo com a camisa do Brasil, a Florida e a de manga longa.
- [ ] Andar, correr, pular, agachar e girar a manivela: nada torto nem dando pulo.
- [ ] Celular e bico da bomba continuam certos na mão.
- [ ] Convoy: o amigo vê os braços iguais.

## Tatuado: parar e agachar sem o "recomeço" no fim (11/12, noite; instalado em 21/12)

A correção de 11/12 nunca tinha chegado ao jogo: com a formatação do PC voltaram as animações antigas, e a parada
dava um teleporte (`TRANSICOES.md` §12). **Reinicie o jogo** antes de testar.

- [ ] Andando, solte o W várias vezes seguidas (umas 20): ele freia e fica parado, **sem** voltar a dar um passo
  no finalzinho e sem o "pulinho" para a frente no começo.
- [ ] O mesmo correndo (Shift + W, soltar os dois).
- [ ] Na troca para o parado, a mão direita não dá mais um tranco (estava virada 21° nas transições).
- [ ] Agachar e levantar (Ctrl): a mão direita não pula ao terminar de levantar.
- [ ] Andando agachado, pare: o pé não escorrega no chão até o agachado.
- Voltar atrás: as animações antigas estão em `Documents\MaxDevMod\personagem_scs\backup-margens-2026-12-11` (a cena,
  os .pia e os .pma) e o plugin no commit a773dd5.

## Tatuado: agachar natural (11/12, padrão v1.1: `compilar_instalar_agachar.bat`, **reinicie o jogo**)

Só o **Tatuado**. Antes: `personagem_scs\backup-agachar-v2`.

- [ ] Ctrl parado: ele desce sem dar passo, os pés no lugar, e fica agachado com os antebraços nos joelhos?
- [ ] Soltando o Ctrl: ele inclina para a frente e sobe, sem tranco no fim?
- [ ] Ctrl + andar: sai do agachado já no passo e anda agachado mais baixo, sem o pé virar?
- [ ] Parando andando agachado: dá o último passo e volta ao agachado (~0,5 s), sem pulo de pose?
- [ ] Engatar a carreta à mão: continua normal (o engatar foi refeito a partir do agachar novo)?
- [ ] 1ª pessoa agachado: a câmera ainda fica boa (o corpo mudou um pouco de lugar)?

## Tatuado: parar natural e sem escorregar (11/12, padrão v1.1: rode o `.bat`, instale o plugin, **reinicie o jogo**)

Só o **Tatuado**. Antes: `personagem_scs\backup-parar-v2` (a cena, o `settle.pma` e o `.pia` antigos).

- [ ] Andando, solte o W em vários momentos: ele dá o último passo e para, sem congelar e sem "ver a troca"?
- [ ] Correndo, solte o W: ele freia (o tronco vai um pouco para trás), dá o passo e para em ~0,8 s?
- [ ] Os pés não escorregam andando (o corpo agora vai a ~1,5 m/s, ~30% mais devagar que antes)? Está lento demais?
- [ ] No `plugin.log`, os `measure:` andando dão perto de 1,5 m/s? (o 0,95 da cápsula foi calculado pela diferença de +0,55 medida com a mulher)
- [ ] Andar de novo no meio da parada: volta a andar sem tranco grande?
- [ ] Os outros personagens continuam como antes?

## Assentos na cabine

Novo (plugin, motor e Launcher, 2026-12-10, Bridge **v63**: instale tudo junto e **reinicie o jogo**). Ainda não
testado no jogo. Como funciona e por quê: `crates/plugin/src/character/seats.rs` (topo do arquivo).

O que é: na câmera de dentro da cabine (1), com o caminhão parado, olhar para outro banco ou para a cama mostra um
balão "Aperte E · Ir para o banco do passageiro" (ou do motorista, ou a cama). Apertando a tecla, a câmera desliza
até lá. A pé (Modo Personagem), dá para entrar pela porta do passageiro, e aí você senta no banco do passageiro.
Saindo (F8) do banco do passageiro, você sai pela porta dele; da cama, pela do motorista. As opções ficam no
Launcher: **Personagem › Assentos na cabine** (ligar/desligar, balão, cama, distância da cama, porta do passageiro) e
**Controles › Assentos na cabine** (a tecla).

O ponto mais incerto: o plugin move a câmera da cabine depois que o jogo a calcula (um gancho na atualização dela).
Se o jogo desenhar de outro lugar, o plugin percebe sozinho em menos de 1 s, volta para o banco do motorista e
desliga a troca até reabrir o jogo. O `plugin.log` diz o que aconteceu (linhas que começam com `seats:`).

- [ ] Na cabine (câmera 1), parado: o `plugin.log` tem `seats: the game's cameras: [...]` e `seats: ... its update hooked`?
- [ ] Olhando para o banco do passageiro aparece o balão sobre ele, com a tecla E? Olhando para a frente, some?
- [ ] Apertando E, a câmera vai até o banco do passageiro sem pular, passando por trás do câmbio (não pelo painel)?
      O log diz `the cab camera moved to the seat (the hook works)`?
- [ ] Sentado no passageiro: o painel, o volante e a cabine aparecem normais (nada transparente, nada faltando)?
- [ ] Do passageiro, olhando para o banco do motorista, o balão aparece e E volta para lá?
- [ ] A cama: olhando para trás, para a cama, aparece "Ir para a cama"? E leva até ela? A câmera fica num lugar bom
      (começa a 55 cm atrás do motorista; se ficar dentro da parede ou longe, mude a **Distância da cama** no Launcher e diga qual ficou boa).
- [ ] Num caminhão sem cama (cabine curta): desligue **Ir para a cama** e confira que o balão da cama não aparece.
- [ ] O E não liga/desliga o motor enquanto o balão está na tela (o jogo não recebe a tecla nessa hora)? Olhando
      para a frente, o E volta a ligar o motor normalmente?
- [ ] Trocar de câmera (2, 3…) com o balão aparecendo: ele some. Voltando para a 1, você continua no banco onde estava?
- [ ] Sentado no passageiro, soltar o freio de mão e andar: a câmera volta sozinha para o banco do motorista?
- [ ] Com o caminhão andando, o balão não aparece.
- [ ] Ligando **Dirigir de qualquer assento**: sentado no passageiro (ou na cama), dá para dirigir e a câmera fica lá;
      o balão aparece também andando e dá para trocar de lugar em movimento. A câmera acompanha o caminhão sem tremer
      nem ficar para trás em curvas e na velocidade?
- [ ] Desligando **Balão sobre o banco**: o balão some, mas olhando para o banco a barra de dicas mostra "E Trocar de
      assento" e o E continua funcionando?
- [ ] Mudando a tecla em Controles (ex.: G): o balão mostra G e o E volta a ser só do jogo?
- [ ] Desligando **Trocar de assento** sentado no passageiro: a câmera volta na hora para o motorista.
- [ ] A pé (F8): chegando perto da porta do passageiro, a barra mostra "F8 Entrar no caminhão"? Entrando por ela, a
      câmera sobe pelo lado do passageiro e você termina sentado no banco do passageiro, olhando para a porta dele?
- [ ] Sentado no passageiro, F8: você sai pela porta do passageiro e anda normalmente?
- [ ] Sentado na cama, F8: você sai pela porta do motorista?
- [ ] Desligando **Entrar pela porta do passageiro**: só a porta do motorista funciona, como antes.
- [ ] No ATS, o mesmo (pelo menos passageiro e volta).
- [ ] No TruckersMP: nada disso aparece (o balão não aparece e o E é do jogo).

## 50. Parada para todos, agachar novo e correr↔andar — novo (22/12/2026; o mod se refaz com o jogo fechado)

1. Com cada personagem, ande e solte; corra e solte: ele para suave, como o Tatuado.
2. Corra e solte só o Shift, sem parar de andar: ele desacelera sem congelar. Aperte de novo: acelera igual.
3. Repita o 2 várias vezes seguidas, rápido, e também parando no meio.
4. Tatuado, parado: Ctrl ajoelha num joelho só; solte e ele levanta. Ande agachado e pare.
5. Tatuado, andando: aperte e solte o Ctrl sem parar. Não pode deslizar ajoelhado.
6. Na 1ª pessoa, agachado: a câmera não pode entrar no corpo.
7. Engate a mangueira ou o cabo com o Tatuado: ele trabalha ajoelhado.
8. Gordinho: veja se os braços entram na barriga ao parar de correr.

## 49. Entrar no caminhão em terceira pessoa — novo (plugin, 2026-11-14 22:10)

Antes, ao apertar F8 em terceira pessoa, o personagem sumia na hora e a câmera ia devagar, de onde estivesse, até a porta. Agora a câmera vai primeiro, rápido (0,25 a 0,6 s), até os olhos do personagem. Ele só some ao chegar lá, e daí segue o caminho de sempre: porta, degrau, assento (`climb::Climb::from_behind`).

- [ ] Em terceira pessoa, longe do caminhão: F8 leva a câmera até ele antes de ele sumir?
- [ ] A porta abre no chão, ao lado dela, como antes?
- [ ] Em primeira pessoa, nada mudou?

## Antes de começar

- [ ] O app abre e a página **Personagem** mostra: o Modo Personagem, a **Tecla de descer e entrar** (F8), a
      sensibilidade do mouse e a lista **Quem anda** (Homem 1 a 8, Mulher 1 a 24; marcado: Homem 6).
- [ ] O Modo Personagem está ligado.

## 1. Pés no chão

Antes: flutuava (1,7 m), depois afundou até o joelho (2,25 m). Agora: 1,8 m abaixo dos olhos.

- [ ] Em pé, parado: os pés encostam no chão (nem no ar, nem enterrados). Se não, mande uma foto.
- [ ] Andando e correndo: continua no chão.
- [ ] Agachado (Ctrl): os pés continuam no chão (o boneco fica em pé, só a câmera desce: não há animação de
      agachar).
- [ ] A câmera atrás ainda mostra o corpo inteiro (não corta os pés).

## 2. Som do passo (a gravação de asfalto que você mandou)

- [ ] Andando: soa como pisar, não como chutar; sem estalo.
- [ ] Correndo: os passos acompanham (mais rápidos), sem um cortar o outro.
- [ ] Volume: bom ao lado do som do jogo? (Muito alto / muito baixo: anote.)
- [ ] O som para quando você para.

## 3. Correr (Shift)

Agora: 2,6 m/s com a animação de andar 1,6× mais rápida (o jogo não tem animação de correr).

- [ ] Os pés não escorregam no chão.
- [ ] Parece uma corrida leve / passo apressado? Ou ainda "andar acelerado"? (Anote.)

## 4. Pulo (Espaço) — novo

O jogo não tem pulo: o plugin dá um impulso pra cima (uns 45 cm) quando os pés estão no chão.

- [ ] Espaço pula; segurar Espaço não pula de novo (só um pulo por aperto).
- [ ] No ar, Espaço não pula de novo (sem pulo duplo).
- [ ] Ao cair: um som de passo.
- [ ] Pular perto do caminhão: **sem dano** (confira o dano antes e depois).
- [ ] Altura: boa, alta ou baixa demais? (Anote.)
- [ ] O boneco fica com a pose de parado no ar (não há animação de pulo) — esperado.

## 5. Tecla de descer escolhida no app — novo

- [ ] Na página Personagem, clique em **F8** e aperte outra tecla (ex.: F7): o botão e o texto mudam para F7.
- [ ] Teclas de andar (W, A, S, D, Shift, Espaço, Ctrl, V, -, =, 0–9) são recusadas com o aviso "Essa tecla já é
      usada para andar a pé".
- [ ] No jogo: a nova tecla desce; perto da porta do motorista, entra; segurando 2 s, volta de qualquer lugar.
- [ ] F8 não desce mais (com outra tecla escolhida).
- [ ] Volte para F8 no fim, se preferir.

## 6. Escolher o personagem — novo

Os 32 pedestres que andam nos dois jogos (os mesmos no ETS2 e no ATS). Vale na próxima vez que você descer.

- [ ] Escolha outro (ex.: Mulher 3), desça: aparece a pessoa escolhida.
- [ ] Andando: anima normal.
- [ ] Parado: só 5 têm pose de parado — **Homem 6** (os dois jogos) e, só no **ETS2**, Homem 1, Homem 5,
      Mulher 8 e Mulher 17. Os outros **congelam a animação de andar** onde pararam (pode ficar no meio do
      passo). Diga se isso fica aceitável ou se prefere só os que têm pose de parado.
- [ ] Se um personagem não aparecer: o log diz "isn't in this game: the default person" e volta pro Homem 6.
- [ ] Teste pelo menos um homem e uma mulher no ETS2 e no ATS.

## 7. Subir no caminhão em primeira pessoa — novo

Ao apertar a tecla de descer **perto da porta do motorista**, o boneco some e a câmera "sobe" como se fosse você:
vai até a porta, sobe o degrau (com som de passo), passa pela porta e senta no banco (uns 2,5 s). Aí o jogo volta
pra câmera da cabine.

- [ ] Funciona vindo da terceira pessoa e da primeira (V).
- [ ] O movimento é suave, sem tranco; parece subir um degrau.
- [ ] A altura no fim bate com a cabine (a troca pra câmera do jogo não dá um "pulo" grande). Se der, anote o
      caminhão (cabine alta/baixa).
- [ ] Não atravessa coisas estranhas (ex.: o retrovisor) — anote se atravessar.
- [ ] Apertar a tecla de novo durante a subida entra na hora.
- [ ] Segurar a tecla 2 s longe da porta continua entrando direto (sem subida).
- [ ] Teste no ETS2 e no ATS, de preferência com caminhões diferentes.

## 8. Avisos na tela do jogo — novo (cuidado: primeiro teste no jogo salvo)

O plugin chama o aviso do próprio jogo (o do canto da tela, como "Pare o veículo!"), no idioma do jogo.

- [ ] Sem freio de mão, aperte a tecla de descer: aparece **"Puxe o freio de mão para descer"** com o ícone de
      freio de mão.
- [ ] Com o caminhão andando: aparece **"Pare o veículo!"** (o texto do próprio jogo).
- [ ] A pé, longe da porta, aperte a tecla: **"Chegue perto da porta do motorista para entrar"**.
- [ ] Com o app fechado: **"Abra o app WestPlay para descer do caminhão"**.
- [ ] Apertar várias vezes **não empilha** avisos (o novo troca o anterior).
- [ ] O jogo não fecha nem trava. **Se fechar**, volte a DLL `antes-aviso-parede` (abaixo) e me mande o log.
- [ ] Com o Modo Personagem desligado: nenhum aviso (de propósito: a tecla pode ser sua pra outra coisa).
- [ ] Em outro idioma do jogo (ex.: inglês): o aviso sai nesse idioma.

## 9. A câmera não atravessa paredes — REMOVIDA (decisão do dono, 2026-11-05)

Fechou o jogo duas vezes no ETS2 (dentro da física do jogo, no raio que o plugin lançava ao ficar em 3ª pessoa),
mesmo esperando 1 s. O dono decidiu tirar: a câmera em 3ª pessoa atravessa paredes, como os jogos sem colisão de
câmera. O código ficou guardado como pesquisa em `docs/personagem/antigo/ray.rs.txt`, fora do plugin.

- [ ] Em 3ª pessoa (V), andar perto de paredes e do caminhão: o jogo **não fecha** mais.

## 10. Barra de teclas no jogo — novo (app e plugin novos, ponte v30)

Embaixo da tela, no meio, uma barra mostra as teclas do que dá pra fazer agora (imagem de exemplo:
`../barra-de-teclas.png`).

- [ ] Na cabine: sempre **[Alt] Usar a tela** e **[Alt + 4] Celular** (as suas teclas do app).
- [ ] Parado e com freio de mão puxado (Modo Personagem ligado): aparece também **[F8] Descer do caminhão**; solte
      o freio ou ande: some.
- [ ] A pé, perto da porta do motorista: **[F8] Entrar no caminhão**; longe: só o celular.
- [ ] Subindo no caminhão: a barra some.
- [ ] Trocou a tecla de descer (ex.: F7) ou a do celular no app: a barra mostra a nova.
- [ ] No menu / pausado: a barra some.
- [ ] Página Personagem: **Barra de teclas no jogo** desligada → some no jogo; ligada → volta.
- [ ] **Tecla de mostrar e esconder**: escolha uma (ex.: F9); no jogo, ela esconde e mostra a barra. Backspace
      volta pra "Nenhuma". Teclas de andar e a de descer são recusadas.
- [ ] O tamanho e o lugar ficam bons (não cobrem nada do jogo)? Anote se quiser maior/menor/mais pra cima.
- [ ] O jogo continua liso (sem travadas) com a barra.

## 11. Lanterna (L, a pé) — DESLIGADA por enquanto (decisão do dono, 2026-11-05)

> Nenhuma luz do jogo acendeu num mover do plugin (nem `light_source`, nem `flare_blink`, nem o `mover.light_flare`
> do próprio jogo). O L e o "Lanterna" saíram da barra; a pé o L volta a ir pro jogo (os faróis), como na cabine.
> O código ficou (`FLASHLIGHT_ON` em `character.rs`); o que foi testado está abaixo e em `INVESTIGACAO.md` §7.11.

> 2026-11-05, 3º teste: de noite, L liga ("Apagar a lanterna" na barra, o log diz "flashlight on") mas **não
> ilumina nada**. Até as 20:19 o jogo recusava o arquivo (`mover.wp_flashlight`, nome longo demais: agora
> `mover.wp_torch`, e o log mostra que ele aparece). O único mover do jogo com ganchos (`light_flare`) só tem
> brilhos (`flare`), então não se sabe se o jogo acende uma `light_source` num mover. **Teste agora**: a lanterna
> virou uma luz **em volta** (não um cone), forte e curta (8000 lúmen, 12 m), só pra saber:
> - [ ] De noite (`g_set_time 22` no console), a pé, **L**: o chão e o caminhão **em volta de você** ficam
>       claros? → **sim**: a luz funciona, falta apontar o cone (eu volto pro cone, na direção certa).
>       **não**: o jogo não acende luz num mover; preciso de outro caminho (me avise).
>
> **Resultado (6º teste, jogo das 21:07 com o mod das 20:57): não acende.** O jogo não acende uma `light_source`
> presa num mover. A lanterna precisa de outro caminho (ainda não feito).
>
> **2º caminho (21:20, app novo):** o único mover do jogo com ganchos usa **brilhos** (`flare_blink`), e um
> `flare_blink` pode levar uma luz junto (o jogo tem: `flare.model.red.arrow2.blink0`, com `type: spot`, lúmen e
> alcance). Agora a lanterna é um `flare_blink` sempre aceso, com um brilho branco pequeno e a mesma luz forte em
> volta (8000 lúmen, 12 m). **Feche o jogo e espere ~30 s** (o app refaz o mod só com o jogo fechado), abra, de
> noite, a pé, **L**:
> - [ ] Aparece um **brilho branco** na mão? (sim = o gancho funciona no mover)
> - [ ] O **chão em volta** clareia? (sim = a luz funciona; aí eu faço o cone apontado pra frente)
>
> **Resultado (7º teste, 21:36, mod das 21:31): nada**, nem o brilho. Como o mover, o modelo e o gancho estão iguais
> aos do jogo (`mover.light_flare`), o mais provável é que o jeito de o plugin criar o mover (o dos passageiros) não
> crie os ganchos do modelo. **Teste decisivo (21:42)**: a lanterna (L) agora cria o próprio **`mover.light_flare`
> do jogo** (dois brilhos vermelhos piscando):
> - [ ] Aparecem **brilhos vermelhos piscando** na mão? **sim**: o plugin cria ganchos, o erro é nos nossos
>       arquivos. **não**: o jeito de criar não faz ganchos; é preciso achar no código do jogo como ele os cria.

A lanterna é uma luz do próprio jogo (do mesmo tipo dos holofotes dos postos), presa num objeto invisível do
WestPlay que fica na sua mão direita e aponta pra onde você olha. A tecla é **L** (fixa por enquanto; a pé o jogo
não recebe o L, então os faróis do caminhão não mudam). O app já refez o mod com ela (`westplay.scs` de 14:36).

- [ ] **Feche e abra o jogo** (o mod e o plugin novos só entram ao abrir).
- [ ] À noite, a pé, aperte **L**: o log diz **"flashlight on"** e aparece um cone de luz à sua frente.
- [ ] A luz aponta **pra onde você olha** (olhe pro chão, pra parede, pro caminhão). Se apontar pra outro lado
      (pra cima, pra baixo, pros lados), me diga pra onde: é só um ajuste.
- [ ] Ela acompanha quando você anda, corre e pula.
- [ ] **L** de novo apaga ("flashlight off"). A barra de teclas mostra **[L] Lanterna** / **[L] Apagar a
      lanterna**.
- [ ] Subir no caminhão apaga a lanterna sozinha.
- [ ] Força da luz: forte/fraca demais? Alcance (uns 30 m)? Largura do cone? Anote.
- [ ] Se **nada acender**: o log diz "flashlight on" ou "no flashlight (…)"? Mande essa linha. (Pode ser que o jogo
      não acenda luz num objeto desses; aí a gente tenta o outro caminho.)
- [ ] O jogo não fecha nem trava ao apertar L. **Se fechar**, volte os arquivos `antes-lanterna` (abaixo).
- [ ] Teste no ETS2 e no ATS.

## 12. Ajustes do teste de 2026-11-05 (barra, porta, passos) — novo

- [ ] **Barra de teclas** menor (letras ~14 px em 1080p) e colada embaixo da tela. Tamanho bom agora?
- [ ] **Porta**: o ponto de subir/descer foi 0,55 m pra frente (antes ficava 0,3 m atrás da cabeça do motorista,
      agora 0,25 m à frente, no degrau). F8 perto da porta entra? A subida sai do rumo da porta?
- [ ] **Passos**: som novo de andar (concreto) e de correr (outro som, mais curto). Soa bem? Alto/baixo?
- [ ] Se piorar: volte `westplay.dll.antes-passos` nos dois jogos.

## 13. Personagem próprio (o da IA + Mixamo) — novo, primeiro teste (app e plugin novos)

É o teste que decide tudo: o jogo aceita um `mover_model` nosso, com esqueleto nosso? Os arquivos convertidos
estão em `%LOCALAPPDATA%\WestPlay\personagem` (fora do código e das versões publicadas: as animações são do
Mixamo, só pra testar). O app põe esses arquivos no `westplay.scs` ao montar o mod. No ETS2 já foi feito. No ATS,
o mod é refeito quando o app estiver no ATS.

> 1º teste (2026-11-05, 20:13): o jogo fechou ao descer. Não era o personagem: a escolha salva era o homem padrão
> (`"person": 5`), e quem fechou o jogo foi o raio da câmera (item 9, agora desligado). E o jogo tinha recusado o
> arquivo dos nossos movers: o nome `mover.wp_player_walk` é longo demais (cada parte tem no máximo 12 letras).
> Agora são `mover.wp_walk`, `mover.wp_idle` e `mover.wp_run`. A lanterna tinha o mesmo erro (`mover.wp_flashlight`,
> agora `mover.wp_torch`), então ela também não aparecia antes.

- [ ] No app, página **Personagem → Quem anda**: o último da lista é **WestPlay**. Escolha ele (o tique fica
      nele; em `%APPDATA%\app.westplay\settings.json` fica `"person": 32`).
- [ ] Depois de abrir o jogo, o `Documents\Euro Truck Simulator 2\game.log.txt` não tem mais "is in wrong format"
      para `mover.westplay_player.sii` nem para `mover.westplay.sii`.
- [ ] No jogo, desça (F8). Aparece o nosso personagem (boné azul, camiseta azul, calça preta)? Ou o homem padrão
      do jogo? (O homem padrão quer dizer que o jogo não achou o nosso: mande o `plugin.log`.)
- [ ] **Parado**: ele fica de pé com a animação de parado (balança um pouco; a mão direita meio fechada).
- [ ] **Andando** (W): anda com a animação de andar, pés no chão, virado pra frente (não de costas, não de lado).
- [ ] Tamanho certo (1,80 m, do tamanho dos pedestres)? Textura com cor (não preto, não branco)?
- [x] 2º teste (2026-11-05): ele apareceu, com textura, andando e parado. Pedidos do dono depois: descer em 1ª
      pessoa, a tecla da câmera na barra, a câmera nas paredes (item 9) e o som no passo. Feito (só o plugin novo,
      vale ao reiniciar o jogo):
- [x] **Desce em 1ª pessoa**; **V** muda para 3ª (e volta). A barra mostra **V Câmera** a pé. (3º teste: ok.)
- [ ] **Correndo (Shift)**: agora com a animação de **correr** de verdade (não a de andar acelerada).
- [x] **Som dos passos no pé** (3º teste: "melhor agora"): o som sai quando o pé da animação encosta no chão
      (andar: a cada ~0,52 s; correr: a cada ~0,35 s).
- [ ] **Volume dos passos mais baixo** (4ª versão, pedido do 3º teste: "um pouco alto, principalmente correndo"):
      andar a 60% do que era, correr a 40%. Bom agora? Ainda alto ou baixo demais?
- [x] ~~Parar suave com freio e "terminar o passo"~~ (5ª versão): o 6º teste achou pior ("continua andando,
      escorregando parado"). Tirado.
- [ ] **Parar sem piscar** (6ª versão): o que incomodava era a **piscada** ao parar. Causa provável: cada
      animação é um boneco separado, e o plugin só desenhava o da vez; o jogo faz um boneco que volta a ser
      desenhado "aparecer" (como os pedestres), e isso pisca. Agora os três (parado, andando, correndo) são
      desenhados sempre, e os que não estão em uso ficam 50 m embaixo do chão; na troca, só mudam de lugar.
      Parar e voltar a andar várias vezes: ainda pisca? (A troca de pose continua imediata, porque o jogo não
      mistura animações; se o "parado" parecer estátua, dá pra trocar a animação de parado no Mixamo por uma
      com mais movimento, como "Breathing Idle".)
      (Voltar: `westplay.dll.antes-piscar` nos jogos.)
      **7º teste: piscou mais.** Os bonecos embaixo do chão foram tirados.
- [ ] **Parar sem piscar** (7ª versão): a causa provável agora é outra. O plugin decidia "andando ou parado" a
      cada quadro pela distância daquele quadro (acima de 0,3 m/s); parando (e nos quadros em que a física não
      anda), alternava andando/parado/andando por alguns quadros, trocando o boneco a cada vez. Agora só passa
      a parado depois de 0,15 s parado (e a andando depois de 0,08 s andando). Pisca ainda?
      (Voltar: `westplay.dll.antes-sem-piscar` nos jogos.)
      **8º teste: pisca igual.**
- [ ] **Piscada: log das trocas** (8ª versão, 21:52): o plugin escreve no `plugin.log` cada troca de boneco
      (`character: shown standing` / `walking` / `running`). Em 3ª pessoa, ande e pare umas 5 vezes, devagar,
      e me avise: pelo log dá pra ver se cada parada tem uma troca só (a piscada é a própria troca) ou várias.
      **Resultado (21:54): uma troca por parada** (sem vai-e-vem): a piscada é a própria troca de boneco. E parando
      de correr eram duas (correndo → andando 0,15 s → parado).
- [x] **Piscada: sobreposição** (9ª versão, 21:57; 9º teste: "ficou bem legal"): na troca, o boneco anterior continua desenhado mais 2 quadros
      junto com o novo (o novo sai errado no 1º quadro). E parando de correr vai direto pra parado. Pisca ainda?
      (Voltar: `westplay.dll.antes-sobrepor` nos jogos.)
- [ ] **Correr um pouco mais rápido**: 3,2 m/s (era 2,6). Os pés escorregam no chão?
- [ ] **Descer do caminhão** (F8): a câmera sai do banco, vai até a porta olhando pra baixo, desce o degrau e
      chega no chão (~1,8 s, passo no degrau e no chão), e aí você anda. F8 de novo no meio pula pro chão.
- [ ] Se piorar: em `%LOCALAPPDATA%\WestPlay`, `westplay.exe.antes-descida`, `westplay.dll.antes-descida` e a
      pasta `ui.antes-descida`; nos jogos, `westplay.dll.antes-descida`.
- [ ] **Descer de novo depois de subir** (5º teste, 20:44, com a versão das 20:41: "às vezes desce, às vezes não;
      o personagem desce mas a câmera fica na cabine"). Causa: ao subir, a câmera 0 terminava na cabeça do
      motorista, no mesmo lugar da câmera da cabine; ao descer de novo, o plugin achava que a 0 já estava na tela,
      não apertava a tecla 0, e a tela ficava na cabine. Agora, ao voltar pra cabine, a câmera 0 fica 3 m fora da
      porta. Teste: descer, subir, descer, subir várias vezes seguidas. A câmera sempre sai junto?
      (Voltar: `westplay.dll.antes-estacionar` nos jogos.)
- [ ] Se piorar: na pasta `plugins` de cada jogo, volte `westplay.dll.antes-sem-colisao` (antes de tirar a
      colisão e baixar o volume) ou `westplay.dll.antes-camera` (antes da 1ª pessoa e dos passos novos), com o
      jogo fechado.
- [ ] Se der errado: escolha outro em "Quem anda" (o jogo volta ao normal), ou volte os arquivos
      `.antes-personagem` (abaixo).

## 14. A mulher e a escolha por foto — novo (etapa 1 de 3; app, plugin e mod novos, 22:44)

A mulher (`wm_`, 1,68 m, do Tripo + Mixamo) convertida como o homem, com andar, correr e parado (e já no mod, mas
ainda sem uso: parar, celular parada e celular andando, das etapas 2 e 3). Os 32 personagens do jogo saíram.

- [ ] No app, **Personagem → Quem anda**: dois **cartões com foto** (Homem 1, Mulher 1), o escolhido com borda azul
      e tique. A escolha antiga (32 = o homem) virou o Homem 1, o primeiro.
- [ ] Escolha a **Mulher 1**, desça (F8), V pra 3ª pessoa: é ela? Textura certa, 1,68 m, de frente pra onde anda?
- [ ] Andando, correndo e parada com as animações dela; os passos no pé (o ritmo dela foi medido à parte).
- [ ] Volte pro Homem 1: continua igual a antes.
- [ ] Se os arquivos não estiverem no PC, quem desce é o homem do jogo (`m_walk_06`), sem erro.
- [ ] Se piorar: em `%LOCALAPPDATA%\WestPlay`, `westplay.exe.antes-mulher`, `westplay.dll.antes-mulher` e a pasta
      `ui.antes-mulher`; nos jogos, `westplay.dll.antes-mulher`.

## 15. Corpo em primeira pessoa e balanço da câmera — novo (etapa 1b; app, plugin e mod novos, 23:01)

Em 1ª pessoa agora aparece o **corpo sem cabeça** do personagem (o mesmo, com a cabeça e o pescoço tirados no
Blender), virado pra onde você olha e 12 cm atrás dos olhos; a câmera fica na altura dos olhos dele (1,64 m o
homem, 1,56 m a mulher; antes ficava a 1,80 m, no alto da cabeça) e **balança com os passos** (sobe e desce duas
vezes por ciclo, o mais baixo quando o pé encosta; de lado uma vez), mais correndo, nada parado.

- [ ] Desça: depois da descida (no chão), olhe pra baixo: aparecem o peito, os braços e as pernas? Andando, as
      pernas andam? Sem "buraco" do pescoço ou pedaço de cabeça no meio da vista?
- [ ] Olhando reto, nada do corpo atrapalha a vista?
- [ ] O balanço: natural ou demais (enjoa)? Correndo, mais forte. Parado, para suave.
- [ ] A altura da vista parece a de uma pessoa (não alto demais)? Com a mulher, um pouco mais baixa.
- [ ] V: 3ª pessoa continua igual (corpo inteiro, com cabeça); V de novo volta ao corpo sem cabeça.
- [ ] Subir e descer do caminhão: durante o caminho da câmera, sem corpo; no chão, ele aparece.
- [ ] Se piorar: em `%LOCALAPPDATA%\WestPlay`, `westplay.exe.antes-corpo` e `westplay.dll.antes-corpo`; nos
      jogos, `westplay.dll.antes-corpo`.
- [x] 1º teste (23:03): 3ª pessoa "excelente"; em 1ª pessoa o corpo **ficava parado**, só girando. Causa: o corpo sem
      cabeça tinha um esqueleto próprio (mesmos ossos, outro nome), e o jogo só toca uma animação no modelo do
      mesmo esqueleto dela. Agora usa o esqueleto do modelo inteiro.
- [ ] **Feche o jogo e espere ~30 s** (o app refaz o mod só com o jogo fechado). Em 1ª pessoa, o corpo anda,
      corre e fica parado com as animações?
- [ ] **Passos mais baixos de novo**: andar a 45% (era 60%), correr a 30% (era 40%). Bom agora?
      (Voltar: `westplay.dll.antes-esqueleto` nos jogos.)

## 16. Pulo da mulher — novo (plugin, app e mod novos, 23:21)

A animação "Jump" que o dono baixou (2,6 s: agacha, sai do chão, aterrissa agachando, levanta). No Blender o quadril
não sobe acima de em pé (quem sobe é a física do pulo do plugin, ~0,45 m); ao apertar Espaço ela começa já no
impulso (sem o agachamento de antes, que ficaria com a cápsula já no ar); toca uma vez até o fim; se você sair
andando depois de cair, ela é cortada. Só a mulher (o homem não tem animação de pulo ainda: pula como antes).

- [ ] **Feche o jogo e espere ~30 s** (o app refaz o mod só com o jogo fechado).
- [ ] Mulher, 3ª pessoa, parada: Espaço. Ela pula com as pernas encolhendo e cai agachando? Sobe junto com a física
      (sem subir o dobro nem afundar)?
- [ ] Pular andando e correndo: o pulo aparece; depois de cair, sai andando normal?
- [ ] 1ª pessoa: olhando pra baixo, as pernas encolhem no pulo?
- [ ] Se piorar: em `%LOCALAPPDATA%\WestPlay`, `westplay.exe.antes-pulo` e `westplay.dll.antes-pulo`; nos jogos,
      `westplay.dll.antes-pulo`.
- [x] 1º teste (23:25): "primeiro pula, depois ativa a animação". A animação começava no empurrão (ainda no chão)
      com a cápsula já no ar, e o pouso tinha hora fixa.
- [ ] **2ª versão (23:27, só o plugin; reinicie o jogo)**: a animação segue a física. Ao apertar Espaço já começa
      **no ar** (os pés saindo do chão), vai até o alto com as pernas encolhidas e **segura ali** enquanto a física a
      mantém no ar; quando ela **encosta no chão de verdade**, vai pro pouso (agacha e levanta). Pula e cai junto?
      Pulando de um degrau ou caindo de mais alto, ela continua no ar até cair?
      (Voltar: `westplay.dll.antes-pulo2` nos jogos.)
- [x] 2º teste (23:33): andando, ela fazia o impulso de quem está parada e o pouso todo; correndo, Espaço "não
      fazia nada".
- [ ] **3ª versão (23:43; app, plugin e mod novos)**: parada, o pulo parado (como antes). **Andando ou correndo**,
      o **pulo correndo** que o dono baixou ("Jump correndo certo": 1 s, sem impulso, no lugar, quadril travado):
      já sai no ar, segura no alto enquanto a física a mantém no ar e, **ao encostar no chão, volta na hora pra
      andar/correr** (sem agachar). Ficou natural andando e correndo?
- [ ] Correndo, se Espaço ainda não pular: o `plugin.log` agora diz cada Espaço (`character: Space (running …)`) e,
      se não pulou, por quê (`character: no jump: not on the ground yet …`). Me avise que eu leio.
      (Voltar: `.antes-pulo-correndo` em `%LOCALAPPDATA%\WestPlay` e nos jogos.)
- [x] 3º teste (23:50): parada, "o cilindro sobe, desce, e depois a animação"; andando e correndo, "parece que
      estou escalando", não fluido. Causa: a animação ficava congelada no alto enquanto a física a mantinha no ar
      (uma pose parada, com um joelho à frente) e pulava pro pouso quando a física caía.
- [ ] **4ª versão (23:56, só o plugin; reinicie o jogo)**: a animação toca direto, sem congelar, e **a física
      segue a animação**. Andando/correndo: o pulo correndo começa no Espaço, junto com a física (os dois ficam
      ~0,6 s no ar), e volta a andar/correr ao cair. Parada: ao apertar Espaço ela **agacha primeiro** e a física
      sobe quando os pés saem do chão (~0,3 s depois), caindo junto com o pouso da animação. Fluido agora? O atraso
      de 0,3 s parada atrapalha?
      (Voltar: `westplay.dll.antes-pulo3` nos jogos.)

## 17. Agachar (Ctrl), pulo parado sincronizado, pulo correndo — novo (app, plugin e mod novos, 00:08)

O agachar da câmera do jogo não fazia nada (owner: "a função de agachar nem tá funcionando"); agora é do plugin.

- [ ] **Feche o jogo e espere ~30 s** (o mod com a animação de agachar da mulher só entra assim).
- [ ] A pé, a **barra mostra "Ctrl Agachar"** (junto de V Câmera).
- [ ] **Segurando Ctrl**: a vista desce devagar (~0,45 m em 1ª pessoa, metade em 3ª), anda mais devagar (0,9 m/s);
      a mulher desce no agachamento ("Air Squat") e **fica embaixo** enquanto segura; **soltando**, ela levanta e a
      vista sobe. O homem só abaixa a vista (sem animação ainda).
- [ ] **Pulo parado** (mulher): agacha, sai do chão junto com o cilindro e, se a física ficar mais no ar, ela
      **espera com as pernas pra baixo** e pousa quando o cilindro pousa. Sincronizado agora? O log diz o tempo no
      ar de cada pulo (`character: landed after … s in the air`).
- [ ] **Pulo correndo**: antes era recusado (o log mostrou a cápsula subindo e descendo 0,2–1,8 m/s correndo);
      agora em movimento pula se não estiver subindo ou caindo rápido. Pula correndo?
- [ ] Se piorar: em `%LOCALAPPDATA%\WestPlay`, `westplay.exe.antes-agachar` e `westplay.dll.antes-agachar`; nos
      jogos, `westplay.dll.antes-agachar`.

## 48. Celular some no menu; Personagem no celular (Alt+5); Alt+6 esconde a barra — novo (app, plugin e ponte v32, 2026-11-07 12:35)

- **Menu do jogo:** com o celular aberto, aperte **Esc**: o celular se guarda sozinho. Se você abrir ele de novo
  no menu (Alt+4), ele fica (só guarda uma vez, quando o menu abre).
- **Alt+5:** abre o celular direto no app **Personagem** (também está na 2ª página do celular). Toque numa foto:
  ela fica marcada, e a página Personagem do app mostra a mesma escolha.
- **Barra de teclas:** agora mostra **Alt + 5 Personagem** (com o Modo Personagem ligado) e **Alt + 6 Esconder a
  barra**. Alt+6 esconde e mostra de novo. As duas teclas podem ser trocadas em **Controles**, junto com Alt+1 a Alt+4.

- [ ] Esc com o celular aberto guarda o celular? Voltar do menu fica normal?
- [ ] Alt+5 abre o celular no Personagem, mesmo com o celular em outro app?
- [ ] **Importante:** trocar de personagem no celular com o jogo aberto e descer (F8): desce o novo? Pelo código, o
      plugin lê a escolha na hora de descer, mas a página do app ainda diz "reinicie o jogo". Se descer o antigo,
      me avisa que eu ajusto (e aí o celular precisa avisar também).
- [ ] A barra mostra as duas teclas novas? Alt+6 esconde e mostra?
- [ ] Se piorar: `westplay.exe.antes-celular-menu`, `westplay.dll.antes-celular-menu` (no app e nas pastas
      `plugins` dos dois jogos) e `ui.antes-celular-menu`. App e plugin voltam juntos (a ponte mudou).

## 47. Música a pé abafada sempre; ao entrar na cabine ela sobe devagar — novo (app e plugin juntos, 00:05)

- **A pé, o som limpo:** o app só abafava a música depois de ter visto a cabine desenhada naquele caminhão. Se o
  app abria (ou era reinstalado) com você já a pé, a música saía limpa, como dentro da cabine. Agora o plugin
  avisa o app que você está a pé, e a música sai sempre abafada, de longe (a ponte do app com o plugin mudou: v31).
- **Entrar na cabine "estourava":** ao voltar para dentro, o som ia de abafado a cheio de uma vez. Agora ele
  sobe devagar em cerca de 3 s (era 1,5 s; dono 2026-11-07: "aumente o tempo"). Para fora continua na hora, como o jogo corta a câmera.

**App e plugin precisam ser os dois novos**: abra o jogo de novo (ele estava fechado na instalação).

- [ ] Caminhão ligado, a pé, celular, passa a música: sai abafada?
- [ ] Sobe na cabine: a música vem baixa e cresce, sem pancada?
- [ ] Trocar de câmera de fora para dentro, dirigindo: a subida suave não incomoda?
- [ ] Se piorar: `westplay.exe.antes-som-a-pe`, `ui.antes-som-a-pe`, `westplay.dll.antes-som-a-pe` (os três juntos).

## 46. Aviso no app: trocar de personagem com o jogo aberto pede reiniciar — novo (só o app, 23:52)

Na página Personagem, embaixo dos cartões:
- **jogo fechado:** "Vale na próxima vez que você descer" (como antes);
- **jogo aberto:** "O jogo está aberto: reinicie o jogo para aplicar a troca de personagem.", já antes de trocar;
- **trocou com o jogo aberto:** o mesmo aviso em vermelho, até o jogo fechar.
Nos 41 idiomas do app.

- [ ] Com o jogo aberto, o aviso aparece; ao trocar, fica vermelho?
- [ ] Fechando o jogo, volta o aviso normal?
- [ ] Se piorar: `westplay.exe.antes-aviso-personagem` e `ui.antes-aviso-personagem`.

## 45. Descendo em 3ª pessoa: a câmera de lado, não na porta — novo (só o plugin, 23:50)

Dono (duas fotos): ao terminar de descer e ir para a 3ª pessoa, a câmera ficava atrás dele, colada na porta, e só
se via o caminhão. Agora ele fica de costas para a porta (olhando para fora) e a câmera começa ao lado dele, ao
longo do caminhão, olhando para a frente do caminhão, um pouco para baixo (como na foto de exemplo).

- [ ] Desce com a 3ª lembrada: vê o personagem de lado, o caminhão à direita (ou à esquerda, no volante inglês)?
- [ ] Ele está de costas para a porta? O mouse gira a câmera normal depois?
- [ ] Se piorar: `westplay.dll.antes-camera-lado`.

## 44. A câmera lembra a última escolha (1ª ou 3ª pessoa) — novo (só o plugin, 23:40)

Descer é sempre em 1ª pessoa (a animação de descer). Quando termina, a câmera fica na última que você escolheu
com o V a pé: trocou para 3ª e voltou ao caminhão → da próxima vez desce em 1ª e, no chão, vai sozinha para a 3ª.
Ficou na 1ª → continua na 1ª. A memória dura enquanto o jogo está aberto (ao reabrir, começa na 1ª).

- [ ] Desce, aperta V (3ª), sobe; desce de novo: termina de descer e muda para a 3ª sozinha?
- [ ] Desce, V até ficar na 1ª, sobe; desce de novo: fica na 1ª?
- [ ] Se piorar: `westplay.dll.antes-lembrar-camera`.

## 43. O celular se guarda sozinho ao correr, descer e subir — novo (só o plugin, 23:30)

Não há animação de correr com o celular, nem de descer ou subir do caminhão com ele. Então, com o celular aberto,
o plugin o guarda (como se você apertasse a tecla do celular):
- ao começar a **correr** (andar com ele continua normal);
- ao **descer** do caminhão;
- ao **subir** no caminhão.
O log do plugin mostra `phone put away: running` (ou `getting out of the truck`, `climbing into the truck`).

- [ ] Celular aberto andando, aperta para correr: o celular fecha e ele corre normal?
- [ ] Celular aberto no caminhão, desce: fecha. Celular aberto a pé, sobe: fecha.
- [ ] Ele não reabre sozinho (um toque só). Se piorar: `westplay.dll.antes-guardar-celular`.

## 42. Cowboy com as pernas abertas; câmera ao correr fora do corpo — novo (plugin e mod, 23:22)

- **Pernas:** as animações vieram do tatuado, de pernas finas, e o cowboy tem calça larga e bota. Do joelho para
  baixo, uma perna encostava e passava pela outra, parado, andando e correndo. Em todas as animações dele, a coxa
  agora abre 4° e a canela e o pé ficam como estavam: a perna de baixo vai uns 2,7 cm para fora de cada lado
  (`tools/personagem/pernas_abertas.py`). Cena antes: `cowboy_animado.antes-pernas.blend`.
- **Câmera ao correr (todos):** correndo, a cabeça vai 15–22 cm à frente dos pés (inclinado). Em 1ª pessoa o corpo
  agora recua essa distância, como no agachado (`RUN_HEAD_AHEAD`).

Com o jogo fechado, o app refaz o mod em até 30 s (as animações do cowboy mudaram).

- [ ] Cowboy parado, andando e correndo: as pernas não se encostam nem passam uma pela outra?
- [ ] Não ficou de perna aberta demais?
- [ ] 1ª pessoa correndo (todos os personagens): sem ver o corpo por dentro?
- [ ] Se piorar: `westplay.dll.antes-correr-camera`.

## 41. Celular a pé: os apps abrem de novo (não ficam pretos) — novo (só o app, 23:13)

Dono: "fora do caminhão, abro o YouTube Music, o Spotify, qualquer app, e fica a tela preta". A economia da tela
fora de vista (item 24) avisa a tela do caminhão para pausar as animações, e o host repassa essa mensagem também
aos celulares. O celular na mão pausava junto, e a animação que abre um app ficava parada, com a tela preta. Agora
só a tela do caminhão obedece.

- [ ] A pé, celular aberto: YouTube Music, Spotify, mapa, configurações abrem normais?
- [ ] No caminhão continua igual; o FPS a pé continua bom.
- [ ] Se piorar: `westplay.exe.antes-celular-preto` e `ui.antes-celular-preto`.

## 40. Personagem 3, o cowboy (`wc`) — novo (app, plugin e mod, 23:05)

Rig do dono (49 ossos), na altura do homem (osso da cabeça a 1,52 m, 1,76 m com o chapéu), com todas as animações
do tatuado (andar, correr, parado, parar, pulo correndo, agachar e andar agachado, celular). O anelar acompanha o
indicador. Os arquivos estão em `%LOCALAPPDATA%\WestPlay\personagem\model\westplay\cowboy`, e o esqueleto foi
conferido nos 16 arquivos. **O mod só se refaz com o jogo fechado**: feche o ETS2, espere uns 30 s com o app
aberto e abra o jogo.

- [ ] O cartão do cowboy aparece em 3º no app, e dá para escolher?
- [ ] No jogo: em pé, andar, correr, parar, pulo correndo, agachar, andar agachado, celular parado e andando.
- [ ] O chapéu some na 1ª pessoa (o corpo sem cabeça) e não aparece cortado olhando para baixo?
- [ ] O celular na palma, sem a mão por cima da tela? Os dedos não ficam duros?
- [ ] Se algo quebrar: `westplay.exe.antes-cowboy`, `westplay.dll.antes-cowboy`, `ui.antes-cowboy`.

## 39. Som da porta ao descer e subir no caminhão — novo (só o plugin, 23:00)

Os dois sons do dono (ElevenLabs, em Downloads), cortados e no mesmo volume, em `crates/plugin/assets/door_open.raw`
(maçaneta e trinco, 0,7 s) e `door_shut.raw` (batida metálica, 1 s; o resto era silêncio):
- **Descer:** a porta abre quando ela levanta do banco; bate 0,35 s depois de pisar no chão (virando para ela).
- **Subir:** abre quando chega na porta, no chão; bate quando senta.

- [ ] Ouve abrir e bater ao descer, nessa ordem e na hora certa?
- [ ] Ouve abrir e bater ao subir?
- [ ] Volume: a batida mais alta que os passos, a maçaneta mais baixa — está bom? (`DOOR_*_VOLUME` em `steps.rs`)
- [ ] Se piorar: `westplay.dll.antes-porta`.

## 38. Celular fora do caminhão: a bolinha do Alt aparece de novo — novo (só o app, 22:50)

Dono: "abro o celular fora do caminhão, seguro o Alt e não aparece a bolinha; no caminhão funciona". Era a
economia da tela fora de vista (item 24): 1 s sem o caminhão desenhado, o app parava de mandar quadros ao jogo — e
o do celular junto, onde a bolinha é desenhada. Agora só a tela do caminhão para; o celular segue mandando.

- [ ] A pé, celular aberto, Alt: a bolinha aparece e mexe, toques funcionam?
- [ ] A tela do celular atualiza a pé (relógio, vídeo).
- [ ] O FPS a pé continua bom com o celular guardado. Se piorar: `westplay.exe.antes-celular-fora`.

## 37. Primeira pessoa agachada: a câmera não fica mais dentro do corpo — novo (só o plugin, 22:35)

Dono: "quando eu ando agachado, o braço tá passando pra frente da câmera… tô dentro do personagem". Medido no
Blender: agachada, a cabeça vai para a frente dos pés (no joelho 31 cm na mulher, 39 no tatuado; andando agachada
30/34 cm à frente e 21/23 cm para a direita), e a câmera ficava onde estavam os pés, nas costas dela. Agora, em
primeira pessoa, o corpo vai para trás (e para a esquerda andando agachada) na mesma medida, devagar com a
descida, e a cabeça fica sob a câmera.

- [ ] Andando agachada em 1ª pessoa: sem braço/ombro cortando a tela, vê os braços e as pernas olhando para baixo?
- [ ] No joelho parada, idem; ao descer e levantar o corpo não "escorrega" estranho.
- [ ] Em pé nada mudou. Se piorar: `westplay.dll.antes-camera-agachado`.

## 36. Agachar: um toque no Ctrl não buga mais — novo (só o plugin, 22:35)

Dono: "só apertar, tá bugando a animação; segurando e andando fica boa". Com um toque, ela descia até o joelho
mesmo assim antes de levantar (1,3 s), e um novo toque levantando era ignorado. Como o levantar é o descer de
trás para frente, agora ela **vira onde está**: soltou descendo → levanta dali; apertou de novo levantando → desce
dali, sempre da mesma pose.

- [ ] Um toque rápido no Ctrl parada: uma abaixadinha e volta, sem pulo de pose?
- [ ] Vários toques seguidos: sobe e desce acompanhando, sem travar?
- [ ] Segurar e andar continua bom.
- [ ] Se piorar: `westplay.dll.antes-agachar-volta`.

## 35. Agachar novo: no joelho, andar agachada, levantar — novo (app, plugin e mod, 22:22)

Com as animações de `Novas animacoes` (Mixamo): "Standing To Crouched" para descer (num joelho) e, de trás para frente,
para levantar (no lugar, as mesmas poses: o "Crouch To Stand" dava um passo para fora do corpo e demorava 2,6 s);
"Crouched Walking" para andar agachada (centrada: vinha 13 cm de lado). Feitos no Blender
(`tools/personagem/agachar_completo.py`), para a mulher e o tatuado:
- do joelho para o andar agachado, com as pernas já dando passo (0,3 s), e do andar agachado de volta ao joelho, do
  pedaço mais perto do passo (0,3 s, como no andar → parado);
- o começo e o fim do agachar entram e saem do quadro 1 do parado (sem tranco).
No plugin: segurando Ctrl ela desce e fica no joelho; andando com Ctrl, anda agachada; parando, volta ao joelho; soltando
o Ctrl parada, levanta; soltando andando, já sai andando normal. A velocidade agachada é 0,7 (era 0,9), para os pés
casarem com a animação (1,24 m/s). Os olhos (1ª pessoa) descem metade da altura no joelho e 22% andando agachada.

- [ ] Ctrl parada: desce até o joelho, sem braços abertos, e fica lá?
- [ ] Ctrl + andar: levanta um pouco e anda agachada, os pés sem escorregar?
- [ ] Parar andando agachada: volta ao joelho sem pulo de pose?
- [ ] Soltar o Ctrl parada: levanta liso e fica parada sem tranco? Andando: sai andando?
- [ ] 1ª pessoa: a câmera na altura certa no joelho e andando agachada?
- [ ] A mulher e o tatuado. No log: `shown walking crouched`, `stopping crouched`, `crouching`.
- [ ] Se piorar: `westplay.exe/.dll.antes-agachar-novo`; cenas `*_animad*.antes-agachar-novo.blend` (Downloads).

## 34. Padrão: sem pulo parado — novo (app, plugin e mod, 22:10)

Decisão do dono: "o padrão é não ter pulo parado, porque não tá ficando bom". Com a mulher ou o tatuado **parados**,
o Espaço não faz nada (log: "no jump standing still"). **Andando ou correndo**, o pulo correndo continua. A animação
do pulo parado saiu do mod (uma pessoa a menos).

- [ ] Parada: Espaço não pula (nem a física, nem a animação).
- [ ] Andando e correndo: Espaço pula como antes.
- [ ] Se quiser o pulo parado de volta: `westplay.dll.antes-sem-pulo-parado` e `westplay.exe.antes-sem-pulo-parado`.

## 33. Fim do pulo sem o "pulinho" — novo (plugin e animação, 22:00)

`TRANSICOES.md` 7.14: o pulo dava a volta no último quadro (abria os braços) e o parado entrava noutra pose. Agora o
pulo nunca passa do fim, termina na pose do parado, e o parado começa do quadro 1.

- [ ] Pulo parado: ao terminar, ela passa para o parado **sem pulinho e sem abrir os braços**?
- [ ] Pulando e saindo andando logo após pousar: continua normal?
- [ ] A mulher e o tatuado.
- [ ] Se piorar: `westplay.dll.antes-fim-pulo`; cenas `*_animad*.antes-emenda.blend` (Downloads).

## 32. Pulo em 3ª pessoa: a câmera não sobe junto — novo (só o plugin, 21:45)

A gravação mostrou que a câmera de 3ª pessoa subia junto com o pulo, então ela não subia na tela (`TRANSICOES.md`
7.13). Agora a câmera fica na altura do chão enquanto ela está no ar.

- [ ] 3ª pessoa, pulo parado: ela **sobe na tela** (a câmera parada) e desce?
- [ ] O encolher das pernas agora parece no ar, não um agachar no chão?
- [ ] Pulo correndo também (a câmera acompanha para a frente, mas não para cima).
- [ ] 1ª pessoa: a vista sobe e desce com o pulo, como antes.
- [ ] No fim do pulo, ainda aparece ela "dobrada" (agachada e de pé ao mesmo tempo)?
- [ ] Se piorar: `westplay.dll.antes-camera-pulo` (no `%LOCALAPPDATA%\WestPlay` e nos jogos).

## 31. Pulo parado: o "Jump" (1) cortado — novo (plugin e animação, 21:30)

O dono achou o "Jumping" cortado "mais ou menos" e baixou o `Novas animacoes\Jump (1).fbx` (um pulo de verdade:
dobra os joelhos e encolhe as pernas no ar). Cortado nos quadros 15–64: começa já no fundo do agachamento, sai do
chão 0,3 s depois do Espaço, fica 0,63 s no ar (a física fica 0,6) e termina de pé. Mulher e tatuado (reaproveitado
da mulher). Cenas de antes: `*_animad*.antes-jump1.blend` (Downloads).

- [ ] Espaço parado: ela agacha rapidinho e sai do chão junto com o corpo?
- [ ] No ar encolhe as pernas e pousa junto com o corpo (sem pulo de novo depois)?
- [ ] O começo (de pé → agachada) não dá um tranco feio?
- [ ] A mulher e o tatuado.

## 30. Pulo parado cortado (começa já no impulso) — novo (plugin e animação, 21:15)

Dono: no pulo parado ela subia, descia os braços e "pulava de novo" levantando as mãos. O "Jumping" foi cortado no
Blender nos quadros 24–55 (`tools/personagem/cortar_animacao.py`): sem a preparação lenta, ele começa já no
agachadinho do impulso, como o pulo correndo. A física sai 0,13 s depois do Espaço (quadro 5), pousa no quadro 19 e
ela termina de pé, de braços baixos (quadro 32). Não há segundo levantar de braços na animação. Cenas de antes:
`*_animad*.antes-corte-pulo.blend` (Downloads).

- [ ] Espaço parado: ela pula na hora, os braços sobem uma vez só, junto com o corpo?
- [ ] Ao pousar, baixa os braços e fica parada (sem levantar de novo)?
- [ ] Se ainda levantar os braços depois de pousar: cortar também o fim (me avisar).
- [ ] A mulher e o tatuado.

## 29. Pulo parado e parar: animação mandada em pedaços — novo (só o plugin, 21:05)

Hipótese (`TRANSICOES.md` 7.12): o jogo não aceita de uma vez um avanço longo da animação. O pulo parado começava do
quadro 1 em vez do 15 (o corpo subia duro, e o pulo vinha depois), e a transição para o parado não chegava ao
pedaço certo (o passinho). Agora todo avanço longo vai em pedaços de 1/30 s.

- [ ] Pulo parado: ao apertar Espaço, ela já agacha e sobe **junto** com o corpo (sem subir dura antes)?
- [ ] Parar andando: sem o passinho para frente?
- [ ] Pulo correndo, agachar e celular continuam como antes?
- [ ] Se piorar: `westplay.dll.antes-passos` (no `%LOCALAPPDATA%\WestPlay` e nos jogos).

## 28. Onde o jogo guarda o tempo da animação (só log) — plugin novo, 19:58

Resultado do 27 (dono): "quando ela para ainda dá um passinho para frente"; o pulo parado ainda fora de sincronia.
Hipótese em `TRANSICOES.md` 7.9: o jogo começa cada animação num ponto próprio, e o plugin acha que é no 0.

- [ ] Abrir o jogo de novo (o plugin novo só entra assim), descer do caminhão e ficar 2 s parado. Só isso.
- [ ] Me avisar: as linhas `probe:` do `plugin.log` dizem onde está o tempo e de onde começou.

## 27. C' de `TRANSICOES.md` 7.8: parar mais cedo — novo (só o plugin, 19:50)

A medição mostrou que a cápsula para em 1 quadro, mas o personagem só contava como parado 0,15 s depois (andando
no lugar nesse tempo). Agora conta depois de **0,05 s** (`STILL_AFTER`): a transição para o parado começa quase
junto com o corpo.

- [ ] Andando, solte o W: ela para sem dar passo no lugar (sem escorregar)?
- [ ] **Não voltou a piscar** ao parar (andar ↔ parado trocando várias vezes)? Se piscar, é este número.
- [ ] Andar em curvas e soltar/apertar o W rápido: nada pisca nem trava.
- [ ] No log (`measure: let go`): "not moving at" perto de 0,05 s (antes 0,15–0,17).
- [ ] Se piorar: `westplay.dll.antes-parada-rapida` (no `%LOCALAPPDATA%\WestPlay` e nos jogos).

## 26. Medição B de `TRANSICOES.md` 7.7 (só log, nada muda no jogo) — plugin novo, 19:39 — FEITO (só a mulher; resultado em `TRANSICOES.md` 7.8)

O plugin passou a escrever no `Documents\WestPlay\logs\plugin.log` (procure por `measure:`):
- a cada vez que um W/S/A/D desce ou sobe: a velocidade da cápsula **quadro a quadro** por 1,5 s, com o resumo
  (`set off`: quando passou de 0,3 m/s e chegou a 90% da velocidade; `let go`: quando caiu abaixo de 0,3 m/s e
  quando o personagem deixou de contar como andando);
- a cada 10 s, a pé: quanto tempo leva posicionar as pessoas por quadro (média e pior) e quantas são.

Roteiro (uns 3 minutos, a pé, com a mulher e depois com o tatuado):
- [ ] Parado 20 s (o custo com o personagem parado).
- [ ] Andar reto 3 s e soltar o W, umas 5 vezes; depois correr (Shift+W) e soltar, umas 5 vezes.
- [ ] Andar e virar (W+A, W+D), e andar para trás (S) um pouco.
- [ ] Me avisar: eu leio o log e passo os números para o `TRANSICOES.md`.

## 25. Andar → parado sem tranco (etapa 2 de `TRANSICOES.md`) — 2ª versão (app, plugin e mod novos, 19:25)

1ª versão (19:15), testada pelo dono: **pior**, "faz duas, três animações já parado, como se escorregasse". O andar
continuava dando passos durante a transição (até 0,26 s esperando o próximo quarto + 0,5 s da transição), com o
corpo já parado. 2ª versão: uma animação só (`settle`, 8 pedaços de 0,3 s). Cada pedaço parte da pose do andar
**congelada** num oitavo do passo e fecha os pés até o primeiro quadro do parado, **sem nenhum passo a mais**.
Soltando o W andando, toca na hora o pedaço mais perto de onde o andar estava (a diferença é de menos de 0,06 s de
movimento) e depois vem o parado do quadro 1. Correndo, continua o "parar" de antes.

- [ ] Andando, solte o W em vários momentos: ela para em ~0,3 s, sem passos no lugar e sem escorregar?
- [ ] Os braços e as pernas não pulam de pose, nem no começo nem quando o parado começa?
- [ ] Solte o W e aperte de novo logo: volta a andar sem travar nem piscar?
- [ ] Os dois (mulher e tatuado), em 3ª e 1ª pessoa; com o celular aberto continua como antes; descer e subir do
      caminhão.
- [ ] No log do plugin: `shown settling` e depois `shown standing`.
- [ ] Se piorar: `westplay.exe.antes-transicao` e `westplay.dll.antes-transicao` (no `%LOCALAPPDATA%\WestPlay` e nos
      jogos) voltam para antes das duas versões.

## 24. Jogo pesado na cabine — novo (app novo e config dos jogos, 18:59)

Medido às 18:45 (ETS2): com a tela do WestPlay à vista (na cabine) o jogo caía de 60 para 38–42 fps, a placa
(RTX 2050) a 100%, no limite de 45 W e a 87 °C (baixando o clock sozinha). Mudado:
- **No jogo** (ETS2 e ATS, `config.cfg`): escala 125% → **100%**; espelhos até **60 m** (eram 120) e sem a luz
  completa (`r_deferred_mirrors 0`). Cópia: `config.cfg.antes-desempenho` na pasta de cada jogo.
- **No WestPlay**: fora da cabine (3ª pessoa, a pé, menu do jogo), depois de 1 s, a tela não é mais enviada ao jogo e
  o mapa e as animações dela ficam parados; voltando à cabine, voltam na hora. Na cabine nada muda (o jogo desenha a
  tela o tempo todo ali).

- [ ] Na cabine, 1ª pessoa, dirigindo: mais fps que antes (antes ~40)? Os espelhos ainda servem (60 m)?
- [ ] O jogo ficou feio demais com a escala 100%? (dá pra voltar só ela, `r_scale_x/y`)
- [ ] Saindo da cabine e voltando: a tela volta na hora, com o mapa no lugar certo (não uma imagem velha)?
- [ ] No log do app (`Documents\WestPlay\logs\app.log`): fora da cabine, "screen: out of view, held" e "0 frames a
      second sent"; de volta, "screen: in view".
- [ ] Se piorar: o app em `%LOCALAPPDATA%\WestPlay` (`westplay.exe.antes-desempenho`, `ui.antes-desempenho`); os
      gráficos: `config.cfg.antes-desempenho` → `config.cfg` (com o jogo fechado).

## 23. O tatuado no lugar do homem — novo (app, plugin e mod novos, 18:35)

O primeiro homem saiu; o **tatuado** (`wt`, personagem 4) é o "Homem 1" no app, com o retrato novo. O rig é o do
Mixamo que o dono fez (41 ossos), na altura do padrão (osso da cabeça a 1,52 m). As animações são reaproveitadas:
andar, correr e parado do primeiro homem (os dedos levemente fechados), e da mulher o parar, os dois pulos, o
agachar e as duas do celular (o celular na mão dele, o corpo sem cabeça na 1ª pessoa). Tudo passou no conferidor.

- [ ] No app, Personagem: o cartão "Homem 1" mostra o tatuado? Escolhido, é ele quem desce do caminhão?
- [ ] Parado, andando, correndo: os pés no chão, sem escorregar, os passos no tempo do som?
- [ ] Parar, pular parado, pular andando/correndo, agachar (Ctrl): como os da mulher, sem atravessar o chão?
- [ ] Celular (Alt+4) parado e andando: na mão dele, sem a mão atravessar a tela?
- [ ] 1ª pessoa: o corpo sem a cabeça (o cabelo e os óculos não aparecem na frente da câmera)?
- [ ] Alguma animação parece "de mulher" demais nele (o parar, o agachar, o celular)? Dá pra trocar por uma do
      Mixamo de homem.
- [ ] Se piorar: em `%LOCALAPPDATA%\WestPlay`, `westplay.exe.antes-tatuado`, `westplay.dll.antes-tatuado` e
      `ui.antes-tatuado`; nos jogos, `westplay.dll.antes-tatuado` (com eles, o primeiro homem volta: os arquivos
      dele continuam na pasta `personagem`).

## 22. Pulo parado novo: "Jumping" — novo (plugin e mod novos, 18:00)

O pulo parado da mulher agora é o "Jumping" (de `Novos pulos parado`): um pulo reto, de braços pra cima, sem o
agachamento fundo depois. Pés fora do chão nos quadros 29 a 41; o Espaço começa no quadro 15 (ela sai do chão
0,43 s depois); com o pé no chão em cada quadro, como o outro.

- [ ] Parado, Espaço: ela dobra os joelhos, sobe junto com o cilindro, desce e pousa junto? Sem tranco no começo?
- [ ] Demora demais entre o Espaço e sair do chão? (dá pra começar mais adiante: o `from` no perfil)
- [ ] Andando ou correndo, o pulo continua o de correr (não mudou).
- [ ] Se piorar: `westplay.dll.antes-jumping` (no `%LOCALAPPDATA%\WestPlay` e nos jogos) e a cena
      `mulher_animada.antes-jumping.blend` (pasta da mulher em Downloads); as animações de antes em
      `%TEMP%\…\scratchpad\antes-jumping\anim`.

## 21. Padrão do personagem: pulos com o pé no chão, perfil único — novo (app, plugin e mod novos, 17:50)

Os dois pulos da mulher foram refeitos com o pé mais baixo no chão em cada quadro (`tools/personagem/pe_no_chao.py`):
no alto do pulo parado ela encolhe as pernas sem subir os pés a 0,85 m ("escalando"), e no pulo correndo a perna
do pouso não entra mais 13 cm no chão. O plugin agora tem um **perfil** por pessoa (os mesmos tempos de antes), e o
app refaz o mod sozinho quando os arquivos do personagem mudam (antes precisava reiniciar o app).
Guia para incluir personagens: `docs/personagem/INCLUIR_PERSONAGEM.md`.

- [ ] Mulher, pulo **parado**: agacha, sai do chão junto com o cilindro, encolhe as pernas lá em cima e pousa
      junto (log: "landed after" ~0,6 s)? Os pés não atravessam o chão ao sair?
- [ ] Pulo **andando** e **correndo**: pousa sem a perna entrar no chão e continua andando/correndo?
- [ ] O resto igual a antes (andar, correr, parar, agachar, celular, homem): nada mudou de tempo.
- [ ] Se piorar: em `%LOCALAPPDATA%\WestPlay`, `westplay.exe.antes-padrao`, `westplay.dll.antes-padrao` e
      `ui.antes-padrao`; nos jogos, `westplay.dll.antes-padrao`. As animações de antes: cena
      `mulher_animada.antes-pe-no-chao.blend` (pasta da mulher em Downloads).

## 20. Celular encaixado na mão — novo (só os modelos com celular, 00:29; o mod se refaz com o jogo fechado)

Na foto do dono (00:2x) o celular atravessava a mão: metade dentro da palma (a pele aparecia por cima da tela,
em 1ª pessoa) e a ponta pra trás, no pulso. Agora ele fica **apoiado na palma**, a tela virada pros olhos dela,
os dedos por baixo (andando, as pontas abraçam a borda). Conferido em Blender nos quadros 25/150/300/450 da
"Texting" e 10/50/80 da "Texting And Walking".

- [ ] 1ª pessoa, celular aberto, olhando pra baixo: a tela inteira à vista, sem a mão por cima dela?
- [ ] 3ª pessoa: o celular na mão, na frente do peito, sem atravessar os dedos?
- [ ] Se piorar: os modelos de antes em `%TEMP%\…\scratchpad\antes-mao` (wm_phone/wm_phbody .pim/.pit) e a
      cena `mulher_celular.antes-mao.blend`, na pasta da mulher em Downloads.

## 19. Pulo: pouso falso no topo corrigido — novo (só o plugin, 00:23; reiniciar o jogo)

No teste das 00:16 o log dizia "pousou" 0,32 s depois de sair do chão: era o **topo** do pulo (a velocidade passa
por zero), e a animação ia direto pro pouso (e, andando/correndo, era cortada) com o cilindro ainda no alto. Agora
o pouso só conta depois de ver o cilindro descendo.

- [ ] Parado: ela agacha, sai do chão junto com o cilindro e pousa junto (no log, "landed after" ~0,6 s)?
- [ ] Andando e correndo: pula, pousa junto e continua andando/correndo, como estava antes?
- [ ] Se piorar: `westplay.dll.antes-pouso` (em `%LOCALAPPDATA%\WestPlay` e nos dois jogos).

## 18. Parar suave e celular na mão (etapas 2 e 3) — novo (app, plugin e mod novos, 00:16)

**Parar** (mulher): ao parar de andar ou correr, toca só o fim da "Female Stop Walking" (do último pé no chão até
ficar parada, ~0,5 s): sem os três passos no lugar, que escorregariam. Andar de novo corta.
**Celular** (mulher): o modelo de celular baixado, diminuído pra 14,7 cm e com a tela trocada (os ícones do iOS
saíram: uma tela escura azulada e o corpo grafite), preso ao osso da mão direita numa versão da mulher "com
celular" (e a sem cabeça, pra 1ª pessoa), usada só nas animações de celular.

- [ ] **Parar**: andando, solte o W: ela acomoda e fica parada, sem piscar e sem passos no lugar?
- [ ] **Celular parada**: Alt+4 com ela parada. Ela **leva o celular ao peito** (~1 s) e fica digitando? O
      celular está **na mão**, do tamanho certo, a tela virada pra ela? Depois de ~18 s ela continua digitando
      (não pega o celular de novo)?
- [ ] **Celular andando**: com o celular aberto, ande: ela anda digitando ("Texting And Walking")? Correndo, volta
      pra corrida normal.
- [ ] Fechando o celular (Alt+4), ela volta ao normal (o celular some da mão).
- [ ] 1ª pessoa: com o celular aberto, olhando pra baixo, aparecem as mãos com o celular?
- [ ] Se piorar: em `%LOCALAPPDATA%\WestPlay`, `westplay.exe.antes-celular` e `westplay.dll.antes-celular`; nos
      jogos, `westplay.dll.antes-celular`.

## O que olhar se der errado

- Log do plugin: `Documents\WestPlay\logs\plugin.log` (linhas que começam com `character:`). Ele diz a altura dos
  pés ("feet … m under the eyes"), o pulo ("jump"), o personagem criado e por que não desceu.
- Mande print ou o trecho do log.

## Voltar atrás

- Só o plugin: na pasta `plugins` de cada jogo, `westplay.dll.antes-aviso-parede` (antes dos avisos e da câmera nas paredes), `westplay.dll.antes-subida` (antes da subida em 1ª pessoa), `westplay.dll.antes-tecla-pessoa` (antes do pulo, da tecla e do
  personagem), `westplay.dll.passo-sintetico` (antes do som gravado), `westplay.dll.terceira-7` (antes de todo o
  polimento de hoje). Renomeie para `westplay.dll` com o jogo fechado.
- **Lanterna** (app e plugin): `%LOCALAPPDATA%\WestPlay\backup-antes-lanterna` + a DLL
  `westplay.dll.antes-lanterna` nos jogos (a ponte é a mesma v30).
- **Barra de teclas** (app e plugin juntos, ponte v30): `%LOCALAPPDATA%\WestPlay\backup-antes-barra` (exe, dll,
  ui) + a DLL `westplay.dll.antes-barra` nos jogos.
- **Personagem próprio** (app e plugin juntos): em `%LOCALAPPDATA%\WestPlay`, `westplay.exe.antes-personagem`,
  `westplay.dll.antes-personagem` e a pasta `ui.antes-personagem`; nos jogos, `westplay.dll.antes-personagem`.
  Pra não usar o personagem, basta escolher outro em "Quem anda" (os arquivos dele ficam no mod sem atrapalhar).
- App e plugin juntos (a ponte mudou de versão: os dois precisam ser da mesma versão):
  `%LOCALAPPDATA%\WestPlay\backup-antes-tecla-pessoa` (westplay.exe, westplay.dll, ui) + a DLL
  `antes-tecla-pessoa` nos jogos.

## Ainda não feito (precisa do jogo aberto para investigar)

- Correr com animação de corrida de verdade (o `run_01.pma` do ETS2 não tem definição que o use).
- Personagem próprio, com editor.

## Homem 3: o de preto com chapéu (`wh`, 2026-11-14, ainda não testado no jogo)

Rig do Mixamo do dono (`pesonagem 6`, "3 Chain Fingers"), todas as animações do tatuado, como o cowboy. Olho esquerdo
pintado de novo (espelhando o direito) e a aba do chapéu sem a mancha. Cenas em `pesonagem 6/mixamo/chapeu_*.blend`.

- [ ] No app, Personagem: aparece o cartão "Homem 3" com a foto dele, e dá para escolher.
- [ ] No jogo (reinicie, o plugin mudou): ele anda, corre, para, pula correndo, agacha, anda agachado.
- [ ] Celular parado e andando: o celular na mão direita, a tela visível (sem a palma por cima).
- [ ] 1ª pessoa olhando para baixo: o corpo sem cabeça (o chapéu não aparece na frente da câmera).
- [ ] Engatar a carreta à mão e abastecer com o bico na mão.
- [ ] O chapéu acompanha a cabeça sem atravessar nada estranho; os olhos estão normais de perto.

## Homem 4: o gordinho de barba e jaqueta jeans (`wg`, 2026-11-14, ainda não testado no jogo)

Feito como o Homem 3: rig do Mixamo do dono ("3 Chain Fingers"), as animações do tatuado, o celular, o bico e o
engatar dele mesmo. Cenas em `pesonagem 5 gordinho/mixamo/gordinho_*.blend`. Ele é bem mais largo que o tatuado,
de onde vêm as animações. No primeiro teste (dono, 2026-11-14) os braços entravam na barriga. Às 10:53 do mesmo
dia todas as animações passaram pelo `bracos_abertos.py`, com os braços abertos só o necessário. Para voltar
atrás há cópias `.antes-bracos` da cena e das pastas `gordinho`.

- [ ] No app, Personagem: aparece o cartão "Homem 4" com a foto dele, e dá para escolher.
- [ ] Andar, correr, parar, pular correndo, agachar, andar agachado: os braços passam por fora da barriga, sem
      ficar abertos demais (caranguejo)?
- [ ] Parado: as mãos ficam apoiadas no quadril e nas costas, sem sumir dentro do corpo?
- [ ] Celular parado e andando, engatar e abastecer: as mãos no lugar, nada atravessando o corpo.
- [ ] 1ª pessoa olhando para baixo: o corpo sem cabeça.

## Mulher 2: a engenheira de capacete e colete (`wo`, 2026-11-20, ainda não testada no jogo)

Modelo do Tripo com os olhos consertados (estavam vesgos) e as sobrancelhas separadas. Rig do Mixamo do dono
("2 Chain Fingers", como a Madame) e todas as animações da Madame. O engatar, o abastecer e o celular são dela
mesma (celular com `up` 0,042). Textura de 4096 (as outras pessoas usam 2048), mais nítida de perto. Cenas em
`DownloadsPesonagem novospesonagem 7 obramixamoobra_*.blend`, pasta do jogo `model/westplay/obra`.

- [ ] No app, Personagem: aparece o cartão "Engenheira" com a foto dela, e dá para escolher.
- [ ] No celular do jogo, app Personagem: aparece "Mulher 2" com a foto dela, e dá para trocar.
- [ ] No jogo (reinicie, o plugin mudou): ela anda, corre, para, pula correndo, agacha, anda agachada.
- [ ] De perto: os olhos olham reto (não vesga) e são duas sobrancelhas separadas.
- [ ] Celular parada e andando: o celular na mão direita, a tela visível (sem os dedos atravessando).
- [ ] 1ª pessoa olhando para baixo: o corpo sem cabeça (o capacete não aparece na frente da câmera).
- [ ] Engatar a carreta à mão e abastecer com o bico na mão.
- [ ] O capacete e o cabelo acompanham a cabeça sem nada estranho.
- [ ] Se der problema: escolha outra pessoa em "Quem anda". Para tirá-la de vez, apague a pasta
      `%LOCALAPPDATA%WestPlaypersonagemmodelwestplayobra` e volte o app e o plugin com os arquivos
      `.antes-engenheira` (em `%LOCALAPPDATA%MaxDevMod` e na pasta `plugins` de cada jogo).

## Cilindro mais fino (19/11, só o plugin: **reinicie o jogo**)

Pedido do dono: "ele barra em muita coisa; entre o caminhão e um objeto, num vão fino, fica engarranchando".

O jogo faz o boneco andar dentro de uma cápsula de **0,6 m de raio** (1,2 m de largura). Agora, ao descer, o plugin
troca essa cápsula por uma de **0,3 m de raio** (0,6 m de largura, mais ou menos os ombros de uma pessoa), feita
pela própria função do jogo. A parte reta ficou mais comprida (0,9 → 1,5 m), então os pés e a cabeça continuam na
mesma altura. A forma que bate no caminhão (sem dano) também ficou fina. DLL antiga: `westplay.dll.antes-cilindro`.

- [ ] Reinicie o jogo e desça. No plugin.log: `character: the capsule thinner: radius 0.60 -> 0.30 m`.
- [ ] Passa entre o caminhão e um objeto (poste, bomba, outro caminhão) onde antes enganchava?
- [ ] Os pés continuam no chão (nem afundado, nem flutuando)? Subir degraus e meio-fio continua igual?
- [ ] Encostar no caminhão: ele ainda bate e **não** dá dano?
- [ ] Voltar para o caminhão e descer de novo: tudo normal (sem travar o jogo)?
- [ ] Ficou fino demais (passa por dentro de coisas, entra na parede)? Ou ainda engancha? Dá para ajustar o número.

## Câmera da 3ª pessoa que não entra nas coisas (19/11, só o plugin: **reinicie o jogo**)

Pedido do dono: "quando a câmera encostar num objeto, dá zoom no personagem; ao descer com algo perto, ela fica dentro
das coisas". Em 05/11 isso fechou o jogo duas vezes e foi tirado (seção 9). Agora usa o caminho dos sensores de ré:
o raio sai **de dentro de uma chamada do próprio jogo**, só num mundo já conferido (o chão achado sob o caminhão).
Ele vai do peito do personagem até onde a câmera quer ficar e acerta o mundo, o trânsito, as carretas e o seu
caminhão. Batendo, a câmera fica 0,3 m antes do obstáculo, no mínimo a 0,6 m do peito. Ela chega perto **na hora** e
volta **devagar** (3 m/s). Na 3ª pessoa, ela começa perto do personagem e vai se afastando.

Trava: o `rays.txt` (Documentos\WestPlay\ets2) passa a dizer "testing" quando a câmera lança os primeiros raios, e
"ok" depois de 3000 (cerca de 1 minuto a pé em 3ª pessoa). Se o jogo fechar 3 vezes seguidas testando, os raios
desligam sozinhos e a câmera volta a ser como antes. DLL antiga: `westplay.dll.antes-camera-3a`.

- [ ] Reinicie o jogo, desça e aperte V (3ª pessoa). O jogo **não fecha**? Se fechar, me mande o `plugin.log`.
- [ ] No plugin.log: `ray: the camera's rays through the game's physics (guard says testing)`. Depois de 1 minuto em
      3ª pessoa: `3000 camera rays cast without trouble: the guard says ok`.
- [ ] Ao lado do caminhão, com a câmera virada para ele: ela chega perto do personagem e **não entra** no caminhão?
- [ ] Encostado numa parede, num prédio ou numa bomba: mesma coisa?
- [ ] Saindo de perto: a câmera volta para trás devagar, sem tranco?
- [ ] Em campo aberto, a câmera fica na distância de antes (4,8 m)?
- [ ] Pulando, agachando, voltando para o caminhão: tudo normal?

## Bater nos carros do trânsito (19/11, só o plugin: **reinicie o jogo**)

Teste do dono: "os carros do jogo não têm física; meu personagem entra dentro deles". Para não dar dano no
caminhão, a cápsula fica na camada 9, que não encontra o trânsito (camada 4). Agora há uma **terceira forma, na
camada 22**: pela tabela do jogo ela bate no trânsito, mas **não** no seu caminhão (6, 7) nem na carreta (8).

- [ ] No plugin.log, ao descer: `character: bumping into the traffic (a shape on layer 22)`.
- [ ] Andando contra um carro do trânsito (parado no sinal ou estacionado): o personagem **bate e para**, sem entrar?
- [ ] O carro reage de algum jeito estranho (pula, voa, buzina)? Anote.
- [ ] Encostar no **seu caminhão** e na carreta: continua batendo **sem dano**?

## Atropelado: piscada e de volta ao lado do caminhão (19/11, 22h; vai instalado junto com o volante)

Pedido do dono: "na frente do carro, ele vai me levando até eu sair; se for atropelado, uma piscada na tela, um
carregamento, e o personagem volta para o lado do caminhão". Agora:
- **Detecção:** o personagem levado a **mais de 5 m/s por 0,2 s**, no chão (correndo, ele chega a 2,6 m/s; pulos e
  quedas não contam), **ou** se mexendo a mais de 1,5 m/s **sem nenhuma tecla de andar apertada** por 0,5 s (carro
  devagar empurrando). 1º teste do dono (19/11, 23h): não funcionou porque ainda não estava instalado (a DLL era a das
  21:54); vai junto com a instalação do volante. No plugin.log: `character: run over (carried at X m/s): back by the truck`.
- **Piscada:** a tela inteira escurece em 0,25 s, fica preta 0,55 s e clareia em 0,4 s (desenhada por cima de tudo).
- **No escuro:** a caminhada acaba e começa de novo, **já no chão ao lado da porta do motorista** (sem a animação de
  descer). Se não der para recomeçar (caminhão andando, freio de mão solto), o log diz por quê.

- [ ] Fique na frente de um carro do trânsito: a tela pisca preta e você aparece ao lado do caminhão?
- [ ] Correndo e pulando normal: **nada** acontece (sem piscadas à toa)?
- [ ] Depois de voltar: dá para andar, entrar no caminhão (F8 na porta) e descer de novo normalmente?
- [ ] O carro que atropelou faz algo estranho? Anote.

## Ícone das teclas no lugar da barra de baixo (22/12, só o plugin: **reinicie o jogo**)

Pedido do dono: a barra de baixo ficou grande demais e cobria os medidores de freio. Agora há um **ícone de teclado na
lateral direita, no meio da altura**, com a tecla embaixo. A tecla abre a lista grande (marca MAXDEV MOD em cima), que
fecha com a mesma tecla ou sozinha em 8 s. O que só dá para fazer ali na hora (engatar, abastecer, trocar de banco,
mexer no rádio…) aparece sozinho ao lado do ícone (`Action::of_the_moment`). Pintura em `hud.rs`, regra em `hints`.

O padrão, para quem instala pela primeira vez, passou a ser **embaixo, no meio** (dono, 22/12), onde ficava a barra.

- [ ] O ícone aparece e não atrapalha a direção?
- [ ] A tecla abre e fecha a lista? Sem mexer, ela fecha sozinha?
- [ ] Perto da carreta, "Engatar" aparece sozinho ao lado do ícone?
- [ ] Com o celular na mão, o ícone e a lista ficam ao lado dele, sem cobrir?
- [ ] Nos menus do jogo e no Esc, tudo some?
- [ ] Launcher, Controles, "Ícone e lista de teclas": mudar lugar, tamanho e mostrar/esconder vale na hora no jogo?

## Saída suave e guardar o celular, no Tatuado (2026-12-22)

- [ ] Parado, andar: ele dá o 1º passo, sem troca seca. Parado, correr: igual.
- [ ] Um toque rápido na tecla: o pé vai e volta.
- [ ] Parar e andar de novo antes de terminar a parada.
- [ ] Guardar o celular parado e andando: a mão vai ao bolso e o aparelho some lá.
- [ ] Guardar o celular e sair andando logo em seguida.
- [ ] Digitando mais de 20 s: o celular não abaixa sozinho.

## Lanterna rosa no asfalto (2026-12-22)

O SnowyMoon grava códigos (30, 0,07, 10) na camada de brilho do jogo (RT1) no asfalto; a lanterna os lia como metal rosa.
Acima de 1 não é brilho: agora conta como chão fosco (`flashlight_mode.rs`, com teste).

- [x] Lanterna no asfalto: sem rosa (dono, 2026-12-22).

## Pegar o celular (Tatuado, 2026-12-23)

- [ ] Parado: a mão vai ao bolso e sobe com o celular, sem corte.
- [ ] Andando devagar: o mesmo, sem os pés pularem.
- [ ] Fechar o celular no meio do gesto, e abrir de novo no meio do guardar: a mão volta, sem corte.
- [ ] Parar ou sair andando no meio do gesto.
- [ ] Correr com o celular aberto e parar: ele pega o celular ao parar.

## Sair, guardar e pegar o celular nos outros seis (2026-12-23)

Em cada um (Mulher, Obra, Cowboy, Homem de Chapéu, Gordinho, MaxDevMod):

- [ ] Sair andando e correndo do parado: sem deslizar com os pés juntos.
- [ ] Pegar e guardar o celular parado: sem corte.
- [ ] Pegar e guardar andando: sem corte, sem os pés pularem.

## A roleta de gestos (2026-12-24, os sete personagens)

- [ ] Segurar G a pé: a roleta aparece ao lado, sem cobrir o personagem, e a câmera para.
- [ ] Mover o mouse e soltar: faz o gesto escolhido, sem corte ao começar e ao acabar. Os oito.
- [ ] Soltar no meio e Esc: cancela, sem abrir o menu do jogo.
- [ ] Toque rápido no G: repete o último; durante um gesto, encerra.
- [ ] Rendido, mãos na cabeça, continência e encostar: ficam até andar; os braços baixam antes do primeiro passo.
- [ ] Encostar de costas para uma parede: a distância do pé e das costas.
- [ ] Em primeira pessoa: vai para a terceira e volta.
- [ ] G não abre a garagem a pé (com o Tatuado e com outro personagem), e abre no caminhão.
- [ ] Trocar a tecla da roleta no Launcher (Controles > Modo Personagem): a nova abre a roleta, a barra de dicas mostra ela, e o G não faz nada a pé.

## Os gestos andando (2026-12-24, os sete personagens; TRANSICOES.md §22)

- [ ] Joinha: o polegar mais curto e curvado.
- [ ] Andando, segurar G e escolher: levanta o braço sem parar de andar. Os sete (o encostar espera parar).
- [ ] Continência, rendido e mãos na cabeça: parar segurando o gesto e sair andando com ele, várias vezes.
- [ ] Acenar, joinha, vem cá e palma andando: acabam sozinhos e o passo segue.
- [ ] Toque no G andando: baixa os braços e segue andando.
- [ ] Shift no meio: baixa os braços e corre. Escolher um gesto correndo: passa a andar e faz.
- [ ] Soltar o W com o braço subindo: termina o passo e para, sem deslizar.
- [ ] Nenhuma travada na imagem ao começar um gesto andando.

## Manivela e gestos nos outros seis (2026-12-24)

Madame, Fazendeiro, Pistoleiro (o de chapéu preto), Gordinho, Engenheira e MaxDevMod.

- [ ] Cada um gira a manivela da carreta com as mãos no cabo.
- [ ] Gordinho: o braço na barriga quando o cabo passa perto incomoda?
- [ ] Cada um faz os oito gestos, sem corte ao começar e ao acabar.
- [ ] Fazendeiro e Pistoleiro: continência e mãos na cabeça sem a mão atravessar a aba.
- [ ] Madame e Engenheira: gestos andando, sem o pé escorregar.

## Manivela em primeira pessoa (2026-12-24)

Dono: "a câmera fica para um lado, a animação fica torta". Em primeira pessoa o corpo seguia a câmera e não era levado à manivela da carreta.
Agora ele é, como na terceira: a pessoa anda até lá, a vista vira para as mãos (0,6 s) e depois olha até ~50° para cada lado.

- [ ] Descer e subir os pés em primeira pessoa: as mãos ficam no cabo da manivela a volta inteira.
- [ ] A vista não entra no pescoço nem no peito quando o corpo vai para a frente, e o balanço não incomoda.
- [ ] Trocar de vista (V) girando: as mãos seguem no cabo nas duas.
- [ ] Ao terminar, a vista volta sem pulo e dá para andar.
- [ ] Em terceira pessoa, tudo como antes.

## Personagem base de teste ("Novo (teste)", `wb`, 25/12/2026)

- [ ] Aparece no Launcher, no aplicativo e no celular do jogo, e desce do caminhão com ele.
- [ ] Parado, andando, correndo e agachando: roupa, cabelo e barba sem falha; os pés no chão.
- [ ] Primeira pessoa: olhando para baixo vê o corpo e o pescoço fechado, nunca o chão pela gola.
- [ ] Celular na mão, bico da bomba, manivela da carreta e a roda de gestos.
- [ ] FPS com ele perto da câmera, comparado com o MaxDevMod (30.018 triângulos contra 13.647).
- [ ] Modelo do dono: braços no alto, correndo e agachado, a camisa não rasga nem estica debaixo do braço.
- [ ] Parado e andando, mãos para cima e atrás da cabeça: o ombro não afunda, sem morrinho na axila, dedão aberto para o lado; costas das mangas sem mancha azul.
- [ ] Braços cruzados e as mãos na manivela do pé da carreta.
- [ ] À noite e na chuva: a pele e o cabelo não brilham.
- [ ] Personalizar, com o jogo aberto e a pé: cada peça muda na hora, em primeira e em terceira pessoa, sem sumir nem ficar preta.
- [ ] Chapéu esconde o cabelo e, sem ele, o cabelo volta; relógio só sem a camisa; descalço, os pés no chão.
- [ ] No Convoy, o amigo vê a mesma roupa, e a troca também.
- [ ] FPS com o modelo de todas as peças (131 mil triângulos no arquivo; só as vestidas são desenhadas).
- [ ] Cada peça nova: bonés, chapéu de aba larga, óculos, camisas, calção, botinas, chinelo, relógio de aço e correntes; e cada cor, na pele também.
- [ ] Tatuagem "Estradeiro" (peito, antebraços, mãos e pernas) nos três tons de pele, e no multijogador.
- [ ] De tênis, não aparece vão entre a perna e o tênis; tênis e chinelo nas três cores.
- [ ] Andando de chinelo, o pé não atravessa; andando de botina e calça, a barra cobre o cano.
- [ ] Palma da mão clara nas três peles; indicadores fechados; mão direita reta parado e andando.

## 51. Câmera fora do caminhão ao entrar — novo (instalação 57, 26/12/2026)

O plugin apertava a tecla 1 uma vez só ao sentar; se o jogo perdesse o toque, a tela ficava na câmera parada do lado de fora. Agora ele confere e aperta de novo.

No log de um amigo (28/12/2026) nem assim bastou: cinco toques e mais de 2 s vendo o caminhão por fora. Desde 29/12/2026 a câmera espera no banco, com a tela escura (até 6 s), e só vai para fora quando a da cabine já aparece.

- [ ] Entrar no caminhão várias vezes, pelas duas portas: a tela sempre termina dentro da cabine, sem precisar apertar 1.
- [ ] Câmera interna em outra tecla nos controles do jogo (`cam1`, 29/12/2026): descer e entrar volta para dentro; o `plugin.log` diz em qual tecla ela está.
- [ ] Em PC mais lento: a tela fica escura um pouco mais e abre já na cabine, nunca do lado de fora. O `plugin.log` diz "the cab's camera drawn after … ms".
- [ ] Depois de entrar, descer de novo (F8) funciona de primeira.
- [ ] Se falhar, o `plugin.log` mostra "still outside the cab".

## 52. Fechar o jogo a pé — novo (27/12/2026, ainda não instalado)

- [ ] Fechar o jogo com o personagem a pé: fecha sem erro, e o `plugin.log` termina com "shutdown".
- [ ] A pé, voltar ao menu do jogo e entrar de novo no perfil: nada trava, e dá para descer do caminhão outra vez.
- [ ] O mesmo no Convoy, com um amigo a pé por perto.
- [ ] Fechar sentado no caminhão continua normal.

## 53. Sentar na cadeira (G) — novo (27/12/2026, ainda não instalado)

- [ ] Segurar G e escolher "Sentar": a cadeira aparece atrás, o personagem senta e fica sentado.
- [ ] Toque no G ou tecla de andar: levanta e a cadeira some.
- [ ] Nos sete personagens e no de Personalizar: não afunda no assento, os pés ficam no chão.
- [ ] Sentado, V para primeira pessoa: a vista fica na altura de quem está sentado e o corpo não gira com o mouse.
- [ ] Sentado, entrar no caminhão ou fechar o jogo: a cadeira some, sem erro.
- [ ] Os outros oito gestos continuam iguais.

## 54. Fumar, comer e beber sentado na cadeira — novo (31/12/2026)

- [ ] Sentado, abrir a mochila (I) e escolher cigarro, comida ou bebida: continua sentado, a mão sai do braço da cadeira e leva à boca.
- [ ] Acaba sozinho: a mão volta ao braço da cadeira e ele continua sentado; dá para pegar outra coisa.
- [ ] Tecla de andar ou toque no G no meio: abaixa a mão primeiro e depois levanta.
- [ ] O item e o cigarro ficam certos na mão, com fumaça e som, nos oito personagens.
- [ ] Um amigo vê a mesma coisa (na versão antiga ele só vê sentado).

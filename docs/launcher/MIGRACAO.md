# Plano de migração: ficar só com o MaxDevMod Launcher

Data: 30/11/2026 · Base lida: `westplay-base` na branch `launcher/prototipo` (Launcher 0.3.0, não commitado, por cima
da reorganização 3.0, commit `d31958a`) e o worktree `..\wp-sonda` (Mapa Vivo, branch `gps/mapa-vivo-sonda`).
Este documento é só um plano. Nada foi mudado, compilado ou instalado para escrevê-lo.

## Andamento

| Etapa | Situação |
|---|---|
| Desinstalar no Launcher | **Feito em 30/11/2026**, esperando seu teste (`docs/launcher/TESTES.md`). Apaga tudo: plugin dos dois jogos, mod, linha do mod nos perfis, console/modo desenvolvedor do jogo, contas, mapas, configurações, pastas e o programa |
| 1. Base única | **Começada em 30/11/2026**: o Mapa Vivo do `wp-sonda` foi trazido para `westplay-base` (sem conflitos, nada commitado). Falta instalar (`launcher\tools\etapa.ps1 -Etapa 1 -Acao instalar`, com o jogo fechado) e você testar |
| Regra (dono, 01/12/2026) | O Mapa Vivo e as próximas mudanças são feitos em `westplay-base` (a base do Launcher), **não** no `wp-sonda`. Instalar sempre com `launcher\tools\etapa.ps1` (faz backup). Em 01/12 às 00:09 a Etapa 1 foi reinstalada com o mapa da outra aba (versão das 23:55) |
| 2. Motor numa peça separada | **Feito na noite de 01/12/2026**: `crates/motor` (crate `maxdev-motor`); o app antigo usa a peça e foi testado ligando o motor (log igual ao de antes) |
| 3. Telas no Launcher | **Feito**: Tela do caminhão (ao vivo, ligar/desligar na cabine, divisão, resolução, faixa, tela sempre ligada, placa de vídeo, QR codes), Mapas (todos os perfis, montar de novo), Personagem (pessoa, mouse, nota fiscal, engate, abastecimento, frentista), Instalação → No jogo (instalar/reinstalar com permissão). Contas, papel de parede e Controles passam a valer na hora pelo motor |
| 4. Motor dentro do Launcher | **Feito e instalado às 06:10** (`launcher\tools\etapa.ps1 -Etapa 4`): Launcher em `%LOCALAPPDATA%\Programs\MaxDevMod`, atalhos, bandeja, abrir/fechar com o jogo, mesma trava do app antigo. Testado no PC sem o jogo; falta seu teste no jogo (`docs/launcher/TESTES.md`) |
| Teste das Etapas 1 a 4 | **Feito pelo dono em 01/12/2026**: tudo funcionando igual no jogo, inclusive um mapa montado e o Mapa Vivo (faltam só polimentos) |
| 5. Programa MaxDevMod | **Começada em 01/12/2026**: o programa instalado passa a ser `MaxDevMod.exe` (`launcher\tools\etapa.ps1 -Etapa 5 -Acao instalar`; o `maxdev-launcher.exe` sai), e os avisos do motor dizem MaxDevMod. Falta: o atualizador atualizar o próprio Launcher, instalar no PC e o seu teste |
| 6. Pastas de dados | **Começada em 01/12/2026**: o Launcher copia na primeira abertura `%APPDATA%\app.westplay` → `%APPDATA%\MaxDevMod` e `%LOCALAPPDATA%\app.westplay` → `%LOCALAPPDATA%\MaxDevMod Dados` (cartão "Trazendo seus dados"; o motor liga depois), grava `migracao-feita.txt` e passa a usar as novas; as antigas ficam. Código em `launcher/src/dados.rs`. Falta instalar (`etapa.ps1 -Etapa 6`) e o seu teste (contas continuam logadas?) |
| 7. Plugin novo | **Começada em 01/12/2026** (pull request, ainda não instalada): plugin `maxdevmod.dll`, `Documents\MaxDevMod`, mods `maxdevmod*.scs`, canais `Local\MaxDevMod.*`, `Bridge.v62` (nomes em `crates/shared/src/names.rs`). Ao instalar, o `westplay.dll` de cada jogo vira `westplay.dll.antigo` (o jogo não carrega). O Launcher copia `Documents\WestPlay` → `Documents\MaxDevMod` na primeira abertura e renomeia os mods (`dados::migrar_documentos`); a antiga fica. `%LOCALAPPDATA%\WestPlay\personagem` ainda não muda. Instalar junto com a 6: `etapa.ps1 -Etapa 7 -ComPlugin`, jogo fechado. **Depois de instalar, não abra o app antigo** (ele poria o `westplay.dll` de volta) |
| 8. Instalador próprio | **Começada em 01/12/2026** (pull request): `launcher\tools\instalador.ps1` monta `MaxDevMod Launcher_<versão>_x64-setup.exe` (NSIS do Tauri, `launcher/tauri.instalador.conf.json` + `launcher/instalador/hooks.nsh`): instala em `%LOCALAPPDATA%\Programs\MaxDevMod` o `MaxDevMod.exe`, o `maxdevmod.dll` e as telas do motor (`ui`), cria os atalhos e a entrada **MaxDevMod Launcher** em Aplicativos instalados, com desinstalador (que deixa os dados). O Desinstalar do Launcher chama esse desinstalador. A conferência `instalador-launcher.yml` monta o instalador no GitHub (artefato para baixar). Falta: o seu teste do zero (seção 4) e a release assinada (só quando você pedir) |

**A ideia em uma frase:** o programa antigo (`westplay.exe`) tem duas partes, a **janela** e o **motor**. A janela
será trocada pelo Launcher. O motor é o que realmente faz as coisas funcionarem no jogo, e ele **não será refeito**:
vai ser tirado do programa antigo e colocado dentro do Launcher, do jeito que está, e só depois trocamos os nomes.

---

## 1. Quem faz o quê hoje

O **app** (`%LOCALAPPDATA%\MaxDevMod\westplay.exe`) é o programa que veio do WestPlay. O **Launcher**
(`maxdev-launcher.exe`) é o nosso. Hoje o Launcher só lê informações, mexe em algumas configurações com o app
fechado e **abre o app**: ele procura o `westplay.exe` (`deteccao::exe_do_app`) e o executa (`abrir_maxdevmod`).
Depois disso, quem trabalha é o app.

| O que é | App antigo (`westplay.exe`) | Launcher 0.3.0 |
|---|---|---|
| Janela principal | Sim (tela "companion": Tela, Mapas, Personagem, Controles, Contas, Personalizar, Suporte, Sobre) | Sim, com identidade própria |
| Ícone na bandeja do Windows (perto do relógio) | Sim ("MaxDevMod", abrir/sair) | Não |
| **Motor da tela do caminhão** (desenha a tela da cabine, o celular e o iPad, YouTube, Spotify, Apple Music, TikTok, YT Music) | **Sim, só ele** | Não |
| **Conversa com o plugin no jogo** (memória compartilhada `Local\WestPlay.Bridge.v60`, texturas da tela) | **Sim, só ele** | Não |
| Volante e celular pela rede (QR Code, HTTPS na porta 47801) | Sim | Não |
| Notificações no celular do jogo (Nupay, caminhão, frete, TikTok LIVE) | Sim | Não |
| Bolsa de fretes, garagem, carteira, abastecimento, suspensão automática, fadiga de freio, faróis | Sim (lado do app; o resto está no plugin) | Não |
| Maps (mapa do jogo) e **Mapa Vivo** (mapa lido da memória do jogo, para mapas pagos/protegidos) | Sim (o Mapa Vivo só na versão instalada a partir do `wp-sonda`) | Não |
| Personagem (copiar os arquivos das pessoas para o jogo) | Sim (`app/src/people.rs`) | Não |
| Instalar o plugin `westplay.dll` e o mod `westplay.scs` no jogo (primeira vez e atualizações) | Sim (assistente de instalação) | Não (só confere se o plugin é "igual") |
| Desinstalar do jogo e apagar dados | Sim | Não |
| Abrir junto com o jogo e fechar junto | Sim (o plugin abre o app com `--from-game`) | Liga/desliga a opção, não é aberto pelo jogo |
| Encontrar ETS2 e ATS no PC | Sim | Sim (o mesmo código, `crates/setup`) |
| Contas (entrar/sair) | Sim | Sim, só com o app fechado |
| Papel de parede | Sim | Sim, só com o app fechado |
| Controles e atalhos | Sim | Sim (lista permitida), só com o app fechado |
| Atualização automática | Código existe, **desligado**, e aponta para o WestPlay original | **Pronta e assinada com a sua chave** (ainda sem release com manifesto) |
| Histórico/registros | Logs em `Documents\WestPlay\logs` | `%LOCALAPPDATA%\MaxDevMod Launcher\registro` |
| Proteção TruckersMP (desliga o que escreve na memória quando o TruckersMP está carregado) | No plugin | Não precisa: fica no plugin |

**Resumo:** quase tudo o que importa no jogo é o **motor** (`crates/host`) mais o **plugin** (`crates/plugin`).
A janela do app é só a casca. O plano é trocar a casca e manter o motor e o plugin.

### Onde o nome WestPlay aparece hoje (o que o jogador pode ver)

| Coisa | Nome atual | Onde está |
|---|---|---|
| Programa e processo no Gerenciador de Tarefas | `westplay.exe` | `%LOCALAPPDATA%\MaxDevMod\` |
| Configurações | `%APPDATA%\app.westplay\` (`settings.json`, `setup.json`) | vem do "identificador" `app.westplay` |
| Dados grandes: mapas, contas logadas, carteira, papéis de parede, volante | `%LOCALAPPDATA%\app.westplay\` (1,2 GB neste PC) | idem |
| Pasta de documentos (logs, frota, fretes, mod de telas, Mapa Vivo, abrir com o jogo) | `Documents\WestPlay\` (212 MB) | usada pelo app **e pelo plugin** |
| Arquivos das pessoas (personagem) | `%LOCALAPPDATA%\WestPlay\personagem` | `crates/setup/src/own_character.rs` |
| Plugin dentro do jogo | `westplay.dll` | pasta `bin\win_x64\plugins` de cada jogo |
| Mods | `westplay.scs`, `westplay_suspensao.scs` | `Documents\WestPlay` e mods do jogo |
| "Trava" de uma cópia só / canal com o plugin | `Local\WestPlay.Instance`, `Local\WestPlay.Bridge.v60` | invisível, mas o plugin depende disso |
| Textos na tela do app | ~148 menções a "WestPlay" em `ui/src` | parte some junto com a janela antiga |
| Nomes internos do código (`westplay_host`, `westplay_setup`...) | invisíveis ao jogador | trocar é opcional, é só faxina |

A bandeja já se chama "MaxDevMod". O nome do processo, as pastas e o plugin ainda são WestPlay.

---

## 2. Onde queremos chegar

- **Um programa só**, o **MaxDevMod Launcher**. É ele que o jogador abre, que aparece na bandeja e que o jogo abre
  sozinho quando "Abrir junto com o jogo" estiver ligado.
- **Uma janela só**: a do Launcher. Todas as telas que hoje estão no app antigo passam para ele.
- **O motor roda por trás**, dentro do Launcher, sem janela própria. Fechar a janela com o jogo aberto **não**
  desliga a tela do caminhão: o Launcher vai para a bandeja, como o app faz hoje.
- **Sem o nome WestPlay** em nada que o jogador vê: nome do programa e do processo, pastas, bandeja, avisos, plugin
  (`maxdevmod.dll` no lugar de `westplay.dll`) e mod.
- **Os dados do jogador continuam**: mapas (inclusive o Mapa Vivo do Eldorado), contas logadas (YouTube, Spotify,
  TikTok, Apple Music), configurações, atalhos, papéis de parede, frota, carteira, histórico de fretes. Nada é
  apagado: primeiro é **copiado** para as pastas novas, e as antigas ficam como backup até você mandar apagar.
- **TruckersMP continua desligado como hoje**: a proteção fica no plugin e não muda (com o TruckersMP carregado,
  Modo Personagem, escrita na memória e Bolsa de Fretes/Garagem/Nupay ao vivo continuam desativados).
- O crédito "baseado no WestPlay, de enes-less" continua só em Configurações → Sobre, como já está. Nenhuma tarefa
  de licença nova.

### Por que "motor dentro do Launcher" e não dois programas

Hoje o app antigo já é assim por dentro: uma janela e o motor rodando numa linha separada do mesmo programa
(`app/src/main.rs`, `start_host`). Então colocar o motor dentro do Launcher é repetir uma receita que já funciona, não
inventar uma nova. Com um programa só:
- o Launcher pode mudar contas, papel de parede e controles **com a tela do caminhão ligada** (hoje ele pede para
  fechar o app);
- não existem dois programas para instalar, atualizar e desinstalar;
- o jogador não vê um segundo processo com outro nome.

A alternativa (manter o motor como um segundo `.exe` escondido, aberto pelo Launcher) é mais rápida de fazer, mas
deixa dois programas e precisa de um "canal" novo entre eles. Ela aparece nas decisões no fim (decisão 1).

---

## 3. As etapas

Regras que valem para todas:
- Cada etapa termina com **um teste seu no jogo**. Só passamos para a próxima depois do seu "funcionou".
- Antes de instalar qualquer etapa, **backup** (o que copiar está em cada etapa). A pasta de backup fica em
  `Documents\MaxDevMod-backups\<data>-etapa-N` (fora das pastas que o programa usa).
- O app antigo **continua instalado e funcionando** até a Etapa 8. Se algo der errado, voltar é sempre "usar o app
  antigo de novo", que nunca foi tocado.
- Tudo em branch própria, sem push e sem release até você pedir.

### Backup geral (antes da Etapa 1, e repetido antes das Etapas 5, 6 e 7)

Com o jogo e o MaxDevMod fechados, copiar:
1. `%LOCALAPPDATA%\MaxDevMod\` (o app e o plugin que o acompanha)
2. `%APPDATA%\app.westplay\` (configurações)
3. `%LOCALAPPDATA%\app.westplay\` (mapas e contas, 1,2 GB)
4. `Documents\WestPlay\` (212 MB, inclui o Mapa Vivo e os backups antigos)
5. `%LOCALAPPDATA%\WestPlay\personagem`
6. O `westplay.dll` de dentro de cada jogo (ETS2 e ATS, pasta `bin\win_x64\plugins`)

A tag `estavel-2026-11-04` e o `restaurar.ps1` continuam valendo para a versão estável antiga.

---

### Etapa 1 — Juntar tudo numa base só (nada muda para o jogador)

**Por que:** hoje existem três versões separadas do código:
- a **2.5.3** (branch `main`), que é a "oficial";
- a **reorganização 3.0** (branch `arch/maxdev-3.0-prep`, 12 commits em cima da 2.5.3), que **ainda não foi testada
  no jogo** — e o Launcher está por cima dela;
- o **Mapa Vivo** (worktree `..\wp-sonda`, branch `gps/mapa-vivo-sonda`, em cima da 2.5.3, não commitado), que é
  o que está instalado no seu PC hoje.

Antes de mover o motor, precisamos de uma base só com as três coisas.

**O que fazer:**
1. Testar a reorganização 3.0 no jogo (ela promete "nada muda", mas ninguém conferiu). Se falhar e não der para
   consertar rápido, o Launcher é levado para cima da 2.5.3 e a 3.0 fica para depois.
2. Levar o Mapa Vivo do `wp-sonda` para a base. O que precisa ir:
   - novos: `crates/mapdata/src/live.rs`, `crates/plugin/src/mapa_vivo_dump.rs`;
   - mudanças em: `crates/mapdata/src/export.rs`, `crates/mapdata/src/lib.rs`, `crates/mapdata/src/world.rs`,
     `crates/setup/src/map.rs`, `crates/host/src/maps.rs`, `crates/plugin/src/lib.rs`,
     `crates/plugin/src/navigation.rs`, `crates/plugin/src/telemetry.rs`;
   - também vieram `crates/plugin/src/mapa_vivo_sonda.rs` e `crates/setup/examples/mapa_vivo.rs`: a gravação do Mapa
     Vivo é chamada de dentro da sonda, então ela fica igual à que está instalada hoje (só age com a marca em
     `DocumentsWestPlay`, nunca no TruckersMP).
   Feito em 30/11/2026: aplicado sem nenhum conflito. Atenção: se o `wp-sonda` mudar de novo (sonda 4), as mudanças
   novas têm de ser trazidas outra vez.
3. Commitar o Launcher e o Mapa Vivo nessa branch (só local, sem push).

**Backup:** o geral.
**Seu teste no jogo:** ETS2 com o Eldorado e ATS. Tela do caminhão, celular, músicas, Maps (o Eldorado aparece pelo
Mapa Vivo), personagem, frete com nota fiscal, abastecimento, câmera de ré. Tem que estar **tudo igual a hoje**.
**Como voltar:** reinstalar o app e o plugin do backup (ou da pasta `backup-antes-mapa-vivo-2026-11-30`).

---

### Etapa 2 — Tirar o motor do app antigo para uma peça separada (nada muda para o jogador)

**O que fazer:** hoje uma parte do motor está escrita dentro do próprio app (`app/src`: ligar e religar o motor,
instalação no jogo, mapas, personagem, papel de parede, diagnóstico). Essa parte vai para uma peça nova,
`crates/motor`, sem mudar o que ela faz. O app antigo passa a usar essa peça. É como tirar o motor do carro, colocar
num suporte e ligar de volta no mesmo carro: o carro anda igual, mas agora o motor pode ir para outro carro.

O que vai para `crates/motor` (de `app/src`): `start_host`/`stop_host` e o religamento automático do motor,
`setup.rs` (instalar no jogo, desinstalar, mods), `maps.rs`, `people.rs`, `customize.rs`, `diagnostics.rs`, abrir e
fechar junto com o jogo, e a "trava" de uma cópia só.

**Backup:** só o app (`%LOCALAPPDATA%\MaxDevMod\`).
**Seu teste no jogo:** o mesmo da Etapa 1. Tudo igual.
**Como voltar:** copiar o app do backup de volta.

---

### Etapa 3 — O Launcher ganha as telas que faltam (o app antigo ainda faz o motor)

**O que fazer:** o Launcher recebe, com o visual dele, as telas que só o app tem hoje:
- **Instalação no jogo** (o assistente da primeira vez: escolher o jogo, instalar plugin e mod, pedir permissão de
  administrador só para copiar o plugin);
- **Tela** (tamanho, divisão, resolução);
- **Mapas** (preparar de novo, progresso, Mapa Vivo);
- **Personagem**;
- **Suporte e Sobre** (com a linha de crédito);
- **Desinstalar** (vem desligado nesta etapa; ver Etapa 8).

As telas chamam o mesmo código da peça `crates/motor`. Nesta etapa o botão "Abrir MaxDevMod" ainda abre o app
antigo para ligar o motor.

**Backup:** nada novo (o app antigo não muda; o Launcher é um programa separado).
**Seu teste:** cada tela nova do Launcher, uma por uma, comparando com a mesma tela do app antigo (as duas devem
mostrar e gravar a mesma coisa). Depois, o jogo com o app antigo: tudo igual.
**Como voltar:** usar só o app antigo; o Launcher não mexeu nele.

---

### Etapa 4 — O motor passa a rodar dentro do Launcher (a grande troca)

**O que fazer:**
- O Launcher liga o motor dentro dele (como o app antigo faz) e ganha o ícone na bandeja.
- Fechar a janela com o jogo aberto manda o Launcher para a bandeja; "Sair" na bandeja desliga tudo.
- **Abrir junto com o jogo** sem mexer no plugin: o plugin abre o programa que está escrito em
  `Documents\WestPlay\auto_launch.txt`. Basta o Launcher gravar ali o caminho **dele** em vez do `westplay.exe`. O
  Launcher aceita o mesmo `--from-game` e abre direto na bandeja.
- O Launcher usa a **mesma trava** (`Local\WestPlay.Instance`) que o app antigo. Assim, se um estiver aberto, o
  outro não abre por cima, e o plugin continua sabendo que "o MaxDevMod já está aberto". O nome da trava só muda na
  Etapa 7, junto com o plugin.
- Nesta etapa o Launcher **ainda usa as pastas antigas** (`app.westplay`, `Documents\WestPlay`). Por isso nada
  precisa ser copiado: você continua com seus mapas, contas e configurações exatamente onde estão.
- O plugin no jogo **não muda**.

**Backup:** o geral.
**Seu teste no jogo (o mais importante de todos):** com o app antigo **fechado e sem abrir**:
1. abrir o jogo com "Abrir junto com o jogo" ligado → o Launcher abre sozinho na bandeja;
2. tela do caminhão, celular, iPad, músicas (YouTube, Spotify, Apple Music, TikTok), notificações no celular;
3. volante pelo celular (QR Code);
4. Maps com Mapa Vivo no Eldorado; personagem; frete; abastecimento; suspensão; fadiga de freio; câmera de ré;
   tela flutuante;
5. mudar papel de parede e um atalho **com o jogo aberto**;
6. fechar a janela do Launcher → a tela do caminhão continua; fechar o jogo → o Launcher fecha junto;
7. entrar no TruckersMP → as funções protegidas ficam desligadas como hoje.
**Como voltar:** abrir o app antigo uma vez e, nos Controles dele, desligar e ligar "Abrir junto com o jogo" (ele
regrava o `auto_launch.txt` com o caminho do `westplay.exe`). Pronto, volta a ser como antes.

---

### Etapa 5 — O programa passa a se chamar MaxDevMod (nome, processo, bandeja, avisos)

**O que fazer:**
- O executável passa a se chamar `MaxDevMod.exe` (o processo no Gerenciador de Tarefas também).
- Ele é instalado numa **pasta nova**, separada do app antigo (sugestão: `%LOCALAPPDATA%\Programs\MaxDevMod`).
  Motivo: o desinstalador do app antigo apaga a pasta `%LOCALAPPDATA%\MaxDevMod` inteira; se o programa novo
  morasse ali, desinstalar o antigo apagaria o novo.
- Atalho no Menu Iniciar e na Área de Trabalho apontando para o programa novo.
- Revisar todos os textos e avisos que o jogador vê (janela, bandeja, mensagem "já está aberto", erros do motor como
  "WestPlay engine stopped") para dizerem MaxDevMod, em português.
- O Launcher regrava o `auto_launch.txt` com o caminho novo.
- O atualizador do Launcher passa a atualizar **ele mesmo** (hoje ele sabe atualizar a pasta do app antigo).

**Backup:** o geral.
**Seu teste:** abrir pelo atalho novo e pelo jogo; no Gerenciador de Tarefas aparece "MaxDevMod"; a bandeja e os
avisos dizem MaxDevMod; tudo da lista da Etapa 4 continua funcionando.
**Como voltar:** igual à Etapa 4 (o app antigo continua na pasta dele).

---

### Etapa 6 — As pastas de dados mudam de nome (com cópia, sem apagar)

**O que fazer:** na primeira vez que o programa novo abrir:
- copia `%APPDATA%\app.westplay` → `%APPDATA%\MaxDevMod` (configurações);
- copia `%LOCALAPPDATA%\app.westplay` → `%LOCALAPPDATA%\MaxDevMod Dados` (mapas, contas logadas, carteira,
  papéis de parede, volante; nome final é decisão sua);
- grava um arquivo "migração feita" na pasta nova, para não copiar de novo;
- **não apaga** as pastas antigas.

Cuidados:
- A cópia é grande (1,2 GB neste PC). O Launcher mostra uma barra "Trazendo seus dados" e só liga o motor depois.
- As contas logadas ficam nas pastas `webview2*`. Copiar dentro do mesmo usuário do Windows costuma manter o login,
  mas isso **tem que ser conferido** no seu PC. Se alguma conta sair, basta entrar de novo pela aba Contas.
- Se a cópia falhar no meio (disco cheio, arquivo preso), o programa continua usando a pasta antiga e avisa.

`Documents\WestPlay` e `%LOCALAPPDATA%\WestPlay\personagem` **não mudam nesta etapa**, porque o plugin também lê e
grava lá. Eles mudam na Etapa 7, junto com o plugin.

**Backup:** o geral (é a etapa em que o backup mais importa).
**Seu teste:** abrir o programa novo; conferir que mapas, Mapa Vivo do Eldorado, contas, atalhos e papel de parede
continuam; jogar com tudo da lista da Etapa 4.
**Como voltar:** apagar as pastas novas; o programa volta a usar as antigas (que não foram tocadas). Ou usar o app
antigo, que só conhece as antigas.

---

### Etapa 7 — O plugin novo: `maxdevmod.dll` (a troca dentro do jogo)

Esta é a etapa mais delicada, porque mexe dentro do jogo. Plugin e programa mudam **juntos**: os dois têm que
combinar os mesmos nomes.

**O que fazer:**
- O plugin passa a se chamar `maxdevmod.dll`; o mod de telas `maxdevmod.scs` (e o de suspensão `maxdevmod_suspensao.scs`).
- Os canais invisíveis mudam de nome: `Local\MaxDevMod.Instance`, `Local\MaxDevMod.Bridge.v62` (a versão do canal
  sobe, então um plugin velho e um programa novo nunca se confundem: só não conversam).
- A pasta de documentos muda para `Documents\MaxDevMod` (copiando a antiga, sem apagar) e os arquivos das pessoas
  para dentro dos dados do programa novo.
- **Ao instalar o plugin novo, o `westplay.dll` antigo é retirado** dos dois jogos. Se ficassem os dois, o jogo
  carregaria dois plugins brigando pela mesma tela. (O mod de telas não está na lista de mods dos perfis: o plugin o
  monta sozinho a partir de `Documents\MaxDevMod`, então basta renomear o arquivo.)
- O `westplay.dll` retirado fica ao lado, como `westplay.dll.antigo` (o jogo só carrega `.dll`), não vai para o lixo.
- A proteção do TruckersMP (`crates/plugin/src/truckersmp.rs`) não muda.

**Backup:** o geral, mais o `westplay.dll` e a lista de mods de cada perfil.
**Seu teste no jogo:** a lista completa da Etapa 4 nos dois jogos (ETS2 e ATS), mais: na pasta `plugins` de cada jogo
só existe `maxdevmod.dll`; o Gerenciador de mods do jogo mostra o mod novo e não o antigo; TruckersMP com as funções
protegidas desligadas.
**Como voltar:** com o jogo fechado, `etapa.ps1 -Etapa 7 -Acao voltar` (tira o `maxdevmod.dll` e devolve o
`westplay.dll` do backup). As pastas antigas continuam intactas.

---

### Etapa 8 — Instalador próprio e despedida do app antigo

**O que fazer:**
- O Launcher ganha a **primeira instalação** de verdade (hoje quem instala é o instalador antigo): baixar, criar
  atalhos, registrar em "Aplicativos instalados" do Windows como **MaxDevMod Launcher** (outro nome, para não
  confundir com a entrada "MaxDevMod" do app antigo) e ter o próprio desinstalador.
- A tela **Desinstalar** do Launcher já existe (feita antes, a pedido do dono): apaga tudo, sem opção de guardar. Aqui ela passa a apagar também o programa novo e as pastas com os nomes novos.
- Uma release assinada com a sua chave (só quando você pedir).

**Seu teste:** instalar o Launcher do zero num usuário do Windows de teste, ou depois de desinstalar o antigo (ver
seção 4).

---

## 4. Quando e como desinstalar o app antigo

**Quando:** só depois que a Etapa 7 passou no seu teste **e** você jogou alguns dias só com o programa novo (sugestão:
uma semana) sem precisar abrir o antigo. Antes disso o app antigo é o seu "paraquedas".

**Como (com o jogo e o MaxDevMod fechados):**
1. Fazer o backup geral uma última vez.
2. **Não usar** a tela "Desinstalar" de dentro do app antigo. Ela foi feita para tirar o MaxDevMod do PC inteiro:
   tira o plugin do jogo e apaga dados e contas. Depois da Etapa 7 o plugin dele já não está no jogo, mas ela
   apagaria `app.westplay` e `Documents\WestPlay` — que são o seu backup.
3. Ir em Configurações do Windows → Aplicativos → Aplicativos instalados → **MaxDevMod** (o antigo; o novo se chama
   **MaxDevMod Launcher**) → Desinstalar.
4. Se o desinstalador mostrar a caixa **"Apagar os dados do aplicativo"**, deixar **desmarcada**.
5. O desinstalador apaga a pasta `%LOCALAPPDATA%\MaxDevMod` (por isso o programa novo mora em outra pasta).
6. Abrir o programa novo e conferir que tudo continua.
7. As pastas antigas (`app.westplay`, `Documents\WestPlay`, `%LOCALAPPDATA%\WestPlay`) ficam. Depois de mais um
   tempo sem problemas, o Launcher pode oferecer um botão "Apagar dados antigos do WestPlay" — só com a sua
   confirmação, mostrando quanto espaço libera.

---

## 5. O que depende de outras coisas ainda não testadas

| Depende de | Situação hoje | O que bloqueia | Se não der certo |
|---|---|---|---|
| **Reorganização 3.0** (`arch/maxdev-3.0-prep`, 12 commits em cima da 2.5.3) | Compila; **nunca foi testada no jogo**. O Launcher está em cima dela | Etapa 1 inteira, e por tabela todas as outras | Levar o Launcher para cima da 2.5.3 (branch `main`) e fazer a migração sem a 3.0 |
| **Mapa Vivo** (worktree `..\wp-sonda`, branch `gps/mapa-vivo-sonda`, em cima da 2.5.3, não commitado) | Instalado no seu PC em 30/11 às 23:24; o mapa do Eldorado foi montado, mas o **Maps no jogo ainda não foi conferido** (ver `docs/gps/FASE2.md`) | Etapa 1 (tem que vir junto, senão a versão nova perde o mapa do Eldorado) | Trazer o Mapa Vivo mesmo assim, desligado, e ligar quando a fase 2 passar no seu teste |
| Mapa Vivo grava em `Documents\WestPlay\mapa-vivo\ultimo.txt` (plugin) e o motor leva para a pasta do mapa | Funciona com os nomes antigos | Etapa 7 (a pasta muda de nome para o plugin e o motor ao mesmo tempo) | Deixar o Mapa Vivo nos nomes antigos até ele estar estável |
| Itens ainda não testados de outras frentes (volante, notificações, tela flutuante, fadiga de freio, suspensão, câmera de ré, pessoa 7) | Instalados, esperando seu teste (listas em cada `docs/*/TESTES.md`) | Nada diretamente, mas deixam o teste de cada etapa confuso: se algo falhar, não dá para saber se é da migração ou se já não funcionava | Testar esses itens com o app antigo **antes** da Etapa 4, para ter uma "foto" de como era |
| Release com manifesto assinado | Chave pronta, nenhuma release publicada | Etapa 8 (atualizar pelo Launcher de verdade) | Continuar instalando localmente, como hoje |

---

## 6. Decisões que só você pode tomar

1. **Um programa ou dois?** Recomendado: **um** (o motor dentro do Launcher, seção 2). A outra opção é manter o
   motor como um segundo programa escondido, aberto pelo Launcher: mais rápido de fazer, mas ficam dois processos e
   as mudanças com o jogo aberto continuam difíceis.
2. **Testar a 3.0 primeiro ou seguir em cima da 2.5.3?** Recomendado: testar a 3.0 no jogo agora (Etapa 1, item 1),
   porque o Launcher já está em cima dela.
3. **Esperar o Mapa Vivo passar no seu teste** antes de começar a Etapa 1, ou trazê-lo desligado e ligar depois?
4. **Nomes finais:**
   - do programa e do processo: `MaxDevMod.exe`? (ou `MaxDevMod Launcher.exe`)
   - da pasta do programa: `%LOCALAPPDATA%\Programs\MaxDevMod`?
   - da pasta de dados: `%LOCALAPPDATA%\MaxDevMod Dados`? (`%LOCALAPPDATA%\MaxDevMod` não dá enquanto o app antigo
     existir, porque é a pasta dele)
   - do plugin e do mod: `maxdevmod.dll` e `maxdevmod.scs`?
   - da pasta de documentos: `Documents\MaxDevMod`?
5. **Por quanto tempo guardar as pastas antigas** depois da troca (sugestão: até você apertar "Apagar dados antigos").
6. **Quanto tempo usar só o programa novo** antes de desinstalar o antigo (sugestão: uma semana de jogo).
7. **Quem já tem o MaxDevMod instalado** (outros jogadores, se houver): a migração deles vem pela atualização do
   Launcher (Etapa 8, precisa de release) ou cada um instala o novo do zero?
8. **Faxina dos nomes internos do código** (`westplay_host`, `westplay_setup`...): o jogador nunca vê. Fazer depois
   de tudo pronto, ou deixar como está?

# Launcher: testes para o dono

Executável: `target\release\maxdev-launcher.exe` (branch `launcher/prototipo`, não commitado ainda).

## Já verificado por mim (30/11/2026)

- [x] Compila em debug e release sem avisos.
- [x] Detecção real neste PC: ATS 1.62.2.2 e ETS2 1.62.3.3, plugin "igual" ao do app nos dois, app 2.5.3.
- [x] Segunda cópia do Launcher fecha sozinha (só uma por vez).
- [x] Todas as telas e estados na prévia do navegador, sem erros no console.
- [x] `npx tauri info` continua apontando para o app principal (`../ui/dist`).

- [x] 0.2.0: 16 testes automáticos (manifesto, assinatura, troca com rollback, queda no meio, hash errado, zip
      malicioso, arquivo em uso, backup adulterado) passando.
- [x] 0.2.0: ponta a ponta numa cópia do app (`launcher\tools\testar-atualizacao.ps1`): sucesso, MaxDevMod
      aberto, pacote adulterado, manifesto adulterado. Instalação real não foi tocada.
- [x] 0.2.0: telas de atualização na prévia (oferta, confirmação, progresso, concluído, falha desfeita, sem
      chave, atualização interrompida).

- [x] 0.3.0: leitura das contas nos perfis reais do jogo (só leitura): YouTube, Spotify e TikTok conectados,
      Apple Music sem conta. 20 testes automáticos passando.
- [x] 0.3.0: Contas, Multimídia e aviso de versão nova conferidos na prévia.

- [x] 0.3.0 Controles: leitura das configurações reais (abrir com o jogo ligado, Alt segurar, Celular 4,
      Personagem F8), arquivo intacto; captura de tecla e salvar conferidos na prévia; 23 testes passando.
- [x] Abertura animada conferida na prévia.

- [x] 0.4.1 Launcher se atualiza: 10 testes da troca (inclui trocar o executável em uso e recusar antes de mexer se
      ele estiver trancado); ponta a ponta numa cópia do Launcher instalado com 5 cenários: sucesso, Launcher
      rodando (processo de verdade no `MaxDevMod.exe`), arquivo trancado, pacote adulterado, manifesto adulterado.

## Para você testar

- [ ] Minhas configurações → Salvar: a pasta abre com o arquivo. Mude o tamanho do HUD do freio, volte ao Launcher, Recuperar esse arquivo com o jogo fechado: o Launcher reabre e o HUD, o rádio e o celular voltam como estavam.
- [ ] Pôr na pasta um arquivo de outro PC e abrir o Launcher: aparece "Encontrei suas configurações".

- [ ] Controles → mudar um atalho, Salvar (MaxDevMod fechado), abrir o jogo: o atalho novo funciona.
- [ ] Controles → desligar "Abrir junto com o jogo", Salvar: o jogo abre sem o MaxDevMod; religar: volta a abrir
      e fechar junto.
- [ ] A abertura "Ignição" roda lisa no seu PC (60 fps na prévia) e o clique pula; Configurações → Animação de entrada troca entre Ignição, Caminhão, Velocímetro e Desligada, e "Ver agora" repete.

- [ ] Contas → Entrar no Apple Music (ou em outro após Sair): a janela de login abre; ao terminar ela fecha
      sozinha (Apple Music: feche você) e o cartão vira "Conectada". Depois abra o jogo e confira que a conta vale lá.
- [ ] Contas → Sair: pede confirmação, o cartão vira "Sem conta", e no jogo o serviço pede login de novo.
- [ ] Com o MaxDevMod aberto, Contas mostra "O MaxDevMod está aberto" e os botões ficam desligados.
- [ ] Multimídia → Adicionar imagens → Usar: com o MaxDevMod fechado; ao abrir o jogo, a tela usa o papel novo.
- [ ] Configurações → Avisos: desligar e religar "Avisar quando houver versão nova".

- [ ] Primeira atualização de verdade: com a 0.4.1 instalada, publicar a 0.4.2 (`tools\publicar-launcher.ps1`) e,
      em Atualizações → Procurar, atualizar: as 8 etapas passam, "Reiniciar o Launcher" abre a 0.4.2, e em
      Aplicativos instalados do Windows a versão aparece 0.4.2.
- [ ] Administrador: entra com a senha nova; a antiga não entra mais.
- [ ] Configurações (ou Histórico, ou Administrador) → Gerar relatório: a pasta abre com o
      `MaxDevMod-Diagnostico-….txt` selecionado; dentro, o registro do Launcher, os logs do plugin/app/jogo, e nenhum
      `C:\Users\<seu nome>` (vira `%USERPROFILE%`).
- [ ] Configurações → Atualizações: "Instalar sozinho" liga e desliga (e fica cinza com "Procurar versão nova
      sozinho" desligado). Com ele ligado e o jogo fechado, a próxima versão se instala sozinha ao abrir o Launcher.
- [ ] A oferta de atualização mostra "O que esta versão troca no seu PC" (Launcher, plugin, telas).
- [ ] Na 0.4.0, Procurar atualizações mostra que precisa do Launcher novo (baixar pelo site uma vez).
- [ ] Atualizar com o jogo aberto: aparece o aviso para fechar o jogo e nada muda.
- [ ] Cancelar durante o download: "Atualização cancelada", nada muda.

- [ ] A janela abre com a barra de título própria; arrastar, minimizar, maximizar e fechar funcionam.
- [ ] "Abrir MaxDevMod" abre o app.
- [ ] Com o jogo aberto, o topo mostra "ETS2 está aberto" / "ATS está aberto".
- [ ] Instalação → "Adicionar pasta do jogo": escolher a pasta certa adiciona o cartão; escolher uma pasta qualquer
      mostra o aviso "Essa pasta não é do jogo".
- [ ] Histórico mostra as linhas do registro; "Abrir pasta de registros" abre o Explorer.
- [ ] "Suporte" e "Ver releases" abrem o GitHub no navegador.
- [ ] Em tela com escala do Windows de 125% / 150%, nada fica cortado.

## Desinstalar (0.3.0+, 30/11/2026)

Já verificado por mim: 2 testes automáticos num PC de mentira (sai plugin, mod, opções do jogo, pastas e programa;
ficam o jogo, outro plugin, mods de outras pessoas e as outras linhas do `config.cfg`); a lista que ele montou neste
PC, só lendo (2 plugins em Arquivos de Programas, console/desenvolvedor nos dois jogos, 4 pastas com 1,6 GB e o
programa); a tela inteira na prévia (lista, confirmação, administrador, fim), sem erros.

**Atenção antes de testar de verdade:** o Desinstalar apaga TUDO, inclusive `Documents\WestPlay` (onde estão os
backups antigos `backup-antes-...`) e `%LOCALAPPDATA%\WestPlay\personagem` (as pessoas: voltam sozinhas quando o
MaxDevMod for instalado de novo). Faça antes o backup (`launcher\tools\etapa.ps1 -Etapa 1 -Acao instalar` já faz um
em `Documents\MaxDevMod-backups`) e tenha o instalador `MaxDevMod_2.5.3` à mão para reinstalar.

- [ ] Desinstalar → a lista mostra os plugins, as opções do jogo, as pastas com o tamanho e o programa.
- [ ] Com o jogo aberto: aviso "O jogo está aberto" e o botão desligado.
- [ ] Com o MaxDevMod aberto: aviso "será fechado sozinho"; ao apagar, ele fecha.
- [ ] "Desinstalar tudo" → "Sim, apagar tudo": tudo some; aparece "Falta o plugin" → "Permitir": o Windows pergunta,
      Sim, e o plugin sai dos dois jogos.
- [ ] Depois: não existe mais `westplay.dll` nas pastas `plugins` dos jogos, nem `app.westplay`, `Documents\WestPlay`,
      `%LOCALAPPDATA%\MaxDevMod`; o MaxDevMod sumiu de "Aplicativos instalados" e do Menu Iniciar.
- [ ] O jogo abre normal, sem console (tecla ") e sem o MaxDevMod; os perfis e saves estão lá.
- [ ] "Fechar o Launcher": a pasta `%LOCALAPPDATA%\MaxDevMod Launcher` some alguns segundos depois.
- [ ] Reinstalar o MaxDevMod: começa do zero (pede para instalar no jogo, contas sem login).

## Migração, Etapa 1 (base única: 3.0 + Mapa Vivo + Launcher)

Instalar (jogo e MaxDevMod fechados): `powershell -ExecutionPolicy Bypass -File launcher\tools\etapa.ps1 -Etapa 1 -Acao instalar`
Voltar: `... -Etapa 1 -Acao voltar`.

- [ ] ETS2 no Eldorado: tela do caminhão, celular, iPad, músicas (YouTube, Spotify, Apple Music, TikTok).
- [ ] Maps no Eldorado mostra o mapa (Mapa Vivo).
- [ ] ATS: tela e Maps.
- [ ] Personagem (F8), frete com nota fiscal, engate, abastecimento, câmera de ré, tela flutuante.
- [ ] Notificações no celular, volante pelo celular.
- [ ] Tudo igual a antes. Se algo mudou, anote o quê: é a reorganização 3.0 que nunca tinha sido testada.

## Visão geral nova (01/12/2026)

A tela inicial deixou de mostrar o "app MaxDevMod" e virou a tela de jogar. Conferida na prévia (tudo pronto, jogo
aberto), sem erros.

- [ ] "Jogar ETS2" abre o ETS2 pela Steam; "Jogar ATS" abre o ATS. A tela do caminhão liga junto.
- [ ] Com o jogo aberto: o topo diz "ETS2 aberto. Boa viagem!"; se a tela do caminhão não ligou, aparece "Ligar a tela do caminhão".
- [ ] Faixa do meio: "Tela do caminhão" (Ligada / Liga com o jogo / Desligada), "Plugin no jogo" (Em dia) e "Versão" com "Procurar".
- [ ] Os atalhos Contas, Multimídia, Controles e Atualizações levam para as telas certas; "Detalhes" em "Seus jogos" leva para Instalação.

## Modo administrador (01/12/2026)

Tela **Administrador** (cadeado). Detalhes e como trocar a senha: `docs/launcher/ADMIN.md`. Testado: hash da senha
(vetores oficiais do PBKDF2 e a senha real), leitura e todas as alterações numa cópia em memória do save real do
perfil "Eu PRO", tela na prévia. Não testado: gravar no save de verdade e abrir no jogo.

- [ ] Senha errada: "Senha errada."; 5 erros seguidos: espera de 2 minutos.
- [ ] Senha certa abre o painel; "Sair do modo administrador" e fechar o Launcher bloqueiam de novo.
- [ ] Com o jogo aberto, qualquer mudança dá "Feche o ETS2/ATS primeiro".
- [ ] Dinheiro: +100.000 aparece no jogo ao carregar o save.
- [ ] Níveis e pontos: o nível sobe e os pontos de habilidade aparecem para gastar.
- [ ] Habilidades: "Liberar todas" e a escolha uma a uma aparecem na tela de habilidades do jogo.
- [ ] Comprar garagem minúscula, pequena e grande: aparece no jogo com as vagas certas (pequena = status 2 é a única sem prova num save real).
- [ ] Melhorar garagem: minúscula → pequena → grande, com os caminhões que já estavam.
- [ ] Backup em Documentos\MaxDevMod-backups\admin a cada mudança.

## Etapas 2, 3 e 4: tudo no Launcher (feito na noite de 01/12/2026)

O que mudou: o motor (a tela do caminhão, o celular, as contas, os mapas, a conversa com o plugin) saiu de dentro do
app antigo para uma peça própria (`crates/motor`) e agora roda **dentro do Launcher**. O app antigo continua instalado
e usa a mesma peça; se abrir, ele funciona como antes.
O jogo passa a abrir o Launcher (na bandeja, perto do relógio) quando "Abrir junto com o jogo" está ligado.
O plugin no jogo **não mudou**.

Onde ficou: `%LOCALAPPDATA%\Programs\MaxDevMod\maxdev-launcher.exe`, com atalho "MaxDevMod Launcher" no Menu Iniciar e
na Área de Trabalho.

Voltar ao app antigo (jogo e Launcher fechados):
`powershell -ExecutionPolicy Bypass -File launcher\tools\etapa.ps1 -Etapa 4 -Acao voltar`

### Testes no jogo
- [ ] Abrir o jogo (sem abrir nada antes): o Launcher abre sozinho, escondido perto do relógio; a tela do caminhão liga.
- [ ] No Gerenciador de Tarefas aparece `maxdev-launcher.exe` e **não** aparece `westplay.exe`.
- [ ] Tela do caminhão, celular, iPad, músicas, notificações, Maps (Eldorado), personagem, frete, abastecimento, câmera de ré.
- [ ] Fechar o jogo: o Launcher fecha junto (se a janela estava escondida). Com a janela aberta, ele fica.
- [ ] TruckersMP: as funções protegidas continuam desligadas.

### Testes no Launcher
- [ ] Abrir pelo atalho: a janela abre; Visão geral mostra "Tela do caminhão: Ligada — Rodando dentro do Launcher".
- [ ] Fechar a janela (X): ela some, o ícone fica perto do relógio; clique nele: volta. Botão direito → Sair: fecha tudo.
- [ ] Tela do caminhão (menu novo): com o jogo aberto mostra "ETS2 conectado" e "Desenhando"; a chave "MaxDevMod na tela
      do caminhão" liga e desliga a tela na hora; dividir com o mapa / resolução valem na próxima vez que o jogo abrir;
      os QR codes do celular e do volante funcionam.
- [ ] Mapas (menu novo): mostra o mapa do perfil e de todos os perfis; "Montar os mapas de novo" com o jogo fechado.
- [ ] Personagem (menu novo): trocar a pessoa, a velocidade do mouse e as chaves (nota fiscal, engate, abastecimento,
      frentista) valem no jogo.
- [ ] Instalação → "No jogo": mostra o jogo instalado; "Reinstalar no jogo" (jogo fechado) pede permissão do Windows e
      termina com "Instalado no jogo".
- [ ] Contas: entrar e sair funcionam **com o jogo aberto** (antes pedia para fechar o MaxDevMod).
- [ ] Multimídia: escolher o papel de parede muda a tela do caminhão na hora.
- [ ] Controles: mudar um atalho e Salvar vale na hora, sem fechar nada.
- [ ] Abrir o app antigo (MaxDevMod no Menu Iniciar) com o Launcher aberto: ele diz que já está aberto. Com o Launcher
      fechado: o app antigo abre e funciona como antes (e o jogo volta a abrir ele até o Launcher ser aberto de novo).

## Celular e volante (01/12/2026)

- [ ] Menu "Celular e volante" (ou o atalho na Visão geral): aparecem os códigos QR do Painel do caminhão, do
      Celular do jogo e do Volante.
- [ ] Os códigos têm o estilo novo (pontos redondos, olhos vermelhos, logo do MaxDevMod no meio) e **a câmera do
      celular lê os três** (o logo cobre o meio; se algum não ler, avisar).
- [ ] Com o celular na mesma Wi-Fi do PC, a câmera lê cada código e abre a página certa (o volante avisa do
      certificado na primeira vez: Avançado → continuar).

## Clicar no ícone com o Launcher já aberto (2026-12-23)

- [ ] Com ele escondido perto do relógio, abrir pelo menu Iniciar: a janela aparece na frente.
- [ ] Com o jogo aberto (Launcher aberto pelo jogo), o mesmo; ao abrir o jogo, nenhuma janela vem para a frente.
- [ ] Com uma versão antiga (até a 0.5.2) aberta, a nova mostra o aviso "O MaxDevMod já está aberto".

## Relatório com os registros anteriores (2026-12-23, depois da 0.5.4)

- [ ] Abrir o Launcher duas vezes: em `Documentos\MaxDevMod\logs` aparece `app.1.log` (a vez anterior; ficam as cinco últimas).
- [ ] "Gerar relatório" depois de jogar e reabrir: a parte MULTIJOGADOR traz "Conexao de antes", com o dia.

## Memória e travadas do PC (2026-12-24)

Os sete personagens têm uns 480 MB. O mod do jogo agora é gravado um arquivo por vez (`game_mod::build_into`), e o que
não mudou é copiado já compactado do mod anterior. Medido fora do Launcher: pico de 862 MB para 354 MB; refazer, de 29 s
para 4 s. O mapa é montado com metade dos núcleos (`export::worker_threads`), não com todos.

Os personagens também iam sem compactar dentro do `MaxDevMod.exe` (547 MB), lidos inteiros a cada abertura. Agora vão
compactados (`crates/motor/build.rs`: 504 MB para 194 MB) e só são abertos se faltarem. O compilador, que chegava a
24 GB, ficou em 2,8 GB.

- [ ] Gerenciador de Tarefas com o Launcher aberto e parado: o processo principal bem abaixo dos ~575 MB de antes.
- [ ] Trocar um mod de mapa com o Launcher aberto: o PC não trava enquanto ele refaz o mod e o mapa.
- [ ] Depois disso, o jogo abre com os personagens, as telas e o tablet como antes.

## Plugin do jogo atualizado sozinho (2026-12-27)

O Launcher atualizava a si mesmo, mas o plugin dentro do jogo ficava o antigo (num PC, Launcher 0.5.8 com plugin da
0.5.6: o personagem Novo virava o Tatuado). Agora `launcher/src/plugin_no_jogo.rs` troca o plugin que é de outra versão
quando o motor liga e quando o jogo fecha. Não instala onde não havia plugin, nem reativa o que o jogador desativou.

- [ ] Depois de uma atualização publicada, a Visão geral mostra "Plugin em dia" sem clicar em nada.
- [ ] Atualizado com o plugin antigo e o jogo aberto: a Visão geral pede para fechar o jogo, e troca quando ele fecha.
- [ ] Jogo numa pasta protegida: "Atualizar no jogo" abre a permissão do Windows e termina num clique.

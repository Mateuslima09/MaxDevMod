# Revisão do trabalho feito com o Antigravity (09/12/2026)

## Juntado em 09/12/2026 (o dono pediu)

Tudo foi trazido para a `etapa7` **menos o minigame das mangueiras** (fica no branch para ser polido depois; o engate
continua como antes). Bridge refeito como **v68** sobre a v67 (sondas e sujeira + tecla da mochila, barra de dicas,
PRF). A chave única "diagnóstico" foi descartada (as chaves por sonda, com senha, já cobrem). Corrigido na PRF: só o
aviso de pesagem do jogo chama o policial (não "fiscal"/"peso" soltos nem os avisos do próprio MaxDevMod); o botão de
teste não chama o policial ao reabrir o jogo; o policial anda no mesmo ritmo em qualquer FPS; a escolha ligada/desligada
do celular vale ao abrir o jogo. Continua: tecla E fixa (como no frete e no abastecimento) e multa sempre em reais.

## Onde estava

Tudo **sem commit**, dentro da própria `etapa7` (arquivos de 08/12 às 00:30 de 09/12): 88 arquivos, ~15 mil linhas.
Para não perder nada e não misturar com o trabalho novo, foi guardado inteiro no branch
**`antigravity/wip-2026-12-08`** (commit `4bb19ff`) e a `etapa7` voltou ao último commit. Nada dele foi juntado à
`etapa7`. Há também um plano do Antigravity em `%USERPROFILE%\.gemini\antigravity\brain\...\plano-minigame-mangueiras.md`.

O que tem: **mochila** (app e janela à direita, tecla própria), **CNH Digital** (cadastro, prova, foto, assinatura,
CRV), **fiscalização da PRF na balança** (`character/inspection.rs` + tela `Inspection.tsx`), **minigame 3D das
mangueiras** no engate (`hose_minigame/`, ~2.800 linhas), DANFE e maquininha no abastecimento (`FuelBill`, `Paper`),
cartão Nupay, mini player do YouTube, barra de dicas configurável por item, e uma chave única "diagnóstico".

## Compila e passa nos testes?

Sim, numa pasta separada: plugin 233 testes, motor 280, Launcher 39, interface 583, tipos sem erro.
Nada disso foi testado no jogo.

## O que está bom

- Segue o jeito do projeto: textos em pt/en (a PRF também em es), mensagens no protocolo, Bridge com versão subida.
- A PRF reaproveita o que já existe (personagens do jogo, avisos, a nota fiscal), e libera o caminhão ao fim.
- A mochila e a CNH guardam os dados no celular do jogo e têm testes.

## O que está errado ou arriscado

1. **Bridge v68 com outro formato**: a `etapa7` agora está na v67 com campos diferentes (sondas e sujeira). Juntar
   exige refazer os campos novos em cima da v67 e subir para v68 de novo.
2. **PRF ligada por padrão para todo jogador**: ao parar em qualquer aviso com palavras como "fiscal", "inspec",
   "peso" + "Enter", trava o motor do caminhão. Pode disparar em avisos que não são balança (a própria nota fiscal
   do MaxDevMod usa "fiscal"). Deveria vir **desligada** e reconhecer a balança de um jeito mais seguro.
3. **PRF dispara sozinha ao reabrir o jogo**: o contador do botão "testar" do celular fica no motor; se o jogo for
   reaberto com o MaxDevMod aberto e o teste já tiver sido usado, o plugin novo vê o contador diferente de zero e
   chama o policial na hora.
4. O policial anda numa velocidade que depende do FPS (usa 1/60 s fixo), e a tecla E é fixa.
5. **Minigame das mangueiras obrigatório no engate manual**: muda o fluxo do engate que já estava testado; precisa
   de teste no jogo antes de valer para todos (ou uma opção para ligar).
6. **Chave de diagnóstico** (uma só) ficou na lista de opções comuns do Launcher (sem senha no Rust) e cobre poucas
   sondas: a `etapa7` já tem as chaves por sonda, com senha. Descartar a dele ao juntar.
7. Foto e assinatura da CNH ficam como imagem dentro do armazenamento do navegador do celular, que tem limite de
   tamanho: uma foto grande pode não salvar, sem aviso.
8. A multa da balança é sempre em reais, mesmo no ATS ou com outra moeda.

## O que falta

- Teste no jogo de tudo (PRF, mochila, CNH, mangueiras, DANFE, maquininha).
- Itens de teste nos `TESTES.md` dos recursos novos (só abastecimento e frete ganharam alguns).
- GUIA/CLAUDE.md não foram atualizados (ainda falam da v65).

## Como trazer, se o dono aprovar

Por partes, cada uma num commit e testada no jogo: 1) mochila + CNH (só interface, menor risco); 2) DANFE/maquininha
e YouTube; 3) PRF com as correções 2–4 e desligada por padrão; 4) mangueiras como opção. Em todas, os campos do
Bridge refeitos sobre a v67.

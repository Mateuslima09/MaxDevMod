# Organização do projeto MaxDevMod: análise e plano

Data: 01/12/2026. Só análise: nada foi movido, renomeado ou apagado para escrever este documento.

## Andamento

- **Fase B feita em 01/12/2026:** `Documents\ATS-CarPlay` -> `Documents\MaxDevMod`, `westplay-base` -> `codigo`.

- **Fase A feita em 01/12/2026:** sobras da pasta de cima movidas para `arquivo` (com um LEIA.md) e `pesquisa`;
  endereço do GitHub neste PC trocado para `MaxDevMod.git`; links de Suporte (motor, manual e 42 arquivos de idioma) para
  `github.com/Mateuslima09/MaxDevMod`; pacote npm `maxdevmod` e `npm run build` consertado; apagadas as branches
  `ats-port`, `chore/graphify-setup`, `local/sem-tela-cheia` e `local/tiktok-nota-fiscal-engate` (todas já no `main`).
- **Achado na Fase A:** 57 dos 532 testes da interface já falhavam antes (a mesma conta no último commit, sem as
  mudanças): `words.test` (40, idiomas da janela antiga com chaves faltando), `connectHost` (8), `store` (5),
  `prefs` (2, conversão de moeda do Nupay), `playsHere` (2). Entram na Fase C: consertar antes de ligar a conferência
  automática.

- **Fase C feita em 01/12/2026:**
  - Todos os testes passam: interface 532/532 (eram 475) e Rust 800/800 (eram 798). Os que falhavam estavam desatualizados,
    não o código: a moeda do Nupay (desde a 2.5.0 o valor é o do jogo, sem conversão; a moeda escolhida só muda o
    símbolo — se um dia quiser a conversão de volta, é decisão sua), o recado de configurações do motor (ganhou o HUD de
    câmbio e os faróis), a tela da Setra que também serve o Volvo FH23, os sons novos do lava-jato e da lanterna, e os
    textos novos dos idiomas da janela antiga.
  - Dois consertos de verdade no código: `store.ts` só usa eventos da janela quando eles existem, e qualquer texto que
    faltar num idioma agora aparece em inglês, nunca em branco.
  - As sondas desligadas do retrovisor e da tela flutuante (limite 0) avisam o clippy que é de propósito: 0 erros no clippy.
    Ficam 192 avisos de estilo para limpar aos poucos (não quebram nada).
  - `tools\compilar.ps1`: um comando que compila tudo na ordem certa e confere que o plugin é o novo (`-Testes` roda os
    testes antes).
  - `.github/workflows/conferir.yml`: a cada envio ao GitHub, testes da interface e do Rust, tipos e clippy.

**Resumo:** o código é bom e bem testado (845 testes em Rust, 75 na interface), mas a "casa" está desarrumada:
nomes antigos em todo lugar (ATS-CarPlay, ETS-ATS-CarPlay, WestPlay), coisas soltas na pasta de cima, código do
app antigo que vai deixar de ser usado, alguns arquivos gigantes e nenhuma conferência automática a cada mudança.
Nada disso atrapalha o jogo hoje, mas deixa cada atualização mais lenta e arriscada. O plano abaixo arruma em fases
pequenas, cada uma com volta.

---

## 1. Nomes errados ou antigos

| Onde | Hoje | Deveria ser | Risco de mudar |
|---|---|---|---|
| Pasta de cima no PC | `Documents\ATS-CarPlay` | `Documents\MaxDevMod` | Médio: as conversas do Claude e a memória dele estão ligadas a esse caminho (ver Fase B) |
| Pasta do código | `MaxDevMod\codigo` | `MaxDevMod\codigo` (ou `maxdevmod`) | Médio: mesmo motivo |
| Repositório no GitHub | **já se chama `MaxDevMod`** | — | Nenhum |
| Endereço do GitHub neste PC (`origin`) | `ETS-ATS-CarPlay.git` (funciona por redirecionamento) | `MaxDevMod.git` | Baixo, mas precisa da sua permissão (o sistema bloqueou para mim) |
| Link "Suporte" no motor e no manual | `github.com/Mateuslima09/ETS-ATS-CarPlay` | `github.com/Mateuslima09/MaxDevMod` | Baixo: troca de texto (crates/motor/src/comandos.rs, docs/MANUAL.md, 42 arquivos de idioma da interface antiga) |
| Peças do código (crates) | `westplay-host`, `westplay-setup`, `westplay-plugin`... | `maxdev-host`, `maxdev-setup`... | Baixo para você (invisível), trabalho mecânico grande: 2.319 menções de "westplay" em 323 arquivos |
| Nome do pacote npm | `westplay` | `maxdevmod` | Baixo |
| Programa, plugin, pastas de dados | `westplay.exe`, `westplay.dll`, `app.westplay`, `Documents\WestPlay` | MaxDevMod | Alto: é a migração, Etapas 5 a 7 de `docs/launcher/MIGRACAO.md` |

O crédito "baseado no WestPlay, de enes-less" continua em Sobre e no LICENSE, como a licença pede.

---

## 2. Pasta de cima (`Documents\ATS-CarPlay`) desarrumada

| Item | O que é | Proposta |
|---|---|---|
| `westplay-base` | O código (o repositório) | Fica, com nome novo |
| `wp-sonda` | Cópia antiga do código para o Mapa Vivo (já foi trazido para o principal) | Apagar quando a aba do mapa terminar (já combinado) |
| `personagem_scs` | Originais dos personagens no Blender (repositório próprio) | Fica, em `MaxDevMod\personagens` |
| `reference`, `capture`, `investigation.cany`, `inbox` | Material de pesquisa e capturas | Juntar em `MaxDevMod\pesquisa` |
| `beta` | Versões beta antigas | `MaxDevMod\arquivo` |
| `MaxDevMod_2.3.2_x64-setup.exe` (30 MB) | Instalador velho | `MaxDevMod\arquivo` ou apagar |
| `build-activity.log`, `build-tiktok-live.log`, `craft.json`, `feed.json`, `usage.json` | Sobras de compilações e ferramentas | `MaxDevMod\arquivo` ou apagar |

---

## 3. Dentro do código

### 3.1 Código que vai deixar de ser usado
- `app/` (417 linhas) e a interface antiga `ui/src/companion/` (**30.727 linhas**, em 42 idiomas): é a janela do
  app antigo. Com o Launcher fazendo tudo (Etapa 8), isso sai: um terço da interface a menos para manter.
- `crates/plugin/src/mapa_vivo_sonda.rs`: a "sonda" de investigação do Mapa Vivo. Quando o Mapa Vivo estiver firme,
  a gravação passa a ser chamada direto e a sonda sai.

### 3.2 Arquivos gigantes (difíceis de mexer sem quebrar)
| Arquivo | Linhas | Proposta |
|---|---|---|
| `crates/mapdata/src/area.rs` | 5.345 | **Feito (01/12, Fase E):** virou a pasta `area/` com 7 partes: `mod.rs` (a exportação, 815), `water.rs` (água e chão, 668), `items.rs` (o que cada item desenha, 333), `places.rs` (lugares e nomes, 437), `roads.rs` (linhas das estradas, 830), `junctions.rs` (junções, 1.065) e `tests.rs` (os 167 testes, 1.217). Nada mudou no mapa |
| `crates/host/src/lib.rs` | 3.696 | Continuar a divisão começada na 3.0 (laço principal × mensagens × contas) |
| `crates/plugin/src/character/mod.rs` + `freight.rs` | 2.471 + 2.304 | Separar andar / interagir / frete |
| `launcher/ui/app.js` | ~2.400 num arquivo só | **Feito (01/12):** dividido em 11 partes em `launcher/ui/js/` (base, telas, contas, multimídia, controles, abertura, desinstalar, admin, motor, navegação), carregadas em ordem pelo `index.html` |
| `crates/host/src/youtube.rs`, `youtube_music.rs` | 2.110 + 1.822 | Juntar o que os dois têm igual |

Regra daqui para frente: arquivo novo passou de ~1.000 linhas, divide.

### 3.3 Documentação espalhada
- 14 arquivos `TESTES.md`, um por recurso (cerca de 980 itens não testados no jogo). **Feito (01/12):** índice único
  `docs/TESTES.md`, com um roteiro rápido de 18 itens para uma sessão de jogo e a tabela de todas as listas.
- 5 documentos na raiz (ARCHITECTURE, MODULES, ROADMAP, DEPENDENCIES, CHANGELOG) + `docs/`: juntar arquitetura e
  módulos num só e deixar a raiz com README, CHANGELOG e LICENSE. **Feito em parte (01/12):** `docs/GUIA.md` é a porta de entrada
  (estrutura, funcionamento, compilar/testar/publicar, regras), ligado no `CLAUDE.md` e no README.
- `docs/MANUAL.pdf` (binário) no Git: gerar a partir do `MANUAL.md` quando precisar, em vez de guardar os dois.

### 3.4 Compilar e instalar
- Hoje são vários comandos em ordem certa (plugin, interface, app, Launcher) e uma armadilha conhecida (o plugin
  velho copiado por cima do novo). Proposta: **um comando só**, `tools\compilar.ps1`, que compila tudo na ordem,
  confere se o plugin é o novo e mostra o que mudou. O `etapa.ps1` continua para instalar.
- `npm run build` está quebrado (chama `tools/dev/sweep.ps1`, que não existe). Consertar ou tirar.

### 3.5 Conferência automática (GitHub Actions)
- Hoje o GitHub só compila quando sai uma versão (tag). Proposta: a cada envio, rodar os testes (Rust e interface) e o
  clippy, para um erro aparecer na hora e não depois no jogo. Grátis para repositório público.

### 3.6 Branches
- 8 branches neste PC. Já estão dentro do `main` e podem ser apagadas: `ats-port`, `chore/graphify-setup`,
  `local/sem-tela-cheia`, `local/tiktok-nota-fiscal-engate`, `gps/mapa-vivo-sonda` (esta só depois de apagar o `wp-sonda`).
- `arch/maxdev-3.0-prep` está dentro de `launcher/prototipo`. Depois dos seus testes no jogo, `launcher/prototipo` vira
  o novo `main` e as outras saem.

### 3.7 Espaço em disco
- `target` com 60 GB (já combinado: limpar quando a aba do mapa terminar) e desligar o cache de compilação de teste
  para não voltar a crescer.

---

## 4. Plano em fases

| Fase | O que | Risco | Precisa |
|---|---|---|---|
| **A** | Arrumar a pasta de cima (mover sobras para `arquivo`/`pesquisa`), trocar o endereço do GitHub neste PC, links de suporte para `MaxDevMod`, consertar `npm run build`, apagar branches já juntadas | Baixo, tudo com volta | Seu OK |
| **B** | Renomear `ATS-CarPlay` → `MaxDevMod` e `westplay-base` → `codigo` | Médio | Todas as abas do Claude fechadas; copiar a memória do Claude para o caminho novo; refazer o `wp-sonda` (ou apagá-lo antes) |
| **C** | Consertar os 57 testes da interface que já falham; um comando de compilar; testes automáticos no GitHub | Baixo | — |
| **D** | Renomear as peças `westplay-*` → `maxdev-*` (invisível para o jogador) | Baixo, trabalho grande e mecânico | Fazer junto com a Etapa 7 da migração (plugin novo), para mexer uma vez só |
| **E** | Dividir os arquivos gigantes, um por vez, com testes antes e depois | Baixo por arquivo | Fazer quando cada parte for mexida de novo |
| **F** | Tirar `app/` e a interface antiga | Médio | Depois da Etapa 8 (instalador do Launcher) e do app antigo desinstalado |

## 5. O que só você decide
1. Nome da pasta do código: `codigo`, `maxdevmod` ou outro?
2. As sobras da pasta de cima (instalador 2.3.2, logs, `beta`): guardar em `arquivo` ou apagar?
3. Posso apagar as branches que já estão dentro do `main`?
4. Quando fazer a Fase B (renomear as pastas): precisa de um momento com todas as abas do Claude fechadas.

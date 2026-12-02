# MaxDevMod Launcher

A porta de entrada do MaxDevMod. É um programa separado do app: ele **não altera** o app (`app/`), o plugin
(`crates/plugin`) nem nada do jogo. Usa a detecção de jogo que já está em produção (`crates/setup`).

## Estado atual (0.3.0)

| Recurso | Estado |
|---|---|
| Identidade visual própria (grafite, vermelho de ação, prata, faixas de velocidade) | pronto |
| Detecção de ETS2/ATS (Steam, programas instalados, pasta escolhida à mão) | pronto, só leitura |
| Plugin em cada jogo comparado com o do app instalado | pronto, só leitura |
| App MaxDevMod instalado e instalação antiga do WestPlay | pronto, só leitura |
| Conflito com outros apps de tela (YMN One) | pronto |
| Abrir o MaxDevMod | pronto |
| Histórico e registros (sem nome de usuário, nada enviado) | pronto |
| Uma instância por vez | pronto |
| O Launcher se atualiza pelas releases assinadas (manifesto, SHA-256, backup, rollback, cancelar; troca o próprio executável e reinicia) | 0.4.1; testado ponta a ponta numa cópia, falta a primeira release de verdade |
| Restaurar atualização interrompida | pronto |
| Detalhes da atualização (o que muda: Launcher, plugin, telas) e "Instalar sozinho" (liga/desliga em Configurações) | 0.4.1 |
| Relatório para o suporte (Configurações, Histórico, Administrador): um `.txt` com o registro do Launcher, logs do plugin/app/jogo e os problemas comuns já apontados, sem o nome de usuário | 0.4.1 |
| Contas (YouTube/YouTube Music, Spotify, TikTok, Apple Music): entrar e sair no mesmo perfil que o jogo usa | pronto; só com o MaxDevMod fechado |
| Aviso de versão nova (ao abrir e a cada 6 h, pode desligar) | pronto (depende da chave) |
| Multimídia: papel de parede (adicionar, usar, remover), com o código do próprio app | pronto; escolher só com o MaxDevMod fechado |
| Controles: abrir/fechar com o jogo, tecla da tela, atalhos, Modo Personagem, recursos (com o código do app) | pronto; salvar só com o MaxDevMod fechado |
| Abertura animada "Ignição" (estrada com rastros de luz, clarão, logo montado por partículas com as cores reais; ~3 s, 60 fps; clique pula). Opções: Caminhão, Velocímetro, Desligada | pronta |
| Ferramenta de publicação (`maxdev-publicar`) e roteiro `tools/publicar-launcher.ps1` | prontos |
| Primeira instalação pelo Launcher (atalhos, desinstalador) | Etapa 8: `tools/instalador.ps1` monta o instalador (`tauri.instalador.conf.json`, `instalador/hooks.nsh`); falta o teste do zero |
| Reparar pelo manifesto | ainda não |

## Compilar

O Launcher compila com `cargo`, sem o Tauri CLI (a feature `custom-protocol` já embute a interface de `ui/`):

```powershell
cargo build --release -p maxdev-launcher
```

Sai em `target/release/maxdev-launcher.exe`. O `.taurignore` da raiz faz o `npx tauri build` do app ignorar esta
pasta, então o build e o release do app continuam exatamente como antes.

## Revisar a interface no navegador

```powershell
node launcher/tools/servir.mjs
```

Abra `http://127.0.0.1:5180`. Sem o Tauri, a interface roda em "prévia", com dados simulados e um seletor de estado
no canto (tudo pronto, carregando, sem jogo, sem app, plugin diferente, jogo aberto, instalação antiga + conflito,
erro).

## Estrutura

- `src/main.rs`: janela, comandos e bloqueio de segunda instância.
- `src/atualizacao.rs`: o fluxo das 8 etapas. `src/manifesto.rs`, `src/confianca.rs`, `src/pacote.rs`,
  `src/instalador.rs`: regras, assinatura, download e troca com rollback. Ver docs/launcher/UPDATE-PROTOCOL.md.
- `src/bin/publicar.rs`: monta pacote e manifesto de uma release; `tools/publicar-launcher.ps1` faz a release
  inteira (compila, monta, assina com a senha do dono, publica como Latest). Notas em `notas/<versao>.md`.
- `chave.pub`: chave **pública** do MaxDevMod (vazia = atualizações desligadas).
- `src/contas.rs` + `src/janelas.rs`: contas (perfis do app, login, cookies), papel de parede, preferências.
- `src/config_app.rs`: configurações do app que o Launcher pode mudar (lista `PERMITIDAS`) e a marca de abrir com o jogo.
- `src/papel.rs`: papel de parede pelo `westplay_host::customize` e `settings` (o mesmo código do app).
- `src/deteccao.rs`: tudo o que é lido do PC (somente leitura).
- `src/registro.rs`: registro de operações em `%LOCALAPPDATA%\MaxDevMod Launcher\registro`.
- `src/versao.rs`: versão de um `.exe`.
- `ui/`: interface (HTML, CSS e JS puros, sem dependências). Identidade em `ui/estilo.css`. O código fica em
  `ui/js/`, uma parte por arquivo (`00-base.js` … `10-navegacao.js`), carregadas em ordem pelo `index.html`: arquivo
  novo entra na lista dele, na posição certa.

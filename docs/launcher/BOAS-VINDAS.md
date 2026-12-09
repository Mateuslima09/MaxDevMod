# Boas-vindas (09/12/2026)

Uma apresentação do MaxDevMod que aparece **só na primeira instalação**, depois da animação de entrada. Quatro passos,
como quatro marchas: a marca, **gratuito de verdade** (com o aviso de golpe e o link da página oficial), o que vem no
caminhão e a partida (o botão **Partida** leva à tela Instalação).

- Tela: `launcher/ui/js/13-boas-vindas.js` e `launcher/ui/boas-vindas.css`.
- Quem decide se aparece: `launcher/src/boas_vindas.rs`. O arquivo `boas-vindas.txt` em
  `%LOCALAPPDATA%\MaxDevMod Launcher` diz `mostrar` (primeira vez, ainda não vista) ou `vista`. Sem ele, só é a
  primeira vez se a pasta não tiver o registro (`registro\launcher.log`) nem `config.json`: **quem já usava o Launcher
  não vê**. Fechar o Launcher sem ver deixa para a próxima abertura; Pular, Partida ou "Só quero explorar" marcam como
  vista.
- Ver de novo: Configurações › Animação de entrada › Boas-vindas › **Ver de novo**.
- Prévia no navegador: `node launcher/tools/servir.mjs` → `http://127.0.0.1:5180` (aparece sempre na prévia;
  `?semboasvindas` tira).
- Teclado: → e Enter avançam, ← volta, Esc pula. Com "menos movimento" no Windows, sem animações.

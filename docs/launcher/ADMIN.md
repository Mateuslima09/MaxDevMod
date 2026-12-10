# Modo administrador do Launcher

Tela **Administrador** (cadeado no menu). Só abre com a senha do dono. Ferramentas de teste no save do jogo:
dinheiro, níveis, pontos de habilidade, habilidades (ADR e as outras cinco), comprar e melhorar garagens.

## Como a senha é protegida

- A senha **não está escrita** em lugar nenhum (código, interface, .exe). O código guarda só o resultado de
  PBKDF2-HMAC-SHA256 com 600 mil iterações e um sal aleatório (`launcher/src/admin.rs`, `SAL` e `HASH`).
- A comparação é em tempo constante. Cada senha errada espera 0,8 s; 5 erros seguidos travam por 2 minutos.
- A liberação fica no Rust (`launcher/src/modo_admin.rs`): cada comando confere de novo. Mexer na tela pelo
  JavaScript não dá acesso. Fechar o Launcher ou "Sair do modo administrador" bloqueia de novo (com a senha
  desligada, abrir o Launcher de novo libera sozinho; veja abaixo).
- Limite honesto: é um programa que roda no PC da pessoa. Ninguém lê a senha, mas alguém que altere o .exe
  (engenharia reversa) poderia pular a tela. Para testes isso basta; não guarde nada secreto atrás dela.

## Desligar a senha e redefinir (dentro do modo administrador)

No cartão **Senha** da tela Administrador (só aparece depois de entrar):

- **Pedir a senha** (chave): desligada, o Launcher abre a tela Administrador direto **neste PC e nesta conta do
  Windows**. Ligada de novo, volta a pedir. "Sair do modo administrador" bloqueia até o Launcher ser aberto outra vez.
- **Redefinir senha**: troca por uma senha escolhida pelo dono (mínimo 4 caracteres). A senha original **continua
  abrindo**, para o caso de esquecer a nova. "Voltar para a senha original" desfaz.

Fica em `%LOCALAPPDATA%\MaxDevMod Launcher\admin.json` (`launcher/src/admin_senha.rs`). Apagar esse arquivo volta
tudo ao normal (senha original, sendo pedida). Um `admin.json` copiado ou montado à mão não abre nada:

- senha desligada = a senha original protegida pelo Windows (DPAPI, presa à conta do Windows deste PC), conferida com
  o `HASH` a cada abertura;
- senha redefinida = sal + conferência da senha nova (PBKDF2, 600 mil iterações) e a senha original cifrada com a
  chave da senha nova; entrar com a nova abre a original, que é conferida com o `HASH`.

Ou seja, só quem sabe a senha original consegue montar esse arquivo.

## Trocar a senha original (no código)

No PowerShell, na raiz do projeto (troque `NOVA_SENHA`):

```powershell
node -e "const c=require('crypto');const s=c.randomBytes(16);console.log(s.toString('hex'));console.log(c.pbkdf2Sync(process.argv[1],s,600000,32,'sha256').toString('hex'))" "NOVA_SENHA"
```

A primeira linha vai em `SAL`, a segunda em `HASH` (`launcher/src/admin.rs`). Compile de novo. Para conferir:
`$env:MAXDEV_SENHA_TESTE='NOVA_SENHA'; cargo test -p maxdev-launcher --lib admin`.

## O que cada ferramenta faz no save

Tudo no `game.sii` do save escolhido, decriptado para texto (o jogo lê igual). Só com o ETS2/ATS fechado. Antes de
gravar, cópia em `Documentos\MaxDevMod-backups\admin\<horário>\` (com `origem.txt` dizendo de onde veio). Para
desfazer: copie o arquivo de volta para o caminho do `origem.txt`.

| Ferramenta | No save |
|---|---|
| Dinheiro | `bank.money_account` (+ valor; limite ±2 bilhões) |
| Níveis / pontos | `economy.experience_points` até o nível pedido; também `cached_experience` no `profile.sii`. Cada nível = 1 ponto |
| Habilidades | `economy.adr` (bits: 1 explosivos, 2 gases, 4 líquidos infl., 8 sólidos infl., 16 tóxicos, 32 corrosivos) e `long_dist`, `heavy`, `fragile`, `urgent`, `mechanical` (0 a 6) |
| Comprar garagem | `garage.<cidade>.status` (6 minúscula, 2 pequena, 3 grande) e vagas `vehicles`/`drivers` vazias; vira sede se não houver |
| Melhorar garagem | minúscula → pequena → grande, mantendo caminhões e motoristas |

O nível é estimado pela tabela do jogo (trucksimulator.wiki.gg, "Levels"): exato nos marcos (5, 10, 15…, 100), e
entre eles um pouco acima do real, para o nível pedido ser sempre alcançado.

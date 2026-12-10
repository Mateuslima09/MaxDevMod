# Modo administrador do Launcher

Tela **Administrador** (cadeado no menu). Só abre com a senha do dono. Ferramentas de teste no save do jogo:
dinheiro, níveis, pontos de habilidade, habilidades (ADR e as outras cinco), comprar e melhorar garagens. E as
**chaves das sondas e diagnósticos** do plugin (abaixo).

## Sondas e diagnósticos (09/12/2026)

O jogo ficou pesado nas cidades com vários testes ligados ao mesmo tempo. Regra do projeto: toda sonda ou
diagnóstico nasce atrás de uma chave aqui, **desligada por padrão**. Cada sonda só roda com a **chave geral** e a
**dela** ligadas. Com o MaxDevMod aberto a mudança vale na hora no jogo (não precisa reiniciar); sem ele, fica
gravada para a próxima vez.

Caminho: a tela chama `admin_sondas` (só com a senha conferida no Rust) → grava `probes` em `settings.json`
(`config_app::SO_ADMIN`: a tela comum de Configurações não consegue mudar) → o motor põe em `HostBlock::probes`
(Bridge v66+) → o plugin lê uma vez por quadro (`crates/plugin/src/probes.rs`).

| Chave | O que faz | Custo ligada |
|---|---|---|
| Banco do motorista | `character/seat_probe.rs`: ~1 MB da memória lido 5×/s na cabine | alto |
| Animação do personagem | `character/probe.rs`: lê o tempo da animação; cria 2 personagens a mais, uma vez por partida | médio |
| Medições do andar | `character/meter.rs`: mede cada quadro a pé e escreve no log | baixo |
| Retrovisores | `mirror_probe.rs`, `mirror_camera_probe.rs` (e a busca na memória): copiam quadros da GPU ao dar ré, travando o quadro | alto |
| Consultas da placa de vídeo | `query_probe.rs`: os 4 ganchos dele só são feitos quando ela liga pela primeira vez | médio |
| Interface e retrovisores virtuais | `hide_virtual.rs`: grava os desenhos da interface num arquivo | médio |
| Câmera de ré | `rear_camera.rs`: grava o que é desenhado na câmera num arquivo | alto |
| Sujeira | `dirt_probe.rs` (resumo a cada 90 s, amostra da cena a cada 600 quadros) e `dirt_trace.rs` (com Ver peças) | médio |
| Freio | logs da fumaça (a cada 3 s) e da fadiga (a cada 1 s) | baixo |
| Luz de teto | logs a cada 10 s | baixo |
| Tela flutuante | contagem da procura da cabine e log a cada 10 s | baixo |
| Texturas | inventário de toda textura criada, `textures.txt` regravado a cada 5 s | baixo |
| Mapa Vivo | `mapa_vivo_sonda.rs`: só o relatório do que foi achado (`logs\mapa-vivo-sonda-5.txt`, partes 5 a 7) | baixo, uma vez |

O que **não** tem chave, por ser recurso: a procura da cabine da tela flutuante (a luz de teto depende dela), a tabela
de shaders da sujeira (reconhece a pintura pelo material), a leitura do Mapa Vivo (o mapa gravado em
`Documentos\MaxDevMod\mapa-vivo\ultimo.txt` toda partida, de onde o app monta o mapa; fora do TruckersMP), os ganchos de desenho em `mirror_camera_probe.rs` (servem à
sujeira, à câmera de ré e à tela flutuante) e a amostra de profundidade da fumaça. Desligada, uma sonda custa só a
leitura de um número por chamada.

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

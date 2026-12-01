# Mapa Vivo — fase 1: a sonda

Instalada em 30/11/2026. Branch `gps/mapa-vivo-sonda`, na pasta `..\wp-sonda`: a 2.5.3 estável (`main`) mais a sonda,
sem a reorganização 3.0. Nada commitado.

## O que ela faz

Uma vez por sessão do jogo (tentando por volta de 30 s, 1 min 30 e 3 min de jogo), numa linha de execução própria,
**só lendo** a memória com `ReadProcessMemory` (um endereço inválido dá erro, não derruba o jogo), e sem chamar
nada do jogo:

1. lista as classes do jogo ligadas ao mapa, pela informação de tipo (RTTI) do executável;
2. acha o objeto central do jogo (como o plugin já acha para a rota) e os arrays que ele guarda;
3. acha a tabela de nós do mapa e confere com os nós da rota (os pontos de passagem e o próximo nó);
4. escreve nós e itens do mapa (estradas, cruzamentos, cidades) campo a campo, com o que cada campo parece ser.

Resultado: `Documents\WestPlay\logs\mapa-vivo-sonda.txt`, e uma linha `mapa vivo:` no `plugin.log`.

Só roda se existir `Documents\WestPlay\mapa_vivo_sonda.txt` (a marca). **Nunca no TruckersMP.**

## Para o teste

1. Abra o ETS2 no perfil **"Eu PRO"** (Mapa Eldorado, com o ModFy aberto como sempre).
2. Entre no jogo e **marque um destino** no mapa do jogo, ou pegue um frete: a rota serve para a conferência.
3. Dirija normalmente por **uns 4 minutos**.
4. Feche o jogo e avise. Se der, repita no perfil "Minas gerais".

## Desfazer

- Desligar a sonda: apague `Documents\WestPlay\mapa_vivo_sonda.txt`.
- Voltar o plugin de antes: os originais estão em `Documents\WestPlay\backup-antes-da-sonda-2026-11-30`
  (copie `ets2-…`, `ats-…` e `app-…` de volta para `…\Euro Truck Simulator 2\bin\win_x64\plugins\westplay.dll`,
  `…\American Truck Simulator\bin\win_x64\plugins\westplay.dll` e `%LOCALAPPDATA%\MaxDevMod\westplay.dll`).

## Resultado da sonda 1 (30/11/2026, ETS2 1.62.3.3, perfil "Minas gerais", ModFy)

- Tabela de nós achada em `objeto central + 0x38` (array_t: dados `+0x08`, quantidade `+0x10`): **49.876 nós**.
- Nó (0x40 bytes): `+0x00` posição x, y, z (i32, 1/256 m); `+0x0C` flags; `+0x10` rotação (quaternion, 4 f32);
  `+0x20` item à frente; `+0x28` item atrás; `+0x30` id (u64); `+0x38` flags.
- O item à frente de um nó é o item atrás do vizinho: é o trecho de estrada entre os dois.
- O jogo não traz RTTI das classes do mapa (só 251 vtables, nenhuma do mapa): tipos reconhecidos pela estrutura.
- Leitura em 0,7 s, jogo estável.

## Sonda 2 (instalada em 30/11/2026)

Junta todos os itens ligados aos nós, agrupa por tipo (vtable), conta quantos nós cada um liga e onde ficam as
referências aos nós (ponteiro, id, array). Saída: `logs\mapa-vivo-sonda-2.txt`. Mesmo teste: jogo num perfil
protegido, destino marcado, uns 4 minutos.

## Resultado da sonda 2 (30/11/2026, Minas Gerais, 47.943 nós)

32.348 itens ligados aos nós, 25 tipos. Os principais:

- `+0x22f5c10`: 11.370 itens, sempre 2 nós em `+0x60`/`+0x68` — **estradas** (0x150 bytes; caixa envolvente em
  floats a partir de `+0x0C`; id em `+0x40`; `+0x78` provável tipo da estrada).
- `+0x22e92e8`: 557 itens, de 2 a 12 nós numa lista (`array_t` em `+0x68`: dados `+0x70`, quantidade `+0x78`) —
  **cruzamentos (prefabs)**; `+0x48` cidade (token "divinopolis"), `+0xB8` empresa (token "postosoberan"),
  `+0x58` provável modelo do cruzamento.
- `+0x2305bf8` (6.079, 2 nós), `+0x2296be8` (3.632, 2 a 6 nós), `+0x2304cc0` (499, 4 a 64 nós em listas) e
  ~5 mil itens de 1 nó (objetos soltos): a identificar.

## Sonda 3 (instalada em 30/11/2026)

Abre o tipo de cada estrada (`+0x78`) e o modelo de cada cruzamento (`+0x58`), agrupados, com um nível de
ponteiros por dentro. Saída: `logs\mapa-vivo-sonda-3.txt`.

## Resultado da sonda 3 (30/11/2026, ETS2 1.62.3.3, perfil "Minas gerais", 49.876 nós, 33.882 itens)

Leitura feita aos 49 s de jogo, conferência 2 de 2 nós da rota. Três descobertas:

### 1. Todo item diz o próprio tipo (a chave para o resto)

O byte `+0x0A` de cada item (dentro do campo `+0x08`) é o **número do tipo do item do próprio jogo**, o mesmo
dos arquivos de setor que o `crates/mapdata` já lê (`sector.rs`, `item_type`). Os 25 tipos achados batem um a um:

| tipo | vtable | itens | o que é |
|---|---|---|---|
| 3 | `+0x22f5c10` | 11.370 | estrada |
| 44 | `+0x2305bf8` | 6.801 | curva (muros, cercas, guard-rails) |
| 2 | `+0x2300ab0` | 3.754 | building (fileiras de prédios) |
| **4** | **`+0x2296be8`** | **3.632** | **prefab (cruzamentos, postos, empresas)** |
| 5 | `+0x22ee408` | 2.742 | modelo solto |
| 36 | `+0x22e1fe0` | 1.771 | road side |
| 6 | `+0x22e92e8` | 557 | **empresa** (não cruzamento, como a sonda 2 supôs) |
| 42 | `+0x2304cc0` | 499 | área do mapa (polígono) |
| 1 | `+0x2301178` | 491 | terreno |
| 12 | `+0x22fbef8` | 73 | **cidade** |
| 18 | `+0x2302438` | 184 | ícone no mapa (map overlay) |
| 7, 9, 11, 21, 22, 23, 34, 38, 39, 40, 41, 46, 47, 48 | | poucos | serviço, mover, ambiente, som, garagem, câmera, gatilho, regra de trânsito, bezier, compound, trajetória, cutscene, hookup, visibilidade |

Cabeçalho comum: `+0x00` vtable, `+0x08` tipo e flags, `+0x0C` caixa envolvente (floats), `+0x40` uid do item
(o mesmo formato dos uids dos arquivos de setor).

Com isso a fase 2 não depende de vtable (que muda a cada versão do jogo): basta ler o tipo.

### 2. Estradas: o tipo está identificado

`estrada +0x78` aponta para o **modelo da estrada** (o `road_look` / road template do 1.62), com nome legível:

- `modelo +0x18`: nome, por exemplo `"balt road 1 tmpl"` (1.375 estradas), `"balt hw 2 lanes one way tmpl"`
  (1.238), `"balt road 1 dirt minim tmpl"` (1.035), `"balt EXPRESSWAY 1 lanes one way tmpl"` (1.026),
  `"balt road 2 narrow one way tmpl"` (945), `"balt EXPRESSWAY 2 lanes one way tmpl"` (640).
- `modelo +0x160`: o arquivo do modelo, por exemplo `"/road_template/balt/balt_road_1.pmd"`.
- 99 modelos diferentes no mapa todo. O mapa de MG usa os modelos do jogo base (Bálticos), que o MaxDevMod já
  sabe ler dos arquivos abertos: o nome liga a estrada à definição do jogo (faixas, classe, mão única).

Estrada completa para desenhar: nós `+0x60`/`+0x68` (sonda 2), modelo `+0x78` → nome. **Pronto.**

### 3. Cruzamentos: o tipo certo é outro

- O tipo `+0x22e92e8` é **empresa** (tipo 6): `+0x58` aponta para a empresa em jogo (lista ligada por `+0x128`),
  que tem a cidade (`"Campo Belo"`, `"@@CAMPO BELO@@"`, token `campobelo`) e a empresa (`"MinasVolt"`, token
  `minasvolt`). Empresas e cidades com nome já aparecem: Campo Belo, Formiga, Bom Despacho, Posto Xavante,
  Supermercados ABC, Prodoeste Pneus, Ferro Velho Bom Despacho.
- Os **cruzamentos** são o tipo 4 (`+0x2296be8`, 3.632 itens): nós direto no item, a partir de `+0x60`, 2 a 6
  ponteiros (`+0x60`, `+0x68`, `+0x70`…); `+0x98` a variante (token `default`); `+0x50`, `+0x90` e `+0xB0`
  (lista de 4) apontam para o que deve ser o **modelo do prefab**. Esses ainda não foram abertos.

### O que falta para a fase 2

1. **Modelo de cada prefab** (tipo 4): abrir `+0x50`, `+0x90`, `+0xB0`, achar o nome ou o arquivo `.ppd`.
   Se for prefab do jogo base, o MaxDevMod já lê as faixas dele dos arquivos abertos; se for prefab do próprio
   mod (criptografado), as faixas terão de vir da memória também.
2. **Cidade de cada item de cidade** (tipo 12, 73 itens): token e tamanho.
3. Cor das áreas do mapa (tipo 42) e o ícone de cada map overlay (tipo 18): enfeite, não obrigatório.
4. Lista dos 99 nomes de estrada (a sonda 3 só detalhou os 6 mais usados).

Tudo isso cabe numa **sonda 4**, achando os itens pelo número do tipo (não pela vtable).

## Sonda 4 (instalada em 30/11/2026, 20:22)

Acha os itens pelo número do tipo (`+0x0A`), não mais pela vtable, e escreve:

- a contagem de itens por tipo do jogo (serve para comparar Eldorado, MG e ATS);
- **todos** os modelos de estrada com nome, arquivo e quantas estradas usam cada um;
- nos **cruzamentos** (tipo 4): quais campos apontam para algo compartilhado (o modelo do prefab), quantos
  modelos diferentes, e os textos dentro deles (nome, arquivo `.ppd`/`.pmd`), dois níveis de ponteiro adentro;
- o mesmo para **cidades** (12), **empresas** (6), **áreas do mapa** (42) e **ícones** (18), e em que campo a
  empresa aponta para o seu prefab.

Saída: `logs\mapa-vivo-sonda-4.txt`. Teste: de preferência no perfil **"Eu PRO" (Eldorado)**, destino marcado logo
no começo, uns 4 minutos, depois fechar o jogo e avisar.

## Resultado da sonda 4 (30/11/2026, Minas Gerais de novo, 47.943 nós, 32.348 itens)

- **Tipo pelo `+0x0A`: confirmado** (25 tipos, cada um com uma vtable só).
- **Estradas** (11.370): 99 modelos. `modelo +0x18` nome, `+0x160` arquivo `.pmd` (às vezes vazio).
  `modelo +0x08`: os 16 bits de baixo são quantas estradas usam o modelo (contador, não token).
  A maioria é do jogo base (balt, blkw, ger, ibe, blke, at, fr), mas há modelos **do próprio mod**:
  `mmg road balt`, `mmg old lane …`, `Estrada Terra 01`, `Estrada Lama`, `buracos 01…23`. Para esses, faixas e
  largura vêm do nome (ou de uma leitura do modelo na memória, a fazer na fase 2).
- **Cruzamentos** (prefab, 3.632): `prefab +0x90` → **modelo do prefab** (859 modelos diferentes):
  `+0x38` arquivo `.pmd`, `+0xD0` arquivo `.ppd` (o descritor com as faixas), `+0x18` o DLC (`dlc_balt`,
  `dlc_rus`, `dlc_balkan_w`), `+0x148` nome (`"balt hw3 x r1 t narrow tmpl ru"`). Caminhos com mais de 48
  letras não apareceram (limite da sonda), mas estão lá. `prefab +0x98` variante.
  Os cruzamentos de estrada são do jogo base (o `.ppd` se lê dos arquivos abertos); os do mod são postos,
  oficinas, lombadas, hotéis, garagens (`/prefab/mapamg/…`, `/prefab/roberto/…`): para eles o `.ppd` é
  criptografado, então ficam desenhados de forma simples (ligando os nós) até lermos as faixas da memória.
- **Cidades** (73, itens de 0x60 bytes): `+0x48` → cidade (`+0x18` nome "Itauna", `+0x38` "@@ITAUNA@@"),
  `+0x50` largura e altura (f32), `+0x58` nó. Completo.
- **Empresas** (557): já descritas na sonda 3 (`+0x58` → empresa com cidade e nome). O campo do prefab da
  empresa não foi achado (não é ponteiro para o prefab): na fase 2, liga-se pela posição.
- Áreas do mapa e ícones: os nós estão, cor/ícone não ficaram claros (enfeite, fica para depois).

**Conclusão:** já há o necessário para a fase 2 desenhar o mapa: nós, estradas com modelo, cruzamentos com o
arquivo `.ppd`, cidades com nome e empresas. Falta só testar no Eldorado e no ATS.

## Sonda 4 no Eldorado (perfil "Eu PRO", 30/11/2026 20:46)

Mesmo formato, mesmas vtables: **69.550 nós**, 57.922 itens; 38.849 estradas (254 modelos, 26 do próprio
Eldorado, como `"Estrada de lama 2"` em `/road_template/eldorado/terra5.pmd`), 5.781 cruzamentos (846 modelos),
473 itens de cidade (115 cidades: "Sao Paulo", "Sorocaba", "Itapetininga"…), 473 empresas.

Diferença importante: no Eldorado muitos cruzamentos de estrada são **do próprio mod**
(`/mapaeldorado/prefab/juncao-br/…`, `/mapaeldorado/prefab/forks/…`, `/prefab/ew/…`), com `.ppd` criptografado.
Para eles, as faixas por dentro do cruzamento terão de vir da memória (o jogo tem o `.ppd` aberto).

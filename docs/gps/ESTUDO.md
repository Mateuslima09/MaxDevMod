# GPS próprio do MaxDevMod — estudo e plano

Data: 30/11/2026. Só leitura: nenhum código foi alterado neste estudo.

## 1. O que já existe (e é muito)

O MaxDevMod já tem um GPS próprio, maduro, com o visual do Apple Maps:

| Peça | Onde | O que faz |
|---|---|---|
| Mapa próprio | `crates/mapdata`, `crates/setup/src/map.rs`, `crates/host/src/maps.rs` | Montado dos arquivos do jogo, DLCs e mods de mapa abertos de cada perfil (vetorial, com prédios 3D, ícones de lugares, placas de rodovia do próprio jogo, modo noite) |
| Planejador próprio | `crates/mapdata/src/routing.rs`, `crates/host/src/planner.rs` | Rotas alternativas antes do "Ir" (mais rápida, mais curta, estradas menores), paradas no caminho, pedágios |
| Entrega ao GPS do jogo | `route_change.rs`, plugin | A rota escolhida vira a rota do jogo, presa por até 9 pontos de passagem escondidos |
| Rota do jogo lida da memória | `crates/host/src/route.rs` | Os nós da rota direto da memória do jogo (só leitura, por formato, não por endereço fixo); **já adaptado ao 1.62** (nós de 0x38 bytes) |
| Curvas e cruzamentos | `junctions.rs`, `ui/src/cabin/maps/route.ts` | A linha da rota segue as curvas da estrada e as faixas de cada cruzamento |
| Curva a curva | `guidance.ts`, `GuidanceCard.tsx`, `ManeuverGlyph.tsx` | Próxima manobra (esquerda, direita, saída, rotatória com número da saída) e a distância |
| Extras | `traffic.ts`, `truckersmp.ts`, `MapView.tsx` | Trânsito do TruckersMP na rota, limite de velocidade, bússola, busca ao longo da rota |

## 2. O problema de verdade no seu PC

Os **dois perfis do seu ETS2 estão sem mapa**:

- "Eu PRO" joga o **Mapa Eldorado** (`/map/eldorado.mbd`).
- "Minas gerais" joga o **MG Mapa Minas Gerais**.
- Os dois são protegidos pelo **ModFy**. Conferido no arquivo: começa com `RL\0RA`, e o ZIP só diz "Open your ModFy to use this Mod". O mapa fica criptografado no disco, e o `ModFy.dll`, dentro do jogo, o abre só na memória.
- Log de hoje: `the map eldorado has no roads` e `the map MinasGerais has no roads`.

Resultado: no seu jogo o Maps mostra só uma grade com a linha da rota. Todo o resto (ruas, cidades, cruzamentos, prédios, busca de lugares) não aparece. Isso vale para todo jogador de mapa brasileiro pago, que é justamente o público do MaxDevMod.

**Conclusão: a melhoria mais importante não é visual, é o mapa existir nos mapas protegidos.**

## 3. O caminho: o "Mapa Vivo", lido do que o jogo já abriu

O jogo precisa do mapa inteiro aberto na memória para funcionar: o GPS dele planeja rotas pelo mapa todo, e a tela de mapa (M) desenha tudo. O ModFy entrega o mapa aberto ao jogo, então **as estradas, os cruzamentos, as cidades e as empresas estão na memória do jogo, já abertos**.

O plano é ler essa estrutura, do mesmo jeito que o `route.rs` já lê a rota:

1. **Sondagem** (build de desenvolvimento, com você abrindo o jogo): achar na memória a tabela de nós do mapa (a mesma que o comando `goto` do console usa), os itens de estrada e de cruzamento (prefab) e as cidades/empresas. Achar **pelo formato**, nunca por endereço fixo, e conferir com o que já sabemos: os nós da rota, que já lemos, têm que estar nessa tabela.
2. **Montar o mapa** com o mesmo construtor que já existe (`crates/mapdata`): em vez de ler os arquivos, ele recebe o que veio da memória. Assim o visual, o planejador, o curva a curva e a busca funcionam iguais, de graça.
3. **Guardar no seu PC**, por perfil, para o mapa aparecer na hora da próxima vez. Ele seria refeito quando o mod mudar.

Cuidados (os mesmos do plano antigo, `docs/gps-mods-pagos/PLANO.md`):

- **Nunca quebrar a criptografia do ModFy**: não abrimos o arquivo do mod; lemos o que o próprio jogo já abriu.
- **Só para uso local**: o mapa gerado fica no PC de quem tem o mod, no formato interno do MaxDevMod, nunca num pacote (a trava da ferramenta de publicação já recusa pastas de dados) nem num arquivo para passar adiante.
- **TruckersMP**: desligar a leitura profunda da memória lá, por segurança contra o anti-cheat. Os mapas do TMP são abertos, então não fazem falta.
- **Atualização do jogo**: se o formato não bater, o recurso se desliga sozinho e o resto do app segue normal (como o `route.rs` já faz).
- **Pendência sua**: conferir os termos do Mapa Eldorado e do MG. A leitura é só para desenhar no aparelho do próprio jogador, mas vale saber o que os autores dizem.

## 4. O que deixa o GPS "top de linha" (depois que o mapa existir)

| Recurso | Hoje | Dados que já temos |
|---|---|---|
| **Voz em português** ("Em 500 metros, pegue a saída à direita") | não existe | manobras e distâncias prontas; voz do Windows em pt-BR |
| **Modo direção 3D**: câmera atrás do caminhão, inclinada, seguindo o rumo, zoom que acompanha a velocidade | o mapa é sempre visto de cima (`PITCH = 0`) | MapLibre já aceita até 70° |
| **Indicação de faixa** (quais faixas servem para a próxima manobra) | não existe | faixas de cada cruzamento (`junctions.rs`, `lanes.rs`) |
| **Placas na orientação** ("Siga pela BR-381") | as placas só aparecem no mapa | números de rodovia (`signs.rs`) |
| **Alerta de velocidade e radares** | só mostra o limite | limite pela telemetria; radares nos itens do mapa |
| **GPS do jogo ⇄ GPS MaxDevMod**: um botão para alternar | foi feito e retirado em 12/11 | o código está descrito no plano antigo e dá para refazer |
| **Paradas inteligentes**: avisar a hora de dormir e de abastecer, com pontos ao longo da rota | busca manual ao longo da rota | telemetria de descanso e combustível; postos e áreas de descanso |

## 5. Plano em fases

| Fase | O quê | Precisa de você |
|---|---|---|
| **1 — Sondagem do Mapa Vivo** | Plugin de teste que acha e confere na memória os nós, estradas, cruzamentos e cidades do Eldorado; relatório do que foi achado | Abrir o jogo no perfil Eldorado algumas vezes, quando eu pedir |
| **2 — Mapa Vivo** | Montar o mapa a partir da memória com o construtor atual; guardar local; Maps completo no Eldorado e no MG | Testar dirigindo |
| **3 — Navegação top** | Voz pt-BR, modo direção 3D, faixas, placas, alertas, GPS do jogo ⇄ nosso, paradas inteligentes | Testar e escolher a voz |

Cada fase só começa depois que a anterior estiver aprovada por você. Tudo em branch separada, sem mexer no que já funciona.

## 6. Decisões que preciso de você

1. Ler da memória o mapa protegido que o jogo já abriu, só para uso local, como descrito acima: **pode?**
2. A ordem: **começar pelo Mapa Vivo** (recomendo, porque sem ele os seus perfis ficam sem mapa) ou pela navegação top (voz e 3D), que funciona hoje só em mapas abertos (ATS e ETS2 sem mod pago).

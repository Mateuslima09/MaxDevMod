# Zoom com a rodinha do mouse no Modo Personagem (estudo, 09/12/2026)

**Feito em 09/12/2026, opção A** (o dono aprovou): `character/mod.rs` (`wheel`, `zoomed`, `eased`, `lift_at`,
`ZOOM_*`, `behind` com a distância) e `input.rs` (a rodinha tirada do jogo nos dois caminhos, só a pé e fora do
celular). O que mudou do plano: cada clique é 12 % (120 contagens; rodinha fina soma até dar um clique); perto, a câmera
sobe até 10 cm; de longe olhando para cima, a câmera nunca fica a menos de 30 cm acima dos pés (em
vez de limitar a inclinação). Em primeira pessoa a rodinha é descartada. Ajuste do dono no mesmo dia: o mais perto passou de 1,5 m para 2,3 m (do peito para cima). Teste: `docs/TESTES.md` item 25.

## Como é hoje

- A pé, a imagem é a da **câmera 0** do jogo (`debug_camera`, `character/memory.rs`), que o plugin põe onde quer a cada
  quadro.
- Em **terceira pessoa** (tecla V) a câmera fica **4,8 m atrás** do peito e 0,5 m acima (`BEHIND`, `LIFT`, função
  `behind` em `character/mod.rs`), girando em volta do personagem com o mouse.
- Já existe a **câmera que não entra nas coisas** (`pulled_in`): um raio da física do jogo do peito até a câmera; se
  bate numa parede, no caminhão ou num carro, a câmera chega mais perto na hora e volta devagar (3 m/s).
- O **mouse** a pé já é tirado do jogo: o plugin lê o X e o Y do DirectInput e zera antes do jogo ver
  (`input.rs`, quando `character::takes_mouse()`). A **rodinha** hoje não é lida nem zerada ali: vai para o jogo.
- Com o **celular, a nota ou a tela** em uso, o mouse inteiro (rodinha também) vai para a página (`take_mouse`):
  é assim que a rodinha rola as listas do celular.

## As opções

| Opção | Como | Bom | Riscos |
|---|---|---|---|
| **A. Distância da câmera (terceira pessoa)** | A rodinha muda o `BEHIND` entre ~1,5 m e ~8 m, indo suave até o valor (~0,15 s) | Só conta nossa (sem memória nova do jogo); o recuo perto de paredes já existe; é como nos jogos de terceira pessoa | Longe demais em lugar apertado: o recuo resolve, mas pode "pular" em quinas; olhando para baixo de longe, a câmera pode ir ao chão (limitar a inclinação com a distância) |
| **B. Campo de visão (FOV) da câmera** | Achar onde a câmera guarda o FOV e mudar (zoom de binóculo, também em primeira pessoa) | Zoom de verdade, inclusive em primeira pessoa | Endereço desconhecido: precisaria de uma sonda (atrás de chave); se não voltar ao normal, o jogo fica com o FOV errado; os balões 3D do plugin (abastecimento, PRF) usam FOV fixo de 55° (`fuel_bubble.rs`) e ficariam fora do lugar |
| **C. A + troca de pessoa** | A de antes, e rolar para perto até o fim passa para primeira pessoa (e para trás volta) | Natural, dispensa o V para quem usa a rodinha | Passar de pessoa sem querer; o V continua para quem prefere |

## A rodinha sem quebrar nada

- Tirar a rodinha do jogo **só** quando o plugin já tira o mouse a pé (`takes_mouse()`), e **não** quando o celular,
  a nota ou a tela estão com o mouse (`interaction_active()`): a rodinha continua rolando o celular.
- Ler nos dois caminhos que o X e o Y já usam: o imediato (`GetDeviceState`) e o com buffer (`GetDeviceData`), como
  `look()` faz, e zerar a rodinha antes do jogo ver.
- No jogo, a pé, a rodinha não faz nada útil hoje (a câmera é a nossa), então tirar não perde função.
- Com o jogo pausado (menu, mapa) nada muda: `takes_mouse()` já é falso.

## Limites e volta suave

- De 1,5 m a 8 m; começa em 4,8 m (o de hoje); cada clique da rodinha ~12 % mais perto ou longe.
- Ir até o valor com suavização exponencial (~0,15 s), para não dar trancos.
- Guardar a última distância enquanto o jogo estiver aberto (como já é com a terceira pessoa, `THIRD_PERSON_LAST`).
- Perto de 1,5 m, levantar um pouco o ponto de mira (ombro), para a cabeça não tapar tudo.
- O recuo das paredes (`pulled_in`) continua mandando: a distância escolhida é o máximo.

## Recomendação

**Opção A** (distância em terceira pessoa), com a rodinha tirada do jogo só a pé e fora do celular, limites de 1,5 a
8 m e volta suave. É a de menor risco: não lê memória nova do jogo, reaproveita o recuo nas paredes e não mexe nos
balões 3D. A troca automática de pessoa (C) pode vir depois, se o dono quiser. O FOV (B) só com uma sonda antes, e
com cuidado com os balões.

Estimativa: pequena (uma tarde), com testes da conta da distância e do recuo.

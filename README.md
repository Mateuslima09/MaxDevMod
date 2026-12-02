<p align="center">
  <img src="docs/readme/hero.jpg" width="100%" alt="MaxDevMod: o Launcher no Windows, a central multimídia na tela da cabine e o celular dentro do jogo">
</p>

<p align="center">
  <a href="https://github.com/Mateuslima09/MaxDevMod/releases/tag/launcher-v0.4.0"><img alt="Baixar o Launcher 0.4.0" src="https://img.shields.io/badge/baixar-Launcher%200.4.0-e2242b?style=for-the-badge&logo=windows&logoColor=white"></a>
  <a href="https://maxdevmod.com.br"><img alt="Site oficial" src="https://img.shields.io/badge/site-maxdevmod.com.br-16191e?style=for-the-badge"></a>
  <img alt="ETS2 e ATS 1.62" src="https://img.shields.io/badge/ETS2%20%C2%B7%20ATS-1.62-16191e?style=for-the-badge">
  <img alt="Windows 10 e 11, 64 bits" src="https://img.shields.io/badge/Windows-10%20%C2%B7%2011-16191e?style=for-the-badge">
  <a href="LICENSE"><img alt="Licença GPL-3.0" src="https://img.shields.io/badge/licen%C3%A7a-GPL--3.0-16191e?style=for-the-badge"></a>
</p>

<p align="center">
  <a href="#-comece-em-3-passos">Começar</a> ·
  <a href="#-como-funciona">Como funciona</a> ·
  <a href="#-o-launcher">O Launcher</a> ·
  <a href="#-na-cabine">Na cabine</a> ·
  <a href="#-novidades-do-launcher-040">Novidades</a> ·
  <a href="#-caminhões-compatíveis">Caminhões</a> ·
  <a href="#-perguntas-frequentes">Perguntas</a> ·
  <a href="#-para-desenvolvedores">Desenvolvedores</a>
</p>

<br>

O **MaxDevMod** coloca uma central multimídia de verdade na tela da cabine do **Euro Truck Simulator 2** e do
**American Truck Simulator**: GPS com o mapa do seu próprio jogo, música, YouTube, um celular dentro do jogo que
também abre no seu celular real, gestão da empresa ao vivo, câmera de ré, freios que esquentam e o **Modo Personagem**
para descer do caminhão e andar a pé.

Tudo começa pelo **MaxDevMod Launcher**: um programa só, que encontra os seus jogos, instala o plugin, abre o jogo com
um clique e mantém tudo em dia.

> [!TIP]
> **Novo aqui?** Baixe o Launcher em **[maxdevmod.com.br](https://maxdevmod.com.br)**. Ele cuida do resto.

<br>

## 🚀 Comece em 3 passos

<table>
  <tr>
    <td width="33%" valign="top">
      <h3>1 · Baixe</h3>
      Pegue o <b>MaxDevMod Launcher</b> no <a href="https://maxdevmod.com.br">site</a> ou na
      <a href="https://github.com/Mateuslima09/MaxDevMod/releases/tag/launcher-v0.4.0">página da versão 0.4.0</a>
      (<code>MaxDevMod-Launcher_0.4.0_x64-setup.exe</code>, 45 MB).
    </td>
    <td width="33%" valign="top">
      <h3>2 · Instale</h3>
      Com o ETS2 e o ATS <b>fechados</b>, rode o instalador. Ele não pede administrador e cria o atalho
      <b>MaxDevMod Launcher</b>.
    </td>
    <td width="33%" valign="top">
      <h3>3 · Jogue</h3>
      Abra o Launcher, confira se o plugin está <b>Em dia</b> e clique em <b>Jogar ETS2</b> ou <b>Jogar ATS</b>. A tela
      do caminhão liga junto.
    </td>
  </tr>
</table>

> [!NOTE]
> O instalador ainda não tem assinatura digital. Se o Windows SmartScreen avisar, clique em **Mais informações →
> Executar assim mesmo**. O código de tudo o que ele instala está neste repositório.

<br>

## 🧩 Como funciona

<p align="center">
  <img src="docs/readme/arquitetura.jpg" width="100%" alt="Launcher no Windows, plugin dentro do jogo e as telas da cabine, do celular e do volante">
</p>

| Peça | Onde fica | O que faz |
|---|---|---|
| **Launcher** (`MaxDevMod.exe`) | `%LOCALAPPDATA%\Programs\MaxDevMod` | Acha os jogos, instala e confere o plugin, roda o motor que alimenta as telas, guarda suas contas e configurações e cuida das atualizações. |
| **Plugin** (`maxdevmod.dll`) | `bin\win_x64\plugins` de cada jogo | Carregado pelo próprio jogo. Lê o caminhão ao vivo e desenha o MaxDevMod na tela real da cabine. |
| **Telas** | Cabine, celular do jogo, seu celular, volante | Onde você usa tudo: a central no painel, o celular com <kbd>Alt</kbd>+<kbd>4</kbd> e o celular de verdade pelo QR Code. |

O Launcher e o plugin conversam só dentro do seu PC. O celular real usa a sua rede Wi-Fi local. Nada passa por
servidores do MaxDevMod, porque eles não existem.

<br>

## 🖥️ O Launcher

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/readme/launcher-visao-geral.jpg" width="100%" alt="Visão geral do Launcher: tudo pronto para jogar">
      <h3>Visão geral</h3>
      O estado de tudo em um olhar: tela do caminhão ligada, plugin em dia nos dois jogos, versão instalada e os botões
      <b>Jogar ETS2</b> e <b>Jogar ATS</b>.
    </td>
    <td width="50%" valign="top">
      <img src="docs/readme/launcher-tela.jpg" width="100%" alt="Tela do caminhão: motor, jogo e tela ao vivo">
      <h3>Tela do caminhão</h3>
      Veja ao vivo se o jogo está conectado e a tela desenhando (60 quadros/s). Divida com o mapa do jogo, escolha a
      resolução (até Ultra) e o que fazer com a faixa lateral de cada caminhão.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/readme/launcher-mapas.jpg" width="100%" alt="Mapas: mapa do jogo ou Mapa Vivo, por perfil">
      <h3>Mapas e Mapa Vivo</h3>
      Escolha, por perfil, de onde vem o mapa do GPS. Em mapas protegidos (como os da ModFy), o <b>Mapa Vivo</b> monta
      as estradas a partir da memória do jogo enquanto você dirige.
    </td>
    <td width="50%" valign="top">
      <img src="docs/readme/launcher-celular.jpg" width="100%" alt="Celular e volante: três QR Codes">
      <h3>Celular e volante</h3>
      Três QR Codes: o painel do caminhão no seu celular, o celular do jogo e o <b>volante pelo giroscópio</b>, com
      acelerador e freio na tela.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/readme/launcher-personagem.jpg" width="100%" alt="Personagem: escolha quem desce do caminhão">
      <h3>Personagem</h3>
      Ligue o Modo Personagem, ajuste a sensibilidade do mouse a pé e escolha quem desce do caminhão.
    </td>
    <td width="50%" valign="top">
      <img src="docs/readme/launcher-atualizacoes.jpg" width="100%" alt="Atualizações em 8 etapas, com assinatura e backup">
      <h3>Atualizações seguras</h3>
      Você decide quando atualizar. Cada versão passa por 8 etapas: assinatura do MaxDevMod, SHA-256 de cada arquivo,
      backup e volta automática se algo falhar no meio.
    </td>
  </tr>
</table>

<details>
<summary><b>Mais telas do Launcher</b>: Contas e Controles</summary>
<br>
<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/readme/launcher-contas.jpg" width="100%" alt="Contas: YouTube, Spotify, TikTok e Apple Music">
      <b>Contas.</b> Entre no YouTube, YouTube Music, Spotify, TikTok e Apple Music pelos sites oficiais, no mesmo
      perfil que a cabine usa.
    </td>
    <td width="50%" valign="top">
      <img src="docs/readme/launcher-controles.jpg" width="100%" alt="Controles: atalhos, abrir com o jogo e recursos">
      <b>Controles.</b> Abrir e fechar junto com o jogo, tecla da tela, atalhos do volante ou do controle, Modo
      Personagem e cada recurso ligado ou desligado.
    </td>
  </tr>
</table>

Ainda no Launcher: **Multimídia** (papel de parede da tela), **Instalação** (plugin em cada jogo), **Reparar**,
**Histórico** de operações (sem dados pessoais) e **Desinstalar**, que tira tudo o que o MaxDevMod pôs no PC.
</details>

<br>

## 🚛 Na cabine

### Central multimídia

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/maps-dark.png" width="100%" alt="GPS com o mapa do próprio jogo">
      <b>GPS com o seu mapa.</b> Desenhado a partir do mapa instalado no seu PC, com DLCs e mods de mapa (ProMods, Minas
      Gerais e outros), rota curva a curva e destino enviado direto para o GPS do jogo.
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/dashboard-dark.png" width="100%" alt="Painel com mapa, música e clima">
      <b>Painel.</b> Mapa, música tocando e clima da viagem na mesma tela, com modo escuro automático quando você
      acende os faróis.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/youtube-music.png" width="100%" alt="YouTube Music, Spotify e Apple Music na cabine">
      <b>Música e vídeo.</b> YouTube, YouTube Music, Spotify e Apple Music, com o som saindo nos <b>alto-falantes da
      cabine</b>, onde o caminhão tem.
    </td>
    <td width="50%" valign="top">
      <img src="docs/tela-flutuante/previa-moldura.png" width="100%" alt="Tela flutuante na cabine">
      <b>Tela flutuante.</b> Caminhão sem tela de GPS? Ponha uma tela virtual onde quiser, ou use o tablet do MaxDevMod
      comprado na oficina.
    </td>
  </tr>
</table>

### Celular e iPad dentro do jogo

<table>
  <tr>
    <td width="34%" valign="top" align="center">
      <img src="docs/images/ipad-home.jpg" width="100%" alt="Modo iPad">
    </td>
    <td width="66%" valign="top">
      Abra com <kbd>Alt</kbd>+<kbd>4</kbd> (segure <kbd>Alt</kbd> para usar o mouse) ou espelhe no seu celular pelo QR
      Code. Escolha <b>iPhone</b> ou <b>iPad</b> nos Ajustes.
      <ul>
        <li><b>Comandos do caminhão:</b> vidros, suspensão a ar, giroflex, pisca-alerta, eixo, luz da cabine, buzinas, freio de mão e carreta.</li>
        <li><b>Empresa ao vivo:</b> Bolsa de Fretes, Minha Empresa, garagens e o banco Nupay com extrato e empréstimos, sem pausar o jogo.</li>
        <li><b>TikTok e LIVE:</b> feed e avisos com som quando alguém segue, envia presente ou compartilha a sua LIVE.</li>
        <li><b>Tutorial de primeiro uso</b>, YouTube com controle de volume e uma tela de Ajustes com a identidade do MaxDevMod.</li>
      </ul>
      <img src="docs/images/phone-panel.png" width="100%" alt="Painel do caminhão no celular real">
    </td>
  </tr>
</table>

### Segurança na estrada

<table>
  <tr>
    <td width="45%" valign="top">
      <img src="docs/fadiga-freio/hud-previa.png" width="100%" alt="HUD de temperatura dos freios">
    </td>
    <td width="55%" valign="top">
      <ul>
        <li><b>Freios que esquentam:</b> temperatura de cada eixo do cavalo e das carretas, avisos sonoros, chiado nas descidas de serra e <b>fumaça 3D</b> nas rodas. O HUD pode ser movido, redimensionado e ficar transparente.</li>
        <li><b>Aviso de radar:</b> voz, bipe e alerta na tela antes das câmeras de velocidade do mapa, inclusive nos mapas protegidos. Ajuste em <i>Ajustes › Radar</i>.</li>
        <li><b>Câmera de ré:</b> engatou a ré, o painel mostra a câmera com linhas-guia que curvam com o volante e sensores com bipe e distância em metros.</li>
        <li><b>Suspensão a ar automática:</b> ajusta sozinha pela velocidade, estrada ruim, carga e frenagem.</li>
      </ul>
    </td>
  </tr>
</table>

### Modo Personagem (beta)

Pare o caminhão, aperte <kbd>F8</kbd> e desça para andar a pé em 1ª ou 3ª pessoa (single player). Ande, corra
(<kbd>Shift</kbd>), pule (<kbd>Espaço</kbd>) e agache (<kbd>Ctrl</kbd>). Assine a **nota fiscal** com o conferente,
engate a carreta **na mão** na quinta roda e **abasteça** pagando o frentista. Um HUD na base da tela mostra as teclas
de cada momento.

<br>

## ✨ Novidades do Launcher 0.4.0

- **Instalador próprio do Launcher**, que já leva o plugin `maxdevmod.dll` e as telas da cabine.
- **Tudo com o nome MaxDevMod:** plugin `maxdevmod.dll` e pasta de dados em `Documentos\MaxDevMod`.
- **Abertura "Ignição" com som**, e a tela do caminhão acompanha a abertura escolhida.
- **Aviso de radar** com voz, bipe e alerta na tela.
- **GPS:** a rota se mantém quando você sai um pouco da estrada, e os pátios e estradas do Mapa Vivo saem no lugar certo.
- **HUD dos freios:** mover, redimensionar e deixar transparente.
- **Menos travadas:** o navegador do motor fica atrás do jogo na placa de vídeo, e o som não engasga quando o jogo pesa.

Histórico completo: [CHANGELOG.md](CHANGELOG.md) e a [página de releases](https://github.com/Mateuslima09/MaxDevMod/releases).

<br>

## 🚚 Caminhões compatíveis

O MaxDevMod aparece **na própria tela do caminhão** nos modelos abaixo e, em qualquer outro, pelo **tablet do
MaxDevMod** (comprado na oficina) ou pela **tela flutuante**.

| Euro Truck Simulator 2 (1.62) | American Truck Simulator (1.62) |
|---|---|
| DAF XF e XG/XG+ 2021, XF Electric e XD | Freightliner Cascadia (2019 e 2024) |
| Scania S e R (tela 7" ou Smart Dash) e S BEV | Kenworth T680 (2022) |
| Iveco S-Way · Renault T (2024) · Volvo FH (2021 e 2024) | Volvo VNL (2018 e 2025) e VNR Electric |
| MAN TGX (2020) | Western Star 5700XE e 57X |
| Ônibus: Travego 16 SHD, MAN Lion's Coach, Setra S 531 DT e S 516 HD/2 | Carros: Ford Bronco (2024) e F-150 (2023) |

**Mods de caminhão:** um scanner acha a tela de GPS nos interiores e acessórios de cabine, e um detector ao vivo no
DirectX 11 encontra a tela mesmo em mods trancados.

<details>
<summary><b>Som nos alto-falantes da cabine (ETS2)</b></summary>
<br>

- **Scania S e R (2016), S BEV:** woofers nas portas, tweeters nas colunas, grave no teto
- **Scania R (2009), Streamline:** woofers nas portas, tweeters nas colunas
- **DAF XF (105), XF Euro 6, XF/XG/XG+ (2021), XF Electric e XD:** portas, colunas, prateleira superior e central
- **MAN TGX, Euro 6 e 2020:** portas, colunas e teto
- **Mercedes-Benz Actros (2009 e 2014):** portas, colunas e prateleira superior
- **Volvo FH (2021, 2024), FH16 (2009 e 2012):** portas e grave na parede traseira
- **Iveco Stralis, Hi-Way e S-Way:** portas, colunas e console superior
- **Renault Magnum, Premium, T e E-Tech T:** portas, colunas, teto e parede traseira

Os outros caminhões tocam em estéreo.
</details>

<br>

## 🔒 Privacidade e TruckersMP

- **Sem servidores, sem conta MaxDevMod, sem coleta de dados.** Os logins de música e vídeo acontecem nos sites oficiais, dentro do seu PC.
- **O mapa é montado no seu PC**, a partir do seu próprio jogo.
- **O celular fala só com o seu PC**, pela rede Wi-Fi local.
- **TruckersMP:** a empresa ao vivo e o Modo Personagem se desligam sozinhos no multiplayer, e a tela continua funcionando.

<br>

## ❓ Perguntas frequentes

<details>
<summary><b>Preciso instalar o MaxDevMod 2.5.3 antes do Launcher?</b></summary>
<br>
Não. O Launcher 0.4.0 já traz o plugin e as telas da cabine. Se você tem o app antigo, o Launcher reconhece essa
instalação.
</details>

<details>
<summary><b>O Launcher atualiza sozinho?</b></summary>
<br>
Ele avisa quando sai uma versão nova, ao abrir e a cada 6 horas (dá para desligar). Nada é instalado sem você pedir.
</details>

<details>
<summary><b>A tela do caminhão ficou preta ou não aparece.</b></summary>
<br>
Confira em <b>Tela do caminhão</b> se o jogo aparece como <i>conectado</i> e o jogo está em <b>DirectX 11</b>. Se o
plugin aparecer como diferente em <b>Instalação</b>, feche o jogo, abra o Launcher de novo e depois o jogo. Persistindo,
use <b>Reparar</b>.
</details>

<details>
<summary><b>Funciona com o meu mapa de mod?</b></summary>
<br>
Sim. Mapas comuns são lidos dos arquivos. Mapas protegidos usam o <b>Mapa Vivo</b>, que monta as estradas enquanto você
dirige, ficando mais completo a cada viagem.
</details>

<details>
<summary><b>Como desinstalo?</b></summary>
<br>
Launcher → <b>Desinstalar</b>. Ele tira o plugin dos jogos, as pastas do MaxDevMod e os atalhos. Seus saves do jogo não
são tocados.
</details>

<br>

## 🛠️ Para desenvolvedores

<details>
<summary><b>Estrutura e compilação</b></summary>
<br>

O MaxDevMod é escrito em **Rust** (plugin, motor e Launcher, com Tauri 2) e **TypeScript/React** (telas da cabine). O
código do Launcher está no branch [`launcher/v0.4.0`](https://github.com/Mateuslima09/MaxDevMod/tree/launcher/v0.4.0).

| Pasta | O que é |
|---|---|
| `launcher/` | MaxDevMod Launcher (Tauri 2, interface em HTML/CSS/JS puros) |
| `crates/plugin` | O plugin do jogo (`maxdevmod.dll`) |
| `crates/motor` | O motor que roda dentro do Launcher e alimenta as telas |
| `crates/mapdata` | Leitura dos mapas, Mapa Vivo e radares |
| `crates/host`, `crates/setup`, `crates/shared` | Serviços, detecção dos jogos e tipos comuns |
| `ui/` | Telas da cabine e do celular (React + Vite) |
| `site/` | O site [maxdevmod.com.br](https://maxdevmod.com.br) |

Requisitos no Windows: [Rust](https://rustup.rs) stable e [Node.js](https://nodejs.org) 24.

```powershell
npm install
powershell -ExecutionPolicy Bypass -File launcher\tools\instalador.ps1   # plugin + telas + instalador do Launcher
cargo test -p maxdev-launcher                                            # testes do Launcher
```

O instalador sai em `target\release\bundle\nsis`. O protocolo de atualização está em
`docs/launcher/UPDATE-PROTOCOL.md`.
</details>

<br>

## 🙏 Créditos

O MaxDevMod nasceu do [WestPlay](https://github.com/enes-less/WestPlay), de enes-less, para o Euro Truck Simulator 2.
Para apoiar o autor original, veja o [Kreosus dele](https://kreosus.com/enes-less).

Gostou? Deixe uma ⭐ no repositório. Isso ajuda mais gente a encontrar o MaxDevMod.

## 📄 Licença

**GNU General Public License v3.0 ou posterior (GPL-3.0-or-later).** Veja [LICENSE](LICENSE),
[THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) e [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

<sub>O MaxDevMod é um projeto independente, sem ligação ou endosso da SCS Software, Apple, Spotify, Google, TikTok,
Nubank ou das montadoras. As marcas citadas pertencem aos seus donos.</sub>

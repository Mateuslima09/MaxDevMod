// O desenho da abertura do MaxDevMod Launcher (launcher/ui/index.html, o #abertura), igual ao dele: a tela do caminhão
// toca a mesma abertura que o jogador escolheu no Launcher (dono 2026-12-01). Mudou lá, mude aqui também.
// Sem as letras "LAUNCHER" embaixo do logo: aqui é a tela do caminhão.
export const MOLDE_ABERTURA = `
      <div class="abertura-fundo"></div>
      <canvas class="abertura-canvas"></canvas>
      <div class="abertura-faixas"><i></i><i></i><i></i><i></i><i></i><i></i><i></i></div>
      <div class="abertura-estrada"></div>
      <!-- Vulto de um cavalo cara-chata com carreta (proporções reais: 16,5 m x 4 m), virado para a esquerda. Quase
           preto, visto pelo contorno que a luz pega, com farol, luzes laterais e rastro da lanterna. -->
      <svg class="abertura-caminhao" viewBox="0 0 900 240" aria-hidden="true">
        <defs>
          <linearGradient id="vt-corpo" x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" stop-color="#16181d" /><stop offset=".45" stop-color="#0b0c0f" /><stop offset="1" stop-color="#040405" />
          </linearGradient>
          <linearGradient id="vt-borda" x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" stop-color="#ffffff" stop-opacity=".95" /><stop offset=".12" stop-color="#ff5a5f" stop-opacity=".9" />
            <stop offset=".5" stop-color="#e2242b" stop-opacity=".35" /><stop offset="1" stop-color="#e2242b" stop-opacity="0" />
          </linearGradient>
          <linearGradient id="vt-vidro" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0" stop-color="#8a96a6" stop-opacity=".35" /><stop offset=".35" stop-color="#1a1f27" stop-opacity=".9" /><stop offset="1" stop-color="#050608" />
          </linearGradient>
          <linearGradient id="vt-feixe" x1="1" y1="0" x2="0" y2="0">
            <stop offset="0" stop-color="#fff6e0" stop-opacity=".5" /><stop offset=".4" stop-color="#fff6e0" stop-opacity=".12" /><stop offset="1" stop-color="#fff6e0" stop-opacity="0" />
          </linearGradient>
          <linearGradient id="vt-rastro" x1="0" y1="0" x2="1" y2="0">
            <stop offset="0" stop-color="#ff2a30" stop-opacity=".9" /><stop offset="1" stop-color="#ff2a30" stop-opacity="0" />
          </linearGradient>
          <radialGradient id="vt-brilho"><stop offset="0" stop-color="#fff" /><stop offset=".25" stop-color="#ffe9c4" stop-opacity=".8" /><stop offset="1" stop-color="#ffe9c4" stop-opacity="0" /></radialGradient>
          <radialGradient id="vt-vermelho"><stop offset="0" stop-color="#ff6a6e" /><stop offset=".3" stop-color="#ff2a30" stop-opacity=".8" /><stop offset="1" stop-color="#ff2a30" stop-opacity="0" /></radialGradient>
          <radialGradient id="vt-sombra"><stop offset="0" stop-color="#000" stop-opacity=".85" /><stop offset="1" stop-color="#000" stop-opacity="0" /></radialGradient>
          <filter id="vt-glow" x="-20%" y="-20%" width="140%" height="140%"><feGaussianBlur stdDeviation="2.2" /></filter>
          <!-- A silhueta: cavalo (cabine com defletor, chassi, tanque) e carreta (baú com pernas de apoio). -->
          <path id="vt-silhueta" d="
            M24 204 L24 162 L27 152 L29 76 L37 41 Q41 30 56 29 L122 26 Q146 11 182 9 L182 40 L156 45 L156 184
            L338 184 L338 200 L322 200 A34 34 0 0 0 238 200 L132 200
            A34 34 0 0 0 62 200 L24 204 Z
            M188 9 L880 9 Q886 9 886 15 L886 178 L872 182 L872 196 L866 196 L866 184 L690 184 L652 184 L652 206 L644 206 L644 184 L196 184 L190 178 Z" />
          <g id="vt-roda">
            <circle r="27" fill="#050506" />
            <circle r="26" fill="none" stroke="#2a2d33" stroke-width="1.5" />
            <circle r="15" fill="#0d0e11" stroke="#3a3f48" stroke-width="1.2" />
            <circle r="4" fill="#3a3f48" />
          </g>
        </defs>
        <ellipse cx="450" cy="232" rx="470" ry="12" fill="url(#vt-sombra)" />
        <!-- rastros da lanterna e das luzes laterais (longa exposição), atrás do caminhão -->
        <rect class="vt-rastro" x="886" y="164" width="520" height="4" rx="2" fill="url(#vt-rastro)" />
        <rect class="vt-rastro" x="886" y="174" width="420" height="2" rx="1" fill="url(#vt-rastro)" opacity=".6" />
        <rect class="vt-rastro" x="660" y="181" width="360" height="1.5" fill="url(#vt-rastro)" opacity=".35" />
        <!-- vultos do movimento -->
        <use href="#vt-silhueta" class="vt-fantasma" transform="translate(26 0)" fill="#e2242b" opacity=".07" />
        <use href="#vt-silhueta" class="vt-fantasma" transform="translate(12 0)" fill="#ffffff" opacity=".05" />
        <!-- feixe do farol -->
        <polygon points="26,150 -420,108 -420,215 26,162" fill="url(#vt-feixe)" />
        <g class="vt-corpo">
          <use href="#vt-silhueta" fill="url(#vt-corpo)" />
          <!-- contorno que a luz pega (com brilho) -->
          <use href="#vt-silhueta" fill="none" stroke="url(#vt-borda)" stroke-width="3" filter="url(#vt-glow)" opacity=".8" />
          <use href="#vt-silhueta" fill="none" stroke="url(#vt-borda)" stroke-width="1.1" />
          <!-- cabine: para-brisa, janela, porta, para-sol, luzes de teto, grade -->
          <path d="M32 78 L39 46 Q42 38 54 37 L100 35 L100 80 Z" fill="url(#vt-vidro)" stroke="#ffffff" stroke-opacity=".18" stroke-width="1" />
          <path d="M106 36 L146 34 L148 72 L106 74 Z" fill="url(#vt-vidro)" stroke="#ffffff" stroke-opacity=".14" stroke-width="1" />
          <path d="M103 34 L103 182" stroke="#ffffff" stroke-opacity=".1" stroke-width="1" />
          <path d="M36 36 L100 32" stroke="#ffffff" stroke-opacity=".35" stroke-width="1.5" />
          <g fill="#ffb347"><circle cx="50" cy="31" r="1.6" /><circle cx="62" cy="30.4" r="1.6" /><circle cx="74" cy="29.8" r="1.6" /><circle cx="86" cy="29.2" r="1.6" /><circle cx="98" cy="28.6" r="1.6" /></g>
          <g stroke="#ffffff" stroke-opacity=".12" stroke-width="1"><line x1="30" y1="96" x2="30" y2="146" /><line x1="34" y1="100" x2="34" y2="144" /></g>
          <rect x="24" y="186" width="30" height="5" fill="#e2242b" opacity=".55" />
          <!-- tanque e degrau -->
          <rect x="164" y="160" width="60" height="22" rx="10" fill="#0f1114" stroke="#ffffff" stroke-opacity=".12" />
          <!-- carreta: emendas, faixa refletiva e luzes laterais -->
          <g stroke="#ffffff" stroke-opacity=".045" stroke-width="1.5">
            <line x1="260" y1="13" x2="260" y2="178" /><line x1="340" y1="13" x2="340" y2="178" /><line x1="420" y1="13" x2="420" y2="178" />
            <line x1="500" y1="13" x2="500" y2="178" /><line x1="580" y1="13" x2="580" y2="178" /><line x1="660" y1="13" x2="660" y2="178" />
            <line x1="740" y1="13" x2="740" y2="178" /><line x1="820" y1="13" x2="820" y2="178" />
          </g>
          <path d="M190 172 L884 172" stroke="#e2242b" stroke-opacity=".6" stroke-width="2" stroke-dasharray="26 10" />
          <g class="vt-laterais" fill="#ffb347"><circle cx="240" cy="180" r="2" /><circle cx="360" cy="180" r="2" /><circle cx="480" cy="180" r="2" /><circle cx="600" cy="180" r="2" /><circle cx="720" cy="180" r="2" /><circle cx="840" cy="180" r="2" /></g>
          <!-- faróis e lanternas acesos -->
          <rect x="24" y="150" width="9" height="10" rx="2" fill="#fff8e8" />
          <circle cx="26" cy="155" r="26" fill="url(#vt-brilho)" class="vt-flare" />
          <rect x="882" y="160" width="5" height="16" rx="1" fill="#ff3a40" />
          <circle cx="885" cy="168" r="20" fill="url(#vt-vermelho)" class="vt-lanterna" />
        </g>
        <g transform="translate(96 203)"><use href="#vt-roda" /></g>
        <g transform="translate(262 203)"><use href="#vt-roda" /></g>
        <g transform="translate(298 203)"><use href="#vt-roda" /></g>
        <g transform="translate(712 203)"><use href="#vt-roda" /></g>
        <g transform="translate(768 203)"><use href="#vt-roda" /></g>
        <g transform="translate(824 203)"><use href="#vt-roda" /></g>
      </svg>
      <div class="abertura-centro">
        <svg class="abertura-mostrador" viewBox="0 0 200 200">
          <circle class="trilho" cx="100" cy="100" r="88" />
          <circle class="arco" cx="100" cy="100" r="88" />
          <g class="marcas"></g>
          <line class="ponteiro" x1="100" y1="100" x2="100" y2="26" />
          <circle class="eixo" cx="100" cy="100" r="5" />
        </svg>
        <div class="abertura-logo"><img src="/maxdevmod-logo.png" alt="" /><span class="abertura-brilho"></span></div>
              </div>
      <div class="abertura-chao"></div>
`

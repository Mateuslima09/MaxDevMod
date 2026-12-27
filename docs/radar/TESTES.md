# Aviso de radar: o que falta testar

Feito em 02/12/2026 (pedido do dono: "aviso de radar com uma assistente que fala, opção para desligar, só aviso sem
fala, volume do aviso"). Ainda **não foi testado no jogo**: os testes automáticos passam e a prévia no navegador mostra
o aviso, mas a voz do Windows dentro da tela do caminhão, a música abaixando e os radares dos mapas protegidos só se
provam jogando.

Precisa de: **plugin novo** (DLL) e **Launcher novo**. Na primeira vez que o jogo abrir, os mapas são refeitos uma vez
(versão do construtor 17), para ganhar a lista de radares (`radars.json`).

## Como funciona (resumo)

- Os radares vêm do próprio mapa do jogo: as câmeras de velocidade são placas na beira da estrada (modelos de
  `/speedcamera/`). No mapa da Europa do ETS2 são 294. Nos mapas protegidos (Eldorado etc.), o Mapa Vivo escreve as
  placas (linhas `S`) e o app separa as que são câmera.
- Com rota no GPS, o aviso segue a rota; sem rota, olha só para a frente do caminhão.
- A voz é a do Windows (sem internet, nada gravado). Se o Windows não tiver voz em português, toca só o bipe.

## Testes

- [ ] R1. **Ajustes › Radar** aparece na tela do caminhão (bloco largo em Veículo), com o número de radares do mapa.
- [ ] R2. Chegando perto de um radar (sem rota): bipe, voz "Radar de 60 quilômetros por hora à frente" e o cartão em
      cima da tela com a distância descendo.
- [ ] R3. Acima do limite: cartão vermelho piscando, "Reduza a velocidade"; perto do radar, aviso de novo (3 bipes).
- [ ] R4. Passou o radar: cartão verde por um instante e some.
- [ ] R5. Com rota no GPS: avisa o radar da rota, e **não** avisa radar de outra estrada ao lado.
- [ ] R6. Música (YouTube/Spotify) **abaixa** enquanto a voz fala e volta depois.
- [ ] R7. **Só bipe**: sem voz. **Só na tela**: nem bipe nem voz, só o cartão.
- [ ] R8. **Volume**: o botão "Ouvir um exemplo" muda de volume com a barra.
- [ ] R9. **Desligado**: nenhum aviso, nem no mapa.
- [ ] R10. **Só acima do limite**: dentro do limite, sem aviso nenhum.
- [ ] R11. **Distância** 300/500/800 m e Automática (uns 20 segundos antes).
- [ ] R12. **Voz**: a lista mostra as vozes do Windows em português; trocar muda a voz.
- [ ] R13. **Radares no Maps**: ícones de câmera no mapa perto do caminhão; desligando, somem.
- [ ] R14. **Eldorado (mapa protegido)**: aparecem radares? Se não, mandar o `ultimo-bruto.txt` do Mapa Vivo (as linhas
      que começam com `S`).
- [ ] R15. **ATS**: os radares aparecem e avisam.
- [ ] R16. Jogo pausado ou tela desligada: nenhum aviso.

## Prévia no navegador (para quem mexer no código)

`npm run dev` na pasta `ui` e abrir `cabin.html?radar&lang=pt_br` (aviso normal) ou `cabin.html?radar=over&lang=pt_br`
(acima do limite).

## Música no aviso de radar (26/12/2026)

- [ ] Depois de vários avisos de voz seguidos, a música volta sempre ao volume de antes (antes ela ficava mais baixa a cada aviso, no YouTube Music e no Apple Music: a página informava o volume já abaixado e ele era guardado como o escolhido; `ui/src/cabin/apps/fade.ts`, `chosenVolume`).
- [ ] Mudar o volume pelo painel ou pela tecla durante um aviso: fica o volume novo.

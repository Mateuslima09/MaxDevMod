# Teste com um amigo (dois PCs)

Feito em 2026-12-22. O instalador é `Documents\MaxDevMod\MaxDevMod-teste-multijogador-setup.exe`. Os **dois** precisam
da mesma versão. É só para o teste: não publicar.

## O amigo, uma vez

1. Fechar o jogo e instalar.
2. Abrir o Launcher › **Multijogador** › **Entrar numa sala**: colar o código (e a senha, se tiver).
   Se o Windows perguntar da rede, permitir. O microfone precisa estar liberado para programas no Windows.
3. Servidor grande (RBR): na mesma tela, **Tamanho do Convoy** em 128, com o jogo fechado.

## Você

1. Launcher › **Multijogador** › **Criar sala** › **Copiar código** e mandar para ele.
2. Administrador › Sondas: desligar a **Chave geral**. O jogador de teste sai sozinho quando o amigo se liga, mas a sonda
   "ouvir a sua voz" repetiria a sua fala no rádio.

## No jogo

1. Os dois no **mesmo servidor** de Convoy. A tela Multijogador mostra o nome do outro em até uns 2 minutos.
2. Rádio: celular (Alt+4) › **Rádio PX** › **Ligado**, com a chave do caminhão ligada e os dois no **mesmo canal** (19).
3. Segurar **Insert** e falar; soltar. O outro ouve em qualquer distância.

## O que conferir

- [ ] Com o Convoy aberto no PC do dono (não num servidor dedicado): os dois se acham.
- [ ] À esquerda da tela aparece "procurando amigos" e, ao ligar, "Fulano conectou"; a tela Multijogador lista quem está.
- [ ] Um fala e o outro ouve, nos dois sentidos; o bipe toca no fim.
- [ ] Em canais diferentes, ninguém ouve.
- [ ] Os dois apertam juntos: só um sai no ar.
- [ ] A voz de perto (sem o rádio) some depois de uns 45 m.
- [ ] A pé: um vê o personagem e o nome do outro.
- [ ] Um fecha o jogo e volta: os dois se ouvem de novo sem reiniciar nada.

Se algo falhar, vale o `Documents\MaxDevMod\logs\app.log` dos **dois** PCs.

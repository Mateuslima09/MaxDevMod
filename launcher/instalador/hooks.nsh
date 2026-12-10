; Os passos do MaxDevMod no instalador do Launcher (Etapa 8, docs/launcher/MIGRACAO.md), pelos ganchos do
; instalador do Tauri (`bundle.windows.nsis.installerHooks`, launcher/tauri.instalador.conf.json).

!include LogicLib.nsh

; A pasta de sempre do Launcher é %LOCALAPPDATA%\Programs\MaxDevMod (onde as etapas o puseram, e onde o Launcher e o
; jogo o procuram), não a que o Tauri escolhe pelo nome (%LOCALAPPDATA%\MaxDevMod Launcher, que é a dos registros
; e backups dele; e %LOCALAPPDATA%\MaxDevMod é a do app antigo, que o desinstalador dele apaga inteira). Só quando
; ninguém escolheu outra pasta: uma reinstalação já vem com a do registro, e uma pasta escolhida à mão fica.
!macro NSIS_HOOK_PREINSTALL
  ${If} $INSTDIR == "$LOCALAPPDATA\${PRODUCTNAME}"
    StrCpy $INSTDIR "$LOCALAPPDATA\Programs\MaxDevMod"
    SetOutPath $INSTDIR
  ${EndIf}
  ; O Launcher com o nome de antes da Etapa 5 e o plugin com o de antes da Etapa 7, se uma etapa os deixou aqui.
  Delete "$INSTDIR\maxdev-launcher.exe"
  Delete "$INSTDIR\westplay.dll"
!macroend

; Instalação pelo instalador (do site): as boas-vindas aparecem na primeira abertura, se ainda não foram vistas ou se
; o MaxDevMod foi desinstalado antes (dono 2026-12-09). Uma atualização pelo próprio Launcher não passa por aqui.
!macro NSIS_HOOK_POSTINSTALL
  StrCpy $0 "$LOCALAPPDATA\MaxDevMod Launcher"
  ${If} ${FileExists} "$0\desinstalado.txt"
  ${OrIfNot} ${FileExists} "$0\boas-vindas.txt"
    CreateDirectory "$0"
    Delete "$0\desinstalado.txt"
    FileOpen $1 "$0\boas-vindas.txt" w
    FileWrite $1 "mostrar"
    FileClose $1
  ${EndIf}
!macroend

; O que o desinstalador do Tauri não conhece: o Launcher com o nome antigo e a pasta, se ficou vazia. Os dados
; (contas, mapas, configurações) e o plugin no jogo ficam: quem tira tudo é a tela Desinstalar do Launcher.
!macro NSIS_HOOK_POSTUNINSTALL
  Delete "$INSTDIR\maxdev-launcher.exe"
  Delete "$INSTDIR\westplay.dll"
  RMDir "$INSTDIR"
!macroend

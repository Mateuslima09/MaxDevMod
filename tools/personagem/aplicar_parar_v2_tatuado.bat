@echo off
chcp 65001 >nul
rem MAXDEV MOD - padrao de animacao v1.1: novo "parar" (andando e correndo) do Tatuado.
rem Feche o ETS2/ATS antes. Deixe o app WestPlay aberto: ele refaz o mod sozinho em ate 30 s.
setlocal
set "B=%LOCALAPPDATA%\Programs\Blender 3.6\blender.exe"
set "ROOT=%USERPROFILE%\Documents\MaxDevMod"
set "T=%ROOT%\etapa7\tools\personagem"
set "CENA=%ROOT%\personagem_scs\fonte\Pesonagem novos\pesonagem 4\mixamo\tatuado_animado.blend"
set "CONV=%LOCALAPPDATA%\Programs\SCS Conversion Tools\bin\win_x64\tools"
set "INST=%LOCALAPPDATA%\WestPlay\personagem"
set "BKP=%ROOT%\personagem_scs\backup-parar-v2"

if not exist "%B%" ( echo Nao achei o Blender 3.6 em "%B%". & pause & exit /b 1 )
if not exist "%CENA%" ( echo Nao achei a cena do Tatuado. & pause & exit /b 1 )

echo [1/5] Copias de seguranca em %BKP%
mkdir "%BKP%" 2>nul
copy /y "%CENA%" "%BKP%\tatuado_animado.blend" >nul
copy /y "%INST%\model\westplay\tatuado\anim\settle.pma" "%BKP%\settle.pma" >nul 2>nul
copy /y "%ROOT%\personagem_scs\base\model\westplay\tatuado\anim\settle.pia" "%BKP%\settle.pia" >nul 2>nul

echo [2/5] Gerando o parar novo no Blender (16 pedacos de 26 quadros)
"%B%" -b "%CENA%" --python "%T%\transicao_parar_v2.py" -- ambos 26 || goto erro

echo [3/5] Exportando so a animacao settle para a SCS
"%B%" -b "%CENA%" --python "%T%\exportar_scs.py" -- tatuado tatuado wt_player "settle:andar_parar" || goto erro

echo [4/5] Convertendo para o jogo
pushd "%CONV%" || goto erro
resconvert.exe -update -root linked_wp || ( popd & goto erro )
popd

echo [5/5] Copiando para a pasta do WestPlay
robocopy "%CONV%\..\..\..\rsrc\linked_wp\@cache" "%INST%" /E /NFL /NDL /NJH /NJS >nul
if errorlevel 8 goto erro

echo.
echo Pronto. Agora instale o plugin novo (mesmo jeito de sempre) e teste o Tatuado.
echo Para voltar: copie de volta os arquivos de %BKP%.
pause
exit /b 0

:erro
echo.
echo Deu erro no passo acima. Nada foi apagado; as copias estao em %BKP%.
pause
exit /b 1

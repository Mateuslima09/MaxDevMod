S="C:/Users/User/AppData/Local/Temp/claude/s/497594548518/scratchpad"; p=$1; c=$2; shift 2
"$LOCALAPPDATA/Programs/Blender 3.6/blender.exe" -t 2 -b "$S/base/jogo3/bico.blend" --python "$S/cadeira/senta.py" -- "$S/base/$p" "${K:-corpo+rosto+cabelo_base+pele_tronco+pele_braco+calca+tenis+camisa+camisa_gola}" "$@" 2>&1 | grep -E "line [0-9]|Error|^Q" | grep -v 'key "'
[ -f "$S/base/${p}_00.jpg" ] && powershell -NoProfile -ExecutionPolicy Bypass -File "$(cygpath -w "$S/base/folha.ps1")" -p $p -w 560 -h 560 -cols $c -n $# | head -1

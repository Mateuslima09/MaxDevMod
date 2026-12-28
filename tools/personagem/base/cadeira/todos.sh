# PASTA: a pasta de trabalho; PERSONAGENS: o clone de personagem_scs. todos.sh nome:prefixo...
S="${PASTA:?}"; P="$(cygpath -m "$TEMP/anim/pacote")/model/westplay"; R="$(cygpath -m "$PWD")"; Q="${PERSONAGENS:-$R/../personagem_scs}"
for x in ${@:-chapeu:wh cowboy:wc gordinho:wg maxdevmod:wx obra:wo tatuado:wt woman:wm base:wb}; do d=${x%:*}; D="$S/cadeira/antes/$d"; mkdir -p "$D"; [ -f "$D/gesture2.pma" ] || cp "$P/$d/anim/"{gesture1,gesture2}.pma "$D/"
b="$Q/${x#*:}_player.blend"; i="$Q/base/model/westplay/$d/${x#*:}_player.pis"; f="$S/base/t_$d"; [ $d = base ] && { b="$S/base/jogo3/bico.blend"; i="$S/base/jogo3/e_wb_player/base/model/westplay/base/wb_player.pis"; f=-; }
[ -n "$SEMFOTO" ] && f=-; "$LOCALAPPDATA/Programs/Blender 3.6/blender.exe" -t 2 -b "$b" --python "$R/tools/personagem/base/cadeira/senta_todos.py" -- "$i" "$D" "$S/cadeira/novas/$d" "$f" $d 2>&1 | grep -E "^Q|Error|line [0-9]"; done

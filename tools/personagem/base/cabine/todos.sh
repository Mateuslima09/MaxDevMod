# PASTA: a pasta de trabalho (a mesma de fumar/todos.sh, que roda antes); PERSONAGENS: o clone de personagem_scs; JOGO: a pasta
# model/westplay com os .dds dos personagens. A mão (mao.py) é feita quando falta <saída>/mao.npz.
#   todos.sh <pasta de saída> nome:prefixo...
S="${PASTA:?}"; O="$1"; shift; R="$(cygpath -m "$PWD")"; Q="${PERSONAGENS:-$R/../personagem_scs}"; G="${JOGO:?}"; C="$R/tools/personagem/base/cabine"; mkdir -p "$O" "$S/cabine"; B="$LOCALAPPDATA/Programs/Blender 3.6/blender.exe"
[ -f "$S/cabine/mao.npz" ] || "$B" -t 2 -b "$Q/wx_player.blend" --python "$C/mao.py" -- "$Q/base/model/westplay/maxdevmod/wx_player.pis" "$S/fumar/antes/maxdevmod" "$S/cabine" - maxdevmod "$S/cabine/mao.npz" 2>&1 | grep -E "^Q|Error|line [0-9]"
for x in "$@"; do d=${x%:*}; p=${x#*:}
b="$Q/${p}_player.blend"; i="$Q/base/model/westplay/$d/${p}_player.pis"; [ $d = base ] && { b="$S/base/jogo3/bico.blend"; i="$S/base/jogo3/e_wb_player/base/model/westplay/base/wb_player.pis"; }
"$B" -t 2 -b "$b" --python "$C/pele.py" -- "$i" "$S/fumar/antes/$d" "$S/cabine" - $d $p "$S/cabine/mao.npz" "$G/$d" "$G/maxdevmod" "$O" 2>&1 | grep -E "^Q|Error|line [0-9]" | grep -v "repouso"; done

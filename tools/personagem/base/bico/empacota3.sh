# the converted character into the game's package, then the pieces and the colours
set -e
S="C:/Users/User/AppData/Local/Temp/claude/s/497594548518/scratchpad"; J="$S/base/jogo3"; C=/c/Users/User/scs-conversion-tools-2.20/programa/rsrc/linked_wb/@cache; P="$TEMP/anim/pacote"; cd /c/Users/User/OneDrive/Documentos/MaxDevMod-repo; export TEMP="$(cygpath -m "$TEMP")"
G="$S/base/pacote_antes"; [ -d "$G" ] || { mkdir -p "$G/automat"; cp "$P/model/westplay/base/"wb_* "$G/"; cp -r "$P/automat/." "$G/automat/"; }
grep -q '^conv 0' "$J/converte.log" || { echo CONVERSOR FALHOU; tail -5 "$J/converte.log"; exit 1; }
cp "$C/model/westplay/base/"wb_nozzle_tex.* "$P/model/westplay/base/"; cp -r "$C/automat/." "$P/automat/"
for m in nozzle nzbody; do node tools/personagem/base/16_aparencias.js "$(cygpath -m "$C")/model/westplay/base/wb_$m" "$J/e_wb_$m/base/model/westplay/base/wb_$m.pit" "$(cygpath -m "$P")/model/westplay/base/wb_$m" "$(cygpath -m "$C")" "$(cygpath -m "$P")" & done; wait
for m in nozzle nzbody; do node "$TEMP/confere_var.js" "$(cygpath -m "$C")/model/westplay/base/wb_$m" "$(cygpath -m "$P")/model/westplay/base/wb_$m" default p7131220 p221a110 p112b230 pa110 pb230 & done; wait
du -sh "$P"; ls "$P/model/westplay/base" | wc -l; ls -la "$P/model/westplay/base/"*.pm[dg] | awk '{print $5,$9}'

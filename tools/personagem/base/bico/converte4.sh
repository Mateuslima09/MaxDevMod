# the game's five models from teste.blend, one at a time and at low priority, into the mod's package
S="C:/Users/User/AppData/Local/Temp/claude/s/497594548518/scratchpad"; J="$S/base/jogo3"; W=/c/Users/User/scs-conversion-tools-2.20/programa; B="$LOCALAPPDATA/Programs/Blender 3.6/blender.exe"; cd /c/Users/User/OneDrive/Documentos/MaxDevMod-repo
L(){ cmd //c start "" //b //wait //low "$(cygpath -w "$B")" -t 2 "$@" 2>&1; }
ex(){ b="$J/e_$2/base"; rm -rf "$J/e_$2"; mkdir -p "$b/model/westplay/base/anim"; cp "$J/tex"/wb_*.tga "$b/model/westplay/base/"; export WESTPLAY_SCS_BASE="$b"; L -b "$J/$1.blend" --python tools/personagem/exportar_scs.py -- base base $2 "" $3 $4 > "$J/$2.log"; }
# two at a time: more than that weighs on the PC
ex bico wb_nozzle wb_player & ex bico wb_nzbody wb_player headless & wait
D="$W/linked_wb/model/westplay/base"
for m in nozzle nzbody; do cp "$J/e_wb_$m/base/model/westplay/base/"wb_$m.pi* "$D/"; cp "$J/e_wb_$m/base/model/westplay/base/"*.tga "$J/e_wb_$m/base/model/westplay/base/"*.tobj "$D/"; done; rm -f "$D"/wb_{body,phone,phbody,nzbody,nozzle}.pis
# the colours: textures no material names yet
for t in "$J/tex"/wb_*.tga; do n=$(basename "$t" .tga); [ -f "$D/$n.tobj" ] && [ -f "$D/$n.tga" ] && continue; b=$(echo "$n" | sed -E 's/_[1-6]$//; s/bota2/bota1/'); cp "$t" "$D/"; sed "s/$b\.tga/$n.tga/" "$D/$b.tobj" > "$D/$n.tobj"; done
for t in "$J/tex"/wb_*_[1-6].tga; do cmp -s "$t" "$D/$(basename "$t")" || cp "$t" "$D/"; done
( cd "$W/bin/win_x64/tools"; timeout 400 ./resconvert.exe -update -root linked_wb > "$J/conv.log" 2>&1; echo "conv $?" ); grep -i -E "error|warning" "$J/conv.log" | head
C="$W/rsrc/linked_wb/@cache"; ls -la --time-style=+%H:%M "$C/model/westplay/base" | awk '{print $5,$6,$7}' | grep -E "pm|ac_|_[1-6]\." ; date +%H:%M

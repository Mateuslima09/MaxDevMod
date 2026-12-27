# the game's five models from teste.blend, one at a time and at low priority, into the mod's package
S="C:/Users/User/AppData/Local/Temp/claude/s/497594548518/scratchpad"; J="$S/base/jogo2"; W=/c/Users/User/scs-conversion-tools-2.20/programa; B="$LOCALAPPDATA/Programs/Blender 3.6/blender.exe"; cd /c/Users/User/OneDrive/Documentos/MaxDevMod-repo
L(){ cmd //c start "" //b //wait //low "$(cygpath -w "$B")" -t 2 "$@" 2>&1; }
WX=$(dirname "$(find /c/Users/User/OneDrive/Documentos/personagem_scs -maxdepth 2 -name wx_phone.blend | head -1)")
L -b "$J/teste.blend" --python "$S/base/mao.py" -- "$(cygpath -m "$WX/wx_phone.blend")" phone_tex "$J/celular.blend" | grep -E "line [0-9]" &
L -b "$J/teste.blend" --python "$S/base/mao.py" -- "$(cygpath -m "$WX/wx_nzbody.blend")" nozzle_tex "$J/bico.blend" | grep -E "line [0-9]"; wait
ex(){ b="$J/e_$2/base"; rm -rf "$J/e_$2"; mkdir -p "$b/model/westplay/base/anim"; cp "$J/tex"/wb_*.tga "$b/model/westplay/base/"; export WESTPLAY_SCS_BASE="$b"; L -b "$J/$1.blend" --python tools/personagem/exportar_scs.py -- base base $2 "" $3 $4 > "$J/$2.log"; }
# two at a time: more than that weighs on the PC
ex teste wb_player & ex teste wb_body wb_player headless & wait; ex celular wb_phone wb_player & ex celular wb_phbody wb_player headless & wait; ex bico wb_nzbody wb_player headless
D="$W/linked_wb/model/westplay/base"
for m in player body phone phbody nzbody; do cp "$J/e_wb_$m/base/model/westplay/base/"wb_$m.pi* "$D/"; cp "$J/e_wb_$m/base/model/westplay/base/"*.tga "$J/e_wb_$m/base/model/westplay/base/"*.tobj "$D/"; done; rm -f "$D"/wb_{body,phone,phbody,nzbody}.pis
( cd "$W/bin/win_x64/tools"; timeout 100 ./resconvert.exe -update -root linked_wb > "$J/conv.log" 2>&1; echo "conv $?" ); grep -i -E "error|warning" "$J/conv.log" | head
C="$W/rsrc/linked_wb/@cache"; P="$TEMP/anim/pacote"; cp "$C/model/westplay/base/"wb_* "$P/model/westplay/base/"; cp -r "$C/automat/." "$P/automat/"
for m in player body phone phbody nzbody; do echo "$m $(xxd -s 24 -l 8 -p "$P/model/westplay/base/wb_$m.pmg") $(date -r "$C/model/westplay/base/wb_$m.pmg" +%H:%M)"; done
for m in player body phone phbody nzbody; do grep -a -o -E "/(automat|model)/[a-z0-9_/]+\.(mat|tobj)" "$P/model/westplay/base/wb_$m.pmd"; done | sort -u | while read f; do [ -f "$P$f" ] && echo ok || echo "FALTA $f"; done | sort | uniq -c; date +%H:%M

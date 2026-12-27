# the five gesture animations (shoulder and thumb fixed) and the five models, into the mod's package
S="C:/Users/User/AppData/Local/Temp/claude/s/497594548518/scratchpad"; J="$S/base/jogo2"; cd /c/Users/User/OneDrive/Documentos/MaxDevMod-repo
L(){ cmd //c start "" //b //wait //low "$(cygpath -w "$LOCALAPPDATA/Programs/Blender 3.6/blender.exe")" -t 2 "$@" 2>&1; }
P="$TEMP/anim/pacote/model/westplay/base"; N="$J/pia_ombro"; A="$J/pessoa_ombro"; mkdir -p "$N" "$A/anim" "$J/pma_ombro" "$J/pma_antes"
for a in gesture1 gesture2 gwalk1 gwalk2 gwalk3; do cp -n "$P/anim/$a.pma" "$J/pma_antes/"; done
L -b "$J/g_andar.blend" --python-exit-code 1 --python tools/personagem/exportar_anim.py -- wb_player "$N" "gwalk1:gandar_1,gwalk2:gandar_2,gwalk3:gandar_3" > "$J/pia_andar.log" &
L -b "$J/g_parado.blend" --python-exit-code 1 --python tools/personagem/exportar_anim.py -- wb_player "$N" "gesture1:gesto_1,gesture2:gesto_2" > "$J/pia_parado.log" & wait
grep -h -E "^PIA|Traceback|line [0-9]" "$J/pia_andar.log" "$J/pia_parado.log" | grep -v 'key "'; date +%H:%M:%S
bash "$S/base/converte.sh"
cp "$J/e_wb_player/base/model/westplay/base/wb_player.pis" "$A/"; cp "$N"/*.pia "$A/anim/"
for a in gesture1 gesture2 gwalk1 gwalk2 gwalk3; do node tools/personagem/pia_para_pma.js "$A" $a "$J/pma_ombro/$a.pma" "$P/anim/walk.pma"; done
cat > "$J/confere.js" <<'EOJ'
const fs=require('fs');const [,,n,v,g]=process.argv;const m=fs.readFileSync(g).subarray(24,32);let ok=1;
for(const a of ['gesture1','gesture2','gwalk1','gwalk2','gwalk3']){const x=fs.readFileSync(`${n}/${a}.pma`),y=fs.readFileSync(`${v}/${a}.pma`);const t=x.length===y.length,k=x.subarray(12,20).equals(m),c=x.subarray(0,12).equals(y.subarray(0,12))&&x.subarray(20,40).equals(y.subarray(20,40));if(!t||!k)ok=0;console.log(a,'tamanho',x.length,y.length,'marca',k,'cabecalho',c,x.subarray(0,40).toString('hex'))}process.exit(ok?0:1)
EOJ
node "$J/confere.js" "$J/pma_ombro" "$J/pma_antes" "$P/wb_player.pmg" && cp "$J/pma_ombro/"*.pma "$P/anim/" && echo COPIADO; date +%H:%M:%S

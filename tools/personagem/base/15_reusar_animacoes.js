// The base's skeleton is the MaxDevMod man's bone for bone; only the skeleton's mark (8 bytes, at 24 in a .pmg, 12 in a .pma)
// differs, from its name. Copy every animation and write the base's own mark.
//   node 15_reusar_animacoes.js <pasta anim de origem> <origem .pmg> <destino .pmg> <pasta anim de destino>
const fs=require('fs'),p=require('path');const [,,de,pmgA,pmgB,para]=process.argv;
const a=fs.readFileSync(pmgA).subarray(24,32),b=fs.readFileSync(pmgB).subarray(24,32);fs.mkdirSync(para,{recursive:true});let n=0;
for(const f of fs.readdirSync(de).filter(f=>f.endsWith('.pma'))){const d=fs.readFileSync(p.join(de,f));if(!d.subarray(12,20).equals(a))throw new Error('outro esqueleto: '+f);b.copy(d,12);fs.writeFileSync(p.join(para,f),d);n++}
console.log(n,'animacoes, marca',a.toString('hex'),'->',b.toString('hex'));

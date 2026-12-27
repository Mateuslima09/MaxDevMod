// The base man's outfits: his model has every piece, each made a part of its own, and each combination is a variant of the .pmd
// that shows only the parts worn (the game doesn't draw the others, nor their shadow). The colours (skin, shirt, trousers, hat,
// boots) are the model's looks: the same materials with other textures, whose .mat this writes beside the converter's.
// The names are `westplay_shared::Outfit`'s: `p` and a digit for each place: head, beard, glasses, shirt with watch, trousers,
// shoes, chain (the headless bodies only from the shirt on); `c` and skin, shirt, trousers, hat, boots,
// glasses, hair (the headless bodies only the first hair).
//   node 16_aparencias.js <convertido sem .pmd> <seu .pit> <saida sem .pmd> <pasta com /automat de onde ler> <pasta do pacote>
const fs=require('fs');const [,,entra,pit,sai,lido,pacote]=process.argv;const b=fs.readFileSync(entra+'.pmd'),g=fs.readFileSync(entra+'.pmg'),u=i=>b.readUInt32LE(i),gu=i=>g.readUInt32LE(i);
const [ver,nm,nl,np,nv,npa,nat]=[0,1,2,3,4,5,6].map(i=>u(i*4));const [oL,oV,oP,oVal,oA,oM,oS]=[9,10,11,12,13,14,15].map(i=>u(i*4));
if(ver!==4||nl!==1||np!==0||nv!==1||npa!==1||nat!==1||oL!==0x40||oV!==0x48||oS!==oM+nm*4)throw new Error('pmd diferente do esperado');
const n=gu(4),oPar=gu(76),oPec=gu(84);if((gu(0)&0xff)!==0x15||gu(8)!==1||gu(20)!==0||gu(80)!==oPar+24||oPec!==oPar+24||gu(88)!==oPec+n*100||gu(92)!==0||gu(oPar+8)!==n||gu(oPar+12)!==0)throw new Error('pmg diferente do esperado');
const nomes=[...fs.readFileSync(pit,'utf8').matchAll(/Alias: "([^"]+)"/g)].map(x=>x[1]);if(nomes.length!==nm)throw new Error('materiais '+nomes.length+' '+nm);
const modelo=nomes.reduce((a,b)=>a.length<b.length?a:b),peca=nomes.map(n=>n===modelo?'corpo':n.slice(modelo.length+1));
const semCabeca=/body$/.test(modelo);
const BARBA=['','barba_rala','barba_curta','barba_cheia','cavanhaque','bigode'],OCULOS=['','juliet','oculos_aviador','oculos_quadrado'],CAMISA=['nua','longa','brasil','florida','moletom','moletom'],CORRENTE=['','grossa','fina'];
// the pieces always worn together are one part
function grupo(n){
  if(n==='corpo'||n==='rosto'||/^(phone|nozzle|celular|bico|wx_)/.test(n))return 'sempre';if(n==='nada')return 'nunca';
  if(/^oculos_(metal|lente|haste|borracha)$/.test(n))return 'juliet';if(/^(pulseira|caixa|mostrador)$/.test(n))return 'relogio';if(n==='cabelo_base'||n==='cabelo_fio')return 'cabelo';if(n==='moletom'||n==='moletom_detalhes')return 'moletom';
  n=n.replace(/^(camisa.*)_gola$/,'$1').replace(/^((?:barba|bigode|cavanhaque).*)_fio$/,'$1');
  if(/^(pele_(tronco|braco|pernas|canela|pes|pes_chinelo)|camisa|camisa_brasil|camisa_florida|calca|calcao|tenis|botina_marrom|chinelo|oculos_aviador|oculos_quadrado|relogio_aco|cabelo_maquina1|chapeu|chapeu_palha|bone_caramelo|bone_bege|chapeu_aba|corrente_(grossa|fina)_(nua|longa|brasil|florida)|moletom_capuz|moletom_capuz_alto)$/.test(n)||BARBA.includes(n))return n;
  throw new Error('peca desconhecida '+n);
}
function ve(g,o){switch(g){
  case 'sempre':return true;case 'nunca':return false;
  case 'pele_tronco':return !o.camisa;case 'pele_braco':return o.camisa!==1&&o.camisa<4;case 'pele_pernas':return !o.calca;case 'pele_canela':return o.calca!==1;case 'pele_pes':return o.sapato===0;case 'pele_pes_chinelo':return o.sapato===3;
  case 'moletom':return o.camisa>=4;case 'moletom_capuz':return o.camisa===4||semCabeca&&o.camisa===5;case 'moletom_capuz_alto':return o.camisa===5;
  case 'camisa':return o.camisa===1;case 'camisa_brasil':return o.camisa===2;case 'camisa_florida':return o.camisa===3;case 'calca':return o.calca===1;case 'calcao':return o.calca===2;
  case 'tenis':return o.sapato===1;case 'botina_marrom':return o.sapato===2;case 'chinelo':return o.sapato===3;case 'relogio':return o.relogio===1;case 'relogio_aco':return o.relogio===2;
  case 'cabelo_maquina1':return o.cabeca===1||o.cabeca>=3;case 'cabelo':return o.cabeca===2;case 'chapeu':return o.cabeca===3;case 'chapeu_palha':return o.cabeca===4;case 'bone_caramelo':return o.cabeca===5;case 'bone_bege':return o.cabeca===6;case 'chapeu_aba':return o.cabeca===7;}
  if(g.startsWith('corrente_'))return g==='corrente_'+CORRENTE[o.corrente]+'_'+CAMISA[o.camisa];
  return g===BARBA[o.barba]||g===OCULOS[o.oculos];
}
// the texture a material has in a look
const PELO=/^(cabelo|cabelo_curto|cabelo_fio|barba_rala|barba_curta|barba_cheia|barba_fio|cavanhaque|bigode)$/;
function tinta(t,l){
  const c=(k)=>k?t+'_'+k:t;if(t==='player')return c(l.pele);if(t==='rosto')return c(l.pele%3);if(PELO.test(t))return l.cabelo?t+'_'+(l.cabelo+1):t;if(t==='ac_moletom')return c(l.camisa%4);if(t==='camisa'||t==='gola')return c(l.camisa);
  if(t==='calca')return c(l.calca%3);if(t==='ac_calcao')return c(l.calca);if(/^(chapeu|chapeu_palha|ac_bone1|ac_bone2|ac_aba)$/.test(t))return c(l.chapeu);if(t==='oculos')return c(l.oculos);if(t==='ac_bota1')return l.bota===1?'ac_bota2':t;if(t==='ac_chinelo'||t==='tenis')return c(l.bota);return t;
}
const ALF='\0'+'0123456789abcdefghijklmnopqrstuvwxyz_';const token=t=>{let v=0n;for(const c of [...t].reverse())v=v*38n+BigInt(ALF.indexOf(c));const q=Buffer.alloc(8);q.writeBigUInt64LE(v);return q};
if(!token('default').equals(b.subarray(oL,oL+8)))throw new Error('nome da aparencia');
const vars=[['default',{cabeca:2,barba:1,oculos:1,camisa:1,calca:1,sapato:1,relogio:0,corrente:0}]],ate=n=>[...Array(n).keys()];
for(const cabeca of semCabeca?[0]:ate(8))for(const barba of semCabeca?[0]:ate(6))for(const oculos of semCabeca?[0]:ate(4))
  for(const [camisa,relogio] of [[0,0],[0,1],[0,2],[1,0],[2,0],[2,1],[2,2],[3,0],[3,1],[3,2],[4,0],[5,0]])for(const calca of ate(3))for(const sapato of ate(4))for(const corrente of ate(3)){
    if(!calca&&sapato===2)continue; // no boots over bare legs: under 65536 variants
    if(camisa>=4&&(!calca||corrente||(camisa===5&&cabeca>2)))continue; // the hoodie: over trousers, no chain, its hood over no hat
    const cr=camisa>=4?'ab'[camisa-4]:camisa===0?relogio:camisa===1?3:camisa*3-2+relogio;vars.push(['p'+(semCabeca?'':`${cabeca}${barba}${oculos}`)+`${cr}${calca}${sapato}${corrente}`,{cabeca,barba,oculos,camisa,relogio,calca,sapato,corrente}])}
const looks=[['default',{pele:0,camisa:0,calca:0,chapeu:0,bota:0,oculos:0,cabelo:0}]];
for(const pele of ate(6))for(const camisa of ate(5))for(const calca of ate(7))for(const chapeu of ate(3))for(const bota of ate(3))for(const oculos of ate(7))for(const cabelo of ate(semCabeca?1:5)){
  if(cabelo===4&&oculos===6&&chapeu===2)continue; // one mix less: under 65536 looks (`Outfit::look` never asks for it)
  looks.push([`c${pele}${camisa}${calca}${chapeu}${bota}${oculos}${cabelo}`,{pele,camisa,calca,chapeu,bota,oculos,cabelo}])}
// .pmg: a part for each group (its pieces brought together), everything after them moved.
const grupos=[...new Set(['sempre',...Array.from({length:n},(_,i)=>grupo(peca[g.readUInt32LE(oPec+i*100+16)]))])],G=grupos.length;
const ordem=Array.from({length:n},(_,i)=>i).sort((a,b)=>grupos.indexOf(grupo(peca[g.readUInt32LE(oPec+a*100+16)]))-grupos.indexOf(grupo(peca[g.readUInt32LE(oPec+b*100+16)]))||a-b);
const mais=(G-1)*24,cab=Buffer.from(g.subarray(0,oPar)),pecas=Buffer.concat(ordem.map(i=>g.subarray(oPec+i*100,oPec+i*100+100))),partes=Buffer.alloc(G*24);
cab.writeUInt32LE(G,8);for(const i of [80,84,88,96,104])cab.writeUInt32LE(gu(i)+mais,i);
for(let i=0;i<n;i++)for(let k=16;k<25;k++){const o=pecas.readUInt32LE(i*100+k*4);if(o===0xffffffff)continue;if(o<gu(96)||o>=g.length)throw new Error('peca '+i+' campo '+k);pecas.writeUInt32LE(o+mais,i*100+k*4)}
let de=0;grupos.forEach((q,i)=>{const q1=ordem.filter(j=>grupo(peca[g.readUInt32LE(oPec+j*100+16)])===q).length;token(i?'peca'+i:'defaultpart').copy(partes,i*24);partes.writeUInt32LE(q1,i*24+8);partes.writeUInt32LE(de,i*24+12);de+=q1});if(de!==n)throw new Error('pecas');
// the materials of each look, by the path of their .mat
const caminho=o=>{const e=b.indexOf(0,o);return b.toString('latin1',o,e)},mats=Array.from({length:nm},(_,i)=>caminho(u(oM+i*4))),texto=mats.map(m=>fs.readFileSync(lido+m,'latin1')),onde=new Map(),str=[];let tam=0;
const poe=t=>{if(!onde.has(t)){onde.set(t,tam);const q=Buffer.from(t+'\0','latin1');str.push(q);tam+=q.length}return onde.get(t)};let novos=0;
const fonte=texto.map((x,i)=>{const r=/source : "(\/model\/westplay\/base\/wb_)([a-z0-9_]+)\.tobj"/.exec(x);if(!r)throw new Error('textura de '+mats[i]);return r});
const doLook=looks.map(([,l])=>mats.map((m,i)=>{
  const r=fonte[i];const t=tinta(r[2],l);if(t===r[2])return poe(m);
  const nome=m.replace(/\.mat$/,'_'+t.slice(-1)+'.mat');if(!onde.has(nome)){for(const e of ['.tobj','.dds'])if(!fs.existsSync(pacote+r[1]+t+e))throw new Error('falta '+r[1]+t+e);fs.mkdirSync(pacote+nome.slice(0,nome.lastIndexOf('/')),{recursive:true});fs.writeFileSync(pacote+nome,texto[i].replace(r[0],`source : "${r[1]}${t}.tobj"`),'latin1');novos++}
  return poe(nome)}));
// .pmd: the looks, a variant for each outfit, "visible" for each part.
const N=looks.length,V=vars.length,oV2=oL+N*8,oP2=oV2+V*8,oA2=oP2+G*8,oVal2=oA2+G*16,oM2=oVal2+V*G*4,oS2=oM2+N*nm*4,c=Buffer.from(b.subarray(0,oL)),P=Buffer.alloc(G*8),A=Buffer.alloc(G*16),val=Buffer.alloc(V*G*4),M=Buffer.alloc(N*nm*4);
if(V>=65536||N>=65536)throw new Error('variantes ou cores demais');
[[2,N],[4,V],[5,G],[6,G],[7,G*4],[8,tam],[10,oV2],[11,oP2],[12,oVal2],[13,oA2],[14,oM2],[15,oS2]].forEach(([i,v])=>c.writeUInt32LE(v,i*4));
for(let i=0;i<G;i++){P.writeUInt32LE(i,i*8);P.writeUInt32LE(i+1,i*8+4);b.copy(A,i*16,oA,oA+12);A.writeUInt32LE(i*4,i*16+12)}
vars.forEach(([,o],v)=>grupos.forEach((q,i)=>{if(ve(q,o))val.writeUInt32LE(1,(v*G+i)*4)}));doLook.forEach((l,k)=>l.forEach((o,i)=>M.writeUInt32LE(o+oS2,(k*nm+i)*4)));
fs.writeFileSync(sai+'.pmd',Buffer.concat([c,...looks.map(x=>token(x[0])),...vars.map(x=>token(x[0])),P,A,val,M,...str]));
fs.writeFileSync(sai+'.pmg',Buffer.concat([cab,partes,pecas,g.subarray(gu(88))]));
console.log(modelo,V,'variantes',N,'cores',G,'partes',nm,'materiais',novos,'mat novos; strings do conversor',u(32),'nossas',tam);

// The cigarette in each person's hand, their mouth and where the stream leaves: what `fuma_todos.py` said (its logs), as Rust.
//   node tabela_fumo.js <logs' folder> > crates/plugin/src/character/smoke_table.rs
const fs=require('fs'),D=process.argv[2],Q={chapeu:'wh',cowboy:'wc',gordinho:'wg',maxdevmod:'wx',obra:'wo',tatuado:'wt',woman:'wm',base:'wb'};
let o=`//! Made by \`tools/personagem/base/fumar/tabela_fumo.js\`: smoking and peeing, for each person, in their own space (right, up,
//! back; millimetres, ways in thousandths). The cigarette between the fingers (its place, the way its lit end points), every
//! other frame of the arm raised and the first breath of it; the mouth; where the stream leaves.

pub(super) struct Smoker {
    pub prefix: &'static str,
    pub mouth: [i16; 3],
    pub stream: [i16; 3],
    pub cigarette: [[i16; 6]; ${108}],
}

#[rustfmt::skip]
pub(super) const SMOKERS: [Smoker; 8] = [
`;
const k=v=>'['+v.map(x=>Math.round(x*1000)).join(', ')+']';
for(const [d,p] of Object.entries(Q)){const l=fs.readFileSync(`${D}/${d}.log`,'utf8').split(/\r?\n/).find(l=>l.startsWith('Q FUMO'));const j=JSON.parse(l.slice(l.indexOf('{'),l.lastIndexOf('}')+1));const c=j.cig.filter((_,i)=>i%2==0);if(c.length!=108)throw d+c.length;
o+=`    Smoker { prefix: "${p}", mouth: ${k(j.boca)}, stream: ${k(j.xixi)}, cigarette: [\n`;for(let i=0;i<108;i+=6)o+='        '+c.slice(i,i+6).map(k).join(', ')+',\n';o+='    ] },\n'}
process.stdout.write(o+'];\n');

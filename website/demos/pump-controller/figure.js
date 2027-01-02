/* The front page: a board with eight mistakes. The visitor finds them or lets better_erc do it, and fixes them. */
(function(){
const {esc,Demo,hold,other}=Site,$=s=>document.querySelector(s),demo=new Demo('pump-controller');
/* Each mistake: the control that fixes it, the parts that are right answers, its checks, and the words of the button */
const M={
 rd:{refs:['J1','R1','R2'],checks:['USB-1'],fix:'Add two 5.1 kΩ resistors'},
 cap:{refs:['C1'],checks:['DEC-12'],fix:'Turn C1 round'},
 en:{refs:['U1'],checks:['SEQ-2'],fix:'Tie EN to VBUS'},
 pu:{refs:['R3','R4','SCL'],checks:['I2C-1','I2C-8','I2C-9'],fix:'Fit 4.7 kΩ pull-ups'},
 addr:{refs:['U3','U4'],checks:['I2C-5'],fix:'Tie ADDR of U4 high'},
 gate:{refs:['Q1','R5'],checks:['IO-11'],fix:'Add a gate pull-down'},
 fly:{refs:['K1','D1'],checks:['DRV-9'],fix:'Add a diode to the coil'},
 led:{refs:['D2','R6'],checks:['DRV-17'],fix:'Add a series resistor'}};
const K=Object.keys(M),st=demo.start(),found=new Set();
let fresh=null,F=demo.at(st);
const right=c=>st[c]===demo.by[c].good;
const of=(k,all=F)=>all.filter(f=>M[k].checks.includes(f.check)&&f.severity!=='suggestion'),fixed=k=>!of(k).length;
const pop=k=>fresh===k?'new':'';
/* The mark of a found mistake: an ellipse, and the check's number beside it or at `at` */
function stamp(s,k,x,y,rx,ry=rx,at){
  if(!found.has(k)||fixed(k))return;
  const c=of(k)[0].check,[X,Y]=at==='left'?[x-rx-c.length*7-11,y+4]:at||[x+rx*.55,y-ry+3];
  s.raw(`<g class="stamp"><ellipse pathLength="100" cx="${x}" cy="${y}" rx="${rx}" ry="${ry}"/><rect x="${X}" y="${Y-12}" width="${c.length*7+8}" height="16"/><text x="${X+4}" y="${Y}">${c}</text></g>`);
}
/* The six pictures, each of a part of the checked sheet */
const T={
 usb:['USB-C socket',['rd'],()=>{const s=new Sch(320,218,{gap:12});s.IC('J1','USB-C',30,36,90,140,{r:['VBUS|A4','CC1|A5','CC2|B5','','GND|A1'],dy:25});
   s.wire('M140 56H172').F('F1','',202,56,90,{gap:12}).pwr(240,56,'VBUS').wire('M232 56H240').gnd(140,156);
   if(right('rd')){s.wire('M140 81H265V90').wire('M140 106H200V111');s.R('R2','5.1k',200,141,0,{c:pop('rd')});s.R('R1','5.1k',265,120,0,{c:pop('rd')});s.gnd(200,171).gnd(265,150)}else{s.nc(140,81).nc(140,106)}
   stamp(s,'rd',143,94,11,24,[158,98]);return s}],
 ldo:['3.3 V supply',['cap','en'],()=>{const s=new Sch(320,218);s.pwr(30,50,'VBUS');s.wire('M30 50H150');s.dot(85,50);
   if(right('cap'))s.CP('C1','4.7u',85,80,0,{c:pop('cap'),lx:-10,ly:70});else s.CP('C1','4.7u',85,80,180,{lx:-10,ly:70});s.gnd(85,110);
   s.IC('U1','AP2112K-3.3',170,30,76,76,{l:['IN|1','','EN|3'],r:['OUT|4'],b:[['GND',38,'2']]});s.gnd(208,126);s.wire('M266 50H300').pwr(300,50,'+3V3');
   if(right('en'))s.wire('M150 90H135V50','',pop('en')).dot(135,50);else s.wire('M150 90H135V165H285V50').dot(285,50);
   stamp(s,'cap',85,80,25,25,'left');stamp(s,'en',143,90,17,17,[141,121]);return s}],
 bus:['I2C bus',['pu'],()=>{const s=new Sch(320,218,{gap:12}),v=demo.option('pu',st.pu).label.replace(' kΩ','k').replace(' Ω','');
   s.IC('U2','STM32F030F4',30,70,92,100,{r:['PA9|17','PA10|18'],y0:38,dy:30,b:[['VSS',46,'15']],t:[['VDD',70,'16']],lx:-4,ly:-14});s.gnd(76,190);s.pwr(100,50,'+3V3');
   s.raw('<g class="sym" data-ref="SCL"><rect class="hit" x="150" y="94" width="160" height="58"/></g>');
   s.wire('M142 108H305','SCL').wire('M142 138H305','SDA').lab(305,108,'SCL','end').lab(305,138,'SDA','end');
   if(st.pu!=='none'){s.R('R3',v,180,72,0,{c:pop('pu')});s.R('R4',v,235,72,0,{c:pop('pu')});s.wire('M180 102V108').wire('M235 102V138').dot(180,108,235,138).pwr(180,42,'+3V3').pwr(235,42,'+3V3')}
   st.pu==='none'?stamp(s,'pu',208,123,26):stamp(s,'pu',218,72,58,34,[258,42]);return s}],
 exp:['Port expanders',['addr'],()=>{const s=new Sch(320,218),high=right('addr');s.wire('M15 34H215').wire('M15 56H265').lab(15,34,'SCL').lab(15,56,'SDA');
   [['U3',60],['U4',195]].forEach(([r,x],i)=>{s.IC(r,'TCA6408A',x,92,90,70,{t:[['SCL',20,'14'],['SDA',70,'15']],b:[['ADDR',45,'2']],in:1,iy:-8});s.t(x+45,92+52,i&&high?'0x21':'0x20','lab','middle');s.wire(`M${x+20} 72V34`).wire(`M${x+70} 72V56`)});
   s.dot(80,34,130,56);s.gnd(105,182);if(high)s.wire('M240 182H305','',pop('addr')).pwr(305,182,'+3V3');else s.gnd(240,182);
   stamp(s,'addr',240,187,22,22,'left');return s}],
 pump:['Pump relay',['fly','gate'],()=>{const s=new Sch(320,218,{gap:12});s.input(44,130,'RUN');s.wire('M44 130H140');
   s.Q('Q1','2N7002',170,130,'n');s.gnd(180,160);s.coil('K1','G5V-1',180,70,0,{lx:24,ly:26});s.pwr(180,40,'VBUS');
   s.raw('<path class="nc" stroke-dasharray="4 4" d="M196 70H252"/>');s.wire('M262 30V52L251 86').wire('M262 84V110').raw('<circle class="part" cx="262" cy="86" r="2.5"/><circle class="part" cx="262" cy="52" r="2.5"/>');s.lab(268,40,'PUMP_A').lab(268,112,'PUMP_B');
   if(right('fly')){s.D('D1','1N4148',115,70,180,{c:pop('fly'),a:'end',gap:14});s.wire('M115 40H180M115 100H180').dot(180,40,180,100)}
   if(right('gate')){s.R('R5','100k',90,160,0,{c:pop('gate')});s.dot(90,130).gnd(90,190)}
   stamp(s,'fly',180,70,25);stamp(s,'gate',148,130,19,19,[90,162]);return s}],
 led:['Status light',['led'],()=>{const s=new Sch(320,218,{gap:12}),r=right('led');s.IC('U2','STM32F030F4',30,50,92,70,{r:['PA1|7'],y0:35});s.wire(r?'M142 85H150M210 85H250V95':'M142 85H250V95');
   if(r)s.R('R6','1k',180,85,90,{c:pop('led'),gap:14});s.LED('D2','red',250,125,0,{gap:31});s.gnd(250,155);stamp(s,'led',250,125,26,26,'left');return s}]};
const B=$('#board');B.innerHTML=Object.keys(T).map(t=>`<div class="tile" data-t="${t}"></div>`).join('');
function tile(t){
  const e=B.querySelector(`[data-t=${t}]`),[name,own,draw]=T[t],act=document.activeElement,keep=e.contains(act)&&act.dataset.ref,done=own.every(k=>fixed(k)&&found.has(k));
  e.innerHTML=`<h2>${name}${done?'<em>fixed</em>':''}</h2>${draw().svg(`role="group" aria-label="${name}"`)}`+(t==='bus'?`<fieldset class="pu" ${found.has('pu')?'':'style="visibility:hidden"'}><legend>Pull-ups</legend>${demo.by.pu.options.map(o=>`<button type="button" data-pu="${o.id}" aria-pressed="${st.pu===o.id}">${esc(o.label)}</button>`).join('')}</fieldset>`:'');
  e.querySelectorAll('.sym[data-ref]').forEach(g=>{g.setAttribute('role','button');g.setAttribute('tabindex','0');g.setAttribute('aria-label',g.dataset.ref==='SCL'?'The I2C wires':g.dataset.ref)});
  if(keep)e.querySelector(`[data-ref="${keep}"]`)?.focus();
}
const tiles=k=>Object.keys(T).filter(t=>!k||T[t][1].includes(k)).forEach(tile);

/* What the dock says; each text with the buttons for it */
const N=['no','one','two','three','four','five','six','seven','eight'];
const fixBtn=k=>`<button class="btn" type="button" data-fix="${k}">${M[k].fix}</button>`,allBtn='<button class="btn o" type="button" data-fixall>Fix all</button>',runBtn='<button class="btn" type="button" data-run>Run berc check</button>',restBtn='<button class="btn o" type="button" data-run>Show the rest</button>';
const say=(text,buttons='')=>{$('#say').innerHTML=text;$('#act').innerHTML=buttons};
const line=(f,left)=>`<b>${f.check}</b> ${esc(f.message)}<small>${left}<span class="fixis"> Fix: ${esc(f.fix)}</span></small>`;
const count=()=>found.size===8?'All eight found.':`${found.size} of 8 found.`;
const HELLO='<b>Select a part or a wire that looks wrong.</b><small>Something that is missing counts too: select the part that needs it.</small>';
const tell=k=>say(line(of(k)[0],count()),fixBtn(k)+(found.size<8?restBtn:allBtn));
function pips(){
  const a=K.filter(k=>found.has(k)).map(k=>fixed(k)?'x':'f').sort().reverse();
  $('#pips').innerHTML=K.map((_,i)=>`<i class="${a[i]||''}"></i>`).join('');
  $('#pips').setAttribute('aria-label',`${found.size} of 8 found, ${a.filter(x=>x==='x').length} fixed`);
}

/* The report: one row for each mistake that never changes its height, and a box for the rest */
const START=demo.at(demo.start()),pins=fs=>fs.length>1?` The same for ${fs.slice(1).map(f=>esc(other(f,fs[0]))).join(', ')}.`:'';
const row=fs=>`<b>${fs[0].check}</b><span>${esc(fs[0].message)}<small>${pins(fs)} Fix: ${esc(fs[0].fix)}</small></span>`;
const GONE=k=>`<b>Fixed</b><span>better_erc no longer reports ${of(k,START)[0].check}.</span>`,CLOSED='<b>?</b><span>Not found yet</span>';
$('#rows').innerHTML=K.map(k=>`<li data-k="${k}"></li>`).join('');
/* The report also sets the nets under the board (tracks.js), each from the mistake on it */
const rowOf=k=>$(`#rows [data-k="${k}"]`);
function report(){
  for(const k of K){const e=rowOf(k),fs=of(k);e.className=!found.has(k)?'closed':fs.length?fs[0].severity:'gone';e.innerHTML=!found.has(k)?CLOSED:fs.length?row(fs):GONE(k)}
  const own=new Set(K.flatMap(k=>M[k].checks)),rest=F.filter(f=>!own.has(f.check)||f.severity==='suggestion'),n=s=>rest.filter(f=>f.severity===s).length;
  Object.entries({en:'+3V3',pu:'SCL',rd:'CC1',fly:'COIL',led:'LED_A'}).forEach(([k,net])=>{const fs=of(k);Site.track(net,!found.has(k)?'':fs.length?'open':'clear',!found.has(k)?'':fs.length?fs[0].check:'clear')});
  const order=['error','warning','suggestion','info'];rest.sort((a,b)=>order.indexOf(a.severity)-order.indexOf(b.severity));
  $('#restname').textContent=`${n('warning')} warnings and ${n('suggestion')} suggestions beside the eight`;
  const like={};for(const f of rest)(like[f.check+f.fix]??=[]).push(f);
  $('#rest').innerHTML=Object.values(like).map(fs=>`<li class="${fs[0].severity}">${row(fs)}</li>`).join('');
}
function check(){F=demo.at(st)}
function all(){check();tiles();pips();report()}

function after(k){
  check();fresh=k;tiles(k);fresh=null;pips();report();
  if(!fixed(k))return tell(k);
  const open=K.filter(x=>found.has(x)&&!fixed(x)),left=8-found.size,gone=`<b>Checked again: ${M[k].checks[0]} is gone.</b>`;
  if(open.length){const f=of(open[0])[0];say(`${gone} Next is ${f.check}.<small>${esc(f.message)}</small>`,fixBtn(open[0])+allBtn)}
  else if(left)say(`${gone} ${N[left][0].toUpperCase()+N[left].slice(1)} ${left===1?'is':'are'} still hidden in the board.`,runBtn);
  else done();
}
const done=()=>say('<b>No errors left.</b> The report below still lists warnings and suggestions: a review does not end where the errors do.','<button class="btn" type="button" data-go>Read the report</button><button class="btn o" type="button" data-reset>Start again</button>');
function pick(ref){
  const k=K.find(k=>M[k].refs.includes(ref)&&!fixed(k));
  if(k){if(!found.has(k)){found.add(k);tiles(k);pips();report()}return tell(k)}
  if(['SCL','R3','R4'].includes(ref))return say('<b>The bus is fine.</b> Its pull-ups are in the range that better_erc allows.',found.size<8?runBtn:'');
  say(`<b>${esc(ref)} is fine.</b> better_erc reports no error on it.`,found.size<8?runBtn:'');
}
function run(){
  const before=found.size;K.forEach(k=>found.add(k));tiles();pips();report();
  const k=K.find(k=>!fixed(k)),f=of(k)[0];
  say(`<b>${before?`You found ${N[before]}, better_erc found all eight.`:'better_erc found all eight.'}</b><small>First: ${f.check}, ${esc(f.message)}</small>`,fixBtn(k)+allBtn);
}
const mend=k=>{st[k]=demo.by[k].good},focusDock=()=>$('#act .btn')?.focus({preventScroll:true});
document.addEventListener('click',e=>{
  const g=e.target.closest('#board .sym[data-ref]')||e.target.closest('#board text[data-for]');if(g)return pick(g.dataset.ref||g.dataset.for);
  const b=e.target.closest('button');if(!b)return;const d=b.dataset;
  if(d.fix){mend(d.fix);after(d.fix);focusDock()}
  else if('run' in d){run();focusDock()}
  else if('fixall' in d){K.forEach(mend);all();done();focusDock()}
  else if(d.pu){st.pu=d.pu;after('pu');B.querySelector(`[data-pu="${d.pu}"]`).focus({preventScroll:true})}
  else if('go' in d)$('#report').scrollIntoView();
  else if('reset' in d){Object.assign(st,demo.start());found.clear();all();say(HELLO,runBtn);B.scrollIntoView({block:'nearest'})}
});
B.addEventListener('keydown',e=>{const g=e.target.closest('.sym[data-ref]');if(g&&(e.key==='Enter'||e.key===' ')){e.preventDefault();pick(g.dataset.ref)}});
all();say(HELLO,runBtn);

/* Every text that a place can show decides its height */
const each=k=>demo.by[k].options.map(o=>of(k,demo.at({...demo.good(),[k]:o.id}))).filter(f=>f.length);
const first=of('rd',START)[0];
hold($('#say'),()=>[HELLO,...K.flatMap(k=>each(k).flatMap(fs=>[line(fs[0],'All eight found.'),`<b>Checked again: USB-1 is gone.</b> Next is ${fs[0].check}.<small>${esc(fs[0].message)}</small>`])),
  `<b>You found seven, better_erc found all eight.</b><small>First: ${first.check}, ${esc(first.message)}</small>`]);
K.forEach(k=>hold(rowOf(k),()=>[...each(k).map(fs=>`<div class="lay">${row(fs)}</div>`),`<div class="lay">${GONE(k)}</div>`]));
})();

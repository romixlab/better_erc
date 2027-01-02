/* An LED with its resistor, and its current on a scale that grows ten times with each step */
(function(){
const ohm=s=>s.endsWith('k')?parseFloat(s)*1e3:+s,VF=2,MAX=30,BRIGHT=8,x=i=>60+440*(Math.log10(i)+1)/4;
const now=st=>(st.v-VF)/ohm(st.r)*1e3,ma=i=>i<10?i.toFixed(1):Math.round(i);
function draw(st,say){
  const none=st.r==='none',i=none?1e3:now(st),bad=say.length?'no':'',s=new Sch(560,330,{gap:16}),glow=Math.min(1,Math.sqrt(i/60));
  s.raw(`<circle cx="150" cy="142" r="${18+52*glow}" style="fill:#ff3b30;stroke:none;opacity:${(.12+.5*glow).toFixed(2)}"/>`);
  s.pwr(150,46,`+${st.v} V`);
  if(none)s.wire('M150 46V112');else s.R('R1',st.r,150,76,0).wire('M150 106V112');
  s.LED('D1','red',150,142,0,{gap:34}).gnd(150,172);
  s.raw(`<text class="big ${bad||'g'}" x="280" y="110" style="font-size:44px">${none?'no limit':ma(i)+' mA'}</text><text class="m" x="282" y="140">${none?'Only the source sets the current':'through the LED'}</text>`);
  s.raw(`<rect class="win" x="${x(.1)}" y="246" width="${x(BRIGHT)-x(.1)}" height="16"/><rect class="win no" x="${x(BRIGHT)}" y="246" width="${x(1000)-x(BRIGHT)}" height="16"/><path class="ax" d="M${x(.1)} 262H${x(1000)}"/>`);
  for(const n of [.1,1,10,100,1000])s.raw(`<path class="ax" d="M${x(n)} 262V270"/><text class="m" x="${x(n)}" y="290" text-anchor="middle">${n===1000?'1 A':n+' mA'}</text>`);
  s.raw(`<path class="lim no" d="M${x(MAX)} 238V268"/><text class="m" x="${x(MAX)}" y="314" text-anchor="middle">most the LED takes: 30 mA</text><circle class="mark ${bad}" cx="${x(Math.min(i,1000))}" cy="254" r="9"/>`);
  return s.svg(`role="img" aria-label="${none?'An LED with no resistor':`An LED with ${ma(i)} milliamperes through it`}"`);
}
figure('led-resistor',{draw,fine:st=>`About ${ma(now(st))} mA flows, which is right for an indicator.<small>(${st.v} V − ${VF} V) / ${st.r}: the LED takes about 2 V, and the resistor takes the rest.</small>`});
})();

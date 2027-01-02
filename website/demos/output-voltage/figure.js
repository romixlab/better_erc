/* A converter with its feedback divider, and the voltage that the two resistors ask for */
(function(){
const ohm=s=>parseFloat(s)*1e3,REF=.6,IN=5,TOP=6,y=v=>290-250*Math.min(v,TOP)/TOP;
function draw(st,say){
  const v=REF*(1+ohm(st.top)/ohm(st.bot)),bad=say.length?'no':'g',s=new Sch(560,320,{gap:14});
  s.IC('U1','RT5760A',70,70,100,100,{l:['VIN'],r:['SW','','FB'],y0:30,dy:30,b:[['GND',50]]}).pwr(50,100,'+5V').gnd(120,190);
  s.wire('M190 100H200').L('L1','2.2u',230,100,90,{gap:12}).wire('M260 100H340').pwr(340,100,'+3V3').dot(300,100);
  s.R('R1',st.top,300,130,0).wire('M300 160V172').wire('M190 160H240V172H300').dot(300,172).R('R2',st.bot,300,202,0).gnd(300,232);
  s.raw(`<path class="ax" d="M430 290V40"/><rect class="win" x="431" y="${y(3.3*1.05)}" width="52" height="${y(3.3*.95)-y(3.3*1.05)}"/>`);
  for(let n=0;n<=TOP;n++)s.raw(`<path class="ax" d="M424 ${y(n)}H430"/><text class="m" x="418" y="${y(n)+5}" text-anchor="end">${n} V</text>`);
  s.raw(`<path class="lim ${bad==='no'?'no':''}" stroke-width="6" d="M431 ${y(v)}H483"/><text class="big ${bad}" x="300" y="308" text-anchor="middle" style="font-size:34px">${v>IN?'more than it has':v.toFixed(2)+' V'}</text>`);
  s.raw(`<text class="m" x="490" y="${y(3.3)+5}">3.3 V</text>`);
  return s.svg(`role="img" aria-label="The divider asks for ${v.toFixed(2)} volts on a rail named +3V3"`);
}
figure('output-voltage',{draw,fine:st=>`The divider sets ${(REF*(1+ohm(st.top)/ohm(st.bot))).toFixed(2)} V, within 5 % of the 3.3 V in the name of the rail.<small>0.6 V × (1 + ${st.top} / ${st.bot})</small>`});
})();

/* The input range of a linear regulator, and the heat that it makes */
(function(){
const OUT=3.3,MAX=5.5,DROP=i=>.375*i/300,x=v=>v<=7?50+(v-3)*92:418+(v-7)*7;
function draw(st,say){
  const v=+st.v,i=+st.i,bad=say.length?'no':'',low=OUT+DROP(i),heat=Math.max(0,v-OUT)*i,s=new Sch(580,300,{gap:12});
  s.pwr(110,50,`${st.v} V`).wire('M110 50H180').C('C1','1u',130,80,0,{a:'end',gap:16}).dot(130,50).gnd(130,110);
  s.IC('U1','TLV70233',200,34,110,52,{l:['IN|1'],r:['OUT|3'],y0:16,b:[['GND',55,'2']]}).gnd(255,106).wire('M330 50H420').C('C2','1u',380,80,0,{gap:16}).dot(380,50).gnd(380,110).pwr(420,50,'+3V3');
  s.raw(`<text class="big ${bad||'g'}" x="290" y="176" text-anchor="middle" style="font-size:32px">${heat<1000?Math.round(heat)+' mW':(heat/1000).toFixed(1)+' W'} of heat in U1</text>`);
  s.raw(`<rect class="win no" x="50" y="216" width="${x(low)-50}" height="18"/><rect class="win" x="${x(low)}" y="216" width="${x(MAX)-x(low)}" height="18"/><rect class="win no" x="${x(MAX)}" y="216" width="${x(24)-x(MAX)}" height="18"/><path class="ax" d="M50 234H${x(24)}"/>`);
  for(const n of [3,4,5,6,7,12,24])s.raw(`<path class="ax" d="M${x(n)} 234V241"/><text class="m" x="${x(n)}" y="260" text-anchor="middle">${n} V</text>`);
  s.raw(`<text class="m" x="${(x(low)+x(MAX))/2}" y="286" text-anchor="middle">${low.toFixed(2)} V to ${MAX} V is right at ${i} mA</text><circle class="mark ${bad}" cx="${x(v)}" cy="225" r="9"/>`);
  return s.svg(`role="img" aria-label="An input of ${v} volts, where ${low.toFixed(2)} to ${MAX} volts is right"`);
}
figure('regulator-input',{draw,fine:st=>`The input leaves enough for the regulator to work with, and it is not above the 5.5 V that the part is made for.<small>At ${st.i} mA the regulator needs about ${Math.round(DROP(+st.i)*1e3)} mV between its input and its output.</small>`});
})();

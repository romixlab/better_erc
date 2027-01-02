/* A 5 V or 3.3 V output into an input of a part on 3.3 V, and the level at the pin */
(function(){
const MAX=3.8,HIGH=2.31,CLAMP=3.9,y=v=>270-42*v;
const pin=st=>st.way==='divider'?st.v*20/30:st.way==='wire'?+st.v:Math.min(st.v,CLAMP);
function draw(st,say){
  const v=pin(st),bad=say.length?'no':'',s=new Sch(580,310,{gap:12});
  s.IC('U1','LVC1G17',30,90,80,70,{r:['Y|4'],y0:35,t:[['VCC',62,'5']],b:[['GND',40]],lx:0,ly:-14}).pwr(92,70,`+${st.v} V`).gnd(70,180);
  s.IC('U2','AC595',280,90,80,70,{l:['SER|14'],y0:35,t:[['VCC',62,'16']],b:[['GND',40]],lx:0,ly:-14}).pwr(342,70,'+3.3 V').gnd(320,180);
  if(st.way==='wire')s.wire('M130 125H260');
  else{s.wire('M130 125H150M210 125H260').R('R1',st.way==='divider'?'10k':st.way,180,125,90,{gap:12});if(st.way==='divider')s.R('R2','20k',236,155,0,{gap:-60,a:'start'}).dot(236,125).gnd(236,185)}
  s.raw(`<path class="ax" d="M450 270V40"/><rect class="win" x="451" y="${y(MAX)}" width="44" height="${y(HIGH)-y(MAX)}"/><rect class="win no" x="451" y="40" width="44" height="${y(MAX)-40}"/>`);
  for(let n=0;n<=5;n++)s.raw(`<path class="ax" d="M444 ${y(n)}H450"/><text class="m" x="438" y="${y(n)+5}" text-anchor="end">${n} V</text>`);
  s.raw(`<text class="m" x="502" y="${y(MAX)+5}">most</text><text class="m" x="502" y="${y(HIGH)+5}">a high</text><circle class="mark ${bad}" cx="473" cy="${y(v)}" r="9"/><text class="big ${bad||'g'}" x="195" y="290" text-anchor="middle" style="font-size:34px">${v.toFixed(1)} V at the pin</text>`);
  return s.svg(`role="img" aria-label="${v.toFixed(1)} volts at the input, which takes at most ${MAX} volts and needs ${HIGH} volts for a high"`);
}
const WHY={wire:'Both parts run from 3.3 V, so a wire is enough.','1k':'Both parts run from 3.3 V. The resistor does no harm.','22k':'',divider:'The divider makes 3.3 V of the 5 V.<small>It loads the driver with 0.17 mA, and it slows a fast edge.</small>'};
figure('level-mismatch',{draw,fine:st=>st.way==='22k'&&st.v==='5'?'The clamp diode of the input holds the pin, and 22 kΩ keeps its current near 50 µA.<small>It protects the pin. The edge gets slow, so this suits a slow signal only.</small>':WHY[st.way]||'Both parts run from 3.3 V. The resistor only makes the edge slow.'});
})();

/* A crystal with its two capacitors, and the load that they give it */
(function(){
const CL=8,STRAY=3,x=c=>60+c*22,load=st=>parseFloat(st.c)/2+STRAY;
function draw(st,say){
  const c=load(st),bad=say.length?'no':'',v=st.c,s=new Sch(560,310,{gap:14});
  s.IC('U1','MCU',40,40,80,90,{r:['XIN','','','XOUT'],y0:20,dy:17});
  s.wire('M140 60H290V75').wire('M140 111H200V160H290V135').Y('Y1','24 MHz',290,105,0,{gap:18}).dot(290,60,290,160);
  s.wire('M290 60H370').wire('M290 160H370').C('C1',v,400,60,90,{gap:21}).C('C2',v,400,160,90,{gap:21}).wire('M430 60H470V160H430').dot(470,160).gnd(470,160);
  s.raw(`<rect class="win no" x="${x(0)}" y="238" width="${x(20)-x(0)}" height="16"/><rect class="win" x="${x(CL-2)}" y="238" width="${x(CL+2)-x(CL-2)}" height="16"/><path class="ax" d="M${x(0)} 254H${x(20)}"/>`);
  for(const n of [0,4,8,12,16,20])s.raw(`<path class="ax" d="M${x(n)} 254V261"/><text class="m" x="${x(n)}" y="280" text-anchor="middle">${n} pF</text>`);
  s.raw(`<text class="${bad||'g'} big" x="${x(0)}" y="222" style="font-size:30px">${c.toFixed(1)} pF of load</text><text class="m" x="${x(CL)}" y="303" text-anchor="middle">made for 8 pF</text><circle class="mark ${bad}" cx="${x(c)}" cy="246" r="9"/>`);
  return s.svg(`role="img" aria-label="The crystal sees ${c.toFixed(1)} picofarads, and it is made for 8"`);
}
figure('crystal-load',{draw,fine:st=>`The crystal sees about ${load(st).toFixed(1)} pF, close to the 8 pF that it is made for.<small>${parseFloat(st.c)} pF / 2 + 3 pF from the board and the pins. Measure the frequency on the real board.</small>`});
})();

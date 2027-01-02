/* The edge of a clock line: 1000 x 440, time over 0.72 of a period, volts upwards */
(function(){
const SPEED={'100k':['100 kHz',1e5,1000],'400k':['400 kHz',4e5,300],'1M':['1 MHz',1e6,120]},VALUES=['470','1k','2.2k','4.7k','10k','22k','47k'];
const ohm=s=>s.endsWith('k')?parseFloat(s)*1e3:+s;
const X0=70,X1=985,Y0=360,Y1=50,VDD=3.3,SINK=400/3,y=v=>Y0-(Y0-Y1)*v/VDD,low=r=>VDD*SINK/(r+SINK);
function edge(r,c,T){
  const t0=.08*T,hi=.5*T,x=t=>X0+(X1-X0)*t/(.72*T),tau=r*c,v0=low(r);let d=`M${X0} ${y(v0)}H${x(t0)}`;
  for(let i=1;i<=160;i++){const t=hi*i/160;d+=`L${x(t0+t).toFixed(1)} ${y(VDD-(VDD-v0)*Math.exp(-t/tau)).toFixed(1)}`}
  const at=f=>{const k=(VDD-v0)/(VDD-f*VDD);return k>1?t0+tau*Math.log(k):t0};
  return{d:d+`L${x(t0+hi+.006*T).toFixed(1)} ${y(v0)}H${X1}`,x,t3:at(.3),t7:at(.7),v0,end:t0+hi};
}
const text=(x,at,s,c='',a='start')=>`<text class="${c}" x="${x}" y="${at}" text-anchor="${a}">${s}</text>`;
function draw(st){
  const [speed,f,limit]=SPEED[st.s],c=st.c*1e-12,T=1/f;
  let s=`<path class="ax" d="M${X0} ${Y0}H${X1}M${X0} ${Y0}V${Y1}"/><path class="th" d="M${X0} ${y(.7*VDD)}H${X1}M${X0} ${y(.3*VDD)}H${X1}"/>`+text(X0-8,y(VDD)+5,'3.3 V','','end')+text(X0-8,y(.7*VDD)+5,'70 %','m','end')+text(X0-8,y(.3*VDD)+5,'30 %','m','end')+text(X0-8,Y0+5,'0 V','','end')+text(X0+8,26,`SCL at ${speed}`,'m');
  let label='Without a resistor the line never rises';
  if(st.r==='none')s+=`<path class="edge" d="M${X0} ${Y0-3}H${X1}"/>`+text((X0+X1)/2,y(1.6),'Nothing pulls the line up','no','middle');
  else{
    const r=ohm(st.r),p=edge(r,c,T),rise=.8473*r*c*1e9,slow=rise>limit?'no':'',a=p.x(p.t3),b=p.x(p.t3+limit*1e-9),seen=p.t7<p.end,strong=r<(VDD-.4)/(st.s==='1M'?.02:.003);
    label=`The clock line rises in ${Math.round(rise)} nanoseconds, ${limit} allowed`;
    s=`<rect class="win ${slow}" x="${a}" y="${y(.7*VDD)}" width="${b-a}" height="${y(.3*VDD)-y(.7*VDD)}"/>`+VALUES.map(v=>`<path class="gh" d="${edge(ohm(v),c,T).d}"/>`).join('')+s+`<path class="edge" d="${p.d}"/><path class="lim ${slow}" d="M${a} ${Y0+16}V${Y0+32}M${b} ${Y0+16}V${Y0+32}M${a} ${Y0+24}H${b}"/>`
     +text(X0,Y0+62,`${limit} ns allowed, this edge takes ${Math.round(rise)} ns`,slow||'g')
     +(seen?`<circle class="mark ${slow}" cx="${p.x(p.t7)}" cy="${y(.7*VDD)}" r="9"/>`:text(p.x(p.end)+14,y(.7*VDD)+32,'never gets to 70 %','no'))
     +(strong?text(p.x(p.end)+16,y(p.v0)-14,`low stays at ${p.v0.toFixed(2)} V`,'no'):'');
  }
  return `<svg viewBox="0 0 1000 440" role="img" aria-label="${label}">${s}</svg>`;
}
figure('i2c-pull-up',{draw,fine:st=>`This pull-up is right for three devices at ${SPEED[st.s][0]} and ${st.c} pF.<small>The edge takes ${Math.round(.8473*ohm(st.r)*st.c*1e-3)} ns of the ${SPEED[st.s][2]} ns allowed, and the value lies inside 2.2 kΩ to 10 kΩ.</small>`});
})();

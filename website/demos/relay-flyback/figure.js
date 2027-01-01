/* A relay coil with its transistor, and a sketch of the voltage at the transistor when it turns off */
(function(){
const X=300,Y0=270,y=v=>Y0-v*3.2;
const WAVE={
  none:[`M${X} ${y(0)}H${X+50}L${X+58} ${y(62)}H${X+84}C${X+92} ${y(62)} ${X+94} ${y(12)} ${X+112} ${y(12)}H${X+260}`,'up to its breakdown'],
  rc:[`M${X} ${y(0)}H${X+50}C${X+62} ${y(30)} ${X+68} ${y(32)} ${X+78} ${y(28)}S${X+98} ${y(5)} ${X+112} ${y(8)}S${X+134} ${y(15)} ${X+150} ${y(13)}S${X+180} ${y(12)} ${X+200} ${y(12)}H${X+260}`,'a short ring'],
  right:[`M${X} ${y(0)}H${X+50}L${X+54} ${y(12.7)}H${X+150}L${X+158} ${y(12)}H${X+260}`,'0.7 V above the supply']};
function draw(st,say){
  const bad=say.length?'no':'',[d,note]=WAVE[st.d],s=new Sch(580,310,{gap:12});
  s.pwr(150,40,'+12V').coil('K1','G5V-1',150,80,0,{lx:24,ly:0}).wire('M150 40V50').wire('M150 110V140');
  s.Q('Q1','2N7002',140,170,'n').gnd(150,200).port(40,170,'DRIVE').wire('M93 170H110');
  if(st.d==='right'){s.D('D1','1N4148',90,80,180,{a:'end',gap:14}).wire('M90 50H150M90 110H150').dot(150,50,150,110)}
  if(st.d==='rc'){s.raw('<path class="pin" d="M90 46V54M90 76V84"/><rect class="body" x="85" y="54" width="10" height="22"/><path class="part b" d="M80 90H100M80 96H100"/><path class="pin" d="M90 84V90M90 96V110"/>').wire('M90 46H150M90 110H150').dot(150,46,150,110).t(76,68,'100','val','end').t(76,97,'100n','val','end')}
  if(st.d==='none')s.raw(`<circle class="mark no" cx="150" cy="125" r="8"/>`);
  s.raw(`<path class="ax" d="M${X} ${Y0}H${X+262}M${X} ${Y0}V40"/><path class="th" d="M${X} ${y(12)}H${X+262}M${X} ${y(60)}H${X+262}"/><text class="m" x="${X-8}" y="${y(12)+5}" text-anchor="end">12 V</text><text class="m" x="${X-8}" y="${y(60)+5}" text-anchor="end">60 V</text><text class="m" x="${X+262}" y="${y(60)-8}" text-anchor="end">rating of Q1</text>`);
  s.raw(`<path class="edge" d="${d}"/><text class="${bad||'g'}" x="${X+262}" y="${y(36)}" text-anchor="end">${note}</text><text class="m" x="${X+50}" y="${Y0+24}" text-anchor="middle">Q1 turns off</text>`);
  return s.svg(`role="img" aria-label="Sketch: when the transistor turns off, its voltage goes ${note}"`);
}
figure('relay-flyback',{draw,fine:st=>st.d==='right'?'The current of the coil goes round through the diode until it is gone.<small>The voltage at Q1 stays about 0.7 V above the supply. The price is a relay that releases more slowly.</small>':'The capacitor takes the current of the coil, and the resistor turns its energy into heat.<small>The two values have to fit the coil: better_erc sees that the parts are there, not that their values are right.</small>'});
})();

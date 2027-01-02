/* Three small pictures: one line from a part with power into a part whose rail is off, wired three ways */
(function(){
const net=(s,d,c)=>s.raw(`<path class="net ${c}" d="${d}"/>`);
const diode=(s,c)=>s.raw(`<g class="diode ${c}" transform="translate(260 52)"><path class="body tri" d="M-5 5H5L0-3Z"/><path class="part" d="M-5-3H5M0 5V10M0-3V-9"/></g>`);
const way={
  straight:['PA4',s=>{net(s,'M70 50H190','back');s.IC('','',210,26,80,60,{l:['DI'],y0:24,t:[['VCC',50]],c:'held',quiet:1});net(s,'M260 6H330','back');diode(s,'back')}],
  resistor:['PA7',s=>{net(s,'M70 50H95M155 50H190','thin');s.R('','47k',125,50,90,{quiet:1}).t(125,36,'47k','val','middle');s.IC('','',210,26,80,60,{l:['DI'],y0:24,t:[['VCC',50]],c:'held',quiet:1});net(s,'M260 6H330','thin');diode(s,'')}],
  buffer:['PA8',s=>{net(s,'M70 50H190','on');s.IC('','',210,26,80,60,{l:['A'],y0:24,t:[['VCC',50]],c:'dead',quiet:1});net(s,'M260 6H330','')}]};
document.querySelectorAll('[data-way]').forEach(e=>{
  const [pin,draw]=way[e.dataset.way],s=new Sch(340,96,{y:-4});
  s.raw('<rect class="body" x="10" y="32" width="40" height="36"/><path class="pin" d="M50 50H70"/>').t(30,54,pin,'pn','middle');
  draw(s);s.t(334,24,'rail off','val','end');e.innerHTML=s.svg('aria-hidden="true"')});
})();

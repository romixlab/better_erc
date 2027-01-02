/* Two switched rails: which wires have power, and where current gets in past a switch. U2 drives both flash parts. */
(function(){
function net(s,d,c){s.raw(`<path class="net ${c}" d="${d}"/>`);if(c)s.raw(`<path class="q ${c}" d="${d}"/>`)}
const diode=(s,x,y,c)=>s.raw(`<g class="diode ${c}" transform="translate(${x} ${y})"><path class="body tri" d="M-5 5H5L0-3Z"/><path class="part" d="M-5-3H5M0 5V10M0-3V-9"/></g>`);
const look=c=>c==='on'?'live':c?'held':'dead';
const U2=['PA0|3','PA1|4','','PA2|5','PA3|6','PA4|7','','','PA5|8','PA6|9','PA7|10','','','PA8|11'];
function draw(st,say){
  const has=id=>say.some(f=>f.check===id);
  const P=st.usb==='on'?'on':'',a=P&&st.a==='on'?'on':has('BKF-1')?'back':'',c=P&&st.c==='on'?'on':has('LEAK-2')?'thin':'',b=P&&a!=='on'?'on':'';
  const ea=a==='on'?'on':'',ec=c==='on'?'on':'',tall=matchMedia('(max-width:760px)').matches;
  const s=tall?new Sch(392,520,{y:4}):new Sch(1130,512,{y:-14});
  const nm=(x,y,t,k)=>s.raw(`<text class="nm ${k}" x="${x}" y="${y}">${t}</text>`);
  const ldo=(r,x,y,k)=>s.IC(r,'LDO 3.3 V',x,y,80,54,{l:['IN|1','EN|3'],r:['OUT|4'],c:look(k)});
  if(!tall){
    net(s,'M70 12H670V70H680',P);net(s,'M140 12V70H150',P);net(s,'M140 70V90H150',P);net(s,'M450 12V70H460',P);
    net(s,'M270 70V160',P);net(s,'M310 210H400V90H460',ea);net(s,'M310 230H640V90H680',ec);
    [270,290,310].forEach(y=>net(s,`M310 ${y}H880`,a==='back'?a:''));
    if(a==='back'){net(s,'M950 230V140H1100V490H1020',a);s.raw('<path class="net back" d="M950 140H600V70H580"/>')}
    else{net(s,'M580 70H600V140H950V230',a);net(s,'M950 140H1100V490H1020',a)}
    [370,390,410].forEach((y,i)=>{net(s,`M310 ${y}H590`,c==='thin'?c:'');net(s,`M650 ${y}H880`,c==='thin'?c:'');s.R('R'+(i+1),'47k',620,y,90,{quiet:1})});
    net(s,c==='thin'?'M1020 370H1060V70H800':'M800 70H1060V370H1020',c);net(s,'M310 470H880',b);
    s.IC('J1','USB',0,-8,50,40,{r:['VBUS|1'],quiet:1,c:P?'live':'dead'});s.t(0,48,'J1, USB','ref');
    ldo('U1',170,50,P);ldo('U3',480,50,ea);ldo('U4',700,50,ec);
    s.IC('U2','Microcontroller',170,180,120,306,{y0:30,r:U2,t:[['VDD',100,'1']],in:1,iy:-10,c:look(P)});
    s.IC('U5','SPI flash',900,250,100,80,{l:['CS|3','CLK|4','DI|5'],t:[['VCC',50,'1']],c:look(a),lx:60,ly:-16});diode(s,950,282,a==='back'?a:'');
    s.IC('U6','SPI flash',900,350,100,80,{l:['CS|3','CLK|4','DI|5'],r:['VCC|1'],c:look(c),in:1,iy:10});
    s.IC('U7','',900,446,100,48,{l:['A|3'],y0:24,c:look(a),quiet:1}).raw('<path class="pin" d="M1000 490H1020"/>').t(995,488,'VCC','pn','end').t(925,461,'U7','ref').t(942,461,'LVC1G125','val');
    s.t(620,354,'R1, R2, R3: 47k','val','middle');nm(84,5,'+5V_USB',P);nm(280,120,'+3V3',P);nm(740,133,'+3V3_A',a);nm(812,63,'+3V3_C',c);nm(408,203,'A_EN',ea);nm(520,224,'C_EN',ec);
  }else{
    net(s,'M170 36V60H180',P);net(s,'M170 436V480H180',P);net(s,'M60 84V100',P);net(s,'M130 140H158V80H180',ea);
    s.pwr(170,36,'+5V',0).pwr(170,436,'+5V',0).pwr(60,84,'+3V3',0);net(s,'M130 160H145V500H180',ec);
    [200,220,240].forEach(y=>net(s,`M130 ${y}H210`,a==='back'?a:''));
    if(a==='back'){net(s,'M340 200H355V400H340',a);s.raw('<path class="net back" d="M355 200V60H300"/>')}else{net(s,'M300 60H355V200H340',a);net(s,'M355 200V400H340',a)}
    [300,320,340].forEach(y=>{net(s,`M130 ${y}H150M200 ${y}H210`,c==='thin'?c:'');s.raw(`<path class="pin" d="M150 ${y}H160M190 ${y}H200"/><rect class="body" x="160" y="${y-5}" width="30" height="10"/>`)});
    net(s,c==='thin'?'M340 300H372V480H300':'M300 480H372V300H340',c);net(s,'M130 400H210',b);
    ldo('U3',200,40,ea);ldo('U4',200,460,ec);
    s.IC('U2','',10,120,100,300,{r:U2,t:[['VDD',50,'1']],in:1,iy:-20,c:look(P)});
    s.IC('U5','SPI flash',230,180,90,78,{l:['CS|3','CLK|4','DI|5'],r:['VCC|1'],c:look(a),lx:0,ly:-16});diode(s,283,210,a==='back'?a:'');
    s.IC('U6','flash',230,280,90,78,{l:['CS|3','CLK|4','DI|5'],r:['VCC|1'],c:look(c),in:1,iy:12});s.IC('U7','LVC1G125',230,380,90,42,{l:['A|3'],r:['VCC|1'],c:look(a),in:1,iy:2});
    s.t(175,288,'47k','val','middle');nm(304,52,'+3V3_A',a);nm(304,500,'+3V3_C',c);
  }
  Site.track?.('+3V3_A',a==='on'?'on':a?'back':'off',a==='on'?'on':a?'back-fed':'off');
  const state=[['+3V3_A',a],['+3V3_C',c]].map(([n,k])=>`${n} is ${k==='on'?'on':k?'off, and current flows back into it':'off'}`).join(', ');
  return s.svg(`role="img" aria-label="A microcontroller that switches two rails and drives the parts on them: ${state}"`);
}
figure('power-states',{draw,fine:st=>st.usb==='on'?'Every rail is on, and every part that is driven has power.<small>A review that looks only at this state passes the board. Switch off a rail.</small>':'Without the cable, no pin can drive anything, so nothing leaks.<small>The state where the whole board is off is rarely the one that hurts.</small>'});
})();

/* A USB-C charger and the two CC pins of a device: whether the charger turns its supply on */
(function(){
function draw(st,say){
  const on=!say.length,half=say.some(f=>f.check==='USB-9'),k=on?'on':'',s=new Sch(580,310,{gap:12}),v=st.r;
  const net=(d,c='')=>s.raw(`<path class="net ${c}" d="${d}"/>${c?`<path class="q ${c}" d="${d}"/>`:''}`);
  s.IC('','Charger',20,50,110,150,{r:['VBUS','CC1','CC2','','GND'],y0:24,dy:26,in:1,iy:52,c:on?'live':''});
  s.IC('J1','your board',250,50,110,150,{l:['VBUS','CC1','CC2','','GND'],r:['VBUS','CC1','CC2','','GND'],y0:24,dy:26,in:1,iy:52,c:on?'live':''});
  net('M150 74H230',k);s.wire('M150 100H230').wire('M150 126H230').wire('M150 178H230').t(190,44,'cable','val','middle');
  net('M380 74H520',k);s.wire('M380 178H392').gnd(392,178).t(526,78,'VBUS','lab');
  if(st.cc==='none')s.nc(380,100).nc(380,126);
  else if(st.cc==='one'){s.wire('M380 100H430V156M380 126H430').dot(430,126).R('R1',v,430,186,0).gnd(430,216)}
  else{const end=st.cc==='up'?(x,y)=>s.pwr(x,y,''):0;
    if(end){s.wire('M380 100H440V112M380 126H410V232H500V172').R('R1',v,440,142,0).R('R2',v,500,142,0);s.wire('M440 172V190H480V74','').dot(480,74).wire('M500 112V74').dot(500,74)}
    else s.wire('M380 100H500V156M380 126H430V156').R('R2',v,430,186,0).R('R1',v,500,186,0).gnd(430,216).gnd(500,216)}
  s.raw(`<text class="big ${on?'g':'no'}" x="20" y="285" style="font-size:34px">${on?'5 V arrives':half?'Off with a marked cable':'The charger stays off'}</text>`);
  return s.svg(`role="img" aria-label="${on?'The charger turns its supply on':half?'With a marked cable, the charger stays off':'The charger stays off'}"`);
}
figure('usb-c-resistors',{draw,fine:()=>'The charger sees 5.1 kΩ on a CC pin, knows that a device is there, and turns VBUS on.<small>The second resistor is for the plug turned over: only one of the two pins is connected at a time.</small>'});
})();

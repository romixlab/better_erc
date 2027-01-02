/* Small schematic drawing library: every circuit on these pages is drawn by it, as SVG, in the colours of the page.
   Two-terminal parts stand upright with pins at (x, y-30) and (x, y+30); r turns them clockwise in degrees. */
(function(){
const esc=s=>String(s).replace(/&/g,'&amp;').replace(/</g,'&lt;');
class Sch{
  constructor(w,h,o={}){this.w=w;this.h=h;this.o=o;this.a=[];this.top=[]}
  raw(s){this.a.push(s);return this}
  g(ref,x,y,r,body,cls=''){return this.raw(`<g class="sym ${cls}" ${ref?`data-ref="${ref}"`:''} transform="translate(${x} ${y})${r?` rotate(${r})`:''}">${body}</g>`)}
  /* text beside a part; anchor s|e|m */
  t(x,y,s,c='val',a='start',ref){return this.raw(`<text x="${x}" y="${y}" class="${c}" text-anchor="${a}"${ref?` data-for="${ref}"`:''}>${esc(s)}</text>`)}
  tag(ref,val,x,y,a='start'){this.t(x,y-2,ref,'ref',a,ref);if(val)this.t(x,y+10,val,'val',a,ref);return this}
  two(ref,val,x,y,r,body,o={}){
    this.g(ref,x,y,r,`<rect class="hit" x="-16" y="-30" width="32" height="60"/>`+body,o.c);
    if(ref&&!o.quiet){const h=r%180!==0;
      if(o.lx!==undefined)this.tag(ref,val,x+o.lx,y+o.ly,o.a||'start');
      else if(h){this.t(x,y-(o.gap||12)-(val?10:0),ref,'ref','middle',ref);if(val)this.t(x,y-(o.gap||12),val,'val','middle',ref)}
      else this.tag(ref,val,x+(o.a==='end'?-Math.max(o.gap||12,this.o.gap||0):Math.max(o.gap||12,this.o.gap||0)),y,o.a)}
    return this}
  R(ref,val,x,y,r=0,o){return this.two(ref,val,x,y,r,'<path class="pin" d="M0-30V-15M0 15V30"/><rect class="body" x="-6" y="-15" width="12" height="30"/>',o)}
  C(ref,val,x,y,r=0,o){return this.two(ref,val,x,y,r,'<path class="pin" d="M0-30V-4M0 4V30"/><path class="part b" d="M-12-4H12M-12 4H12"/>',o)}
  /* polarised: + is the top plate */
  CP(ref,val,x,y,r=0,o){return this.two(ref,val,x,y,r,'<path class="pin" d="M0-30V-5M0 4V30"/><rect class="body" x="-12" y="-8" width="24" height="5"/><path class="part b" d="M-12 4H12"/><path class="part" d="M-16-15h7M-12.5-18.5v7"/>',o)}
  L(ref,val,x,y,r=0,o){return this.two(ref,val,x,y,r,'<path class="pin" d="M0-30V-20M0 20V30"/><path class="part" d="M0-20a5 5 0 0 1 0 10a5 5 0 0 1 0 10a5 5 0 0 1 0 10a5 5 0 0 1 0 10"/>',o)}
  /* diodes: current flows down the page, the cathode is at the bottom */
  D(ref,val,x,y,r=0,o={}){const k=o.k||'d';const bar={d:'M-9 7H9',z:'M-13 3L-9 7H9L13 11',s:'M-9 3V7H9V11',t:'M-9 7H9'}[k];
    return this.two(ref,val,x,y,r,`<path class="pin" d="M0-30V-8M0 7V30"/><path class="body" d="M-9-8H9L0 7Z"/><path class="part b" d="${bar}"/>`+(k==='d'&&o.led?'<path class="part" d="M13-5l8-5m-4.500 0h4.500v4.500M13 4l8-5m-4.500 0h4.500v4.500"/>':''),o)}
  LED(ref,val,x,y,r=0,o={}){return this.D(ref,val,x,y,r,{...o,led:1,gap:o.gap||26})}
  F(ref,val,x,y,r=0,o){return this.two(ref,val,x,y,r,'<path class="pin" d="M0-30V-15M0 15V30"/><rect class="body" x="-5" y="-15" width="10" height="30"/><path class="part" d="M0-15V15"/>',o)}
  Y(ref,val,x,y,r=0,o){return this.two(ref,val,x,y,r,'<path class="pin" d="M0-30V-10M0 10V30"/><rect class="body" x="-10" y="-6" width="20" height="12"/><path class="part b" d="M-10-10H10M-10 10H10"/>',o)}
  /* button: open contact, pins at top and bottom */
  SW(ref,val,x,y,r=0,o){return this.two(ref,val,x,y,r,'<path class="pin" d="M0-30V-14M0 14V30"/><circle class="part" cx="0" cy="-11" r="2.500"/><circle class="part" cx="0" cy="11" r="2.500"/><path class="part" d="M8-14V14M8 0H15M15-5V5"/>',o)}
  coil(ref,val,x,y,r=0,o){return this.two(ref,val,x,y,r,'<path class="pin" d="M0-30V-12M0 12V30"/><rect class="body" x="-16" y="-12" width="32" height="24"/><path class="part" d="M-16 12L16-12"/>',{gap:22,...o})}
  BAT(ref,val,x,y,r=0,o){return this.two(ref,val,x,y,r,'<path class="pin" d="M0-30V-8M0 8V30"/><path class="part b" d="M-13-8H13M-6-3H6M-13 3H13M-6 8H6"/><path class="part" d="M-18-15h7M-14.500-18.500v7"/>',o)}
  /* transistors: gate/base at (x-30,y), drain/collector (x+10,y-30), source/emitter (x+10,y+30) */
  Q(ref,val,x,y,k='n',o={}){const m={
    n:'<path class="pin" d="M-30 0H-8M10-30V-10M10 30V10"/><path class="part b" d="M-8-11V11"/><path class="part b" d="M-3-14V-6M-3-4V4M-3 6V14"/><path class="part" d="M-3-10H10M-3 10H10M-3 0H10V10"/><path class="fillp" d="M-2 0l7-3.500v7z"/><path class="part" d="M10-10H18V10H10M14.500 3H21.500"/><path class="fillp" d="M18-3l3.500 6h-7z"/>',
    p:'<path class="pin" d="M-30 0H-8M10-30V-10M10 30V10"/><path class="part b" d="M-8-11V11"/><path class="part b" d="M-3-14V-6M-3-4V4M-3 6V14"/><path class="part" d="M-3-10H10M-3 10H10M-3 0H10V-10"/><path class="fillp" d="M9 0l-7-3.500v7z"/><path class="part" d="M10-10H18V10H10M14.500-3H21.500"/><path class="fillp" d="M18 3l3.500-6h-7z"/>',
    npn:'<path class="pin" d="M-30 0H-5M10-30V-13M10 30V13"/><path class="part b" d="M-5-12V12"/><path class="part" d="M-5-5L10-13M-5 5L10 13"/><path class="fillp" d="M9.500 13l-7.500-.8 3.600-6z"/>'}[k];
    this.g(ref,x,y,0,`<rect class="hit" x="-30" y="-30" width="56" height="60"/><circle class="disc" cx="3" cy="0" r="20"/>`+m,o.c);
    if(!o.quiet)this.tag(ref,val,x+(o.lx??28),y+(o.ly??0),o.a||'start');return this}
  /* amplifier pointing right: pins (-40,-12) and (-40,12), output (40,0) */
  A(ref,val,x,y,o={}){const top=o.minusTop?'−':'+',bot=o.minusTop?'+':'−';
    this.g(ref,x,y,0,`<path class="pin" d="M-40-12H-22M-40 12H-22M24 0H40"/><path class="body" d="M-22-26V26L24 0Z"/><text class="pn" x="-18" y="-8">${top}</text><text class="pn" x="-18" y="16">${bot}</text>`);
    return o.quiet?this:this.tag(ref,val,x+(o.lx??-4),y+(o.ly??-30),'start')}
  /* box with pins: o.l, o.r = names down each side every 20; "name|num"; pins 20 long; first pin at y+20 */
  IC(ref,val,x,y,w,h,o={}){let s=`<rect class="body" x="0" y="0" width="${w}" height="${h}"/>`;
    const side=(a,l)=>(a||[]).forEach((p,i)=>{if(!p)return;const [n,num]=p.split('|'),Y=(o.y0||20)+i*(o.dy||20);
      s+=l?`<path class="pin" d="M-20 ${Y}H0"/><text class="pn" x="5" y="${Y+3.5}">${esc(n)}</text>${num?`<text class="nn" x="-3" y="${Y-3}" text-anchor="end">${num}</text>`:''}`
          :`<path class="pin" d="M${w} ${Y}H${w+20}"/><text class="pn" x="${w-5}" y="${Y+3.5}" text-anchor="end">${esc(n)}</text>${num?`<text class="nn" x="${w+3}" y="${Y-3}">${num}</text>`:''}`});
    side(o.l,1);side(o.r,0);
    const tb=(a,t)=>(a||[]).forEach(([n,X,num])=>{s+=t?`<path class="pin" d="M${X}-20V0"/><text class="pn" x="${X}" y="12" text-anchor="middle">${esc(n)}</text>${num?`<text class="nn" x="${X+3}" y="-4">${num}</text>`:''}`:`<path class="pin" d="M${X} ${h}V${h+20}"/><text class="pn" x="${X}" y="${h-5}" text-anchor="middle">${esc(n)}</text>${num?`<text class="nn" x="${X+3}" y="${h+10}">${num}</text>`:''}`});
    tb(o.t,1);tb(o.b,0);this.g(ref,x,y,0,s,'ic '+(o.c||''));
    if(o.in){this.t(x+w/2,y+h/2+(o.iy||0),ref,'ref','middle',ref);if(val)this.t(x+w/2,y+h/2+12+(o.iy||0),val,'val','middle',ref)}
    else if(!o.quiet)this.tag(ref,val,x+(o.lx??0),y+(o.ly??-14),o.a);return this}
  /* ground and power at the end of a wire or a pin (x, y): first one grid of wire down or up, then the symbol. g: that
     length, 0 where the figure draws the wire itself */
  gnd(x,y,n,g=10){if(g)this.wire(`M${x} ${y}v${g}`);return this.raw(`<g class="gnd" transform="translate(${x} ${y+g})"><path d="M0 0V6M-9 6H9M-5.500 10H5.500M-2 14H2"/>${n?`<text class="val" y="26" text-anchor="middle">${esc(n)}</text>`:''}</g>`)}
  pwr(x,y,n,g=10){if(g)this.wire(`M${x} ${y}v${-g}`);return this.raw(`<g class="pwr" data-net="${n}" transform="translate(${x} ${y-g})"><path d="M0 0V-7M-4.500-7L0-14L4.500-7Z"/><text y="-19" text-anchor="middle">${esc(n)}</text></g>`)}
  w_(d,net,c=''){return this.raw(`<path class="wire ${c}" ${net?`data-net="${net}"`:''} d="${d}"/>`)}
  wire(d,net,c){return this.w_(d,net,c)}
  dot(...p){for(let i=0;i<p.length;i+=2)this.raw(`<circle class="dot" cx="${p[i]}" cy="${p[i+1]}" r="2.800"/>`);return this}
  lab(x,y,n,a='start'){return this.raw(`<text class="lab" x="${x}" y="${y-3}" text-anchor="${a}">${esc(n)}</text>`)}
  nc(x,y){return this.raw(`<path class="nc" d="M${x-4} ${y-4}l8 8m0-8l-8 8"/>`)}
  /* a signal that comes in from another sheet: the flag ends at (x, y) and points right, into the circuit */
  input(x,y,n){return this.raw(`<g class="port" transform="translate(${x} ${y})"><path d="M0 0l-6-6H${-(n.length*6.4+14)}V6H-6Z"/><text x="-9" y="3.500" text-anchor="end">${esc(n)}</text></g>`)}
  svg(a=''){return `<svg class="sch" viewBox="${this.o.x||0} ${this.o.y||0} ${this.w} ${this.h}" ${a}>${this.a.join('')}</svg>`}
}
window.Sch=Sch;
})();

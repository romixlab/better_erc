/* Shared by the pages with recorded demos: reads a recording, and keeps the places of changing text at one size. */
(function(){
const esc=s=>String(s).replace(/&/g,'&amp;').replace(/</g,'&lt;');

/* A recording (demo.js, written by erc_site): what better_erc says of each setting of the controls.
   A setting is {control id: option id}. */
class Demo{
  constructor(name){
    const d=window.DEMOS[name];
    this.name=name;this.checks=d.checks;this.controls=d.controls;this.d=d;
    this.findings=d.findings.map(([check,severity,message,fix,subjects])=>({check,severity,message,fix,subjects}));
    this.by=Object.fromEntries(d.controls.map(c=>[c.id,c]));
  }
  start(){return Object.fromEntries(this.controls.map(c=>[c.id,c.start]))}
  good(){return Object.fromEntries(this.controls.map(c=>[c.id,c.good]))}
  option(c,id){return this.by[c].options.find(o=>o.id===id)}
  at(setting){
    const key=this.controls.map(c=>c.options.findIndex(o=>o.id===setting[c.id]).toString(36)).join('');
    return this.d.runs[key].concat(this.d.always).sort((a,b)=>a-b).map(i=>this.findings[i]);
  }
}

/* Gives `el` the height of the tallest of the HTML texts that `texts()` lists, at its present width, now and whenever
   the width changes */
function hold(el,texts){
  let width=-1;
  const fit=force=>{
    const w=el.getBoundingClientRect().width;
    if(!w||!force&&w===width)return;
    width=w;
    const m=el.cloneNode(false);m.removeAttribute('id');m.removeAttribute('aria-live');
    Object.assign(m.style,{position:'absolute',visibility:'hidden',width:w+'px',height:'auto',minHeight:'0',display:'grid',gridTemplateColumns:'minmax(0,1fr)',alignContent:'start'});
    m.innerHTML=texts().map(t=>`<div style="grid-area:1/1">${t}</div>`).join('');
    el.parentNode.append(m);
    el.style.minHeight=Math.ceil(m.getBoundingClientRect().height)+'px';
    m.remove();
  };
  fit();document.fonts.ready.then(()=>fit(true));
  new ResizeObserver(()=>fit()).observe(el);
}

/* What sets a finding apart from one like it: the pin or the part that only it names */
const other=(f,like)=>f.subjects.find(s=>!like.subjects.includes(s))||f.subjects[0];

window.Site={esc,Demo,hold,other};
})();

/* The framework of the interactive checks. A page has one or more places

     <div class="play" data-demo="NAME"><div class="fig"></div><div class="ctl"></div><div class="words"></div></div>

   and loads web/demos/NAME/demo.js (the recorded answers, written by erc_site) and web/demos/NAME/figure.js, which calls

     figure('NAME',{draw(st,say){return '<svg ...>'},fine(st){return 'text'}})

   draw: the picture for the setting st ({control: option}); say holds the findings of better_erc for it.
   fine: what the page says where better_erc has no finding. The controls and the words come from the recording. */
(function(){
const {esc,Demo,hold,other}=Site,figures={};
window.figure=(name,f)=>{figures[name]=f};

/* Every setting of the demo */
function* settings(demo,i=0,st={}){
  if(i===demo.controls.length){yield {...st};return}
  const c=demo.controls[i];for(const o of c.options)yield* settings(demo,i+1,{...st,[c.id]:o.id});
}

/* The findings as HTML; one that differs from the one before only in its pin is named in a line of that */
function words(say,fine){
  if(!say.length)return `<p class="fine"><b>No finding</b>${fine}</p>`;
  const seen={};
  for(const f of say)(seen[f.check+f.fix]??=[]).push(f);
  return Object.values(seen).map(([f,...same])=>`<p class="${f.severity}"><b>${f.check}</b>${esc(f.message)}${same.length?`<small>The same for ${same.map(s=>esc(other(s,f))).join(', ')}.</small>`:''}<small>Fix: ${esc(f.fix)}</small></p>`).join('');
}

function control(c){
  if(c.kind==='range')return `<div><label for="c-${c.id}">${esc(c.label)}</label><output for="c-${c.id}" data-out="${c.id}"></output><input id="c-${c.id}" data-c="${c.id}" type="range" min="0" max="${c.options.length-1}" step="1"></div>`;
  if(c.kind==='switch')return `<button class="sw" type="button" role="switch" data-c="${c.id}"><i></i><span>${esc(c.label)}<small data-out="${c.id}"></small></span></button>`;
  return `<fieldset><legend>${esc(c.label)}</legend><div class="opts">${c.options.map(o=>`<button type="button" data-c="${c.id}" data-o="${o.id}">${esc(o.label)}</button>`).join('')}</div></fieldset>`;
}

function mount(root){
  const demo=new Demo(root.dataset.demo),f=figures[demo.name],st=demo.start(),$=s=>root.querySelector(s);
  const inAddress='address' in root.dataset;
  if(inAddress)for(const p of location.hash.slice(1).split(',')){const [c,o]=decodeURIComponent(p).split('=');if(demo.by[c]&&demo.option(c,o))st[c]=o}
  const own=s=>demo.at(s).filter(x=>demo.checks.includes(x.check)),text=s=>words(own(s),f.fine(s));
  $('.ctl').innerHTML=demo.controls.map(control).join('');
  const W=$('.words');W.setAttribute('aria-live','polite');
  function show(){
    for(const c of demo.controls){
      const i=c.options.findIndex(o=>o.id===st[c.id]),label=c.options[i].label;
      root.querySelectorAll(`[data-out="${c.id}"]`).forEach(e=>e.textContent=label);
      root.querySelectorAll(`[data-c="${c.id}"]`).forEach(e=>{
        if(c.kind==='range'){e.value=i;e.setAttribute('aria-valuetext',label)}
        else if(c.kind==='switch')e.setAttribute('aria-checked',st[c.id]==='on');
        else e.setAttribute('aria-pressed',e.dataset.o===st[c.id])});
    }
    $('.fig').innerHTML=f.draw(st,own(st));W.innerHTML=text(st);
  }
  function set(c,o){
    st[c]=o;show();
    if(inAddress)history.replaceState(null,'','#'+demo.controls.map(c=>`${c.id}=${st[c.id]}`).join(','));
  }
  root.addEventListener('input',e=>{const c=e.target.dataset.c;if(c)set(c,demo.by[c].options[+e.target.value].id)});
  root.addEventListener('click',e=>{const b=e.target.closest('button[data-c]');if(!b)return;const c=b.dataset.c;
    set(c,b.dataset.o??demo.by[c].options.find(o=>o.id!==st[c]).id)});
  hold(W,()=>[...new Set([...settings(demo)].map(text))]);
  let phone=matchMedia('(max-width:760px)');phone.addEventListener('change',show);
  show();
}
addEventListener('DOMContentLoaded',()=>document.querySelectorAll('[data-demo]').forEach(mount));
})();

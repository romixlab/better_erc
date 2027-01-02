/* The atlas: draws the catalogue as cells, and fills the panel from the cell under the pointer, in focus or tapped */
(function(){
const $=s=>document.querySelector(s),all=s=>document.querySelectorAll(s),esc=s=>s.replace(/&/g,'&amp;').replace(/</g,'&lt;');
const STATUS=['planned','in progress','done'],FIRST='I2C-1',DWELL=90;
const C=CATALOGUE.checks.map(([id,severity,status,title,what,finding,fix,demo])=>({id,cat:id.split('-')[0],severity,status,title,what,finding,fix,demo})),by=Object.fromEntries(C.map(c=>[c.id,c]));
const root='../',file=location.protocol==='file:'?'index.html':'',page=id=>`${root}book/checks/${id.split('-')[0].toLowerCase()}/${id.toLowerCase()}/${file}`;

const plates={};for(const id in SPECIMENS)if(by[id])(plates[by[id].cat]??=[]).push(id);
const draw=id=>{const p=SPECIMENS[id],s=p.d();s.raw(`<circle class="ring" pathLength="100" cx="${p.m[0]}" cy="${p.m[1]}" r="${p.m[2]}"/>`);return s.svg('aria-hidden="true"')};
const plate=id=>`<button type="button" class="plate" data-id="${id}">${draw(id)}<span class="note"><b>${id}</b>${esc(by[id].title)}</span></button>`;
const cell=(c,i)=>`<button type="button" class="c ${c.severity} s${c.status}" data-id="${c.id}" aria-label="${c.id}, ${c.severity}, ${STATUS[c.status]}: ${esc(c.title)}" tabindex="${i?-1:0}">${c.id.split('-')[1]}</button>`;
/* The zones at the edge of the drawing */
all('.zone').forEach(z=>{z.innerHTML=(z.matches('.n')?[...'12345678']:[...'ABCDEFGHJKLMNPRT']).map(s=>`<span>${s}</span>`).join('')});
$('#atlas').innerHTML=CATALOGUE.cats.map(([id,name])=>{
  const own=C.filter(c=>c.cat===id);if(!own.length)return '';
  return `<section class="grp" aria-label="${esc(name)}"><header><h2>${id}</h2><a href="${root}book/checks/${id.toLowerCase()}/${file}">${esc(name)}</a></header>${(plates[id]||[]).map(plate).join('')}<div class="cells" role="group" aria-label="${esc(name)}">${own.map(cell).join('')}</div></section>`}).join('');

/* The panel. A click or Enter keeps a check, so that the pointer can go to the links without changing it. */
const P=$('#panel'),pin=$('#pin');let shown,kept=false,wait;
function show(id){
  if(id===shown)return;shown=id;const c=by[id];
  all('.c.on').forEach(x=>x.classList.remove('on'));$(`.c[data-id="${id}"]`).classList.add('on');
  P.classList.toggle('has',!!c.finding);const n=c.fix.length;P.classList.toggle('mid',n>90);P.classList.toggle('long',n>150);P.classList.toggle('huge',n>270);
  $('#p-id').textContent=id;$('#p-kind').textContent=`${c.severity}, ${STATUS[c.status]}`;$('#p-title').textContent=c.title;$('#p-what').textContent=c.what;
  $('#p-say').textContent=c.finding?`“${c.finding}”`:'';$('#p-fix').innerHTML=c.fix?`<b>Fix:</b> ${esc(c.fix)}`:'';
  $('#p-page').href=page(id);$('#p-page').setAttribute('aria-label',`The page of ${id} in the book`);
  const t=$('#p-try');t.style.visibility=c.demo?'':'hidden';t.href=c.demo?root+c.demo+file:'#';
}
function keep(on){kept=on;pin.setAttribute('aria-pressed',on)}
const A=$('#atlas'),id=e=>e.target.closest('[data-id]')?.dataset.id;
A.addEventListener('pointerover',e=>{clearTimeout(wait);if(e.pointerType!=='mouse'||kept)return;const i=id(e);if(i)wait=setTimeout(()=>show(i),DWELL)});
A.addEventListener('pointerleave',()=>clearTimeout(wait));
A.addEventListener('focusin',e=>{const i=id(e);if(i&&e.target.matches(':focus-visible')){keep(false);show(i)}});
A.addEventListener('click',e=>{const i=id(e);if(!i)return;clearTimeout(wait);const again=kept&&i===shown;show(i);keep(!again)});
A.addEventListener('keydown',e=>{
  const c=e.target.closest('.c');if(!c)return;
  const g=[...c.parentNode.children],wide=getComputedStyle(c.parentNode).gridTemplateColumns.split(' ').length;
  const d={ArrowRight:1,ArrowLeft:-1,ArrowDown:wide,ArrowUp:-wide}[e.key];
  const t=e.key==='Home'?g[0]:e.key==='End'?g.at(-1):d&&g[g.indexOf(c)+d];
  if(t){e.preventDefault();c.tabIndex=-1;t.tabIndex=0;t.focus()}});
pin.addEventListener('click',()=>keep(!kept));

/* The search */
const q=$('#q'),hits=$('#hits'),text=Object.fromEntries(C.map(c=>[c.id,`${c.id} ${c.title} ${c.what} ${c.finding}`.toLowerCase()]));
function find(){
  const words=q.value.toLowerCase().split(/\s+/).filter(Boolean);A.classList.toggle('q',!!words.length);
  if(!words.length){hits.textContent='';return}
  const found=C.filter(c=>words.every(w=>text[c.id].includes(w))),set=new Set(found.map(c=>c.id));
  all('#atlas .c').forEach(b=>b.classList.toggle('hit',set.has(b.dataset.id)));all('.grp').forEach(g=>g.classList.toggle('has',!!g.querySelector('.hit')));
  hits.textContent=found.length?`${found.length} ${found.length===1?'check looks for it and stays':'checks look for it and stay'} lit in the atlas.`:'No check names it yet.';
  const best=found.find(c=>c.id.toLowerCase()===words[0])||found.find(c=>words.every(w=>c.title.toLowerCase().includes(w)))||found[0];
  if(best){keep(false);show(best.id)}
}
q.addEventListener('input',find);$('#words').addEventListener('click',e=>{const b=e.target.closest('button');if(b){q.value=b.textContent;find()}});
addEventListener('keydown',e=>{if(e.key==='Escape')keep(false);else if(e.key==='/'&&!e.target.matches('input')){e.preventDefault();q.focus()}});

const seen=new IntersectionObserver(es=>es.forEach(e=>{if(e.isIntersecting){e.target.classList.add('seen');seen.unobserve(e.target)}}),{rootMargin:'0px 0px -25% 0px'});all('.plate').forEach(p=>seen.observe(p));
const asked=location.hash.slice(1).toUpperCase();
show(by[asked]?asked:by[FIRST]?FIRST:C[0].id);
if(by[asked]){keep(true);$(`.c[data-id="${asked}"]`).scrollIntoView({block:'center'})}
})();

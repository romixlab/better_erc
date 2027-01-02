/* The nets between the sections of the front page. Each is a net of a demo board, and shows what better_erc has on it:

     <div class="track" data-net="+3V3" data-k="power" data-from="20" data-to="70"></div>

   Site.track(net, state, note) sets it. A state is '' (nothing found yet), 'open' (a finding, the note names its
   check), 'on', 'off' or 'back' (current flows back). The label has room for NOTE characters, so its box never changes. */
(function(){
const NOTE=10,CHAR=7.26,all={},MID=.5;
function draw(t){
  const {el,note,state}=t,d=el.dataset,W=el.clientWidth-parseFloat(getComputedStyle(el).paddingLeft)*2,H=el.clientHeight;if(W<=0)return;
  const a=W*d.from/100,b=W*d.to/100,s=b>a?1:-1,y=H*MID,c=14,w=(d.net.length+NOTE+1)*CHAR+14,m=(a+b)/2,x=m-w/2,g=(s>0?a+c+x:b+c+x)/2;
  const p=`M${a} 12V${y-c}L${a+s*c} ${y}H${b-s*c}L${b} ${y+c}V${H-12}`;
  el.innerHTML=`<svg role="img" aria-label="The net ${d.net}${note?`: ${note}`:''}"><g><path d="${p}"/><path class="flow" d="${p}"/><circle cx="${a}" cy="8" r="5"/><circle cx="${b}" cy="${H-8}" r="5"/><rect x="${x}" y="${y-10}" width="${w}" height="20" rx="2"/><text x="${m}" y="${y+4}" text-anchor="middle">${d.net}${note?` ${note}`:''}</text><g class="gap"><rect x="${g-11}" y="${y-8}" width="22" height="16" style="stroke:none"/><path d="M${g-5} ${y-5}l10 10M${g+5} ${y-5}l-10 10"/></g></g></svg>`;
  el.className=`track ${state} ${t.seen?'seen':''}`;
}
document.querySelectorAll('.track').forEach(el=>{el.style.setProperty('--k',`var(--${el.dataset.k})`);all[el.dataset.net]={el,state:'',note:''}});
Site.track=(net,state,note='')=>{const t=all[net];if(t.state===state&&t.note===note)return;Object.assign(t,{state,note});draw(t)};
const list=Object.values(all);list.forEach(draw);addEventListener('resize',()=>list.forEach(draw));
const see=new IntersectionObserver(es=>es.forEach(e=>{if(e.isIntersecting){const t=all[e.target.dataset.net];t.seen=1;t.el.classList.add('seen');see.unobserve(e.target)}}),{rootMargin:'0px 0px -12% 0px'});list.forEach(t=>see.observe(t.el));
})();

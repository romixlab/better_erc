/* Runs in the head, so that a page never shows the wrong theme first. The choice is kept where the book keeps its own,
   so that the site and the book always agree: index 0 follows the system, 1 is light, 2 is dark. */
(function(){
const root=document.documentElement,key=new URL('..',document.currentScript.src).pathname+'book/.__palette',THEMES=[null,'light','dark'];
try{const t=THEMES[JSON.parse(localStorage.getItem(key))?.index];if(t)root.dataset.theme=t}catch(e){}
function keep(t){
  const color={media:`(prefers-color-scheme: ${t})`,scheme:t==='dark'?'slate':'default',primary:'custom',accent:'custom'};
  try{localStorage.setItem(key,JSON.stringify({index:THEMES.indexOf(t),color}))}catch(e){}
}
addEventListener('DOMContentLoaded',()=>{
  const b=document.querySelector('.theme'),dark=matchMedia('(prefers-color-scheme: dark)');
  const now=()=>root.dataset.theme||(dark.matches?'dark':'light');
  const name=()=>b.setAttribute('aria-label',`Switch to the ${now()==='dark'?'light':'dark'} theme`);
  b.addEventListener('click',()=>{root.dataset.theme=now()==='dark'?'light':'dark';keep(root.dataset.theme);name()});
  dark.addEventListener('change',name);name()});
})();

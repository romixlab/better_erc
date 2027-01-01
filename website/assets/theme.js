/* Runs in the head, so that a page never shows the wrong theme first. The choice of the button is kept. */
(function(){
const root=document.documentElement;
try{const t=localStorage.getItem('berc-theme');if(t)root.dataset.theme=t}catch(e){}
addEventListener('DOMContentLoaded',()=>{
  const b=document.querySelector('.theme'),dark=matchMedia('(prefers-color-scheme: dark)');
  const now=()=>root.dataset.theme||(dark.matches?'dark':'light');
  const name=()=>b.setAttribute('aria-label',`Switch to the ${now()==='dark'?'light':'dark'} theme`);
  b.addEventListener('click',()=>{root.dataset.theme=now()==='dark'?'light':'dark';try{localStorage.setItem('berc-theme',root.dataset.theme)}catch(e){}name()});
  dark.addEventListener('change',name);name()});
})();

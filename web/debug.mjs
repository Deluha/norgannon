import { createRequire } from 'node:module';import { readFileSync } from 'node:fs';import {createServer} from 'node:http';
const { firefox } = createRequire(import.meta.url)('playwright');
const s=createServer((q,r)=>{r.setHeader('content-type','text/html; charset=utf-8');r.end(readFileSync(new URL('dist/index.html',import.meta.url)))});await new Promise(r=>s.listen(0,r));
const b=await firefox.launch();const c=await b.newContext({viewport:{width:1280,height:720},reducedMotion:'reduce'});const p=await c.newPage();p.on('pageerror',e=>console.log('ERR',e.message));
await p.goto(`http://127.0.0.1:${s.address().port}/`);const fr=p.frames()[1];
const L=Array.from({length:600},(_,i)=>`2026-01-01 10:${String(i/60|0).padStart(2,'0')}:${String(i%60).padStart(2,'0')} job ${1000+(i/2|0)} ${i%2?'shut':'open'}`).filter((_,i)=>i!==101).join('\n')+'\n';
await fr.setInputFiles('#file',{name:'a.log',mimeType:'text/plain',buffer:Buffer.from(L)});await fr.waitForSelector('#my-disc');await p.waitForTimeout(500);
const st=(t)=>fr.evaluate((t)=>{const r=document.querySelector('#record');return JSON.stringify([t,Math.round(performance.now()),'top',r.scrollTop,'h',r.scrollHeight,'busy',busy,'gone',gone,'ptr',pointer,'say',document.querySelector('#say p')?.innerText.slice(0,50),'act',document.activeElement.textContent.slice(0,30),'rm',still.matches])},t).then(x=>console.log(x));
await fr.evaluate(()=>{window.LOG=[];const r=document.querySelector('#record');r.addEventListener('scroll',()=>LOG.push(['scroll',Math.round(performance.now()),r.scrollTop]));for(const e of ['pointermove','pointerdown','click','focusin','mousemove'])document.addEventListener(e,(v)=>LOG.push([e,Math.round(performance.now()),v.clientX,v.clientY,v.target.closest?.('li')?.querySelector('time')?.textContent]),true);});
const bring=(n)=>fr.evaluate((n)=>{const r=document.querySelector('#record');const li=[...document.querySelectorAll('#rows li')].find(l=>l.querySelector('time')?.textContent===String(n));const b0=li.getBoundingClientRect();r.scrollBy({top:b0.top-380,behavior:'instant'});const q=li.getBoundingClientRect();return{x:q.left+q.width*(0.4+Math.random()*0.3),y:(q.top+q.bottom)/2}},n);
for(const [n,key] of [[150,false],[301,true],[450,false],[200,false],[90,true],[400,false]]){
 console.log('---',n,key);const q=await bring(n);await st('brought');await p.mouse.move(q.x,q.y);await p.waitForTimeout(100);await st('moved');
 if(key){await fr.evaluate((n)=>[...document.querySelectorAll('#rows li')].find(l=>l.querySelector('time')?.textContent===String(n)).firstChild.focus(),n);await p.keyboard.press('Delete');}else{await p.mouse.down();await p.mouse.up();}
 await p.waitForTimeout(1200);await st('after');console.log(JSON.stringify(await fr.evaluate(()=>LOG.splice(0))));}
await b.close();s.close();

import { createRequire } from 'node:module';import { readFileSync } from 'node:fs';import {createServer} from 'node:http';
const { webkit } = createRequire(import.meta.url)('playwright');
let html=readFileSync(new URL('dist/index.html',import.meta.url),'utf8');
html=html.replace(/script-src 'sha256-[^']*'/,"script-src 'unsafe-inline'").replace("worker.onmessage = ({ data }) =&gt; {","worker.onmessage = ({ data }) => {").replace("worker.onmessage = ({ data }) => {","worker.onmessage = ({ data }) => { (window.LOG ??= []).push([Math.round(performance.now()), data.kind]);").replace("worker.onerror = (event) => {","worker.onerror = (event) => { (window.LOG ??= []).push([&quot;error&quot;, event.message]);");
console.log('patched',html.includes('window.LOG ??= []).push([Math'));
const s=createServer((q,r)=>{r.setHeader('content-type','text/html; charset=utf-8');r.end(html)});await new Promise(r=>s.listen(0,r));
const b=await webkit.launch();const L=Array.from({length:60},(_,i)=>`2026-01-01 10:00:${String(i).padStart(2,'0')} job ${1000+i} open secret`).join('\n');
let n=0,bad=0;await Promise.all(Array.from({length:8},async()=>{while(n<240){const k=n++;const c=await b.newContext();const p=await c.newPage();p.on('console',m=>m.type()==='error'&&console.log(k,m.text().slice(0,200)));
await p.goto(`http://127.0.0.1:${s.address().port}/`);const fr=p.frames()[1];await fr.setInputFiles('#file',{name:'a.log',mimeType:'text/plain',buffer:Buffer.from(L)});
const ok=await fr.waitForSelector('#my-disc',{timeout:8000}).then(()=>1,()=>0);if(!ok){bad++;console.log(k,'HANG',await fr.evaluate(()=>JSON.stringify([window.LOG,performance.now()|0,document.querySelector('#mine').innerText,mine&&{lines:mine.lines,held:!!mine.held},document.querySelector('#file').files.length])));await p.waitForTimeout(10000);console.log(k,'later',await fr.evaluate(()=>JSON.stringify([window.LOG,!!document.querySelector('#my-disc')])));}
await c.close();}}));console.log('bad',bad,'of',n);await b.close();s.close();

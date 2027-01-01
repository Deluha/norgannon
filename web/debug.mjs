import { createRequire } from 'node:module';import { createServer } from 'node:http';
const { firefox } = createRequire(import.meta.url)('playwright');
const inner='<body><div id=l>'+Array.from({length:12},(_,i)=>`<button style=\'display:block;width:100%;height:27px\'>${i}</button>`).join('')+'</div><script>window.n=0;window.log=[];for(const e of [\'pointerdown\',\'pointerup\',\'pointercancel\',\'click\',\'blur\',\'focus\'])addEventListener(e,v=>{log.push(e+(e===\'click\'?(v.target.tagName):\'\'));if(e===\'click\')n++},true)</script>';
for (const framed of [true]) for (const locked of [false,true]) {
 const html=framed?`<!doctype html><iframe sandbox="allow-scripts" style="position:absolute;inset:0;width:100%;height:100%;border:0" srcdoc="${inner.replaceAll('"','&quot;')}"></iframe>`:'<!doctype html>'+inner;
 const s=createServer((q,r)=>{r.setHeader('content-type','text/html');r.end(html)});await new Promise(r=>s.listen(0,r));
 const b=await firefox.launch();let lost=0,total=0;const ev=[];let chain=Promise.resolve();const lock=(f)=>{const p=chain.then(f);chain=p.catch(()=>{});return p};
 let run=true;const openers=Array.from({length:3},async()=>{let k=0;while(run){const go=async()=>{const c=await b.newContext();const p=await c.newPage();await p.goto(`http://127.0.0.1:${s.address().port}/`);return c};const c=await(locked?lock(go):go());await c.pages()[0].evaluate(()=>document.querySelector('iframe').focus());await c.close();k++}return k});
 await Promise.all(Array.from({length:3},async(_,w)=>{const c=await b.newContext();const p=await c.newPage();await p.goto(`http://127.0.0.1:${s.address().port}/`);const f=framed?p.frames()[1]:p;
  const end=Date.now()+100000;for(let i=0;Date.now()<end;i++){const y=20+27*(i%10);await p.mouse.move(100+(i%4)*30,y);await f.evaluate(()=>{n=0;log.length=0});const press=async()=>{await p.mouse.down();await p.mouse.up()};await (locked?lock(press):press());await f.evaluate(()=>new Promise(r=>setTimeout(r,5)));total++;const [n_,l]=await f.evaluate(()=>[n,log.join()]);if(n_!==1){lost++;if(ev.length<8)ev.push(l)}}
  await c.close();}));run=false;const opened=(await Promise.all(openers)).reduce((a,x)=>a+x);
 console.log(`RESULT framed ${framed} locked ${locked}: ${lost} of ${total} clicks lost, ${opened} windows opened`,ev.join(' || '));await b.close();s.close();}

import { createHash } from 'node:crypto';
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join, relative } from 'node:path';
const dir = 'dist';
const keys = readdirSync(dir, { recursive: true, withFileTypes: true })
  .filter((e) => e.isFile() && e.name !== 'sw.js')
  .map((e) => relative(dir, join(e.parentPath, e.name)).replaceAll('\\', '/'))
  .sort();
const hash = createHash('sha256');
for (const key of keys) hash.update(key).update(readFileSync(join(dir, key)));
writeFileSync(
  join(dir, 'sw.js'),
  `const version='suseng-shell-${hash.digest('hex')}'
const scope=self.registration.scope, prefix='suseng:'+scope+':', name=prefix+version
const urls=${JSON.stringify(keys)}.map(file=>new URL(file,scope).href)
self.addEventListener('install',e=>e.waitUntil(caches.open(name).then(cache=>cache.addAll(urls))))
self.addEventListener('activate',e=>e.waitUntil((async()=>{
 for(const k of await caches.keys())if(k.startsWith(prefix)&&k!==name)await caches.delete(k)
 await self.clients.claim()
})()))
self.addEventListener('fetch',e=>{
 const r=e.request
 if(r.method!=='GET'||r.headers.has('authorization')||r.headers.has('range'))return
 const key=r.url===scope?new URL('index.html',scope).href:r.url
 if(!urls.includes(key))return
 e.respondWith(caches.open(name).then(cache=>cache.match(key)).then(response=>response||fetch(r)))
})`,
);

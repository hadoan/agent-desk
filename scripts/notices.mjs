// Generate local review material only. Network access requires --fetch and source pins.
import fs from 'node:fs'
import path from 'node:path'
import {createHash} from 'node:crypto'

const metadata=JSON.parse(fs.readFileSync('rust.local','utf8').replace(/^\uFEFF/,''))
const output=path.resolve('target','release','notices')
const packages=metadata.packages.filter(x=>x.source).sort((a,b)=>
  a.name.localeCompare(b.name,'en')||a.version.localeCompare(b.version,'en'))
const documents=new Map()
const pins=JSON.parse(fs.readFileSync("scripts/notice-sources.json","utf8"))
const cache=path.resolve('target','notice-cache')
async function pinned(url,expected){
  if(!/^[a-f0-9]{64}$/.test(expected))throw Error('Invalid notice hash')
  const file=path.join(cache,expected)
  const cached=fs.existsSync(file)
  let data
  if(cached)data=fs.readFileSync(file)
  else {
    if(!process.argv.includes('--fetch'))return
    const response=await fetch(url,{redirect:'error',signal:AbortSignal.timeout(10000)})
    if(!response.ok)throw Error('Notice retrieval failed for '+url)
    data=Buffer.from(await response.arrayBuffer())
  }
  if(createHash('sha256').update(data).digest('hex')!==expected)throw Error('Notice integrity failure for '+url)
  if(!cached){
    fs.mkdirSync(cache,{recursive:true})
    fs.writeFileSync(file,data,{flag:'wx'})
  }
  return data
}
const unresolved=[]
const rows=[]
const inventory=fs.readFileSync('docs/dependencies.tsv','utf8').replace(/\r/g,'').split('\n').filter(l=>l.startsWith('cargo\t'))
if(inventory.length!==packages.length) throw Error('Refresh the dependency inventory first')
for(const pkg of packages){
  const key=pkg.name+' '+pkg.version
  if(!inventory.includes(['cargo',pkg.name,pkg.version,pkg.license].join('\t')))throw Error('Stale metadata for '+key)
  const dir=path.dirname(pkg.manifest_path)
  const names=fs.readdirSync(dir,{withFileTypes:true}).filter(e=>e.isFile()&&
    /^(licen[cs]es?|notice|copyright|copying|unlicense|authors)(?:[._-]|$)/i.test(e.name)).map(e=>e.name).sort()
  for(const folder of fs.readdirSync(dir,{withFileTypes:true}).filter(e=>e.isDirectory()&&/^licen[cs]es$/i.test(e.name))){
    for(const entry of fs.readdirSync(path.join(dir,folder.name),{withFileTypes:true}).filter(e=>e.isFile()).sort((a,b)=>a.name.localeCompare(b.name,'en'))){
      names.push(folder.name+'/'+entry.name)
    }
  }
  const sources=names.map(name=>[name,fs.readFileSync(path.join(dir,name))])
  if(!names.some(n=>/^(licen[cs]es?|copying|unlicense)(?:[._/-]|$)/i.test(n))){
    const info=path.join(dir,'.cargo_vcs_info.json')
    const rev=fs.existsSync(info)?JSON.parse(fs.readFileSync(info,'utf8')).git?.sha1:null
    for(const {repo,commit,file,sha256} of pins){
      if(commit!==rev||!pkg.repository?.startsWith('https://github.com/'+repo))continue
      if(!/^[a-zA-Z0-9_-]+\/[a-zA-Z0-9_-]+$/.test(repo)||!/^LICENSE[.a-zA-Z0-9_-]*$/.test(file))throw Error('Unexpected notice path')
      const url='https://raw.githubusercontent.com/'+repo+'/'+commit+'/'+file
      const data=await pinned(url,sha256)
      if(data)sources.push([url,data])
    }
    if(pkg.name==='selectors'&&pkg.license==='MPL-2.0'){
      const url='https://www.mozilla.org/media/MPL/2.0/index.815ca599c9df.txt'
      const data=await pinned(url,'fab3dd6bdab226f1c08630b1dd917e11fcb4ec5e1e020e2c16f83a0a13863e85')
      if(data)sources.push([url,data])
    }
  }
  let found=false
  for(const [name,data] of sources){
    if(data.includes(0)||data.length>1024*1024)throw Error('Unexpected notice format for '+key)
    const hash=createHash('sha256').update(data).digest('hex')
    const entry=documents.get(hash)??{data,refs:[]}
    entry.refs.push(key+' / '+name)
    documents.set(hash,entry)
    rows.push([pkg.name,pkg.version,pkg.license,name,hash].join('\t'))
    if(name.startsWith("https://")||/^(licen[cs]es?|copying|unlicense)(?:[._/-]|$)/i.test(name))found=true
  }
  if(!found)unresolved.push([pkg.name,pkg.version,pkg.license].join('\t'))
}
fs.mkdirSync(output,{recursive:true})
const parts=['Rust dependency notices for local review. Build and test dependencies included. See missing.tsv for outstanding source review.\n']
for(const [hash,{data,refs}] of documents){
  parts.push('\n'+refs.join('\n')+'\nSHA-256 '+hash+'\n\n',data,'\n')
}
fs.writeFileSync(path.join(output,'rust.txt'),Buffer.concat(parts.map(p=>Buffer.from(p))))
const writeRows=(name,head,lines)=>fs.writeFileSync(path.join(output,name),[head,...lines].join('\n')+'\n')
writeRows('sources.tsv','crate\tversion\tlicense\tfile\tsha256',rows)
writeRows('missing.tsv','crate\tversion\tdeclared_license',unresolved)
fs.copyFileSync('docs/frontend-notices.txt',path.join(output,'frontend.txt'))
console.log(JSON.stringify({packages:packages.length,files:rows.length,distinctTexts:documents.size,missing:unresolved.length}))

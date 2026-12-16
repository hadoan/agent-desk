import fs from 'node:fs'
const load = name => JSON.parse(fs.readFileSync(name,'utf8').replace(/^\uFEFF/,''))
const packages=load("rust.local").packages.filter(p=>p.source).map(p=>["cargo",p.name,p.version,p.license])
const notices=[]
for(const group of Object.values(load("web.local"))){
  for(const p of group){
    for(const version of p.versions)packages.push(["npm",p.name,version,p.license])
    const root=p.paths[0]
    const name=fs.existsSync(root+"/LICENSE")?"LICENSE":"LICENSE-MIT"
    notices.push(p.name+" "+p.versions.join(", ")+"\n\n"+fs.readFileSync(root+"/"+name,"utf8").replace(/\r\n/g,"\n").trimEnd())
  }
}
fs.writeFileSync("docs/frontend-notices.txt",notices.sort().join("\n\n-----\n\n")+"\n")
if(packages.some(row=>!row[3]))throw Error("Missing license")
fs.writeFileSync("docs/dependencies.tsv","source\tname\tversion\tlicense\n"+packages.map(row=>row.join("\t")).sort().join("\n")+"\n")

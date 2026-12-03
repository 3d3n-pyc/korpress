const acorn = require('acorn');
const fs = require('fs');
const f = process.argv[2];
function parse(src){ for (const sourceType of ['script','module']) { try { return acorn.parse(src,{ecmaVersion:'latest',sourceType,allowHashBang:true,allowReturnOutsideFunction:true,allowAwaitOutsideFunction:true,allowImportExportEverywhere:true}); } catch(e){} } }
const a = parse(fs.readFileSync(f,'utf8')), b = parse(fs.readFileSync(f+'.min','utf8'));
function walk(x,y,path){
  if (typeof x !== typeof y) return path+': type '+typeof x+' vs '+typeof y;
  if (x && typeof x==='object') {
    if (Array.isArray(x)) { if (x.length!==y.length) return path+`: array len ${x.length} vs ${y.length}`; for (let i=0;i<x.length;i++){const r=walk(x[i],y[i],path+'['+i+']'); if(r) return r;} return null; }
    for (const k of new Set([...Object.keys(x),...Object.keys(y)])) { if (k==='start'||k==='end') continue; const r=walk(x[k],y[k],path+'.'+k); if(r) return r; }
    return null;
  }
  return x===y?null:path+': '+String(x).slice(0,80)+' !== '+String(y).slice(0,80);
}
console.log(f, walk(a,b,'$'));

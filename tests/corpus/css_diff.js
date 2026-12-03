const csso = require('csso');
const fs = require('fs');
const list = fs.readFileSync(process.argv[2], 'utf8').split('\n').filter(Boolean);
let ok = 0, bad = [], skipped = 0;
for (const f of list) {
  const src = fs.readFileSync(f, 'utf8');
  const min = fs.readFileSync(f + '.min', 'utf8');
  let a, b;
  try { a = csso.minify(src).css; } catch (e) { skipped++; continue; }
  try { b = csso.minify(min).css; } catch (e) { bad.push([f, 'csso failed on our output: ' + e.message]); continue; }
  const nv = s => s.replace(/(var\(--[\w-]+),\s+/g, '$1,').replace(/(?<![\d.])0\.(\d)/g, '.$1'); if (nv(a) === nv(b)) ok++; else bad.push([f, 'differs', a.length, b.length]);
}
console.log({ total: list.length, same: ok, skipped, different: bad.length });
for (const b of bad.slice(0, 25)) console.log(b.join(' '));

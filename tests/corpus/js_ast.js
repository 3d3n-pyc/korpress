// usage: node astcheck.js LIST_FILE [--errors]
// For every path in LIST_FILE compares the AST of FILE and FILE.min.
const acorn = require('acorn');
const fs = require('fs');

const list = fs.readFileSync(process.argv[2], 'utf8').split('\n').filter(Boolean);
const mode = process.argv[3] || '';

function parse(src) {
  for (const sourceType of ['script', 'module']) {
    try {
      const ast = acorn.parse(src, {
        ecmaVersion: 'latest', sourceType, allowHashBang: true,
        allowReturnOutsideFunction: true, allowAwaitOutsideFunction: true,
        allowImportExportEverywhere: true,
      });
      return { ast, sourceType };
    } catch (e) { var last = e; }
  }
  return { error: last };
}
const strip = (k, v) => (k === 'start' || k === 'end' ? undefined : typeof v === 'bigint' ? v.toString() + 'n' : Array.isArray(v) ? v.filter(n => !(n && n.type === 'EmptyStatement')) : v);

let identical = 0, origFail = 0, minFail = 0, differ = 0;
const problems = [];
for (const f of list) {
  const src = fs.readFileSync(f, 'utf8');
  const o = parse(src);
  if (mode === '--errors') {
    console.log(f, o.error ? 'ORIGINAL DOES NOT PARSE: ' + o.error.message : 'ORIGINAL PARSES (our lexer is wrong)');
    continue;
  }
  if (o.error) { origFail++; continue; }
  let minSrc;
  try { minSrc = fs.readFileSync(f + '.min', 'utf8'); } catch { continue; }
  const m = parse(minSrc);
  if (m.error) { minFail++; problems.push(`PARSE-FAIL ${f}: ${m.error.message}`); continue; }
  if (JSON.stringify(o.ast, strip) === JSON.stringify(m.ast, strip)) identical++;
  else { differ++; problems.push(`AST-DIFF ${f}`); }
}
if (mode !== '--errors') {
  console.log({ total: list.length, identical, origFail, minFail, differ });
  console.log(problems.slice(0, 40).join('\n'));
}

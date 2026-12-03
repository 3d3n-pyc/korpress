const parse5 = require('parse5');
const fs = require('fs');
const list = fs.readFileSync(process.argv[2], 'utf8').split('\n').filter(Boolean);
const BLOCK = new Set('html head body title meta link base style script noscript template div p h1 h2 h3 h4 h5 h6 ul ol li dl dt dd table caption colgroup col thead tbody tfoot tr td th form fieldset legend section article aside nav header footer main address blockquote figure figcaption hr pre details summary menu dialog select option optgroup datalist br hgroup search center dir frameset frame noframes'.split(' '));
const BOOL = new Set('allowfullscreen async autofocus autoplay checked controls default defer disabled formnovalidate hidden inert ismap itemscope loop multiple muted nomodule novalidate open playsinline readonly required reversed selected'.split(' '));
const attrNorm = (tag, a) => {
  let v = a.value;
  if (BOOL.has(a.name) && (v === '' || v === a.name)) return [a.name, ''];
  if (a.name === 'class') v = v.trim().replace(/\s+/g, ' ');
  if (a.name === 'style') v = v.replace(/\s+/g, '').replace(/;$/, '').toLowerCase().replace(/(?<![\d.])0\.(\d)/g, '.$1').replace(/(?<![\d.#a-z])0(px|em|rem|pt)\b/g, '0').replace(/#([0-9a-f])\1([0-9a-f])\2([0-9a-f])\3\b/g, '#$1$2$3');
  if (['href','src','action','poster','cite','data','formaction'].includes(a.name)) v = v.trim();
  return [a.name, v];
};
function sig(doc) {
  const text = [];
  const walk = (n, inRaw, svg = 0, intext = false) => {
    if (n.nodeName === '#text') { text.push(inRaw ? '\u0000RAW' : n.value); return ''; }
    if (n.nodeName === '#comment') return '';
    if (n.nodeName === '#documentType') return '<!doctype>';
    const tag = n.nodeName;
    if (n.tagName === undefined && !n.childNodes) return '';
    let attrs = (n.attrs || []).map(a => attrNorm(tag, a))
      .filter(([k, v]) => !((k === 'class' || k === 'style') && v === ''))
      .filter(([k, v]) => !(k === 'type' && ((tag === 'script' && (v === '' || v.toLowerCase() === 'text/javascript')) || ((tag === 'style' || tag === 'link') && v.toLowerCase() === 'text/css'))))
      .sort((a, b) => a[0] < b[0] ? -1 : 1);
    const raw = inRaw || tag === 'pre' || tag === 'textarea';
    const isScript = tag === 'script' || tag === 'style';
    const nsvg = svg || tag === 'svg' ? 1 : 0;
    const ntext = intext || (nsvg && ['text','tspan','textPath','title','desc','foreignObject'].includes(tag));
    const block = BLOCK.has(tag) || (nsvg && !ntext);
    if (block) text.push(' ');
    const kids = (n.content ? n.content.childNodes : n.childNodes || []).map(c => isScript ? (c.nodeName === '#text' && c.value.trim() ? '[code]' : '') : walk(c, raw, nsvg, ntext)).join('');
    if (block) text.push(' ');
    return `<${tag} ${JSON.stringify(attrs)}>${kids}</${tag}>`;
  };
  const tree = walk(doc, false);
  // text is rendered with whitespace collapsed, except inside pre/textarea where we keep it raw
  return { tree, text: text.join('').replace(/[ \t\n\r\f]+/g, ' ').trim() };
}
let ok = 0; const bad = [];
for (const f of list) {
  const a = sig(parse5.parse(fs.readFileSync(f, 'utf8')));
  const b = sig(parse5.parse(fs.readFileSync(f + '.min', 'utf8')));
  if (a.tree === b.tree && a.text === b.text) ok++;
  else {
    let i = 0; const [x, y] = a.tree === b.tree ? [a.text, b.text] : [a.tree, b.tree];
    while (i < x.length && x[i] === y[i]) i++;
    bad.push(`${f} ${a.tree === b.tree ? 'TEXT' : 'TREE'} @${i}\n   ref : ${JSON.stringify(x.slice(Math.max(0, i - 50), i + 70))}\n   ours: ${JSON.stringify(y.slice(Math.max(0, i - 50), i + 70))}`);
  }
}
console.log({ total: list.length, same: ok, different: bad.length });
console.log(bad.slice(0, +process.argv[3] || 12).join('\n'));

"""Runs original and minified JS in node and compares what they print."""

import shutil
import subprocess

import pytest

import korpress

NODE = shutil.which("node")
pytestmark = pytest.mark.skipif(NODE is None, reason="node is not installed")

# Each script prints something. ASI, regex/division and templates are the risky parts.
SCRIPTS = {
    "asi": """
        var a = 1
        var b = 2
        a
        ++b
        console.log(a, b)
        let c
        ;[1, 2].forEach(x => console.log(x))
        const f = () => {
        }
        ;(function () { console.log('iife') })()
        function g() { return
          42 }
        console.log(g())
    """,
    "regex": """
        const s = 'a/b/c'
        console.log(s.split(/\\//).length, 8 / 2 / 2, /[/]/.test('/'), 'x'.replace(/x/g, '$&$&'))
        let i = 4
        console.log(i++ / 2, (i) / 5)
        if (true) /y/.test('y') && console.log('regex after paren')
    """,
    "templates": """
        const o = { a: 1, b: `x${'y'}` }
        console.log(`a ${o.a} b ${ `n${o.b}` } c ${ 'x'.replace(/x/g, '}') }`)
        const tag = (s, ...v) => s.raw.join('|') + v.join(',')
        console.log(tag`a${1}b${2}c`)
    """,
    "classes": """
        class A {
          x = 1
          y = 2
          static z = 3
          m() { return this.x + this.y }
          get v() { return 5 }
          static { A.k = 9 }
        }
        console.log(new A().m(), new A().v, A.z, A.k)
    """,
    "operators": """
        let a = 1, b = 2
        console.log(a + +b, a - -b, a+ ++b, b-- - a, a ? .5 : 2, a?.b, typeof typeof a)
        console.log(1..toString(), 1 .toFixed(1), 0.1 + 0.2)
    """,
    "labels_and_blocks": """
        outer: for (let i = 0; i < 3; i++) { for (let j = 0; j < 3; j++) { if (j == 1) continue outer; console.log(i, j) } }
        switch (2) { case 1: console.log('one'); break; case 2: { console.log('two') } default: console.log('fall') }
        try { throw new Error('x') } catch { console.log('caught') } finally { console.log('done') }
    """,
    "html_comments": """
        var a = 1;
        <!-- hi
        console.log(a)
        var x = a<!--b
        console.log(x)
        --> c
        /*
        */--> d
        console.log(a)
    """,
    "regex_after_block": """
        var s = 'a  b'
        switch (1) { case 1: {}
        / +/.test(s) && console.log('case')
        }
        lbl: {}
        / +/.test(s) && console.log('label')
        var y = 1
        {}
        / +/.test(s) && console.log('block')
        var f = () => {}
        / +/.test(s) && console.log('arrow')
        var o = {}
        console.log(8 / 2 / 2, o)
        for (const t of /a  b/.exec(s)) console.log(t)
    """,
}


@pytest.mark.parametrize("name", SCRIPTS)
def test_same_output(name, tmp_path):
    src = SCRIPTS[name]
    minified = korpress.minify_js(src)
    assert len(minified) < len(src)
    assert NODE is not None  # the module is skipped without node
    (tmp_path / "a.js").write_text(src)
    (tmp_path / "b.js").write_text(minified)
    outs = [
        subprocess.run([NODE, str(tmp_path / f)], capture_output=True, text=True, timeout=20) for f in ("a.js", "b.js")
    ]
    assert outs[0].returncode == 0, outs[0].stderr
    assert outs[1].returncode == 0, outs[1].stderr + "\n" + minified
    assert outs[0].stdout == outs[1].stdout

//! `cargo run --release --example min -- FILE...`
//!
//! Minifies each file (by extension) and writes `FILE.min` next to it.
//! With `--stdout` and a single file, prints to stdout instead.
use std::{env, fs, path::Path, process};

fn main() {
    let mut stdout = false;
    let mut tokens = false;
    let mut files = Vec::new();
    for a in env::args().skip(1) {
        if a == "--tokens" {
            tokens = true;
        } else if a == "--stdout" {
            stdout = true;
        } else {
            files.push(a);
        }
    }
    let mut failed = 0;
    for f in files {
        let Ok(src) = fs::read_to_string(&f) else {
            continue; // not UTF-8
        };
        if tokens {
            // best effort: tokens known until the first error
            let (t, err) = _korpress::js::debug_tokens(&src);
            for (s, e) in t {
                println!("{s} {e}");
            }
            if let Some(e) = err {
                eprintln!("ERR {f}: {e}");
            }
            continue;
        }
        let ext = Path::new(&f).extension();
        let is_ext = |names: &[&str]| {
            names
                .iter()
                .any(|n| ext.is_some_and(|e| e.eq_ignore_ascii_case(n)))
        };
        let result = if is_ext(&["css"]) {
            Ok(_korpress::css::minify(&src))
        } else if is_ext(&["html", "htm"]) {
            Ok(_korpress::html::minify(
                &src,
                &_korpress::html::Options::default(),
            ))
        } else {
            _korpress::js::minify(&src)
        };
        match result {
            Ok(out) => {
                if stdout {
                    print!("{out}");
                } else {
                    fs::write(format!("{f}.min"), out).unwrap();
                }
            }
            Err(e) => {
                failed += 1;
                eprintln!("ERR {f}: {e}");
            }
        }
    }
    if failed > 0 {
        process::exit(1);
    }
}

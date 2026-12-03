//! Python bridge (PyO3). Built only with `--features python` (maturin does it).

use pyo3::create_exception;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use crate::{css, html, js, Error};

create_exception!(
    korpress,
    KorpressError,
    PyValueError,
    "Raised when a source cannot be minified safely (e.g. an unterminated JS string)."
);

fn to_py_err(py: Python<'_>, e: Error) -> PyErr {
    let err = KorpressError::new_err(e.to_string());
    let value = err.value(py);
    let _ = value.setattr("line", e.line);
    let _ = value.setattr("column", e.column);
    err
}

/// Minify HTML. Inline <style>, <script> and style="" are minified too.
#[pyfunction]
#[pyo3(signature = (src, *, collapse_whitespace=true, remove_comments=true, minify_css=true, minify_js=true))]
fn minify_html(
    py: Python<'_>,
    src: &str,
    collapse_whitespace: bool,
    remove_comments: bool,
    minify_css: bool,
    minify_js: bool,
) -> String {
    let opts = html::Options {
        collapse_whitespace,
        remove_comments,
        minify_css,
        minify_js,
    };
    py.detach(|| html::minify(src, &opts))
}

/// Minify CSS.
#[pyfunction]
#[pyo3(signature = (src, *, keep_important_comments=true))]
fn minify_css(py: Python<'_>, src: &str, keep_important_comments: bool) -> String {
    let opts = css::Options {
        keep_important_comments,
    };
    py.detach(|| css::minify_with(src, &opts))
}

/// Minify JavaScript. Raises `KorpressError` on unterminated strings,
/// comments, templates or regular expressions.
#[pyfunction]
#[pyo3(signature = (src, *, keep_important_comments=true, drop_final_semicolon=false))]
fn minify_js(
    py: Python<'_>,
    src: &str,
    keep_important_comments: bool,
    drop_final_semicolon: bool,
) -> PyResult<String> {
    let opts = js::Options {
        keep_important_comments,
        drop_final_semicolon,
    };
    py.detach(|| js::minify_with(src, &opts))
        .map_err(|e| to_py_err(py, e))
}

#[pymodule]
fn _korpress(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(minify_html, m)?)?;
    m.add_function(wrap_pyfunction!(minify_css, m)?)?;
    m.add_function(wrap_pyfunction!(minify_js, m)?)?;
    m.add("KorpressError", m.py().get_type::<KorpressError>())?;
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    Ok(())
}

//! korpress: a fast HTML, CSS and JS minifier.
//!
//! The three minifiers are written by hand, without any parsing dependency:
//!
//! * [`css::minify`] never fails and is lossless for valid CSS.
//! * [`js::minify`] is token based (no AST, no renaming): it removes comments
//!   and whitespace and keeps the line breaks that automatic semicolon
//!   insertion needs. It fails on unterminated strings, comments, templates
//!   and regular expressions.
//! * [`html::minify`] collapses whitespace like a browser would, removes
//!   comments, shortens attributes and delegates inline `<style>`,
//!   `<script>` and `style=""` to the two others.

pub mod css;
mod error;
pub mod html;
pub mod js;

pub use error::{Error, Result};

#[cfg(feature = "python")]
mod python;

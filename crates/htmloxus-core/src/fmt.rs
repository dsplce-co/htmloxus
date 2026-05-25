//! Interpolation transform for `LitStr` values appearing in text nodes and
//! attribute values.
//!
//! Rewrites `"text {expr} more"` literals into `::std::format!("text {} more",
//! expr)` invocations so users can splice arbitrary expressions (not just
//! identifiers like Dioxus's own pass-through allows).

use proc_macro2::{Span, TokenStream};
use proc_macro2_diagnostics::SpanDiagnosticExt;
use quote::{quote, ToTokens};

use crate::translate::Errors;

pub(crate) struct InterpolatedString {
    /// Rewritten format string with positional `{}` placeholders (and any
    /// preserved format specs after the colon).
    format_string: String,
    /// Expression token streams, one per `{}` placeholder, in order.
    args: Vec<TokenStream>,
    /// Span of the original literal — used to attach the synthesized call.
    span: Span,
}

impl InterpolatedString {
    /// Emit a `::std::format!(fmt, arg0, arg1, …)` invocation.
    pub(crate) fn into_format_call(self) -> TokenStream {
        let lit = syn::LitStr::new(&self.format_string, self.span);
        let args = self.args;
        quote! { ::std::format!(#lit, #(#args),*) }
    }
}

/// Parse a string literal for `{expr}` interpolations.
///
/// Returns `Some` only when at least one interpolation was found, so plain
/// literals stay byte-identical to the pre-transform output. On parse errors
/// (unmatched braces, empty `{}`, invalid expression), pushes a diagnostic to
/// `errors` and returns `None`; the caller then emits the original literal
/// verbatim alongside the error.
pub(crate) fn parse_interpolated(
    lit: &syn::LitStr,
    errors: &mut Errors,
) -> Option<InterpolatedString> {
    let raw = lit.value();
    let mut chars = raw.chars().peekable();
    let mut format_string = String::new();
    let mut args: Vec<TokenStream> = Vec::new();

    while let Some(c) = chars.next() {
        if c == '{' {
            if chars.peek() == Some(&'{') {
                chars.next();
                format_string.push_str("{{");
                continue;
            }
            let (expr_text, spec_text) = match scan_interpolation(&mut chars) {
                Ok(parts) => parts,
                Err(msg) => {
                    errors.push(lit.span().error(msg));
                    return None;
                }
            };
            let trimmed = expr_text.trim();
            if trimmed.is_empty() {
                errors.push(
                    lit.span()
                        .error("empty `{}` interpolation; use `{{}}` to render literal braces"),
                );
                return None;
            }
            let expr: syn::Expr = match syn::parse_str(trimmed) {
                Ok(e) => e,
                Err(e) => {
                    errors.push(lit.span().error(format!(
                        "could not parse interpolation as a Rust expression: {e}"
                    )));
                    return None;
                }
            };
            args.push(expr.into_token_stream());
            format_string.push('{');
            if let Some(spec) = spec_text {
                format_string.push(':');
                format_string.push_str(&spec);
            }
            format_string.push('}');
        } else if c == '}' {
            if chars.peek() == Some(&'}') {
                chars.next();
                format_string.push_str("}}");
            } else {
                errors.push(
                    lit.span()
                        .error("unmatched `}` in literal; use `}}` to render a literal `}`"),
                );
                return None;
            }
        } else {
            format_string.push(c);
        }
    }

    if args.is_empty() {
        None
    } else {
        Some(InterpolatedString {
            format_string,
            args,
            span: lit.span(),
        })
    }
}

/// Inside an opened `{`, scan until the matching `}`. Splits at the first
/// **single** `:` at depth 0 (which marks the format-spec boundary). Returns
/// `(expr_text, optional_format_spec)`.
fn scan_interpolation(
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
) -> Result<(String, Option<String>), &'static str> {
    let mut expr = String::new();
    let mut spec: Option<String> = None;
    let mut depth: u32 = 0;
    let mut state = LexState::Normal;

    while let Some(c) = chars.next() {
        // We pick the destination (expression or spec buffer) inside each
        // branch — the lexer state and the spec-active flag both matter, and
        // pre-computing a single mutable reference fights the borrow checker.
        match state {
            LexState::Normal => match c {
                '"' => {
                    push_to(&mut expr, &mut spec, c);
                    state = LexState::Str;
                }
                '\'' => {
                    push_to(&mut expr, &mut spec, c);
                    state = LexState::Char;
                }
                'r' if matches!(chars.peek(), Some('"') | Some('#')) => {
                    push_to(&mut expr, &mut spec, c);
                    let mut hashes = 0u32;
                    while chars.peek() == Some(&'#') {
                        hashes += 1;
                        push_to(&mut expr, &mut spec, chars.next().unwrap());
                    }
                    if chars.peek() == Some(&'"') {
                        push_to(&mut expr, &mut spec, chars.next().unwrap());
                        state = LexState::RawStr(hashes);
                    }
                    // else: `r###` followed by something else — just a leading
                    // `r` ident with trailing `#` tokens. Unusual; leave as-is.
                }
                '/' if chars.peek() == Some(&'/') => {
                    push_to(&mut expr, &mut spec, c);
                    push_to(&mut expr, &mut spec, chars.next().unwrap());
                    state = LexState::LineComment;
                }
                '/' if chars.peek() == Some(&'*') => {
                    push_to(&mut expr, &mut spec, c);
                    push_to(&mut expr, &mut spec, chars.next().unwrap());
                    state = LexState::BlockComment(1);
                }
                '{' => {
                    depth += 1;
                    push_to(&mut expr, &mut spec, c);
                }
                '}' => {
                    if depth == 0 {
                        return Ok((expr, spec));
                    }
                    depth -= 1;
                    push_to(&mut expr, &mut spec, c);
                }
                ':' if depth == 0 && spec.is_none() => {
                    // `::` is the path separator — keep it in the expression.
                    if chars.peek() == Some(&':') {
                        expr.push(c);
                        expr.push(chars.next().unwrap());
                    } else {
                        // Start the format spec; do not write the `:` itself.
                        spec = Some(String::new());
                    }
                }
                _ => push_to(&mut expr, &mut spec, c),
            },
            LexState::Str => {
                push_to(&mut expr, &mut spec, c);
                if c == '\\' {
                    if let Some(esc) = chars.next() {
                        push_to(&mut expr, &mut spec, esc);
                    }
                } else if c == '"' {
                    state = LexState::Normal;
                }
            }
            LexState::RawStr(hashes) => {
                push_to(&mut expr, &mut spec, c);
                if c == '"' {
                    let mut matched = 0u32;
                    while matched < hashes && chars.peek() == Some(&'#') {
                        matched += 1;
                        push_to(&mut expr, &mut spec, chars.next().unwrap());
                    }
                    if matched == hashes {
                        state = LexState::Normal;
                    }
                }
            }
            LexState::Char => {
                push_to(&mut expr, &mut spec, c);
                if c == '\\' {
                    if let Some(esc) = chars.next() {
                        push_to(&mut expr, &mut spec, esc);
                    }
                } else if c == '\'' {
                    state = LexState::Normal;
                }
            }
            LexState::LineComment => {
                push_to(&mut expr, &mut spec, c);
                if c == '\n' {
                    state = LexState::Normal;
                }
            }
            LexState::BlockComment(d) => {
                push_to(&mut expr, &mut spec, c);
                if c == '/' && chars.peek() == Some(&'*') {
                    push_to(&mut expr, &mut spec, chars.next().unwrap());
                    state = LexState::BlockComment(d + 1);
                } else if c == '*' && chars.peek() == Some(&'/') {
                    push_to(&mut expr, &mut spec, chars.next().unwrap());
                    if d == 1 {
                        state = LexState::Normal;
                    } else {
                        state = LexState::BlockComment(d - 1);
                    }
                }
            }
        }
    }

    Err("unmatched `{` in literal; expected a closing `}`")
}

#[derive(Clone, Copy)]
enum LexState {
    Normal,
    Str,
    RawStr(u32),
    Char,
    LineComment,
    BlockComment(u32),
}

/// Append a character to the format-spec buffer if it's active, else to the
/// expression buffer.
fn push_to(expr: &mut String, spec: &mut Option<String>, c: char) {
    match spec {
        Some(s) => s.push(c),
        None => expr.push(c),
    }
}

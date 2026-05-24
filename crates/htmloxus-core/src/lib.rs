//! Internal translation engine for the `htmloxus::view!` macro.
//!
//! This crate is an implementation detail of `htmloxus-macros` and is not
//! a stable public API. It lives outside the proc-macro crate so that tests
//! and snapshot harnesses can exercise the translator without going through
//! the `#[proc_macro]` boundary (which forbids exporting non-macro items).

use proc_macro2::TokenStream;
use proc_macro2_diagnostics::Diagnostic;
use quote::quote;

mod attr;
mod name;
mod translate;

use translate::Errors;

/// Translate a `view!` body into a `::dioxus::prelude::rsx! { … }` invocation.
pub fn expand(input: TokenStream) -> TokenStream {
    let mut errors = Errors::default();
    let nodes = parse(input, &mut errors);
    let body = translate::translate(&nodes, &mut errors);
    let diagnostics: Vec<_> = errors
        .into_iter()
        .map(Diagnostic::emit_as_expr_tokens)
        .collect();

    if diagnostics.is_empty() {
        quote! { ::dioxus::prelude::rsx! { #body } }
    } else {
        quote! {
            {
                #(#diagnostics)*
                ::dioxus::prelude::rsx! { #body }
            }
        }
    }
}

/// Translate a `view!` body and return only the inner rsx tokens (without
/// the `rsx! { … }` wrapper). Useful for snapshot tests that want to inspect
/// what we produce without expanding `rsx!` itself.
pub fn translate_body(input: TokenStream) -> TokenStream {
    let mut errors = Errors::default();
    let nodes = parse(input, &mut errors);
    translate::translate(&nodes, &mut errors)
}

fn parse(input: TokenStream, errors: &mut Errors) -> Vec<rstml::node::Node> {
    let config = rstml::ParserConfig::new()
        .recover_block(true)
        .always_self_closed_elements(
            [
                "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta",
                "source", "track", "wbr",
            ]
            .into_iter()
            .collect(),
        )
        .raw_text_elements(["script", "style"].into_iter().collect());

    let parser = rstml::Parser::new(config);
    let (nodes, diagnostics) = parser.parse_recoverable(input).split_vec();
    for diag in diagnostics {
        errors.push(diag);
    }
    nodes
}

//! Walk the rstml `Node` tree and emit the body of a `rsx! { … }` invocation.

use proc_macro2::TokenStream;
use proc_macro2_diagnostics::{Diagnostic, SpanDiagnosticExt};
use quote::quote;
use rstml::{
    node::{Node, NodeElement, NodeFragment},
    Infallible,
};
use syn::spanned::Spanned;

use crate::{attr, name};

/// Accumulator for compile-time diagnostics.
#[derive(Default)]
pub(crate) struct Errors(Vec<Diagnostic>);

impl Errors {
    pub(crate) fn push(&mut self, d: Diagnostic) {
        self.0.push(d);
    }
}

impl IntoIterator for Errors {
    type Item = Diagnostic;
    type IntoIter = std::vec::IntoIter<Diagnostic>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

/// Translate a slice of top-level nodes into rsx body tokens.
pub(crate) fn translate(nodes: &[Node], errors: &mut Errors) -> TokenStream {
    let mut out = TokenStream::new();
    for node in nodes {
        out.extend(translate_node(node, errors));
    }
    out
}

fn translate_node(node: &Node, errors: &mut Errors) -> TokenStream {
    match node {
        Node::Element(el) => translate_element(el, errors),
        Node::Text(t) => {
            let lit = &t.value;
            quote! { #lit }
        }
        Node::RawText(raw) => {
            // Bare text picked up by rstml outside a string literal. Emit it
            // as a string literal so rsx accepts it.
            let s = raw.to_string_best();
            let lit = syn::LitStr::new(&s, raw.span());
            quote! { #lit }
        }
        Node::Block(block) => {
            // Pass the brace-wrapped expression through verbatim. rstml gives
            // us a `NodeBlock` that already to-tokens as `{ expr }`.
            quote! { #block }
        }
        Node::Fragment(frag) => translate_fragment(frag, errors),
        Node::Comment(_) => {
            // Silently drop — Dioxus rsx has no comment node.
            TokenStream::new()
        }
        Node::Doctype(d) => {
            errors.push(
                d.span()
                    .error("`<!DOCTYPE …>` is not supported inside a `view!` block")
                    .help("doctype is emitted automatically by SSR renderers"),
            );
            TokenStream::new()
        }
        Node::Custom(_) => TokenStream::new(),
    }
}

fn translate_element(el: &NodeElement<Infallible>, errors: &mut Errors) -> TokenStream {
    let name_tokens = name::to_tokens(el.name());
    let kind = name::classify(el.name());

    // Reject Leptos-only special-tag features in v0.1.
    if matches!(kind, name::NameKind::Element | name::NameKind::WebComponent)
        && el.name().to_string() == "!DOCTYPE"
    {
        errors.push(
            el.open_tag
                .name
                .span()
                .error("`<!DOCTYPE>` is not supported inside `view!`"),
        );
        return TokenStream::new();
    }

    let attrs = attr::translate_all(el.attributes(), errors);

    let mut children = TokenStream::new();
    for child in &el.children {
        children.extend(translate_node(child, errors));
    }

    quote! { #name_tokens { #attrs #children } }
}

fn translate_fragment(frag: &NodeFragment<Infallible>, errors: &mut Errors) -> TokenStream {
    // Fragments splice their children into the surrounding context. Dioxus
    // `rsx!` accepts multiple sibling nodes anywhere a single child is valid.
    let mut out = TokenStream::new();
    for child in &frag.children {
        out.extend(translate_node(child, errors));
    }
    out
}

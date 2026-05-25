//! Walk the rstml `Node` tree and emit the body of a `rsx! { … }` invocation.

use proc_macro2::TokenStream;
use proc_macro2_diagnostics::{Diagnostic, SpanDiagnosticExt};
use quote::quote;
use rstml::{
    node::{Node, NodeElement, NodeFragment},
    Infallible,
};
use syn::spanned::Spanned;

use crate::{
    attr,
    control_flow::{self, CtrlKind, ElseShape},
    fmt, name,
};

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
    translate_children(nodes, errors)
}

/// Walk a slice of sibling nodes, pairing bare `for` / `if` / `match` / etc.
/// keyword RawTexts with the immediately-following block. The matched pairs
/// are emitted as real Rust statements that Dioxus rsx accepts as children.
fn translate_children(nodes: &[Node], errors: &mut Errors) -> TokenStream {
    let mut out = TokenStream::new();
    let mut i = 0;
    while i < nodes.len() {
        // Try to recognise a control-flow construct that spans several
        // siblings (RawText header + Block body, possibly extended by else
        // arms).
        if let Node::RawText(raw) = &nodes[i] {
            if let Some(head) = control_flow::classify_raw(raw) {
                // Emit any plain text that preceded the keyword as a literal
                // child, so `<div>"prefix " for x in xs { … }</div>` is
                // preserved correctly.
                emit_leading(&head.leading, raw.span(), &mut out, errors);

                if let Some((tokens, consumed)) =
                    try_emit_control_flow(&head, nodes, i + 1, errors)
                {
                    out.extend(tokens);
                    i += consumed + 1;
                    continue;
                }
                // No following block — fall through and emit the RawText as a
                // plain text node (preserves today's behaviour for stray
                // keywords like a sentence ending in "for").
            }
        }
        out.extend(translate_node(&nodes[i], errors));
        i += 1;
    }
    out
}

fn emit_leading(
    leading: &TokenStream,
    span: proc_macro2::Span,
    out: &mut TokenStream,
    errors: &mut Errors,
) {
    if leading.is_empty() {
        return;
    }
    let s = leading.to_string();
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return;
    }
    let lit = syn::LitStr::new(trimmed, span);
    out.extend(translate_text_lit(&lit, errors));
}

/// Synthesise the rsx body for a control-flow construct. Returns the emitted
/// tokens plus the number of *additional* siblings consumed beyond the
/// keyword's RawText (always >= 1 for a body block; more for else chains).
fn try_emit_control_flow(
    head: &control_flow::CtrlHead,
    nodes: &[Node],
    body_idx: usize,
    errors: &mut Errors,
) -> Option<(TokenStream, usize)> {
    let body_node = nodes.get(body_idx)?;
    let body_tokens = control_flow::try_block_body(body_node)?;
    let header = &head.header;

    match head.kind {
        CtrlKind::For | CtrlKind::While | CtrlKind::WhileLet => {
            let inner = translate_body_tokens(body_tokens, errors);
            Some((quote! { #header { #inner } }, 1))
        }
        CtrlKind::If | CtrlKind::IfLet => {
            let inner = translate_body_tokens(body_tokens, errors);
            let mut out = quote! { #header { #inner } };
            let mut consumed = 1;
            // Greedily consume `else` / `else if` chains.
            loop {
                let head_idx = body_idx + consumed;
                let block_idx = head_idx + 1;
                let Some(next_head_node) = nodes.get(head_idx) else {
                    break;
                };
                let Some(next_block_node) = nodes.get(block_idx) else {
                    break;
                };
                let Some(shape) = control_flow::is_else_continuation(next_head_node) else {
                    break;
                };
                let Some(next_body) = control_flow::try_block_body(next_block_node) else {
                    break;
                };
                let next_inner = translate_body_tokens(next_body, errors);
                match shape {
                    ElseShape::Else => {
                        out.extend(quote! { else { #next_inner } });
                        consumed += 2;
                        break; // terminal arm
                    }
                    ElseShape::ElseIf { header: else_header } => {
                        out.extend(quote! { #else_header { #next_inner } });
                        consumed += 2;
                    }
                }
            }
            Some((out, consumed))
        }
        CtrlKind::Match => {
            // We do NOT recurse into arm bodies — rstml cannot reliably parse
            // `Pat => Expr,` sequences. The user puts `view! { … }` on each
            // arm's right-hand side; we splice the arms verbatim.
            Some((quote! { #header { #body_tokens } }, 1))
        }
    }
}

/// Re-run the rstml parser on a control-flow body's tokens, then translate
/// the resulting child node list. This is the recursion point: nested loops
/// and conditionals fall out naturally because the inner `translate_children`
/// applies the same sibling-pairing logic.
fn translate_body_tokens(body: TokenStream, errors: &mut Errors) -> TokenStream {
    let nodes = crate::parse(body, errors);
    translate_children(&nodes, errors)
}

/// Emit a string-literal child, applying interpolation rewriting if the
/// literal contains `{expr}` placeholders. Non-interpolated literals are
/// emitted byte-identically to the pre-transform output.
fn translate_text_lit(lit: &syn::LitStr, errors: &mut Errors) -> TokenStream {
    match fmt::parse_interpolated(lit, errors) {
        Some(interp) => {
            let call = interp.into_format_call();
            quote! { { #call } }
        }
        None => quote! { #lit },
    }
}

fn translate_node(node: &Node, errors: &mut Errors) -> TokenStream {
    match node {
        Node::Element(el) => translate_element(el, errors),
        Node::Text(t) => translate_text_lit(&t.value, errors),
        Node::RawText(raw) => {
            // Bare text picked up by rstml outside a string literal. Emit it
            // as a string literal so rsx accepts it.
            let s = raw.to_string_best();
            let lit = syn::LitStr::new(&s, raw.span());
            translate_text_lit(&lit, errors)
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
    let children = translate_children(&el.children, errors);

    quote! { #name_tokens { #attrs #children } }
}

fn translate_fragment(frag: &NodeFragment<Infallible>, errors: &mut Errors) -> TokenStream {
    // Fragments splice their children into the surrounding context. Dioxus
    // `rsx!` accepts multiple sibling nodes anywhere a single child is valid.
    translate_children(&frag.children, errors)
}

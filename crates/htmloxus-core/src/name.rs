//! Decide whether an opening tag names an HTML element, a web component, or a
//! Dioxus component.
//!
//! The rules match `dioxus_rsx::BodyNode::parse` so that the tokens we emit
//! land on the same branch when `rsx!` re-parses them:
//!
//! * `<x-tag/>` (any name containing a dash) → web component, emitted verbatim.
//! * `<div/>` (single lowercase ident, no `_`, no `::`) → HTML element.
//! * Everything else (`<MyComp/>`, `<a::B/>`, `<foo_bar/>`) → component.

use proc_macro2::TokenStream;
use quote::ToTokens;
use rstml::node::NodeName;

pub(crate) enum NameKind {
    /// `div`, `span`, …
    Element,
    /// `my-tag` — passed straight through; `rsx!` handles web components.
    WebComponent,
    /// `MyComponent`, `path::to::Component`, `foo_bar`.
    Component,
}

pub(crate) fn classify(name: &NodeName) -> NameKind {
    if name.is_dashed() {
        return NameKind::WebComponent;
    }
    if let NodeName::Path(path) = name {
        let p = &path.path;
        if p.segments.len() == 1 && p.leading_colon.is_none() {
            let seg = &p.segments[0];
            if seg.arguments.is_empty() {
                let s = seg.ident.to_string();
                let first = s.chars().next().unwrap_or('_');
                if first.is_ascii_lowercase() && !s.contains('_') {
                    return NameKind::Element;
                }
            }
        }
        return NameKind::Component;
    }
    // Punctuated (e.g. `foo:bar` as a tag name) — uncommon; treat as element so
    // it goes through Dioxus's custom attribute path.
    NameKind::Element
}

/// Render a node name as Dioxus tokens. For elements and web components we
/// emit the name verbatim; for components we emit the syn path.
pub(crate) fn to_tokens(name: &NodeName) -> TokenStream {
    name.to_token_stream()
}

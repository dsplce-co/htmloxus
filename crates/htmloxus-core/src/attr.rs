//! Attribute classification, coalescing, and emission.
//!
//! Maps Leptos/JSX attribute syntax to the comma-separated `name: value` form
//! that Dioxus's `rsx!` macro expects. The interesting case is class/style:
//! Leptos allows a literal `class="…"` alongside any number of
//! `class:foo=cond` toggles on the same element. Dioxus has no native toggle
//! syntax, so we have to aggregate every class-related attribute on one
//! element into a single `class: …` emission. The same applies to `style`.

use proc_macro2::{Ident, Punct, Span, TokenStream};
use proc_macro2_diagnostics::SpanDiagnosticExt;
use quote::quote;
use rstml::node::{
    AttributeValueExpr, KVAttributeValue, KeyedAttribute, KeyedAttributeValue, NodeAttribute,
    NodeName, NodeNameFragment,
};
use syn::{punctuated::Punctuated, spanned::Spanned};

use crate::{fmt, translate::Errors};

/// Aggregate state collected while classifying one element's attributes.
#[derive(Default)]
struct ClassStyleBucket {
    /// The literal `class="…"` / `style="…"` value, if any.
    base: Option<TokenStream>,
    /// `(name_tokens, condition_tokens_or_none)`. `None` condition means the
    /// toggle is unconditional (e.g. `class:foo` with no value), which is
    /// equivalent to `class:foo=true`.
    toggles: Vec<(TokenStream, Option<TokenStream>)>,
}

impl ClassStyleBucket {
    fn is_empty(&self) -> bool {
        self.base.is_none() && self.toggles.is_empty()
    }
}

/// Translate every attribute on one element into the `name: value,` token
/// sequence (including trailing commas) that Dioxus's `rsx!` expects. Class
/// and style toggles are coalesced; spread (`<div {props}/>`) is emitted last
/// so it lines up with Dioxus's "spreads after attributes" rule.
pub(crate) fn translate_all(attrs: &[NodeAttribute], errors: &mut Errors) -> TokenStream {
    let mut out = TokenStream::new();
    let mut class = ClassStyleBucket::default();
    let mut style = ClassStyleBucket::default();
    let mut spreads = TokenStream::new();

    for attr in attrs {
        translate_one(attr, &mut class, &mut style, &mut out, &mut spreads, errors);
    }

    if !class.is_empty() {
        out.extend(emit_class_attr("class", &class));
    }
    if !style.is_empty() {
        out.extend(emit_style_attr("style", &style));
    }
    out.extend(spreads);
    out
}

fn translate_one(
    attr: &NodeAttribute,
    class: &mut ClassStyleBucket,
    style: &mut ClassStyleBucket,
    out: &mut TokenStream,
    spreads: &mut TokenStream,
    errors: &mut Errors,
) {
    match attr {
        NodeAttribute::Block(block) => {
            // `<div {props}/>` → `..{ props },`. The braced rstml block is
            // already a valid Rust expression; Dioxus's `..expr` parser
            // accepts block expressions.
            spreads.extend(quote! { ..#block, });
            let _ = errors;
        }
        NodeAttribute::Attribute(kv) => translate_keyed(kv, class, style, out, errors),
    }
}

fn translate_keyed(
    attr: &KeyedAttribute,
    class: &mut ClassStyleBucket,
    style: &mut ClassStyleBucket,
    out: &mut TokenStream,
    errors: &mut Errors,
) {
    match &attr.key {
        NodeName::Block(b) => errors.push(
            b.span()
                .error("attribute keys cannot be `{block}` expressions"),
        ),
        NodeName::Path(path) => translate_path_key(path, attr, class, style, out, errors),
        NodeName::Punctuated(parts) => {
            translate_punctuated_key(parts, attr, class, style, out, errors)
        }
    }
}

fn translate_path_key(
    path: &syn::ExprPath,
    attr: &KeyedAttribute,
    class: &mut ClassStyleBucket,
    style: &mut ClassStyleBucket,
    out: &mut TokenStream,
    errors: &mut Errors,
) {
    let p = &path.path;
    if p.segments.len() != 1 || p.leading_colon.is_some() {
        errors.push(
            p.span()
                .error("multi-segment paths are not valid attribute names"),
        );
        return;
    }
    let ident = &p.segments[0].ident;
    let name = ident.to_string();

    if name == "node_ref" || name == "_ref" {
        errors.push(
            ident
                .span()
                .error("`node_ref` is not yet supported")
                .help("planned for v0.2; for now use `onmounted: …` directly"),
        );
        return;
    }

    if name == "inner_html" {
        if let Some(value) = require_value(attr, errors) {
            let value_tokens = render_value(value, errors);
            let key = Ident::new("dangerous_inner_html", ident.span());
            out.extend(quote! { #key: #value_tokens, });
        }
        return;
    }

    if name == "key" {
        // Dioxus's `key:` parser rejects block expressions, so we must NOT
        // rewrite `key="ch-{col}"` into a `format!` call. Pass the literal
        // through verbatim and let rsx's own identifier interpolation handle
        // it.
        if let Some(value) = require_value(attr, errors) {
            let value_tokens = render_value_verbatim(value);
            out.extend(quote! { key: #value_tokens, });
        }
        return;
    }

    // Literal `class="…"` / `style="…"` go into the bucket so toggles can
    // append to them. If there are no toggles we'll re-emit the base verbatim.
    if name == "class" {
        if let Some(value) = require_value(attr, errors) {
            class.base = Some(render_value(value, errors));
        }
        return;
    }
    if name == "style" {
        if let Some(value) = require_value(attr, errors) {
            style.base = Some(render_value(value, errors));
        }
        return;
    }

    if let Some(t) = emit_plain_attribute(&name, ident.span(), attr, errors) {
        out.extend(t);
    }
}

fn translate_punctuated_key(
    parts: &Punctuated<NodeNameFragment, Punct>,
    attr: &KeyedAttribute,
    class: &mut ClassStyleBucket,
    style: &mut ClassStyleBucket,
    out: &mut TokenStream,
    errors: &mut Errors,
) {
    let first_punct = parts
        .pairs()
        .next()
        .and_then(|p| p.punct().map(|x| x.as_char()));
    match first_punct {
        Some(':') => translate_namespaced(parts, attr, class, style, out, errors),
        Some('-') | Some('.') => {
            // `data-foo` / `aria-label` etc. → emit as string-keyed custom
            // attribute. Dioxus accepts string keys for hyphenated names.
            let key = render_punctuated_as_string(parts);
            if let Some(value) = require_value(attr, errors) {
                let value_tokens = render_value(value, errors);
                out.extend(quote! { #key: #value_tokens, });
            }
        }
        _ => {
            errors.push(parts.span().error("unsupported attribute name shape"));
        }
    }
}

fn translate_namespaced(
    parts: &Punctuated<NodeNameFragment, Punct>,
    attr: &KeyedAttribute,
    class: &mut ClassStyleBucket,
    style: &mut ClassStyleBucket,
    out: &mut TokenStream,
    errors: &mut Errors,
) {
    // First fragment is the namespace; the rest of the name is rebuilt from
    // pairs, preserving original puncts (e.g. `style:font-size` keeps `-`).
    let mut pairs = parts.pairs();
    let ns = match pairs.next() {
        Some(p) => match p.value() {
            NodeNameFragment::Ident(i) => i.to_string(),
            _ => {
                errors.push(parts.span().error("expected an identifier before `:`"));
                return;
            }
        },
        None => {
            errors.push(parts.span().error("empty attribute name"));
            return;
        }
    };
    let mut local = String::new();
    for pair in pairs {
        match pair.value() {
            NodeNameFragment::Ident(i) => local.push_str(&i.to_string()),
            NodeNameFragment::Literal(l) => local.push_str(&l.to_string()),
            NodeNameFragment::Empty => {}
        }
        if let Some(p) = pair.punct() {
            local.push(p.as_char());
        }
    }
    let span = parts.span();

    match ns.as_str() {
        "on" => {
            if local.is_empty() {
                errors.push(span.error("`on:` requires an event name"));
                return;
            }
            let key = make_attr_ident(&format!("on{}", local), span);
            if let Some(value) = require_value(attr, errors) {
                // Event handlers are closures, not strings — bypass the
                // interpolation transform.
                let value_tokens = render_value_verbatim(value);
                out.extend(quote! { #key: #value_tokens, });
            }
        }
        "prop" => {
            if local.is_empty() {
                errors.push(span.error("`prop:` requires a property name"));
                return;
            }
            let key = make_attr_ident(&local, span);
            if let Some(value) = require_value(attr, errors) {
                let value_tokens = render_value(value, errors);
                out.extend(quote! { #key: #value_tokens, });
            }
        }
        "attr" => {
            if local.is_empty() {
                errors.push(span.error("`attr:` requires an attribute name"));
                return;
            }
            let key = make_attr_ident(&local, span);
            if let Some(value) = require_value(attr, errors) {
                let value_tokens = render_value(value, errors);
                out.extend(quote! { #key: #value_tokens, });
            }
        }
        "class" => {
            // `class:foo=cond` or `class:foo` → coalesced toggle.
            if local.is_empty() {
                errors.push(span.error("`class:` requires a class name"));
                return;
            }
            let name_lit = syn::LitStr::new(&local, span);
            let cond = optional_condition(attr, errors);
            class.toggles.push((quote! { #name_lit }, cond));
        }
        "style" => {
            // `style:prop=val` → coalesced style segment. The "value" of a
            // style toggle is the property value, not a boolean condition.
            if local.is_empty() {
                errors.push(span.error("`style:` requires a property name"));
                return;
            }
            let name_lit = syn::LitStr::new(&local, span);
            let value = match require_value(attr, errors) {
                Some(v) => render_value(v, errors),
                None => return,
            };
            style.toggles.push((quote! { #name_lit }, Some(value)));
        }
        "bind" => errors.push(
            span.error("`bind:` is not yet supported")
                .help("planned for v0.2; for now wire value + oninput manually"),
        ),
        other => errors.push(span.error(format!("unknown attribute namespace `{}`", other))),
    }
}

/// Emit a plain ident attribute (`value=expr`, `disabled`). Handles reserved
/// keywords by using raw identifiers.
fn emit_plain_attribute(
    name: &str,
    span: Span,
    attr: &KeyedAttribute,
    errors: &mut Errors,
) -> Option<TokenStream> {
    let key = make_attr_ident(name, span);
    match &attr.possible_value {
        KeyedAttributeValue::None => Some(quote! { #key: true, }),
        KeyedAttributeValue::Value(v) => {
            let value_tokens = render_value(v, errors);
            Some(quote! { #key: #value_tokens, })
        }
        KeyedAttributeValue::Binding(b) => {
            errors.push(
                b.span()
                    .error("function-binding attribute syntax is not supported"),
            );
            None
        }
    }
}

/// Build a single `class: …` (or `style: …`) attribute from a bucket of
/// literal base + toggles.
fn emit_class_attr(key: &str, bucket: &ClassStyleBucket) -> TokenStream {
    let key = Ident::new(key, Span::call_site());

    // Fast paths so simple inputs stay readable in `cargo expand`.
    match (&bucket.base, bucket.toggles.as_slice()) {
        (Some(base), []) => return quote! { #key: #base, },
        (None, [(name, None)]) => return quote! { #key: #name, },
        (None, [(name, Some(cond))]) => {
            return quote! {
                #key: if #cond { #name } else { "" },
            };
        }
        _ => {}
    }

    // General case: build a String at runtime.
    let push_toggles = bucket.toggles.iter().map(|(name, cond)| match cond {
        Some(c) => quote! {
            if #c {
                if !__h.is_empty() { __h.push(' '); }
                __h.push_str(#name);
            }
        },
        None => quote! {
            if !__h.is_empty() { __h.push(' '); }
            __h.push_str(#name);
        },
    });
    let base = match &bucket.base {
        Some(b) => quote! { let mut __h = ::std::string::String::from(#b); },
        None => quote! { let mut __h = ::std::string::String::new(); },
    };
    quote! {
        #key: {
            #base
            #(#push_toggles)*
            __h
        },
    }
}

/// `style` differs from `class` in two ways:
/// * Toggles always carry a value (the property value, not a boolean).
/// * Segments are joined as `"prop: val; "` rather than space-separated.
fn emit_style_attr(key: &str, bucket: &ClassStyleBucket) -> TokenStream {
    let key = Ident::new(key, Span::call_site());

    // Fast path: literal only.
    if bucket.toggles.is_empty() {
        if let Some(base) = &bucket.base {
            return quote! { #key: #base, };
        }
    }

    let push_toggles = bucket.toggles.iter().map(|(name, value)| {
        let value = value.as_ref().expect("style toggles always carry a value");
        quote! {
            {
                if !__s.is_empty() && !__s.ends_with(';') && !__s.ends_with(' ') {
                    __s.push(';');
                    __s.push(' ');
                }
                __s.push_str(#name);
                __s.push_str(": ");
                __s.push_str(&::std::string::ToString::to_string(&(#value)));
                __s.push(';');
            }
        }
    });
    let base = match &bucket.base {
        Some(b) => quote! { let mut __s = ::std::string::String::from(#b); },
        None => quote! { let mut __s = ::std::string::String::new(); },
    };
    quote! {
        #key: {
            #base
            #(#push_toggles)*
            __s
        },
    }
}

fn make_attr_ident(name: &str, span: Span) -> Ident {
    match syn::parse_str::<Ident>(name) {
        Ok(ident) => Ident::new(&ident.to_string(), span),
        Err(_) => Ident::new_raw(name, span),
    }
}

fn require_value<'a>(
    attr: &'a KeyedAttribute,
    errors: &mut Errors,
) -> Option<&'a AttributeValueExpr> {
    match &attr.possible_value {
        KeyedAttributeValue::Value(v) => Some(v),
        KeyedAttributeValue::None => {
            errors.push(
                attr.key
                    .span()
                    .error("this attribute requires a value (`name=value`)"),
            );
            None
        }
        KeyedAttributeValue::Binding(b) => {
            errors.push(
                b.span()
                    .error("function-binding attribute syntax is not supported"),
            );
            None
        }
    }
}

/// For `class:foo=cond` the RHS is the boolean predicate; for `class:foo`
/// (no value) the toggle is unconditional.
fn optional_condition(attr: &KeyedAttribute, errors: &mut Errors) -> Option<TokenStream> {
    match &attr.possible_value {
        KeyedAttributeValue::None => None,
        // `class:foo=cond` rhs is a boolean expression, never a string we'd
        // want to interpolate.
        KeyedAttributeValue::Value(v) => Some(render_value_verbatim(v)),
        KeyedAttributeValue::Binding(b) => {
            errors.push(
                b.span()
                    .error("function-binding attribute syntax is not supported"),
            );
            None
        }
    }
}

/// Render an attribute value, applying `{expr}` interpolation if the value is
/// a string literal containing brace placeholders.
fn render_value(value: &AttributeValueExpr, errors: &mut Errors) -> TokenStream {
    match &value.value {
        KVAttributeValue::Expr(expr) => {
            if let syn::Expr::Lit(syn::ExprLit {
                lit: syn::Lit::Str(lit),
                ..
            }) = expr
            {
                if let Some(interp) = fmt::parse_interpolated(lit, errors) {
                    // Dioxus rsx's attribute-value parser doesn't accept bare
                    // macro calls (`format!(…)`); wrap in braces to force the
                    // block-expression branch of its grammar.
                    let call = interp.into_format_call();
                    return quote! { { #call } };
                }
            }
            quote! { #expr }
        }
        KVAttributeValue::InvalidBraced(_) => quote! { /* invalid */ },
    }
}

/// Render an attribute value without applying any interpolation transform.
/// Used for attributes (like `key`) where Dioxus rsx requires a string literal
/// or a closure (events) on the right-hand side.
fn render_value_verbatim(value: &AttributeValueExpr) -> TokenStream {
    match &value.value {
        KVAttributeValue::Expr(expr) => quote! { #expr },
        KVAttributeValue::InvalidBraced(_) => quote! { /* invalid */ },
    }
}

fn render_punctuated_as_string(parts: &Punctuated<NodeNameFragment, Punct>) -> syn::LitStr {
    let mut s = String::new();
    for pair in parts.pairs() {
        match pair.value() {
            NodeNameFragment::Ident(i) => s.push_str(&i.to_string()),
            NodeNameFragment::Literal(l) => s.push_str(&l.to_string()),
            NodeNameFragment::Empty => {}
        }
        if let Some(p) = pair.punct() {
            s.push(p.as_char());
        }
    }
    syn::LitStr::new(&s, parts.span())
}

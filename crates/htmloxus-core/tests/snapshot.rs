//! Snapshot tests for the translator. We pretty-print the emitted rsx body
//! and compare against `insta` snapshots. This lets us iterate on the
//! translator without depending on Dioxus.

use htmloxus_core::translate_body;
use proc_macro2::TokenStream;

/// Pretty-print a token stream by wrapping it in a dummy `fn` so prettyplease
/// has a syntactic frame to render.
fn pretty(tokens: TokenStream) -> String {
    let wrapped: TokenStream = quote::quote! {
        fn __view() {
            ::dioxus::prelude::rsx! { #tokens }
        }
    };
    let file: syn::File = syn::parse2(wrapped).expect("translator emitted invalid Rust");
    prettyplease::unparse(&file)
}

fn translate(src: &str) -> String {
    pretty(translate_body(src.parse().expect("test input must tokenize")))
}

#[test]
fn empty_div() {
    insta::assert_snapshot!(translate("<div/>"));
}

#[test]
fn text_node() {
    insta::assert_snapshot!(translate(r#"<p>"hi"</p>"#));
}

#[test]
fn mixed_text_and_block() {
    insta::assert_snapshot!(translate(r#"<h1>"Count: " {count}</h1>"#));
}

#[test]
fn static_attribute() {
    insta::assert_snapshot!(translate(r#"<div class="container"/>"#));
}

#[test]
fn dynamic_attribute() {
    insta::assert_snapshot!(translate(r#"<input value=name/>"#));
}

#[test]
fn reserved_keyword_attribute() {
    insta::assert_snapshot!(translate(r#"<input type="text"/>"#));
}

#[test]
fn event_handler() {
    insta::assert_snapshot!(translate(
        r#"<button on:click=move |_| count += 1>"+"</button>"#
    ));
}

#[test]
fn component() {
    insta::assert_snapshot!(translate(r#"<Counter initial=10/>"#));
}

#[test]
fn web_component() {
    insta::assert_snapshot!(translate(r#"<my-tag value="x"/>"#));
}

#[test]
fn hyphenated_attribute() {
    insta::assert_snapshot!(translate(r#"<div data-id="42"/>"#));
}

#[test]
fn inner_html_rename() {
    insta::assert_snapshot!(translate(r#"<div inner_html=html/>"#));
}

#[test]
fn nested() {
    insta::assert_snapshot!(translate(
        r#"<div class="outer"><span>"hello "</span><b>{name}</b></div>"#
    ));
}

#[test]
fn fragment_splices() {
    insta::assert_snapshot!(translate(r#"<><h1>"a"</h1><h2>"b"</h2></>"#));
}

#[test]
fn self_closing_void_element() {
    insta::assert_snapshot!(translate(r#"<br/>"#));
}

#[test]
fn boolean_attribute() {
    insta::assert_snapshot!(translate(r#"<input disabled/>"#));
}

#[test]
fn class_literal_only() {
    insta::assert_snapshot!(translate(r#"<div class="card"/>"#));
}

#[test]
fn class_single_toggle_only() {
    insta::assert_snapshot!(translate(r#"<div class:active=active/>"#));
}

#[test]
fn class_unconditional_toggle() {
    insta::assert_snapshot!(translate(r#"<div class:done/>"#));
}

#[test]
fn class_literal_plus_multiple_toggles() {
    insta::assert_snapshot!(translate(
        r#"<li class="item" class:done=item.done class:hover=hovered/>"#
    ));
}

#[test]
fn style_literal_only() {
    insta::assert_snapshot!(translate(r#"<div style="color: red"/>"#));
}

#[test]
fn style_single_toggle() {
    insta::assert_snapshot!(translate(r#"<div style:color="red"/>"#));
}

#[test]
fn style_literal_plus_toggles() {
    insta::assert_snapshot!(translate(
        r#"<div style="margin: 0" style:color="red" style:font-size="14px"/>"#
    ));
}

#[test]
fn spread_attribute() {
    insta::assert_snapshot!(translate(r#"<Card {props}/>"#));
}

#[test]
fn spread_with_other_attrs() {
    insta::assert_snapshot!(translate(r#"<Card class="featured" {props}/>"#));
}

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

// --- Gap B: interpolation in text nodes -----------------------------------

#[test]
fn text_node_interpolation_ident() {
    insta::assert_snapshot!(translate(r#"<p>"hello {name}"</p>"#));
}

#[test]
fn text_node_interpolation_expr() {
    insta::assert_snapshot!(translate(r#"<p>"col {Coord::col_label(col)}"</p>"#));
}

#[test]
fn text_node_interpolation_arithmetic() {
    insta::assert_snapshot!(translate(r#"<p>"x={x * 2 + 1}"</p>"#));
}

#[test]
fn text_node_interpolation_with_format_spec() {
    insta::assert_snapshot!(translate(r#"<p>"pi={pi:.2}"</p>"#));
}

#[test]
fn text_node_escaped_braces() {
    insta::assert_snapshot!(translate(r#"<p>"a {{literal}} {x}"</p>"#));
}

#[test]
fn text_node_no_interp() {
    // Regression: plain literals must pass through byte-identically.
    insta::assert_snapshot!(translate(r#"<p>"plain"</p>"#));
}

#[test]
fn text_node_nested_braces() {
    insta::assert_snapshot!(translate(r#"<p>"{if x { 1 } else { 2 }}"</p>"#));
}

#[test]
fn text_node_string_in_expr() {
    insta::assert_snapshot!(translate(
        r#"<p>"{format!(\"hi {}\", name)}"</p>"#
    ));
}

#[test]
fn text_node_turbofish() {
    insta::assert_snapshot!(translate(r#"<p>"{xs.iter().sum::<i32>()}"</p>"#));
}

// --- Gap B: interpolation in attribute values -----------------------------

#[test]
fn attr_class_with_expr_interp() {
    insta::assert_snapshot!(translate(r#"<div class="text-[{color * 2}]"/>"#));
}

#[test]
fn attr_style_with_interp() {
    insta::assert_snapshot!(translate(r#"<div style="left: {x}px"/>"#));
}

#[test]
fn attr_key_pass_through() {
    // `key` must NOT be rewritten to `format!` — rsx requires a literal here.
    insta::assert_snapshot!(translate(r#"<div key="ch-{col}"/>"#));
}

#[test]
fn attr_no_interp() {
    // Regression: plain attribute literals unchanged.
    insta::assert_snapshot!(translate(r#"<div class="card-2"/>"#));
}

#[test]
fn attr_data_with_interp() {
    insta::assert_snapshot!(translate(r#"<div data-id="row-{i}"/>"#));
}

// --- Gap A: bare control flow as direct children --------------------------

#[test]
fn for_as_direct_child() {
    insta::assert_snapshot!(translate(
        r#"<ul> for x in 0..3 { <li>"item"</li> } </ul>"#
    ));
}

#[test]
fn for_at_top_level() {
    insta::assert_snapshot!(translate(r#"for x in xs { <li>"item"</li> }"#));
}

#[test]
fn nested_for() {
    insta::assert_snapshot!(translate(
        r#"<table> for r in 0..rows { <tr> for c in 0..cols { <td/> } </tr> } </table>"#
    ));
}

#[test]
fn if_then_else_children() {
    insta::assert_snapshot!(translate(
        r#"<div> if cond { <span>"yes"</span> } else { <span>"no"</span> } </div>"#
    ));
}

#[test]
fn if_only_no_else() {
    insta::assert_snapshot!(translate(r#"<div> if cond { <a/> } </div>"#));
}

#[test]
fn if_let_else_if_chain() {
    insta::assert_snapshot!(translate(
        r#"<div> if let Some(x) = opt { <a/> } else if other { <b/> } else { <c/> } </div>"#
    ));
}

#[test]
fn match_with_view_arms() {
    insta::assert_snapshot!(translate(
        r#"<div> match shape { Shape::Tri => view!{<tri/>}, Shape::Sq => view!{<sq/>}, } </div>"#
    ));
}

#[test]
fn text_before_for() {
    insta::assert_snapshot!(translate(
        r#"<div>"prefix " for x in xs { <i/> } </div>"#
    ));
}

#[test]
fn for_with_keyed_child() {
    // Exercises Gap B (interpolation) inside a Gap A (for) body — key bypass
    // means the interpolated literal stays as-is for rsx to handle.
    insta::assert_snapshot!(translate(
        r#"<ul> for col in 0..n { <li key="ch-{col}">"x"</li> } </ul>"#
    ));
}

#[test]
fn control_flow_inside_block_still_works() {
    // Regression: the legacy braced form must keep producing the same output.
    insta::assert_snapshot!(translate(
        r#"<div>{for x in xs { view!{<li/>} }}</div>"#
    ));
}

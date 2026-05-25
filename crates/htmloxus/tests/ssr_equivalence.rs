//! End-to-end tests that prove the `view!` macro produces output equivalent
//! to hand-written `rsx!`. For each case we render twice through `dioxus_ssr`
//! and assert the HTML matches byte-for-byte.

use dioxus::prelude::*;
use htmloxus::view;

fn render(app: fn() -> Element) -> String {
    let mut vdom = VirtualDom::new(app);
    vdom.rebuild_in_place();
    dioxus_ssr::render(&vdom)
}

#[test]
fn empty_div() {
    fn lhs() -> Element {
        view! { <div></div> }
    }
    fn rhs() -> Element {
        rsx! { div {} }
    }
    assert_eq!(render(lhs), render(rhs));
}

#[test]
fn nested_text() {
    fn lhs() -> Element {
        view! { <div class="outer"><span>"hello"</span></div> }
    }
    fn rhs() -> Element {
        rsx! { div { class: "outer", span { "hello" } } }
    }
    assert_eq!(render(lhs), render(rhs));
}

#[test]
fn void_self_closing() {
    fn lhs() -> Element {
        view! { <br/> }
    }
    fn rhs() -> Element {
        rsx! { br {} }
    }
    assert_eq!(render(lhs), render(rhs));
}

#[test]
fn dynamic_text() {
    fn lhs() -> Element {
        let name = "world";
        view! { <h1>"Hello, " {name}</h1> }
    }
    fn rhs() -> Element {
        let name = "world";
        rsx! { h1 { "Hello, " {name} } }
    }
    assert_eq!(render(lhs), render(rhs));
}

#[test]
fn reserved_keyword_attribute() {
    fn lhs() -> Element {
        view! { <input type="text" value="initial"/> }
    }
    fn rhs() -> Element {
        rsx! { input { r#type: "text", value: "initial" } }
    }
    assert_eq!(render(lhs), render(rhs));
}

#[test]
fn event_handler_attaches() {
    // We can't easily fire events in SSR, but we can prove the rsx compiles.
    fn lhs() -> Element {
        view! { <button on:click=move |_| { /* noop */ }>"click"</button> }
    }
    fn rhs() -> Element {
        rsx! { button { onclick: move |_| { /* noop */ }, "click" } }
    }
    assert_eq!(render(lhs), render(rhs));
}

#[test]
fn fragment_top_level() {
    fn lhs() -> Element {
        view! { <><h1>"a"</h1><h2>"b"</h2></> }
    }
    fn rhs() -> Element {
        rsx! { h1 { "a" } h2 { "b" } }
    }
    assert_eq!(render(lhs), render(rhs));
}

#[test]
fn hyphenated_attribute() {
    fn lhs() -> Element {
        view! { <div data-id="42"/> }
    }
    fn rhs() -> Element {
        rsx! { div { "data-id": "42" } }
    }
    assert_eq!(render(lhs), render(rhs));
}

#[test]
fn inner_html_renames() {
    fn lhs() -> Element {
        view! { <div inner_html="<b>raw</b>"/> }
    }
    fn rhs() -> Element {
        rsx! { div { dangerous_inner_html: "<b>raw</b>" } }
    }
    assert_eq!(render(lhs), render(rhs));
}

#[test]
fn class_literal_only_matches() {
    fn lhs() -> Element {
        view! { <div class="card"/> }
    }
    fn rhs() -> Element {
        rsx! { div { class: "card" } }
    }
    assert_eq!(render(lhs), render(rhs));
}

#[test]
fn class_single_toggle_true_matches() {
    fn lhs() -> Element {
        view! { <div class:active=true/> }
    }
    fn rhs() -> Element {
        rsx! { div { class: if true { "active" } else { "" } } }
    }
    assert_eq!(render(lhs), render(rhs));
}

#[test]
fn class_single_toggle_false_emits_empty() {
    // `class=""` is the literal output; we want both forms to agree.
    fn lhs() -> Element {
        view! { <div class:active=false/> }
    }
    fn rhs() -> Element {
        rsx! { div { class: if false { "active" } else { "" } } }
    }
    assert_eq!(render(lhs), render(rhs));
}

#[test]
fn class_literal_plus_toggle_concatenates() {
    let active = true;
    let html_lhs = {
        fn render_with(active: bool) -> String {
            let mut vdom = VirtualDom::new_with_props(App, AppProps { active });
            vdom.rebuild_in_place();
            dioxus_ssr::render(&vdom)
        }
        #[derive(Props, Clone, PartialEq)]
        struct AppProps {
            active: bool,
        }
        fn App(props: AppProps) -> Element {
            let AppProps { active } = props;
            view! { <li class="item" class:done=active/> }
        }
        render_with(active)
    };
    assert!(
        html_lhs.contains(r#"class="item done""#),
        "actual: {html_lhs}"
    );
}

#[test]
fn style_literal_only_matches() {
    fn lhs() -> Element {
        view! { <div style="color: red"/> }
    }
    fn rhs() -> Element {
        rsx! { div { style: "color: red" } }
    }
    assert_eq!(render(lhs), render(rhs));
}

#[test]
fn text_interpolation_renders() {
    fn lhs() -> Element {
        let name = "world";
        view! { <h1>"Hello, {name}!"</h1> }
    }
    fn rhs() -> Element {
        let name = "world";
        rsx! { h1 { {format!("Hello, {}!", name)} } }
    }
    assert_eq!(render(lhs), render(rhs));
}

#[test]
fn text_interpolation_with_expr_renders() {
    fn lhs() -> Element {
        let n = 3;
        view! { <p>"sum={n * 2 + 1}"</p> }
    }
    fn rhs() -> Element {
        let n = 3;
        rsx! { p { {format!("sum={}", n * 2 + 1)} } }
    }
    assert_eq!(render(lhs), render(rhs));
}

#[test]
fn attr_interpolation_renders() {
    fn lhs() -> Element {
        let color = 7;
        view! { <div class="text-[{color * 2}]"/> }
    }
    fn rhs() -> Element {
        let color = 7;
        rsx! { div { class: format!("text-[{}]", color * 2) } }
    }
    assert_eq!(render(lhs), render(rhs));
}

#[test]
fn for_as_direct_child_renders() {
    fn lhs() -> Element {
        view! { <ul> for _x in 0..3 { <li>"item"</li> } </ul> }
    }
    fn rhs() -> Element {
        rsx! { ul { for _x in 0..3 { li { "item" } } } }
    }
    assert_eq!(render(lhs), render(rhs));
}

#[test]
fn if_then_else_children_renders() {
    fn lhs_t() -> Element {
        let cond = true;
        view! { <div> if cond { <span>"yes"</span> } else { <span>"no"</span> } </div> }
    }
    fn rhs_t() -> Element {
        let cond = true;
        rsx! { div { if cond { span { "yes" } } else { span { "no" } } } }
    }
    assert_eq!(render(lhs_t), render(rhs_t));
}

#[test]
fn for_with_interpolated_key_renders() {
    fn lhs() -> Element {
        view! {
            <ul>
                for col in 0..3 { <li key="ch-{col}">"x"</li> }
            </ul>
        }
    }
    fn rhs() -> Element {
        rsx! { ul { for col in 0..3 { li { key: "ch-{col}", "x" } } } }
    }
    assert_eq!(render(lhs), render(rhs));
}

#[test]
fn nested_for_renders() {
    fn lhs() -> Element {
        view! {
            <table>
                for _r in 0..2 {
                    <tr> for _c in 0..3 { <td/> } </tr>
                }
            </table>
        }
    }
    fn rhs() -> Element {
        rsx! {
            table {
                for _r in 0..2 {
                    tr { for _c in 0..3 { td {} } }
                }
            }
        }
    }
    assert_eq!(render(lhs), render(rhs));
}

#[test]
fn match_with_view_arms_renders() {
    #[derive(Clone, Copy, PartialEq)]
    enum Shape {
        Tri,
        Sq,
    }
    #[derive(Props, Clone, PartialEq)]
    struct P {
        shape: Shape,
        f: fn(Shape) -> Element,
    }
    #[component]
    fn ShapeApp(props: P) -> Element {
        (props.f)(props.shape)
    }
    fn lhs(shape: Shape) -> Element {
        view! {
            <div>
                match shape {
                    Shape::Tri => view! { <span>"tri"</span> },
                    Shape::Sq => view! { <span>"sq"</span> },
                }
            </div>
        }
    }
    fn rhs(shape: Shape) -> Element {
        rsx! {
            div {
                match shape {
                    Shape::Tri => rsx! { span { "tri" } },
                    Shape::Sq => rsx! { span { "sq" } },
                }
            }
        }
    }
    fn render_with(shape: Shape, f: fn(Shape) -> Element) -> String {
        let mut vdom = VirtualDom::new_with_props(ShapeApp, P { shape, f });
        vdom.rebuild_in_place();
        dioxus_ssr::render(&vdom)
    }
    assert_eq!(render_with(Shape::Tri, lhs), render_with(Shape::Tri, rhs));
    assert_eq!(render_with(Shape::Sq, lhs), render_with(Shape::Sq, rhs));
}

#[test]
fn spread_attribute_on_component_matches() {
    #[derive(Props, Clone, PartialEq)]
    struct CardProps {
        title: String,
    }
    #[component]
    fn Card(props: CardProps) -> Element {
        let CardProps { title } = props;
        rsx! { div { "{title}" } }
    }
    fn lhs() -> Element {
        let props = CardProps {
            title: "via view".into(),
        };
        view! { <Card {props}/> }
    }
    fn rhs() -> Element {
        let props = CardProps {
            title: "via view".into(),
        };
        rsx! { Card { ..props } }
    }
    assert_eq!(render(lhs), render(rhs));
}

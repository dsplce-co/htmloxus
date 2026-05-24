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

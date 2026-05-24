# htmloxus

A Leptos-style `view!` macro for [Dioxus](https://dioxuslabs.com).

`htmloxus` lets you write Dioxus components in JSX/HTML-shaped syntax instead
of Dioxus's native `rsx!` brace syntax. Under the hood it is a thin
transpiler: `view!` parses your markup with [`rstml`](https://github.com/rs-tml/rstml)
(the same parser Leptos uses) and emits an equivalent
`::dioxus::prelude::rsx! { … }` invocation. Everything inside `{ … }` blocks
is passed through verbatim, so reactivity stays in Dioxus's normal model
(signals, hooks, etc.).

```rust
use dioxus::prelude::*;
use htmloxus::view;

#[component]
fn Counter(initial: i32) -> Element {
    let mut count = use_signal(|| initial);
    view! {
        <div class="counter">
            <h1>"Count: " {count.to_string()}</h1>
            <button on:click=move |_| count += 1>"+"</button>
            <button on:click=move |_| count -= 1>"-"</button>
        </div>
    }
}
```

## Status

v0.1: covers elements, attributes (static, dynamic, hyphenated, reserved
keyword names), event handlers (`on:event=…`), DOM properties (`prop:name=…`),
explicit attribute escape hatch (`attr:name=…`), `inner_html`, class/style
toggles (`class:foo=cond`, `style:prop=val`, including coalescing with literal
`class`/`style` attributes), components, web components (dashed names), spread
(`<Card {props}/>`), and fragments (`<>…</>`).

Deferred to v0.2: `node_ref`, `bind:value`, `<For>`/`<Show>` Leptos-compat
sugars, generic-component syntax `<Foo<T>/>`, tuple class form
`class=("name", cond)`.

## Translation reference

The macro is **purely syntactic** — it does not translate Leptos reactive
patterns. The expressions you put inside `{ … }` are forwarded unchanged into
`rsx!`, so write Dioxus signal code there.

### Elements and text

| `view!` (input) | `rsx!` (emitted) |
| --- | --- |
| `<div>…</div>` | `div { … }` |
| `<br/>` | `br {}` |
| `<MyComp/>` | `MyComp {}` |
| `<path::to::Comp/>` | `path::to::Comp {}` |
| `<x-tag/>` | `x-tag {}` (web component) |
| `"text"` | `"text"` |
| `{expr}` | `{expr}` |
| `<></>` (fragment) | children spliced as siblings |

### Attributes

| `view!` (input) | `rsx!` (emitted) |
| --- | --- |
| `class="foo"` | `class: "foo",` |
| `value=expr` | `value: expr,` |
| `type="text"` | `r#type: "text",` (raw ident for keywords) |
| `data-id="42"` | `"data-id": "42",` (string key for hyphenated names) |
| `disabled` | `disabled: true,` |
| `on:click=h` | `onclick: h,` |
| `prop:value=v` | `value: v,` (DOM property) |
| `attr:foo=v` | `foo: v,` (escape hatch, bypasses namespacing) |
| `inner_html=h` | `dangerous_inner_html: h,` |
| `{props}` | `..props,` (spread) |

### Class / style coalescing

Both `class` and `style` can be combined from a literal attribute and any
number of `class:foo=cond` / `style:prop=val` toggles. The macro coalesces
them into one emitted attribute and picks the simplest representation that
works:

| Input | Output |
| --- | --- |
| `<div class="card"/>` | `class: "card"` |
| `<div class:active=cond/>` | `class: if cond { "active" } else { "" }` |
| `<div class="item" class:done=d class:hover=h/>` | runtime `String` builder concatenating `"item"`, `"done"`, and `"hover"` based on the conditions |
| `<div style="margin: 0" style:color="red"/>` | runtime `String` builder concatenating `"margin: 0"` and `"color: red"` |

## Crate layout

* `htmloxus` — facade. Re-exports the `view!` macro. This is what users depend on.
* `htmloxus-macros` — proc-macro crate (`#[proc_macro] pub fn view`).
* `htmloxus-core` — pure-Rust translation engine. Used by `htmloxus-macros` and exercised directly by snapshot tests so we can iterate on the translator without going through `rsx!`.

## Testing

* `cargo test -p htmloxus-core` — snapshot tests over emitted token streams (24 cases).
* `cargo test -p htmloxus` — SSR equivalence tests asserting that `view!` and hand-written `rsx!` render byte-identical HTML through `dioxus-ssr` (15 cases), plus `trybuild` compile-fail tests for diagnostics.
* `cargo run -p counter-example` — end-to-end smoke test.

## Non-goals

* Translating Leptos reactivity. `move || signal.get()` is forwarded as-is; users porting Leptos code need to switch to Dioxus signals.
* Hosting a runtime adapter between Leptos and Dioxus reactive primitives.
* Replacing `rsx!`. `view!` is an optional alternative syntax, not a fork.

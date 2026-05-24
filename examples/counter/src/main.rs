//! Counter example for the `view!` macro, served via `dx serve --platform web`.

use dioxus::prelude::*;
use htmloxus::view;

#[component]
fn Counter(
    /// An initial value for the counter
    #[props(default)]
    initial: i32,
) -> Element {
    let mut count = use_signal(|| initial);

    view! {
        <div class="counters">
            <h1>"Count: " {count.to_string()}</h1>
            <h2 title={count}>siemkasz co tam</h2>
            <h3>lol</h3>
            <button on:click=move |_| count += 3>"+ hej"</button>
            <button on:click=move |_| count -= 1>"-"</button>
        </div>
    }
}

#[component]
fn App() -> Element {
    view! {
        <main>
            <Counter />
        </main>
    }
}

fn main() {
    dioxus::launch(App);
}

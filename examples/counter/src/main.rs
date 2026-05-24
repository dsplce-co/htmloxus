//! Counter example for the `view!` macro, served via `dx serve --platform web`.

use dioxus::prelude::*;
use htmloxus::view;

#[component]
fn Counter(initial: i32) -> Element {
    let mut count = use_signal(|| initial);

    view! {
        <div class="counters">
            <h1>"Count: " {count.to_string()}</h1>
            <h2>siemka  </h2>
            <button on:click=move |_| count += 5>"+ hej"</button>
            <button on:click=move |_| count -= 1>"-"</button>
        </div>
    }
}

#[component]
fn App() -> Element {
    view! {
        <main>
            <Counter initial=10/>
        </main>
    }
}

fn main() {
    dioxus::launch(App);
}

use dioxus::prelude::*;
use htmloxus::view;

fn main() {}

fn _app() -> Element {
    let r = ();
    view! {
        <input type="text" node_ref=r/>
    }
}

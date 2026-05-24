//! Leptos-style `view!` macro for Dioxus.
//!
//! `htmloxus` provides a single macro, [`view!`], that accepts JSX/HTML-shaped
//! syntax (as in the Leptos `view!` macro) and transpiles it into the
//! equivalent `dioxus::prelude::rsx! { … }` invocation. The macro is purely
//! syntactic: expressions inside `{ … }` blocks are passed through verbatim,
//! so users write Dioxus signal code (e.g. `use_signal`) inside their views.
//!
//! ```ignore
//! use dioxus::prelude::*;
//! use htmloxus::view;
//!
//! fn App() -> Element {
//!     let mut count = use_signal(|| 0);
//!     view! {
//!         <div class="container">
//!             <h1>"Count: " {count}</h1>
//!             <button on:click=move |_| count += 1>"+"</button>
//!         </div>
//!     }
//! }
//! ```

pub use htmloxus_macros::view;

//! Proc-macro entry point for the `htmloxus::view!` macro. All actual
//! translation logic lives in the `htmloxus-core` crate.

use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;

/// Leptos-style `view!` macro for Dioxus.
///
/// Accepts JSX/HTML-shaped tokens and emits a `::dioxus::prelude::rsx! { … }`
/// invocation. See the `htmloxus` crate for the full syntax reference.
#[proc_macro]
pub fn view(input: TokenStream) -> TokenStream {
    let input: TokenStream2 = input.into();
    htmloxus_core::expand(input).into()
}

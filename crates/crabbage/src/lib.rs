//! The crabbage web app: a Leptos shell rendered on the server and hydrated in the browser.

#![recursion_limit = "256"]

#[expect(
    unreachable_pub,
    clippy::same_name_method,
    reason = "the #[component] props builder adds pub methods to a private type, and a builder method named like the trait method"
)]
mod app;

#[expect(
    unreachable_pub,
    clippy::same_name_method,
    reason = "the component props builder adds pub methods"
)]
mod today_page;

pub use app::{App, shell};

#[cfg(feature = "ssr")]
mod access;

#[cfg(feature = "ssr")]
mod api;

#[expect(
    unreachable_pub,
    clippy::same_name_method,
    reason = "the #[component] props builder adds pub methods to a private type, and a builder method named like the trait method"
)]
mod admin;

mod background_form;

mod page_cache;

mod catalog;

mod notice;

#[expect(
    unreachable_pub,
    clippy::same_name_method,
    reason = "the #[component] props builder adds pub methods"
)]
mod navigation;

#[expect(
    unreachable_pub,
    clippy::same_name_method,
    reason = "the #[component] props builder adds pub methods to a private type"
)]
mod navigation_transition;

#[expect(
    unreachable_pub,
    clippy::same_name_method,
    reason = "the component props builder adds pub methods"
)]
mod page_title;

mod route;

#[expect(
    unreachable_pub,
    clippy::same_name_method,
    reason = "the #[component] props builder adds pub methods to a private type, and a builder method named like the trait method"
)]
mod recipes;

mod user;

#[expect(
    unreachable_pub,
    clippy::same_name_method,
    reason = "the #[component] props builder adds pub methods to a private type, and a builder method named like the trait method"
)]
mod shopping_page;

#[expect(
    unreachable_pub,
    clippy::same_name_method,
    reason = "the component props builder adds pub methods"
)]
mod plan_page;

#[cfg(feature = "ssr")]
mod config;

mod i18n;

#[cfg(feature = "ssr")]
pub use config::{Config, ConfigError};

pub use i18n::Language;

#[cfg(feature = "ssr")]
mod auth;

#[cfg(feature = "ssr")]
pub use auth::SessionUser;

#[cfg(feature = "ssr")]
mod favicon;

#[cfg(feature = "ssr")]
mod household;

#[cfg(feature = "ssr")]
mod images;

#[cfg(feature = "ssr")]
mod server;

#[cfg(feature = "ssr")]
mod healthcheck;

#[cfg(feature = "ssr")]
pub use server::router;

#[cfg(feature = "ssr")]
pub use healthcheck::healthcheck;

#[cfg(feature = "ssr")]
mod planner;
#[cfg(feature = "ssr")]
mod recipe_pick;
#[cfg(feature = "ssr")]
mod shopping;
#[cfg(feature = "ssr")]
mod state;

#[cfg(feature = "hydrate")]
use i18n::document_language;
#[cfg(feature = "hydrate")]
use leptos::prelude::provide_context;
#[cfg(feature = "hydrate")]
use wasm_bindgen::prelude::wasm_bindgen;

/// Hydrates the server-rendered page in the browser, in the language the server rendered it in.
#[cfg(feature = "hydrate")]
#[wasm_bindgen]
pub fn hydrate() {
    let language = document_language();
    leptos::mount::hydrate_body(move || {
        provide_context(language);
        App()
    });
    let _marked = leptos::prelude::document()
        .document_element()
        .map(|element| {
            element
                .set_attribute("data-crabbage-hydrated", "true")
                .is_ok()
        });
}

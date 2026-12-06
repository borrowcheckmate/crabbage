//! Page data kept in the browser between visits, so a page seen before shows at once while it
//! reloads, the way a client-side app keeps its data.

use std::fmt::Debug;
use std::future::Future;

use leptos::prelude::*;
use serde::Serialize;
use serde::de::DeserializeOwned;

/// A resource for the data of page `name`, keyed by `key`. In the browser a page seen before
/// resolves at once from the cache and reloads in the background, rendering again only when the
/// data changed. On the server it is a plain resource.
pub(crate) fn cached_resource<K, T, F, Fut>(
    name: &'static str,
    key: impl Fn() -> K + Send + Sync + 'static,
    fetch: F,
) -> Resource<T>
where
    K: Debug + Clone + PartialEq + Send + Sync + 'static,
    T: Clone + PartialEq + Serialize + DeserializeOwned + Send + Sync + 'static,
    F: Fn(K) -> Fut + Clone + Send + Sync + 'static,
    Fut: Future<Output = T> + Send + 'static,
{
    #[cfg(feature = "hydrate")]
    {
        let key = std::sync::Arc::new(key);
        let tracked = std::sync::Arc::clone(&key);
        let version = RwSignal::new(0_u32);
        let resource = Resource::new(
            move || (tracked(), version.get()),
            move |(key, _)| {
                let slot = slot(name, &key);
                let fetch = fetch.clone();
                async move {
                    match client::lookup::<T>(&slot) {
                        Some((value, fresh)) => {
                            if !fresh {
                                client::revalidate(slot, fetch(key), version);
                            }
                            value
                        }
                        None => fetch(key).await,
                    }
                }
            },
        );
        Effect::new(move |_| {
            if let Some(value) = resource.get() {
                client::store(&slot(name, &untrack(|| key())), value);
            }
        });
        resource
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _: &'static str = name;
        Resource::new(key, fetch)
    }
}

/// Fills the cache for page `name` under `key` unless it holds it already, so a later visit
/// shows at once.
#[cfg(feature = "hydrate")]
pub(crate) fn preload<K, T, Fut>(name: &'static str, key: K, fetch: impl FnOnce(K) -> Fut)
where
    K: Debug,
    T: Clone + PartialEq + 'static,
    Fut: Future<Output = T> + 'static,
{
    let slot = slot(name, &key);
    if client::lookup::<T>(&slot).is_none() {
        let pending = fetch(key);
        leptos::task::spawn_local(async move {
            client::store(&slot, pending.await);
        });
    }
}

/// The cache slot of page `name` under `key`.
#[cfg(feature = "hydrate")]
fn slot(name: &str, key: &impl Debug) -> String {
    format!("{name}:{key:?}")
}

/// Drops every cached page each time an action with this `version` is sent, for an action that
/// changes what pages show.
pub(crate) fn forget_on_dispatch(version: RwSignal<usize>) {
    Effect::new(move |_| {
        if version.get() > 0 {
            forget_all();
        }
    });
}

/// Drops every cached page, after a change that any of them may show.
#[cfg(feature = "hydrate")]
pub(crate) fn forget_all() {
    client::forget_all();
}

/// Without hydration nothing is cached.
#[cfg(not(feature = "hydrate"))]
pub(crate) const fn forget_all() {}

#[cfg(feature = "hydrate")]
mod client {
    use std::any::Any;
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::future::Future;
    use std::rc::Rc;

    use leptos::prelude::*;

    /// How long, in milliseconds, a reloaded page counts as fresh and is not reloaded again.
    const FRESH_MS: f64 = 2_000.0;

    struct Entry {
        stored_at: f64,
        value: Rc<dyn Any>,
    }

    thread_local! {
        static PAGES: RefCell<HashMap<String, Entry>> = RefCell::new(HashMap::new());
    }

    pub(super) fn lookup<T: Clone + 'static>(slot: &str) -> Option<(T, bool)> {
        PAGES.with_borrow(|pages| {
            let entry = pages.get(slot)?;
            let value = entry.value.downcast_ref::<T>()?.clone();
            Some((value, js_sys::Date::now() - entry.stored_at < FRESH_MS))
        })
    }

    /// Stores `value` under `slot` and says whether it differs from what was there.
    pub(super) fn store<T: PartialEq + 'static>(slot: &str, value: T) -> bool {
        PAGES.with_borrow_mut(|pages| {
            let changed = pages
                .get(slot)
                .and_then(|entry| entry.value.downcast_ref::<T>())
                .is_none_or(|old| *old != value);
            pages.insert(
                slot.to_owned(),
                Entry {
                    stored_at: js_sys::Date::now(),
                    value: Rc::new(value),
                },
            );
            changed
        })
    }

    pub(super) fn revalidate<T: PartialEq + 'static>(
        slot: String,
        pending: impl Future<Output = T> + 'static,
        version: RwSignal<u32>,
    ) {
        leptos::task::spawn_local(async move {
            if store(&slot, pending.await) {
                let _rendered = version.try_update(|number| *number += 1);
            }
        });
    }

    pub(super) fn forget_all() {
        PAGES.with_borrow_mut(HashMap::clear);
    }
}

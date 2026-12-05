use std::error::Error;
use std::sync::{Arc, OnceLock};

use axum::Router;
use axum::extract::Request;
use axum::http::{HeaderValue, header};
use axum::middleware::{Next, from_fn, from_fn_with_state};
use axum::response::Response;
use axum::routing::get;
use leptos::config::LeptosOptions;
use leptos::prelude::provide_context;
use leptos_axum::{AxumRouteListing, LeptosRoutes, generate_route_list};
use sqlx::sqlite::SqlitePool;
use tokio::sync::OnceCell;
use tower_http::compression::CompressionLayer;

use crate::admin::mealie::routes as mealie_routes;
use crate::api;
use crate::app::{App, shell};
use crate::auth;
use crate::config::Config;
use crate::favicon;
use crate::household;
use crate::images;
use crate::planner::routes as planner_routes;
use crate::recipes::{PhotoDrafts, import_photo_routes, photo_routes, rating_routes};
use crate::shopping::routes as shopping_routes;
use crate::state::AppState;

/// The page routes, generated once per process.
///
/// Generating them suppresses resource loading process-wide, so a page rendered at the same time
/// waits forever (leptos-rs/leptos#4773). Every router shares the first list instead.
fn route_list() -> Vec<AxumRouteListing> {
    static ROUTES: OnceLock<Vec<AxumRouteListing>> = OnceLock::new();
    ROUTES.get_or_init(|| generate_route_list(App)).clone()
}

/// Builds the router for the app.
///
/// It serves the health check, sign-in, the icon, the rendered pages and the site files. Every
/// route except the health check, sign-in, the icon and the site files needs a session. The
/// `OpenID` Connect provider is not contacted here; sign-in discovers it on first use.
///
/// # Errors
///
/// Returns an error if the HTTP client for the provider cannot be built.
pub fn router(
    options: LeptosOptions,
    config: &Config,
    pool: SqlitePool,
) -> Result<Router, Box<dyn Error>> {
    let http = auth::http_client()?;
    let routes = route_list();
    let asset_cache = asset_cache_control(options.hash_files);
    let state = AppState {
        options: options.clone(),
        pool,
        http: http.into(),
        config: Arc::new(config.clone()),
        oidc: Arc::new(OnceCell::new()),
        admin_group: config.admin_group.clone(),
        household_group_prefix: config.household_group_prefix.clone(),
        language: config.language,
        photo_drafts: Arc::new(PhotoDrafts::default()),
        shopping: crate::shopping::ShoppingHub::default(),
        mealie_migration: Arc::default(),
    };
    let language = state.language;
    let context_pool = state.pool.clone();
    let context_data_dir = config.data_dir.clone();
    let context_config = Arc::clone(&state.config);
    let context_drafts = Arc::clone(&state.photo_drafts);
    let context_migration = Arc::clone(&state.mealie_migration);
    Ok(Router::<AppState>::new()
        .route("/healthz", get(|| async { "ok" }))
        .merge(auth::routes())
        .merge(favicon::routes())
        .merge(household::routes())
        .merge(api::routes())
        .merge(images::routes())
        .merge(photo_routes())
        .merge(import_photo_routes())
        .merge(rating_routes())
        .merge(shopping_routes())
        .merge(planner_routes())
        .merge(mealie_routes())
        .leptos_routes_with_context(
            &state,
            routes,
            move || {
                provide_context(context_pool.clone());
                provide_context(language);
                provide_context(context_data_dir.clone());
                provide_context(Arc::clone(&context_config));
                provide_context(Arc::clone(&context_drafts));
                provide_context(Arc::clone(&context_migration));
            },
            move || shell(options.clone()),
        )
        .fallback(leptos_axum::file_and_error_handler_with_context::<
            AppState,
            _,
        >(move || provide_context(language), shell))
        .layer(from_fn_with_state(state.clone(), auth::require_session))
        .layer(from_fn(move |request: Request, next: Next| {
            cache_assets(request, next, asset_cache.clone())
        }))
        .layer(CompressionLayer::new())
        .with_state(state))
}

/// How long browsers keep the stylesheet and app bundle. Hashed names change with every build, so
/// those files never change and are kept for a year; fixed names must be revalidated on every load.
const fn asset_cache_control(hash_files: bool) -> HeaderValue {
    if hash_files {
        HeaderValue::from_static("public, max-age=31536000, immutable")
    } else {
        HeaderValue::from_static("no-cache")
    }
}

/// Sets `cache` as the cache policy of the stylesheet and app bundle served under `/pkg/`. The
/// JavaScript snippets under `/pkg/snippets/` keep their names across builds, so they are always
/// revalidated, or an update would pair a new bundle with an old snippet.
async fn cache_assets(request: Request, next: Next, cache: HeaderValue) -> Response {
    let path = request.uri().path();
    let policy = if path.starts_with("/pkg/snippets/") {
        Some(HeaderValue::from_static("no-cache"))
    } else {
        path.starts_with("/pkg/").then_some(cache)
    };
    let mut response = next.run(request).await;
    if let Some(policy) = policy
        && response.status().is_success()
    {
        response.headers_mut().insert(header::CACHE_CONTROL, policy);
    }
    response
}

use axum::Router;
use axum::http::header;
use axum::response::IntoResponse;
use axum::routing::get;

use crate::state::AppState;

/// The address of the app's icon. It needs no session, so the sign-in pages show it too.
pub(crate) const FAVICON_PATH: &str = "/favicon.svg";

/// The address of the web app manifest, which lets phones install the app. Browsers fetch it
/// without cookies, so it needs no session.
pub(crate) const MANIFEST_PATH: &str = "/manifest.webmanifest";

/// The prefix of the home screen icons, served without a session.
pub(crate) const ICONS_PREFIX: &str = "/icons/";

const FAVICON: &str = include_str!("../assets/favicon.svg");
const MANIFEST: &str = include_str!("../assets/manifest.webmanifest");
const ICON_192: &[u8] = include_bytes!("../assets/icon-192.png");
const ICON_512: &[u8] = include_bytes!("../assets/icon-512.png");
const APPLE_TOUCH_ICON: &[u8] = include_bytes!("../assets/apple-touch-icon.png");
const CACHE_FOR_A_DAY: &str = "public, max-age=86400";

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route(
            FAVICON_PATH,
            get(|| async { served("image/svg+xml", FAVICON) }),
        )
        .route(
            MANIFEST_PATH,
            get(|| async { served("application/manifest+json", MANIFEST) }),
        )
        .route(
            "/icons/icon-192.png",
            get(|| async { served("image/png", ICON_192) }),
        )
        .route(
            "/icons/icon-512.png",
            get(|| async { served("image/png", ICON_512) }),
        )
        .route(
            "/icons/apple-touch-icon.png",
            get(|| async { served("image/png", APPLE_TOUCH_ICON) }),
        )
}

fn served(content_type: &'static str, body: impl IntoResponse + 'static) -> impl IntoResponse {
    (
        [
            (header::CONTENT_TYPE, content_type),
            (header::CACHE_CONTROL, CACHE_FOR_A_DAY),
        ],
        body,
    )
}

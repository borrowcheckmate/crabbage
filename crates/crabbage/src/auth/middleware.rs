use axum::extract::{Request, State};
use axum::http::Method;
use axum::http::uri::PathAndQuery;
use axum::middleware::Next;
use axum::response::{IntoResponse, Redirect, Response};
use crabbage_store::sessions;

use super::cookie::SESSION;
use super::{AuthError, SessionUser, return_to, session};
use crate::state::AppState;

pub(crate) async fn require_session(
    State(state): State<AppState>,
    mut request: Request,
    next: Next,
) -> Response {
    if is_public(request.uri().path()) {
        return next.run(request).await;
    }
    let Some(token) = SESSION.value(request.headers()) else {
        return to_login(&request);
    };
    match sessions::find_user(&state.pool, &token, session::now()).await {
        Ok(Some(user_id)) => {
            request.extensions_mut().insert(SessionUser(user_id));
            next.run(request).await
        }
        Ok(None) => to_login(&request),
        Err(error) => AuthError::from(error).into_response(),
    }
}

/// The redirect to sign-in. A page the browser navigates to is remembered, so sign-in returns to
/// it; requests made by the page itself are not.
fn to_login(request: &Request) -> Response {
    let navigates = request.method() == Method::GET
        && request
            .headers()
            .get("sec-fetch-mode")
            .is_some_and(|mode| mode == "navigate");
    let page = request
        .uri()
        .path_and_query()
        .map(PathAndQuery::as_str)
        .filter(|page| navigates && *page != "/" && return_to::is_local(page));
    let location = page.map_or_else(
        || "/auth/login".to_owned(),
        |page| format!("/auth/login?next={}", return_to::encode(page)),
    );
    Redirect::to(&location).into_response()
}

fn is_public(path: &str) -> bool {
    path == "/healthz"
        || path == crate::favicon::FAVICON_PATH
        || path == crate::favicon::MANIFEST_PATH
        || path.starts_with(crate::favicon::ICONS_PREFIX)
        || path.starts_with("/auth/")
        || path.starts_with("/pkg/")
}

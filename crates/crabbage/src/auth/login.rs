use axum::extract::{Query, State};
use axum::http::header::SET_COOKIE;
use axum::response::{AppendHeaders, IntoResponse, Redirect};
use crabbage_store::login_attempts;
use serde::Deserialize;

use super::AuthError;
use super::cookie::{LOGIN, RETURN};
use super::return_to;
use super::session;
use crate::state::AppState;

#[derive(Deserialize)]
pub(super) struct LoginQuery {
    next: Option<String>,
}

pub(super) async fn login(
    State(state): State<AppState>,
    Query(query): Query<LoginQuery>,
) -> Result<impl IntoResponse, AuthError> {
    let (url, state_value, attempt) = state.oidc().await?.authorization();
    login_attempts::create(&state.pool, &state_value, &attempt, session::now()).await?;
    let return_cookie = query
        .next
        .filter(|next| return_to::is_local(next))
        .map_or_else(
            || RETURN.clear(),
            |next| RETURN.set(&return_to::encode(&next)),
        );
    Ok((
        AppendHeaders([
            (SET_COOKIE, LOGIN.set(&state_value)),
            (SET_COOKIE, return_cookie),
        ]),
        Redirect::to(url.as_str()),
    ))
}

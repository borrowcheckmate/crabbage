//! Sign-in returns to the page the browser asked for before it had a session.

use axum::body::Body;
use axum::http::header::LOCATION;
use axum::http::{Request, StatusCode};

use crate::common::{Harness, LOGIN_COOKIE, authorization_params, cookie_pair, header, set_cookie};

const RETURN_COOKIE: &str = "crabbage_return";

async fn navigate(harness: &Harness, path: &str) -> String {
    let request = Request::builder()
        .uri(path)
        .header("sec-fetch-mode", "navigate")
        .body(Body::empty())
        .expect("request builds");
    let response = harness.send(request).await;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    header(&response, LOCATION).expect("redirect has a location")
}

async fn sign_in_from(harness: &Harness, login_path: &str) -> (String, Option<String>) {
    let login = harness.get(login_path, None).await;
    let (state, nonce) = authorization_params(&login);
    let mut cookies = cookie_pair(&login, LOGIN_COOKIE).expect("login sets the login cookie");
    let returning = set_cookie(&login, RETURN_COOKIE);
    if let Some(pair) =
        cookie_pair(&login, RETURN_COOKIE).filter(|pair| pair.len() > RETURN_COOKIE.len() + 1)
    {
        cookies = format!("{cookies}; {pair}");
    }
    harness.issuer.expect_nonce(&nonce);
    let callback = harness
        .get_with_cookies(&format!("/auth/callback?code=code&state={state}"), &cookies)
        .await;
    assert_eq!(callback.status(), StatusCode::SEE_OTHER);
    let cleared =
        set_cookie(&callback, RETURN_COOKIE).expect("the callback clears the return cookie");
    assert!(cleared.contains("Max-Age=0"), "{cleared}");
    (
        header(&callback, LOCATION).expect("callback redirects"),
        returning,
    )
}

#[tokio::test]
async fn sign_in_returns_to_the_page_the_browser_opened() {
    let harness = Harness::start("auth-return").await;
    let login = navigate(&harness, "/recipes/5?servings=2").await;
    assert_eq!(login, "/auth/login?next=%2Frecipes%2F5%3Fservings%3D2");

    let (destination, returning) = sign_in_from(&harness, &login).await;
    let returning = returning.expect("login remembers the page");
    assert!(
        returning.contains("HttpOnly") && returning.contains("Path=/auth/"),
        "{returning}"
    );
    assert_eq!(destination, "/recipes/5?servings=2");
}

#[tokio::test]
async fn requests_made_by_the_page_and_the_home_page_are_not_remembered() {
    let harness = Harness::start("auth-return-fetch").await;
    let fetched = harness.get("/recipes/5", None).await;
    assert_eq!(header(&fetched, LOCATION).as_deref(), Some("/auth/login"));
    assert_eq!(navigate(&harness, "/").await, "/auth/login");
}

#[tokio::test]
async fn sign_in_never_returns_to_another_site() {
    let harness = Harness::start("auth-return-foreign").await;
    for next in [
        "%2F%2Fevil.example%2F",
        "https%3A%2F%2Fevil.example%2F",
        "%2Fauth%2Flogin",
    ] {
        let (destination, returning) =
            sign_in_from(&harness, &format!("/auth/login?next={next}")).await;
        assert!(
            returning.is_some_and(|cookie| cookie.contains("Max-Age=0")),
            "{next}"
        );
        assert_eq!(destination, "/", "{next}");
    }
}

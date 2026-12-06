//! The provider is discovered on first use, so the app serves while it is unreachable.

use axum::Router;
use axum::body::Body;
use axum::http::header::{ACCEPT_ENCODING, CACHE_CONTROL, CONTENT_ENCODING, LOCATION};
use axum::http::{Request, Response, StatusCode};
use leptos::config::LeptosOptions;
use tower::ServiceExt;

use crate::common::{FakeIssuer, TempDir, config, header};

async fn get(router: &Router, path: &str) -> Response<Body> {
    router
        .clone()
        .oneshot(
            Request::builder()
                .uri(path)
                .body(Body::empty())
                .expect("request builds"),
        )
        .await
        .expect("router is infallible")
}

fn free_loopback_address() -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("port is free");
    listener.local_addr().expect("address is known").to_string()
}

#[tokio::test]
async fn sign_in_is_unavailable_until_the_provider_is_reachable() {
    let address = free_loopback_address();
    let dir = TempDir::new("server-lazy-discovery");
    let pool = crabbage_store::open(dir.path())
        .await
        .expect("database opens");
    let config = config(&format!("http://{address}"), dir.path(), None, &[]);
    let options = LeptosOptions::builder().output_name("crabbage").build();
    let router = crabbage::router(options, &config, pool).expect("router builds");

    assert_eq!(get(&router, "/healthz").await.status(), StatusCode::OK);
    assert_eq!(
        get(&router, "/auth/login").await.status(),
        StatusCode::SERVICE_UNAVAILABLE
    );

    let _issuer = FakeIssuer::start_on(&address).await;
    let response = get(&router, "/auth/login").await;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    assert!(header(&response, LOCATION).is_some_and(|location| location.contains(&address)));
}

async fn site_router(name: &str, hash_files: bool) -> (TempDir, Router) {
    let dir = TempDir::new(name);
    let site = dir.path().join("site");
    std::fs::create_dir_all(site.join("pkg")).expect("site directory is created");
    std::fs::write(site.join("pkg/crabbage.css"), "p.a,p.b ".repeat(200))
        .expect("stylesheet is written");
    std::fs::create_dir_all(site.join("pkg/snippets/crabbage-0")).expect("snippets directory");
    std::fs::write(
        site.join("pkg/snippets/crabbage-0/inline0.js"),
        "export {};",
    )
    .expect("snippet is written");
    let pool = crabbage_store::open(dir.path())
        .await
        .expect("database opens");
    let config = config("http://127.0.0.1:9", dir.path(), None, &[]);
    let options = LeptosOptions::builder()
        .output_name("crabbage")
        .site_root(site.to_string_lossy().into_owned())
        .hash_files(hash_files)
        .build();
    let router = crabbage::router(options, &config, pool).expect("router builds");
    (dir, router)
}

#[tokio::test]
async fn app_assets_with_fixed_names_are_revalidated_on_every_load() {
    let (_dir, router) = site_router("server-asset-cache", false).await;

    let stylesheet = get(&router, "/pkg/crabbage.css").await;
    assert_eq!(stylesheet.status(), StatusCode::OK);
    assert_eq!(
        header(&stylesheet, CACHE_CONTROL).as_deref(),
        Some("no-cache")
    );
    assert!(header(&get(&router, "/healthz").await, CACHE_CONTROL).is_none());
    let missing = get(&router, "/pkg/missing.css").await;
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    assert!(header(&missing, CACHE_CONTROL).is_none());
}

#[tokio::test]
async fn hashed_app_assets_are_kept_for_a_year() {
    let (_dir, router) = site_router("server-asset-cache-hashed", true).await;

    let stylesheet = get(&router, "/pkg/crabbage.css").await;
    assert_eq!(
        header(&stylesheet, CACHE_CONTROL).as_deref(),
        Some("public, max-age=31536000, immutable")
    );
}

#[tokio::test]
async fn snippets_keep_their_names_so_they_are_revalidated_even_with_hashed_assets() {
    let (_dir, router) = site_router("server-asset-cache-snippets", true).await;

    let snippet = get(&router, "/pkg/snippets/crabbage-0/inline0.js").await;
    assert_eq!(snippet.status(), StatusCode::OK);
    assert_eq!(header(&snippet, CACHE_CONTROL).as_deref(), Some("no-cache"));
}

#[tokio::test]
async fn responses_are_compressed_when_the_browser_accepts_it() {
    let (_dir, router) = site_router("server-compression", true).await;
    let request = |encoding: &str| {
        Request::builder()
            .uri("/pkg/crabbage.css")
            .header(ACCEPT_ENCODING, encoding)
            .body(Body::empty())
            .expect("request builds")
    };

    let brotli = router
        .clone()
        .oneshot(request("br, gzip"))
        .await
        .expect("router is infallible");
    assert_eq!(header(&brotli, CONTENT_ENCODING).as_deref(), Some("br"));
    let gzip = router
        .clone()
        .oneshot(request("gzip"))
        .await
        .expect("router is infallible");
    assert_eq!(header(&gzip, CONTENT_ENCODING).as_deref(), Some("gzip"));
    let plain = get(&router, "/pkg/crabbage.css").await;
    assert!(header(&plain, CONTENT_ENCODING).is_none());
}

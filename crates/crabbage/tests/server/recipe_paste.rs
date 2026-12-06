//! Pasting an ingredient list: a signed-in member gets one row per line, and the endpoint refuses
//! anyone signed out.

use axum::http::StatusCode;
use serde_json::Value;

use crate::common::{Harness, sign_in_as};
use crate::recipes::call;

#[tokio::test]
async fn a_member_gets_one_ingredient_row_per_pasted_line() {
    let harness = Harness::start("recipe-paste").await;
    let member = sign_in_as(&harness, "member", &[]).await;

    let (status, body) = call(
        &harness,
        &member,
        "parse_ingredient_lines",
        &[("text", "- 200 g flour\n\n2 eggs\n")],
    )
    .await;

    assert_eq!(status, StatusCode::OK, "{body}");
    let rows: Vec<Value> = serde_json::from_str(&body).expect("a list of rows");
    let read: Vec<(&str, &str, &str)> = rows
        .iter()
        .map(|row| {
            (
                row["amount"].as_str().unwrap_or_default(),
                row["unit"].as_str().unwrap_or_default(),
                row["ingredient"].as_str().unwrap_or_default(),
            )
        })
        .collect();
    assert_eq!(read, [("200", "g", "flour"), ("2", "", "eggs")]);
}

#[tokio::test]
async fn pasting_needs_a_signed_in_member() {
    let harness = Harness::start("recipe-paste-signed-out").await;

    let (status, body) = call(
        &harness,
        "not-a-session",
        "parse_ingredient_lines",
        &[("text", "2 eggs")],
    )
    .await;

    assert_ne!(status, StatusCode::OK, "{body}");
}

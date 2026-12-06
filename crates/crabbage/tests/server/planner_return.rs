use axum::http::StatusCode;
use axum::http::header::LOCATION;

use crate::common::{Harness, header, sign_in_as};
use crate::recipes::create;

#[tokio::test]
async fn changing_a_day_returns_to_that_day_of_its_week() {
    let harness = Harness::start("crabbage-planner-return").await;
    let token = sign_in_as(
        &harness,
        "planner-return",
        &["crabbage-household-planner-return"],
    )
    .await;
    create(&harness, &token, "Return recipe").await;
    for (path, form) in [
        ("/plan/2024-02-28/recipe", "recipe=Return+recipe"),
        ("/plan/2024-02-28/servings", "servings=3"),
        ("/plan/2024-02-28/reroll", ""),
    ] {
        let response = harness.post_form(path, Some(&token), form).await;
        assert_eq!(response.status(), StatusCode::SEE_OTHER, "{path}");
        assert_eq!(
            header(&response, LOCATION).as_deref(),
            Some("/plan?week=2024-02-26&day=2024-02-28"),
            "{path}"
        );
    }
}

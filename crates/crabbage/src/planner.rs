use axum::Router;
use axum::extract::{Extension, Form, Path, State};
use axum::http::StatusCode;
use axum::response::Redirect;
use axum::routing::post;
use std::collections::HashMap;

use crabbage_domain::allergens::Allergen;
use crabbage_domain::dates::{format_iso_date, parse_iso_date};
use crabbage_domain::meal_types::MealType;
use crabbage_domain::planner::{Candidate, DayPlan, HistoryEntry, PlanningDay};
use crabbage_domain::warnings::Warning;
use crabbage_store::planner::{self, Avoid, PlanEntry, PlannerSettings};
use crabbage_store::shopping;
use serde::Deserialize;

use crate::SessionUser;
use crate::access::internal_error;
use crate::i18n::Messages;
use crate::recipe_pick::{Pick, pick};
use crate::state::AppState;

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/plan/generate", post(generate))
        .route("/plan/shopping", post(add_week))
        .route("/plan/{date}/reroll", post(reroll))
        .route("/plan/{date}/recipe", post(recipe))
        .route("/plan/{date}/servings", post(servings))
        .route("/plan/settings", post(settings))
}

#[derive(Deserialize)]
struct WeekForm {
    week: String,
}

#[derive(Deserialize)]
struct RecipeForm {
    recipe: String,
}

#[derive(Deserialize)]
struct ServingsForm {
    servings: String,
}

#[derive(Deserialize)]
struct SettingsForm {
    lookback_weeks: String,
    servings: String,
    monday: String,
    tuesday: String,
    wednesday: String,
    thursday: String,
    friday: String,
    saturday: String,
    sunday: String,
    #[serde(flatten)]
    checked: HashMap<String, String>,
}

async fn household(state: &AppState, user: &SessionUser) -> Result<i64, StatusCode> {
    crabbage_store::households::active_household(&state.pool, user.0)
        .await
        .map_err(internal_error)?
        .ok_or(StatusCode::NOT_FOUND)
}

async fn avoided(state: &AppState, household: i64) -> Result<Vec<i64>, StatusCode> {
    let avoid = planner::avoid(&state.pool, household)
        .await
        .map_err(internal_error)?;
    planner::conflicting_recipes(&state.pool, &avoid)
        .await
        .map_err(internal_error)
}

fn week_start(value: &str) -> Result<i64, StatusCode> {
    let day = parse_iso_date(value).ok_or(StatusCode::BAD_REQUEST)?;
    Ok(day - (day + 3).rem_euclid(7))
}

fn redirect_week(value: &str) -> Result<Redirect, StatusCode> {
    let start = week_start(value)?;
    let date = format_iso_date(start).ok_or(StatusCode::BAD_REQUEST)?;
    Ok(Redirect::to(&format!("/plan?week={date}")))
}

fn redirect_day(value: &str) -> Result<Redirect, StatusCode> {
    let day = parse_iso_date(value).ok_or(StatusCode::BAD_REQUEST)?;
    let week = format_iso_date(week_start(value)?).ok_or(StatusCode::BAD_REQUEST)?;
    let day = format_iso_date(day).ok_or(StatusCode::BAD_REQUEST)?;
    Ok(Redirect::to(&format!("/plan?week={week}&day={day}")))
}

async fn generate(
    State(state): State<AppState>,
    Extension(user): Extension<SessionUser>,
    Form(form): Form<WeekForm>,
) -> Result<Redirect, StatusCode> {
    fill_week(&state, &user, &form.week).await?;
    state.shopping.publish(household(&state, &user).await?);
    redirect_week(&form.week)
}

async fn add_week(
    State(state): State<AppState>,
    Extension(user): Extension<SessionUser>,
    Form(form): Form<WeekForm>,
) -> Result<Redirect, StatusCode> {
    let start = week_start(&form.week)?;
    let home = household(&state, &user).await?;
    let from = date(start)?;
    let to = date(start + 6)?;
    shopping::add_plan(&state.pool, home, &from, &to)
        .await
        .map_err(internal_error)?;
    state.shopping.publish(home);
    redirect_week(&form.week)
}

async fn fill_week(state: &AppState, user: &SessionUser, week: &str) -> Result<(), StatusCode> {
    let start = week_start(week)?;
    let household = household(state, user).await?;
    let settings = planner::settings(&state.pool, household)
        .await
        .map_err(internal_error)?;
    let existing = planner::entries(&state.pool, household, &date(start)?, &date(start + 6)?)
        .await
        .map_err(internal_error)?;
    let days = planned_days(start, &existing, &settings);
    let history_days = settings.lookback_weeks.saturating_mul(7);
    let history_start = start.saturating_sub(history_days);
    let history = planner::history(
        &state.pool,
        household,
        &date(start - 1)?,
        &date(history_start)?,
    )
    .await
    .map_err(internal_error)?;
    let history = history
        .into_iter()
        .filter_map(|(recipe_id, day)| {
            parse_iso_date(&day).map(|day| HistoryEntry { recipe_id, day })
        })
        .collect::<Vec<_>>();
    let avoided = avoided(state, household).await?;
    let candidates = candidates(state, &settings, &avoided).await?;
    let mut rng = fastrand::Rng::new();
    let picks = crabbage_domain::planner::plan(
        &days,
        &candidates,
        &history,
        u32::try_from(settings.lookback_weeks).unwrap_or(u32::MAX),
        &mut rng,
    );
    for (day, recipe_id) in days.iter().zip(picks) {
        if recipe_id.is_none() && matches!(day.plan, DayPlan::Category(_)) {
            continue;
        }
        planner::set_entry(
            &state.pool,
            household,
            &PlanEntry {
                date: date(day.day)?,
                recipe_id,
                servings: settings.servings,
            },
        )
        .await
        .map_err(internal_error)?;
    }
    Ok(())
}

async fn candidates(
    state: &AppState,
    settings: &PlannerSettings,
    avoided: &[i64],
) -> Result<Vec<Candidate>, StatusCode> {
    Ok(planner::recipes_in_categories(
        &state.pool,
        &settings
            .weekdays
            .iter()
            .flatten()
            .copied()
            .collect::<Vec<_>>(),
        &settings.meal_types,
    )
    .await
    .map_err(internal_error)?
    .into_iter()
    .filter(|(_, recipe_id)| !avoided.contains(recipe_id))
    .map(|(category_id, recipe_id)| Candidate {
        category_id,
        recipe_id,
    })
    .collect())
}

fn planned_days(
    start: i64,
    existing: &[PlanEntry],
    settings: &PlannerSettings,
) -> Vec<PlanningDay> {
    (0_i64..7)
        .filter(|offset| {
            !existing
                .iter()
                .any(|entry| entry.date == date(start + offset).unwrap_or_default())
        })
        .filter_map(|offset| {
            settings
                .weekdays
                .get(weekday(start + offset))
                .map(|category| (offset, category))
        })
        .map(|(offset, category)| PlanningDay {
            day: start + offset,
            plan: category.map_or(DayPlan::Rest, DayPlan::Category),
        })
        .collect()
}

async fn reroll(
    State(state): State<AppState>,
    Extension(user): Extension<SessionUser>,
    Path(day): Path<String>,
) -> Result<Redirect, StatusCode> {
    let day_number = parse_iso_date(&day).ok_or(StatusCode::BAD_REQUEST)?;
    let household = household(&state, &user).await?;
    let settings = planner::settings(&state.pool, household)
        .await
        .map_err(internal_error)?;
    let category = settings
        .weekdays
        .get(weekday(day_number))
        .copied()
        .flatten();
    let existing = planner::entries(&state.pool, household, &day, &day)
        .await
        .map_err(internal_error)?;
    let current = existing.first().and_then(|entry| entry.recipe_id);
    let avoided = avoided(&state, household).await?;
    let mut choices: Vec<_> = reroll_candidates(&state, category, &settings.meal_types)
        .await?
        .into_iter()
        .filter(|id| Some(*id) != current && !avoided.contains(id))
        .collect();
    if choices.is_empty() {
        choices = existing
            .first()
            .and_then(|entry| entry.recipe_id)
            .into_iter()
            .collect();
    }
    if choices.is_empty() {
        return Err(StatusCode::NOT_FOUND);
    }
    let mut rng = fastrand::Rng::new();
    let id = choices
        .get(rng.usize(..choices.len()))
        .copied()
        .ok_or(StatusCode::NOT_FOUND)?;
    planner::set_entry(
        &state.pool,
        household,
        &PlanEntry {
            date: day.clone(),
            recipe_id: Some(id),
            servings: existing
                .first()
                .map_or(settings.servings, |entry| entry.servings),
        },
    )
    .await
    .map_err(internal_error)?;
    state.shopping.publish(household);
    redirect_day(&day)
}

async fn reroll_candidates(
    state: &AppState,
    category: Option<i64>,
    meal_types: &[MealType],
) -> Result<Vec<i64>, StatusCode> {
    let ids = match category {
        Some(category) => planner::recipes_in_categories(&state.pool, &[category], meal_types)
            .await
            .map(|pairs| pairs.into_iter().map(|(_, id)| id).collect()),
        None => planner::recipe_ids(&state.pool, meal_types).await,
    };
    ids.map_err(internal_error)
}

async fn recipe(
    State(state): State<AppState>,
    Extension(user): Extension<SessionUser>,
    Path(day): Path<String>,
    Form(form): Form<RecipeForm>,
) -> Result<Redirect, StatusCode> {
    parse_iso_date(&day).ok_or(StatusCode::BAD_REQUEST)?;
    let household = household(&state, &user).await?;
    let recipes = planner::recipe_titles(&state.pool, &[])
        .await
        .map_err(internal_error)?;
    let rest_label = Messages::for_language(state.config.language).get("plan.rest");
    let recipe_id = match pick(&form.recipe, rest_label, &recipes) {
        Some(Pick::Rest) => None,
        Some(Pick::Recipe(id)) => Some(id),
        None => return Err(StatusCode::BAD_REQUEST),
    };
    let settings = planner::settings(&state.pool, household)
        .await
        .map_err(internal_error)?;
    let current = planner::entries(&state.pool, household, &day, &day)
        .await
        .map_err(internal_error)?;
    planner::set_entry(
        &state.pool,
        household,
        &PlanEntry {
            date: day.clone(),
            recipe_id,
            servings: current
                .first()
                .map_or(settings.servings, |entry| entry.servings),
        },
    )
    .await
    .map_err(internal_error)?;
    state.shopping.publish(household);
    redirect_day(&day)
}

async fn servings(
    State(state): State<AppState>,
    Extension(user): Extension<SessionUser>,
    Path(day): Path<String>,
    Form(form): Form<ServingsForm>,
) -> Result<Redirect, StatusCode> {
    parse_iso_date(&day).ok_or(StatusCode::BAD_REQUEST)?;
    let count = form
        .servings
        .parse::<i64>()
        .map_err(|_error| StatusCode::BAD_REQUEST)?;
    if !(1..=99).contains(&count) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let household = household(&state, &user).await?;
    let mut entries = planner::entries(&state.pool, household, &day, &day)
        .await
        .map_err(internal_error)?;
    let mut entry = entries.pop().ok_or(StatusCode::NOT_FOUND)?;
    entry.servings = count;
    planner::set_entry(&state.pool, household, &entry)
        .await
        .map_err(internal_error)?;
    state.shopping.publish(household);
    redirect_day(&day)
}

async fn settings(
    State(state): State<AppState>,
    Extension(user): Extension<SessionUser>,
    Form(form): Form<SettingsForm>,
) -> Result<Redirect, StatusCode> {
    let lookback_weeks = form
        .lookback_weeks
        .parse::<i64>()
        .map_err(|_error| StatusCode::BAD_REQUEST)?;
    let servings = form
        .servings
        .parse::<i64>()
        .map_err(|_error| StatusCode::BAD_REQUEST)?;
    if !(0..=52).contains(&lookback_weeks) || !(1..=99).contains(&servings) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let weekdays = [
        form.monday,
        form.tuesday,
        form.wednesday,
        form.thursday,
        form.friday,
        form.saturday,
        form.sunday,
    ]
    .map(|value| {
        if value == "rest" {
            Ok(None)
        } else {
            value
                .parse::<i64>()
                .map(Some)
                .map_err(|_error| StatusCode::BAD_REQUEST)
        }
    })
    .into_iter()
    .collect::<Result<Vec<_>, _>>()?;
    let weekdays: [Option<i64>; 7] = weekdays
        .try_into()
        .map_err(|_values| StatusCode::BAD_REQUEST)?;
    let category_exists = planner::categories_exist(&state.pool, &weekdays)
        .await
        .map_err(internal_error)?;
    if !category_exists {
        return Err(StatusCode::BAD_REQUEST);
    }
    let household = household(&state, &user).await?;
    planner::save_settings(
        &state.pool,
        household,
        &PlannerSettings {
            lookback_weeks,
            servings,
            weekdays,
            meal_types: checked_meal_types(&form.checked),
        },
    )
    .await
    .map_err(internal_error)?;
    planner::save_avoid(&state.pool, household, &checked_avoid(&form.checked))
        .await
        .map_err(internal_error)?;
    Ok(Redirect::to("/plan"))
}

fn checked_meal_types(fields: &HashMap<String, String>) -> Vec<MealType> {
    MealType::ALL
        .into_iter()
        .filter(|meal| fields.contains_key(&format!("meal_{}", meal.code())))
        .collect()
}

fn checked_avoid(fields: &HashMap<String, String>) -> Avoid {
    let checked = |code: &str| fields.contains_key(&format!("avoid_{code}"));
    Avoid {
        allergens: Allergen::ALL
            .into_iter()
            .filter(|allergen| checked(allergen.code()))
            .collect(),
        warnings: Warning::ALL
            .into_iter()
            .filter(|warning| checked(warning.code()))
            .collect(),
    }
}

fn date(day: i64) -> Result<String, StatusCode> {
    format_iso_date(day).ok_or(StatusCode::BAD_REQUEST)
}
fn weekday(day: i64) -> usize {
    usize::try_from((day + 3).rem_euclid(7)).unwrap_or(0)
}

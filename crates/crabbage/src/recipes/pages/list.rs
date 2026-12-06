//! The recipe list: a search box, a row of filters, then a card per recipe that passes them and the
//! button for a new one.

use leptos::prelude::*;

use std::time::Duration;

use leptos::leptos_dom::helpers::TimeoutHandle;
use leptos_router::NavigateOptions;
use leptos_router::components::Form;
use leptos_router::hooks::{use_navigate, use_query_map};

use crabbage_domain::meal_types::MealType;
use leptos_router::params::ParamsMap;

use crate::catalog::CategoryRow;
use crate::i18n::{t, t_with};
use crate::navigation_transition::NavigationTransition;
use crate::notice::{error_notice, message};
use crate::page_cache::cached_resource;
use crate::recipes::categories::list_recipe_categories;
use crate::recipes::list::list_recipes;
use crate::recipes::meal_types::meal_key;
use crate::recipes::rating_text::rating_text;
use crate::recipes::types::RecipeSummaryRow;

type RecipeListResult = Result<(Vec<CategoryRow>, Vec<RecipeSummaryRow>), ServerFnError>;
type RecipeListData = (Filters, RecipeListResult);

/// The recipe list. Every signed-in user sees every recipe, narrowed by the `category`,
/// `favourites` and `q` values in the address.
#[component]
pub(crate) fn RecipesPage() -> impl IntoView {
    let query = use_query_map();
    let data = cached_resource("recipes", move || query.with(Filters::from_query), load);
    view! {
        <header class="recipe-list-heading">
            <h1>{t("recipes.heading")}</h1>
            <div class="row"><a class="button" href="/recipes/new">{t("recipes.new")}</a>
            <a class="button secondary" href="/recipes/import">{t("recipes.import")}</a></div>
        </header>
        <div class="recipe-list-content">
            {search_form(query)}
        </div>
        <NavigationTransition fallback=|| ()>
            {move || {
                Suspend::new(async move { recipe_list(data.await) })
            }}
        </NavigationTransition>
    }
}

/// The filters the address names: a category, a meal type code, the favourites alone and a search
/// text.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
struct Filters {
    category: Option<i64>,
    meal: Option<String>,
    favourites: bool,
    safe: bool,
    search: String,
}

impl Filters {
    /// The filters in `map`; an unknown meal type is no meal filter.
    fn from_query(map: &ParamsMap) -> Self {
        Self {
            category: map.get("category").and_then(|id| id.parse().ok()),
            meal: map
                .get("meal")
                .and_then(|code| MealType::from_code(&code))
                .map(|meal| meal.code().to_owned()),
            favourites: map.get("favourites").as_deref() == Some("1"),
            safe: map.get("safe").as_deref() == Some("1"),
            search: map.get("q").unwrap_or_default().trim().to_owned(),
        }
    }

    /// The address of the list with these filters.
    fn href(&self) -> String {
        let mut parts = Vec::new();
        if let Some(id) = self.category {
            parts.push(format!("category={id}"));
        }
        if let Some(meal) = &self.meal {
            parts.push(format!("meal={meal}"));
        }
        if self.favourites {
            parts.push("favourites=1".to_owned());
        }
        if self.safe {
            parts.push("safe=1".to_owned());
        }
        if !self.search.is_empty() {
            parts.push(format!("q={}", encode(&self.search)));
        }
        if parts.is_empty() {
            "/recipes".to_owned()
        } else {
            format!("/recipes?{}", parts.join("&"))
        }
    }
}

fn recipe_list((filters, result): RecipeListData) -> AnyView {
    match result {
        Ok((categories, rows)) => {
            let empty = empty_text(&filters);
            view! {
                <div class="recipe-list-content">
                {filter_links(categories, &filters)}
                {if rows.is_empty() {
                    view! { <p class="recipe-empty">{empty}</p> }.into_any()
                } else {
                    view! { <div class="recipe-grid">{rows.into_iter().enumerate().map(|(index, row)| recipe_card(row, &filters, index == 0)).collect_view()}</div> }.into_any()
                }}
                </div>
            }
            .into_any()
        }
        Err(error) => error_notice(&message(&error)),
    }
}

async fn load(filters: Filters) -> RecipeListData {
    let result = load_rows(&filters).await;
    (filters, result)
}

async fn load_rows(filters: &Filters) -> RecipeListResult {
    Ok((
        list_recipe_categories().await?,
        list_recipes(
            filters.category,
            filters.meal.clone(),
            filters.favourites,
            filters.safe,
            Some(filters.search.clone()),
        )
        .await?,
    ))
}

/// The message for a list without rows: it names the search, otherwise it explains the filter.
fn empty_text(filters: &Filters) -> String {
    if !filters.search.is_empty() {
        t_with("recipes.empty_search", &[("q", &filters.search)])
    } else if filters.favourites {
        t("recipes.empty_favourites").to_owned()
    } else if filters.category.is_some() || filters.meal.is_some() || filters.safe {
        t("recipes.empty_category").to_owned()
    } else {
        t("recipes.empty").to_owned()
    }
}

/// The search form: a search box for `q`, and hidden fields that keep the category, meal type and
/// favourites filters when the search is submitted. Typing updates the list after a short pause,
/// replacing the address instead of adding a history entry per key.
fn search_form(query: Memo<ParamsMap>) -> impl IntoView {
    let filters = move || query.with(Filters::from_query);
    let input = NodeRef::<leptos::html::Input>::new();
    let pending = StoredValue::new(None::<TimeoutHandle>);
    let navigate = use_navigate();
    Effect::new(move |_| {
        let search = filters().search;
        if let Some(element) = input.get()
            && pending.get_value().is_none()
            && element.value().trim() != search
        {
            element.set_value(&search);
        }
    });
    let on_input = move |event| {
        if let Some(handle) = pending.get_value() {
            handle.clear();
        }
        let href = Filters {
            search: event_target_value(&event).trim().to_owned(),
            ..query.with_untracked(Filters::from_query)
        }
        .href();
        let navigate = navigate.clone();
        let options = NavigateOptions {
            replace: true,
            scroll: false,
            ..NavigateOptions::default()
        };
        let search = move || {
            pending.set_value(None);
            navigate(&href, options);
        };
        pending.set_value(set_timeout_with_handle(search, SEARCH_PAUSE).ok());
    };
    view! {
        <Form attr:class="recipe-search-form" method="get" action="/recipes" attr:role="search">
            {move || filters().category.map(|id| view! { <input type="hidden" name="category" value=id/> })}
            {move || filters().meal.map(|meal| view! { <input type="hidden" name="meal" value=meal/> })}
            {move || filters().favourites.then(|| view! { <input type="hidden" name="favourites" value="1"/> })}
            {move || filters().safe.then(|| view! { <input type="hidden" name="safe" value="1"/> })}
            <label class="recipe-search-label"><span class="recipe-search-icon" aria-hidden="true"><svg viewBox="0 0 24 24"><circle cx="11" cy="11" r="7"/><path d="m20 20-4-4"/></svg></span><input node_ref=input type="search" name="q" aria-label=t("recipes.search.label") placeholder=t("recipes.search.placeholder") value=query.with_untracked(Filters::from_query).search on:input=on_input/></label>
        </Form>
    }
}

/// How long typing must pause before the list follows the search box.
const SEARCH_PAUSE: Duration = Duration::from_millis(250);

/// The filter links under a visible label: All, the favourites toggle, then one per category. The active ones are marked
/// for assistive tech. Every link keeps the search text; All clears the other two filters and the
/// others keep the filter they do not change.
fn filter_links(categories: Vec<CategoryRow>, filters: &Filters) -> impl IntoView {
    let unfiltered = filters.category.is_none()
        && filters.meal.is_none()
        && !filters.favourites
        && !filters.safe;
    let all = Filters {
        category: None,
        meal: None,
        favourites: false,
        safe: false,
        ..filters.clone()
    }
    .href();
    let safe_toggle = Filters {
        safe: !filters.safe,
        ..filters.clone()
    }
    .href();
    let toggle = Filters {
        favourites: !filters.favourites,
        ..filters.clone()
    }
    .href();
    view! {
        <div class="recipe-filters">
        <span class="filters-label" id="recipe-filter-categories">{t("recipes.categories.label")}</span>
        <nav class="row filters" aria-labelledby="recipe-filter-categories">
            <a href=all aria-current=unfiltered.then_some("page")>{t("recipes.category.all")}</a>
            <a href=toggle aria-current=filters.favourites.then_some("page")>{t("recipes.filter.favourites")}</a>
            <a href=safe_toggle aria-current=filters.safe.then_some("page")>{t("recipes.filter.safe")}</a>
            {categories
                .into_iter()
                .map(|category| {
                    let current = (filters.category == Some(category.id)).then_some("page");
                    let href = Filters {
                        category: Some(category.id),
                        ..filters.clone()
                    }
                    .href();
                    view! { <a href=href aria-current=current>{category.name}</a> }
                })
                .collect_view()}
        </nav>
        {meal_links(filters)}
        </div>
    }
}

/// One link per meal type. The active one is marked and leads back to the list without a meal
/// filter; the others keep every other filter.
fn meal_links(filters: &Filters) -> impl IntoView + use<> {
    view! {
        <span class="filters-label" id="recipe-filter-meals">{t("recipes.meal_types.label")}</span>
        <nav class="row filters" aria-labelledby="recipe-filter-meals">
            {MealType::ALL
                .into_iter()
                .map(|meal| {
                    let active = filters.meal.as_deref() == Some(meal.code());
                    let href = Filters {
                        meal: (!active).then(|| meal.code().to_owned()),
                        ..filters.clone()
                    }
                    .href();
                    view! { <a href=href aria-current=active.then_some("page")>{t(meal_key(meal))}</a> }
                })
                .collect_view()}
        </nav>
    }
}

/// The text of a query value: letters, digits and `-_.~` as they are, every other byte as `%XX`.
fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                char::from(byte).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

fn encode_hex(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len().saturating_mul(2));
    for byte in text.bytes() {
        for digit in [byte >> 4, byte & 0x0f] {
            if let Some(character) = char::from_digit(u32::from(digit), 16) {
                encoded.push(character);
            }
        }
    }
    encoded
}

fn recipe_card(row: RecipeSummaryRow, filters: &Filters, first: bool) -> impl IntoView {
    let id = row.id;
    let href = format!("/recipes/{}", row.id);
    let href = if filters.category.is_some()
        || filters.favourites
        || filters.safe
        || !filters.search.is_empty()
    {
        format!("{href}?return={}", encode_hex(&filters.href()))
    } else {
        href
    };
    let servings_key = if row.servings == 1 {
        "recipe.servings.one"
    } else {
        "recipe.servings.many"
    };
    let servings = t_with(servings_key, &[("count", &row.servings.to_string())]);
    let has_image = row.image.is_some();
    let loading = if first { "eager" } else { "lazy" };
    let image = row
        .image
        .map(|name| view! { <img src=format!("/images/{name}") alt="" loading=loading/> });
    let favourite = row.favourite.then(
        || view! { <span class="recipe-card-favourite">{t("recipe.favourite.badge")}</span> },
    );
    let avoided = row
        .avoided
        .then(|| view! { <span class="recipe-card-avoided">{t("recipes.avoided")}</span> });
    let rating = (row.rating_count > 0).then(|| rating_text(row.average, row.rating_count));
    view! {
        <section class="recipe-card" on:pointerenter=move |_| preload_recipe(id) on:touchstart=move |_| preload_recipe(id)>
            <a class="recipe-card-photo" href=href.clone() aria-label=row.title.clone()>
                {image}
                {(!has_image).then(|| view! { <span class="recipe-photo-fallback" aria-hidden="true"></span> })}
            </a>
            <div class="recipe-card-copy">
                <div class="recipe-card-meta">{favourite}{avoided}</div>
                <h2><a href=href>{row.title}</a></h2>
                <p>{servings}</p>
                {rating.map(|text| view! { <p class="recipe-card-rating">{text}</p> })}
            </div>
        </section>
    }
}

/// Starts loading recipe `id` when a pointer or finger reaches its card, so opening it shows at
/// once.
#[cfg(feature = "hydrate")]
fn preload_recipe(id: i64) {
    crate::page_cache::preload("recipe", Some(id), crate::recipes::read::load_recipe);
}

/// Without hydration links load their page.
#[cfg(not(feature = "hydrate"))]
const fn preload_recipe(_id: i64) {}

/// Loads the unfiltered recipe list into the page cache, so opening it shows at once.
#[cfg(feature = "hydrate")]
pub(crate) fn preload() {
    crate::page_cache::preload("recipes", Filters::default(), load);
}

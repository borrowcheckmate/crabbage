//! The rating of a recipe and the controls for the signed-in user: five star buttons, filled up to
//! their own rating and that one pressed, and a button to add the recipe to their favourites or
//! remove it. The buttons are plain forms that post to the rating and favourite routes; after
//! hydration they post in the background and the section changes in place.

use leptos::prelude::*;

use crate::background_form::submit_in_background;
use crate::i18n::{t, t_with};
use crate::recipes::rating_text::rating_text;

/// The rating section of recipe `id`, with its average and count, the signed-in user's own rating
/// and whether the recipe is their favourite.
pub(crate) fn rating_section(
    id: i64,
    average: Option<f64>,
    rating_count: i64,
    mine: Option<i64>,
    favourite: bool,
) -> AnyView {
    let rating_href = format!("/recipes/{id}/rating");
    let favourite_href = format!("/recipes/{id}/favourite");
    let own = RwSignal::new(mine);
    let favourite = RwSignal::new(favourite);
    let summary = move || {
        let (average, count) = match own.get() {
            Some(stars) if own.get() != mine => with_own_rating(average, rating_count, mine, stars),
            _ => (average, rating_count),
        };
        rating_text(average, count)
    };
    let stars = (1..=5_i64)
        .map(|value| {
            let label = t_with("recipe.rating.choose", &[("stars", &value.to_string())]);
            view! {
                <button name="stars" value=value.to_string() aria-label=label aria-pressed=move || (own.get() == Some(value)).to_string() on:click=move |_| own.set(Some(value))>
                    {move || if own.get().is_some_and(|stars| value <= stars) { t("recipe.rating.star") } else { t("recipe.rating.star_empty") }}
                </button>
            }
        })
        .collect_view();
    view! {
        <section class="card">
            <p aria-live="polite">{summary}</p>
            <form class="row rating" method="post" action=rating_href aria-label=t("recipe.rating.yours") on:submit=move |event| { submit_in_background(&event); }>
                {stars}
            </form>
            <form method="post" action=favourite_href on:submit=move |event| if submit_in_background(&event) { favourite.update(|on| *on = !*on); }>
                <input type="hidden" name="on" value=move || (!favourite.get()).to_string()/>
                <button class="secondary">{move || if favourite.get() { t("recipe.favourite.remove") } else { t("recipe.favourite.add") }}</button>
            </form>
        </section>
    }
    .into_any()
}

/// The average and count once the user's rating is `stars`, from the `average` and `count` the
/// page loaded with their earlier rating `before` in it.
fn with_own_rating(
    average: Option<f64>,
    count: i64,
    before: Option<i64>,
    stars: i64,
) -> (Option<f64>, i64) {
    let others = count - i64::from(before.is_some());
    let total = average
        .unwrap_or_default()
        .mul_add(float(count), -float(before.unwrap_or_default()));
    let count = others + 1;
    (Some((total + float(stars)) / float(count)), count)
}

/// A small count or star value as a float.
fn float(value: i64) -> f64 {
    i32::try_from(value).map_or(0.0, f64::from)
}

#[cfg(test)]
mod tests {
    use super::with_own_rating;

    #[test]
    fn a_first_rating_joins_the_others() {
        assert_eq!(with_own_rating(None, 0, None, 4), (Some(4.0), 1));
        assert_eq!(with_own_rating(Some(5.0), 1, None, 3), (Some(4.0), 2));
    }

    #[test]
    fn a_changed_rating_replaces_the_earlier_one() {
        assert_eq!(with_own_rating(Some(4.5), 2, Some(4), 2), (Some(3.5), 2));
        assert_eq!(with_own_rating(Some(3.0), 1, Some(3), 5), (Some(5.0), 1));
    }
}

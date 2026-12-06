//! The names of the known ingredients, for the ingredient field of a recipe. Any signed-in user may
//! read them; only admins change them.

#![cfg_attr(
    not(feature = "ssr"),
    expect(
        clippy::unused_async_trait_impl,
        reason = "the client build replaces each server function body with a stub that does not await"
    )
)]

use leptos::prelude::ServerFnError;
use leptos::server;

/// The names of every ingredient, ordered by name.
#[server(prefix = "/api", endpoint = "ingredient_names")]
pub(crate) async fn ingredient_names() -> Result<Vec<String>, ServerFnError> {
    use crabbage_store::catalog::ingredients::list;
    let (pool, _user) = crate::access::signed_in().await?;
    let rows = list(&pool)
        .await
        .map_err(|error| crate::access::store_failure(&error))?;
    Ok(rows.into_iter().map(|ingredient| ingredient.name).collect())
}

/// The most characters a pasted ingredient list may hold.
#[cfg(feature = "ssr")]
const MAX_PASTED_CHARS: usize = 20_000;

/// The most lines read from a pasted ingredient list.
#[cfg(feature = "ssr")]
const MAX_PASTED_LINES: usize = 200;

/// The ingredient lines in `text`, one per line, read like the lines of an imported recipe: the
/// amount, the unit, the name and the note. Blank lines and list bullets are left out. Any
/// signed-in user may use it; nothing is stored.
#[server(prefix = "/api", endpoint = "parse_ingredient_lines")]
pub(crate) async fn parse_ingredient_lines(
    text: String,
) -> Result<Vec<crate::recipes::types::LineDraft>, ServerFnError> {
    let _signed_in = crate::access::signed_in().await?;
    if text.chars().count() > MAX_PASTED_CHARS {
        return Err(ServerFnError::new(crate::i18n::t("recipe.paste.too_long")));
    }
    Ok(line_drafts(&text))
}

#[cfg(feature = "ssr")]
fn line_drafts(text: &str) -> Vec<crate::recipes::types::LineDraft> {
    use crabbage_import::lines::parse_line;
    text.lines()
        .map(|line| line.trim().trim_start_matches(['-', '*', '•', '·']).trim())
        .filter(|line| !line.is_empty())
        .take(MAX_PASTED_LINES)
        .map(|line| {
            let parsed = parse_line(line);
            crate::recipes::types::LineDraft {
                amount: parsed
                    .amount
                    .map(|amount| amount.to_string())
                    .unwrap_or_default(),
                unit: parsed
                    .unit
                    .map(|unit| unit.symbol().to_owned())
                    .unwrap_or_default(),
                ingredient: parsed.name,
                note: parsed.note.unwrap_or_default(),
                ..crate::recipes::types::LineDraft::default()
            }
        })
        .collect()
}

#[cfg(all(test, feature = "ssr"))]
mod tests {
    use super::line_drafts;

    #[test]
    fn each_line_becomes_an_ingredient_row_without_bullets_or_blank_lines() {
        let rows = line_drafts("- 200 g flour\n\n• 2 eggs\n1 onion, finely chopped\n");
        assert_eq!(rows.len(), 3);
        assert_eq!(
            (
                rows[0].amount.as_str(),
                rows[0].unit.as_str(),
                rows[0].ingredient.as_str()
            ),
            ("200", "g", "flour")
        );
        assert_eq!(
            (rows[1].amount.as_str(), rows[1].ingredient.as_str()),
            ("2", "eggs")
        );
        assert_eq!(
            (
                rows[2].amount.as_str(),
                rows[2].ingredient.as_str(),
                rows[2].note.as_str()
            ),
            ("1", "onion", "finely chopped")
        );
    }

    #[test]
    fn a_long_list_stops_at_the_line_limit() {
        let text = "1 egg\n".repeat(super::MAX_PASTED_LINES + 5);
        assert_eq!(line_drafts(&text).len(), super::MAX_PASTED_LINES);
    }
}

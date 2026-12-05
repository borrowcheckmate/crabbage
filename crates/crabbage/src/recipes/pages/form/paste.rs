//! A box on the recipe form for pasting a whole ingredient list: each line becomes an ingredient
//! row, its amount, unit and note read the way an imported recipe's lines are.

use leptos::prelude::*;

use super::draft::Draft;
use crate::i18n::t;
use crate::recipes::ingredients::ParseIngredientLines;

/// The paste box of the ingredient section of `draft`. The rows it reads are added after the rows
/// already there, and the box empties.
#[component]
pub(super) fn PasteIngredients(draft: Draft) -> AnyView {
    let text = RwSignal::new(String::new());
    let parse = ServerAction::<ParseIngredientLines>::new();
    Effect::new(move |_| {
        if let Some(Ok(lines)) = parse.value().get() {
            for line in lines {
                draft.add_line(line);
            }
            text.set(String::new());
        }
    });
    let failure = move || {
        parse
            .value()
            .get()
            .and_then(Result::err)
            .map(|error| view! { <p class="error" role="alert">{error.to_string()}</p> })
    };
    view! {
        <details class="paste-ingredients">
            <summary>{t("recipe.paste.open")}</summary>
            <label>
                {t("recipe.paste.label")}
                <textarea rows="6" placeholder=t("recipe.paste.placeholder") prop:value=move || text.get() on:input=move |event| text.set(event_target_value(&event))></textarea>
            </label>
            {failure}
            <button type="button" class="secondary" disabled=move || parse.pending().get() || text.with(|text| text.trim().is_empty()) on:click=move |_| { parse.dispatch(ParseIngredientLines { text: text.get_untracked() }); }>
                {t("recipe.paste.add")}
            </button>
        </details>
    }
    .into_any()
}

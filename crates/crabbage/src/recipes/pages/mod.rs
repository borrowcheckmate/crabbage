//! The recipe pages: the list, one recipe, and the form for new and changed recipes.

mod detail;
mod editor_list;
mod form;
mod import;
mod list;
mod photo_card;
mod rating_section;
mod stepper;

pub(crate) use detail::RecipePage;
pub(crate) use form::{RecipeEditPage, RecipeNewPage};
pub(crate) use import::RecipeImportPage;
pub(crate) use list::RecipesPage;
#[cfg(feature = "hydrate")]
pub(crate) use list::preload as preload_list;

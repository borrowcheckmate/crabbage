//! The form for new and changed recipes: the signals behind it, its fields and its two pages.

mod draft;
mod fields;
mod page;
mod paste;

pub(super) use draft::{Draft, LineSignals, StepSignals};
pub(crate) use fields::CategoryBoxes;
pub(super) use fields::unit_select;
pub(crate) use page::{RecipeEditPage, RecipeNewPage};

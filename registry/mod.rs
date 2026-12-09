//! The component registry: one file per component. Used as-is through `ramen::ui`,
//! or copied into a project by `ramen add` to be edited there. `ramen.css` holds
//! the matching styles.
#![allow(dead_code, unused_imports)]

pub mod alert;
pub mod badge;
pub mod button;
pub mod card;
pub mod dialog;
pub mod field;
pub mod input;

pub use alert::Alert;
pub use badge::Badge;
pub use button::Button;
pub use card::Card;
pub use dialog::Dialog;
pub use field::Field;
pub use input::Input;

pub const CSS: &str = include_str!("ramen.css");

//! Library and game-detail view models.

mod game_details;
mod library;

pub use game_details::{GameAction, available_game_actions, command_for_action, primary_action};
#[cfg(feature = "desktop-gui")]
pub(crate) use library::LibraryView;

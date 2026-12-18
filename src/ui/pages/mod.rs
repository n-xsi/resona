//! Pages shown in the main area, one module each.

mod artist;
mod collection;
mod home;
mod library;
mod local;
mod queue;
mod search;

pub(crate) use artist::{ArtistView, art_tint, section_head};
pub(crate) use home::CONNECT_INFO;
pub(crate) use local::*;
pub(crate) use queue::reorder;

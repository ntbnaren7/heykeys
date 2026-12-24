//! The HeyKeys window: what it knows, what it does, and how it is drawn. Nothing here depends on the system.

mod draw;
pub mod font;
pub mod paint;
mod view;

pub use draw::{Role, logo};
pub use view::{Act, Do, Press, View};

/// How long a typing test of this kind takes.
pub fn seconds(length: usize) -> u32 {
    view::LENGTHS[length]
}

/// The window's size in the design's pixels. It never changes.
pub const SIZE: (f32, f32) = (1080.0, 706.0);

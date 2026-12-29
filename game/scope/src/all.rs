//! The radar's picture: lines, rings, runways, high ground and aircraft, as strokes and quads.
//!
//! What comes in is plain data in m, with x to the east and y to the north, and nothing here knows an aircraft of the
//! simulation. North is up. A `Scope` collects one picture, and what lies outside of its window is left out. Any numbers may
//! come in: whatever has a place that isn't finite isn't drawn.

mod airspace;
mod colours;
mod drawing;
mod labels;
mod target;
#[cfg(test)]
mod tests;
mod view;

pub use airspace::{Rings, Runway};
pub use colours::*;
pub use drawing::{Pen, Scope};
pub use labels::Spot;
pub use target::{Look, Target};
pub use view::View;

/// A nautical mile in m.
pub const MILE: f64 = 1852.0;

//! The look of the radar, in linear colours: pale targets on a dark ground, and all that never moves is muted.

use canvas::Colour;

/// Behind everything. #0a1216
pub const GROUND: Colour = [0.0030, 0.0060, 0.0080, 1.0];
/// #a9d8b5
pub const PLAIN: Colour = [0.3968, 0.6867, 0.4621, 1.0];
/// #ffc861
pub const CHOSEN: Colour = [1.0, 0.5776, 0.1195, 1.0];
/// #ff5a4a
pub const WARNING: Colour = [1.0, 0.1022, 0.0685, 1.0];
/// #6fb7e8
pub const DEPARTURE: Colour = [0.1590, 0.4735, 0.8070, 1.0];
/// #2a3e47
pub const RING: Colour = [0.0232, 0.0482, 0.0630, 1.0];
/// #6f838c
pub const RING_TEXT: Colour = [0.1590, 0.2270, 0.2623, 1.0];
/// #4d646e
pub const CENTRELINE: Colour = [0.0742, 0.1274, 0.1559, 1.0];
/// #e8eef1
pub const RUNWAY: Colour = [0.8070, 0.8550, 0.8796, 1.0];
/// #6b5527
pub const HIGH_GROUND: Colour = [0.1470, 0.0908, 0.0203, 1.0];
/// #a88a4a
pub const HIGH_GROUND_TEXT: Colour = [0.3916, 0.2542, 0.0685, 1.0];
/// #8a979e
pub const NOTE: Colour = [0.2542, 0.3095, 0.3419, 1.0];

//! The outline of the jet everybody flies, metres, in its own axes: right, up and ahead of its middle. Measured from the model of
//! the F-15EX that the game draws. Whatever asks how big it is asks here.

use guns_core::V3;
use guns_core::math::v3;

/// From the nose to the ends of the tail booms, and from the middle to a wing tip.
pub const LENGTH: f64 = 19.45;
pub const HALF_SPAN: f64 = 6.65;
/// The nose, and the furthest back.
pub const NOSE: f64 = 10.45;
pub const TAIL: f64 = -9.0;

/// Boxes round its parts: the middle, and half of each side. The body with its intakes and engines, the wing, the tailplanes, and
/// the right fin.
pub const BODY: (V3, V3) = (v3(0.0, 0.1, 0.96), v3(1.9, 0.9, 9.49));
pub const WING: (V3, V3) = (v3(0.0, 0.35, -2.4), v3(HALF_SPAN, 0.2, 2.8));
pub const TAILPLANE: (V3, V3) = (v3(0.0, -0.07, -7.35), v3(4.42, 0.12, 1.65));
pub const FIN: (V3, V3) = (v3(1.72, 1.9, -7.0), v3(0.12, 1.7, 1.5));

/// The tip of its right wing, at the leading edge, and the eye of whoever sits in front.
pub const WING_TIP: V3 = v3(HALF_SPAN, 0.25, -3.05);
pub const EYE: V3 = v3(0.0, 1.3, 4.7);

//! How to arrive somewhere without passing it.

/// The rate at which to close `error`, with its sign, so that the rate never has to change by more than `limit`.
///
/// Far away this is braking at `limit`, as `sqrt(2 * limit * error)`. Near the end the rate fades as `gain * error`,
/// since the root alone would shake there. The two parts meet with the same slope.
pub fn closing(error: f64, gain: f64, limit: f64) -> f64 {
    let near = limit / (gain * gain);
    let size = error.abs();
    if size <= near {
        return gain * error;
    }
    let rate = (2.0 * limit * (size - 0.5 * near)).sqrt();
    if error < 0.0 { -rate } else { rate }
}

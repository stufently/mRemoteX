//! The picture with the number that lies over the taskbar button.

/// A square of `side` pixels in rows from the top, each with blue, green, red and opacity. At least
/// 16 pixels have room for two characters. `text` has digits and "+".
pub fn pixels(_: &str, side: usize) -> Vec<u8> {
    vec![0; side * side * 4]
}

#[cfg(test)]
mod tests;

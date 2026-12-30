//! The reports that programs send to their terminal, OSC 7501.

mod records;
mod report;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

fn base64(text: &str) -> String {
    STANDARD.encode(text)
}

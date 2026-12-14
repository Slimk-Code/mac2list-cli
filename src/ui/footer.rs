use std::io::Write;

use super::{BODY_LINES, FRAME_WIDTH, MARGIN};

/// Fills the body up to `BODY_LINES` so the footer always sits on the same row.
/// `used` is the number of body lines already printed below the header.
pub fn pad_body(used: usize) {
    for _ in used..BODY_LINES {
        println!();
    }
}

pub fn footer(menu: &str) {
    let rule = "-".repeat(FRAME_WIDTH);
    println!();
    println!("{MARGIN}{rule}");
    println!("{MARGIN}{menu}");
    println!();
    print!("{MARGIN}> ");
    let _ = std::io::stdout().flush();
}

/// Prints the menu with `right` pushed to the right edge of the frame.
pub fn footer_right(left: &str, right: &str) {
    let pad = FRAME_WIDTH.saturating_sub(left.chars().count() + right.chars().count());

    footer(&format!("{left}{}{right}", " ".repeat(pad)));
}

/// Prints the menu with `[B] Back` pushed to the right edge of the frame.
pub fn footer_back(left: &str) {
    footer_right(left, "[B] Back");
}

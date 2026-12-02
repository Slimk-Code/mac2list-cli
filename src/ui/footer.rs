use std::io::Write;

use super::{FRAME_WIDTH, MARGIN};

pub fn footer(menu: &str) {
    let rule = "-".repeat(FRAME_WIDTH);
    println!();
    println!("{MARGIN}{rule}");
    println!("{MARGIN}{menu}");
    println!();
    print!("{MARGIN}> ");
    let _ = std::io::stdout().flush();
}

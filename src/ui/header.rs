use super::{FRAME_WIDTH, MARGIN};

pub fn header(title: &str) {
    let rule = "=".repeat(FRAME_WIDTH);
    println!("{MARGIN}{rule}");
    println!("{MARGIN}{title}");
    println!("{MARGIN}{rule}");
    println!();
}

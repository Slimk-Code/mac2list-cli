use crate::ui::{FRAME_WIDTH, MARGIN};

pub struct Row {
    pub title: String,
    pub status: String,
}

pub fn render(rows: &[Row]) {
    let header = format!("[#] {:<45} {}", "Item", "Status");
    println!("{MARGIN}{header}");
    println!("{MARGIN}{}", "-".repeat(FRAME_WIDTH));

    for (index, row) in rows.iter().enumerate() {
        println!(
            "{MARGIN}[{}] {:<45} {}",
            index + 1,
            row.title,
            row.status
        );
    }
}

use crate::ui::{FRAME_WIDTH, MARGIN};

pub struct Row {
    pub number: usize,
    pub status: &'static str,
    pub name: String,
    pub items: usize,
}

pub fn render(rows: &[Row]) {
    let header = format!(
        "{:<4} {:<8} {:<40} {:<10}",
        "#", "Status", "Name", "Items"
    );
    println!("{MARGIN}{header}");
    println!("{MARGIN}{}", "-".repeat(FRAME_WIDTH));

    for row in rows {
        println!(
            "{MARGIN}{:<4} {:<8} {:<40} {:<10}",
            row.number, row.status, row.name, row.items
        );
    }
}

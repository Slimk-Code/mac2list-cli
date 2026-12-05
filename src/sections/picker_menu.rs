use crate::ui::{FRAME_WIDTH, MARGIN};

pub enum Row {
    Item {
        number: usize,
        status: &'static str,
        name: String,
        right: String,
    },
    Gap,
}

pub fn render(rows: &[Row], right_label: &str) {
    let header = format!(
        "{:<4} {:<8} {:<40} {:<10}",
        "#", "Status", "Name", right_label
    );
    println!("{MARGIN}{header}");
    println!("{MARGIN}{}", "-".repeat(FRAME_WIDTH));

    for row in rows {
        match row {
            Row::Item {
                number,
                status,
                name,
                right,
            } => println!("{MARGIN}{number:<4} {status:<8} {name:<40} {right:<10}"),
            Row::Gap => println!(),
        }
    }
}

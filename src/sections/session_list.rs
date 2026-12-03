use crate::core::utils::domain_of;
use crate::ui::{FRAME_WIDTH, MARGIN};

pub struct Row {
    pub portal: String,
    pub mac: String,
    pub scraped: String,
}

pub fn render(rows: &[Row]) {
    let header = format!(
        "{:<4}{:<24}{:<19}{:<12}{}",
        "#", "Provider", "MAC", "Expiry", "Health"
    );
    println!("{MARGIN}{header}");
    println!("{MARGIN}{}", "-".repeat(FRAME_WIDTH));

    for (index, row) in rows.iter().enumerate() {
        let provider: String = domain_of(&row.portal).chars().take(24).collect();
        let mac: String = row.mac.chars().take(19).collect();
        let expiry = if row.scraped == "No" {
            "-"
        } else {
            row.scraped.as_str()
        };
        let line = format!(
            "{:<4}{:<24}{:<19}{:<12}{}",
            index + 1,
            provider,
            mac,
            expiry,
            "-"
        );
        println!("{MARGIN}{line}");
    }
}

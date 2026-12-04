use crate::core::utils::domain_of;
use crate::ui::{FRAME_WIDTH, MARGIN};

pub struct Row {
    pub portal: String,
    pub mac: String,
    pub scraped: String,
    pub error: String,
    pub error_type: String,
    pub health: String,
    pub expiry: String,
}

pub fn render(rows: &[Row]) {
    let header = format!(
        "{:<4}{:<24}{:<19}{:<8}{}",
        "#", "Provider", "MAC", "Health", "Expiry"
    );
    println!("{MARGIN}{header}");
    println!("{MARGIN}{}", "-".repeat(FRAME_WIDTH));

    for (index, row) in rows.iter().enumerate() {
        let provider: String = domain_of(&row.portal).chars().take(24).collect();
        let mac: String = row.mac.chars().take(19).collect();
        let expiry = if row.error == "Yes" {
            row.error_type.as_str()
        } else if row.scraped == "No" {
            "-"
        } else if row.expiry == "-" {
            "unknown"
        } else {
            row.expiry.as_str()
        };
        let line = format!(
            "{:<4}{:<24}{:<19}{:<8}{}",
            index + 1,
            provider,
            mac,
            row.health.as_str(),
            expiry
        );
        println!("{MARGIN}{line}");
    }
}

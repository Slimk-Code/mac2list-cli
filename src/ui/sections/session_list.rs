use crate::core::utils::domain_of;
use crate::ui::{FRAME_WIDTH, MARGIN};

pub fn render(rows: &[(String, String)]) {
    let header = format!(
        "{:<4}{:<8}{:<24}{:<20}{}",
        "#", "Health", "Provider", "MAC", "Expiry"
    );
    println!("{MARGIN}{header}");
    println!("{MARGIN}{}", "-".repeat(FRAME_WIDTH));

    for (index, (portal, mac)) in rows.iter().enumerate() {
        let provider: String = domain_of(portal).chars().take(24).collect();
        let mac: String = mac.chars().take(19).collect();
        let line = format!("{:<4}{:<8}{:<24}{:<20}{}", index + 1, "-", provider, mac, "-");
        println!("{MARGIN}{line}");
    }
}

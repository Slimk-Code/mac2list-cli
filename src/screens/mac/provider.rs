use crate::core::utils::domain_of;
use crate::sections;
use crate::ui;

pub fn render(portal: &str, mac: &str) {
    let title = format!("Mac2List Advanced v1.2 — {} — {}", domain_of(portal), mac);

    ui::clear();
    ui::header(&title);
    sections::provider_menu::render();
    ui::footer("[S] Setting  |  [A] Auth  |  [B] Back");
}

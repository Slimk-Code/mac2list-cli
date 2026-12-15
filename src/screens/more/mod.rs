pub mod about;
pub mod refresh;
pub mod search;
pub mod settings;

use std::io::Write;
use std::thread::sleep;
use std::time::Duration;

use crate::sections;
use crate::ui::{self, MARGIN};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Hub,
    Search,
    Refresh,
    Settings,
    About,
}

pub fn render(from_mac: bool, page: Page) {
    match page {
        Page::Hub => hub(from_mac),
        Page::Search => search::render(),
        Page::Refresh => refresh::render(),
        Page::Settings => settings::render(),
        Page::About => about::render(),
    }
}

fn hub(from_mac: bool) {
    let menu = if from_mac {
        "[1-4] Select  |  [X] Xtream"
    } else {
        "[1-4] Select  |  [M] MAC"
    };

    let rows = vec![
        sections::menu::Row::item("1", "Search categories", "Soon"),
        sections::menu::Row::item("2", "Refresh providers", "Soon"),
        sections::menu::Row::item("3", "Settings", "Ready").gap(),
        sections::menu::Row::item("4", "About", "Ready"),
    ];

    ui::clear();
    ui::header("More", "4 actions");
    sections::menu::render(&rows, "Action", "Status");
    ui::pad_body(7);
    ui::footer_back(menu);
}

pub fn notice(feature: &str) {
    println!();
    println!("{MARGIN}[i] {feature} — not available yet.");
    let _ = std::io::stdout().flush();
    sleep(Duration::from_millis(900));
}

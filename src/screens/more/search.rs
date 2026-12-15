use crate::sections;
use crate::ui::{self, MARGIN};

pub fn render() {
    ui::clear();
    ui::header("More / Search categories", "idle");
    sections::menu::render(&[], "Category", "Provider");

    println!();
    println!("{MARGIN}Type a word to search categories across every provider.");
    println!("{MARGIN}Results list the category and the provider it came from.");

    ui::pad_body(5);
    ui::footer_back("[Enter] Search");
}

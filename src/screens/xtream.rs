use crate::ui;
use crate::ui::sections;

const TITLE: &str = "Xtream2List Advanced v1.2 — Page 1/1 — 0 saved";
const MENU: &str = "[N] New session | [M] Mac2List | [Q] Quit";

pub fn render() {
    ui::clear();
    ui::header(TITLE);
    sections::session_empty::render();
    ui::footer(MENU);
}

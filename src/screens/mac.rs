use crate::ui;

const TITLE: &str = "Mac2List Advanced v1.2 — Page 1/1 — 0 saved";
const MENU: &str = "[N] New session | [X] Xtream2List | [Q] Quit";

pub fn render() {
    ui::clear();
    ui::header(TITLE);
    ui::section("No saved sessions.");
    ui::footer(MENU);
}

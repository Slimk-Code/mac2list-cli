pub mod new_session;
pub mod provider;

use crate::core::session_store;
use crate::sections;
use crate::ui;

const TITLE_PREFIX: &str = "Mac2List Advanced v1.2 — Page 1/1 — ";

pub fn render() {
    draw();
}

pub fn draw() {
    let sessions = session_store::list().unwrap_or_default();
    let count = sessions.len();
    let title = format!("{TITLE_PREFIX}{count} saved");
    let menu = if count == 0 {
        "[N] New session | [X] Xtream2List | [Q] Quit".to_string()
    } else {
        format!("[1-{count}] Scan # | [N] New session | [X] Xtream2List | [Q] Quit")
    };

    ui::clear();
    ui::header(&title);
    if sessions.is_empty() {
        sections::session_empty::render();
    } else {
        let rows: Vec<(String, String)> = sessions
            .iter()
            .map(|session| (session.portal.clone(), session.mac.clone()))
            .collect();
        sections::session_list::render(&rows);
    }
    ui::footer(&menu);
}

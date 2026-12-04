pub mod fetch;
pub mod media;
pub mod new_session;
pub mod picker;
pub mod provider;
pub mod scan;

use std::io::Write;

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
        let rows: Vec<sections::session_list::Row> = sessions
            .iter()
            .map(|record| sections::session_list::Row {
                portal: record.session.portal.clone(),
                mac: record.session.mac.clone(),
                scraped: record.status.scraped.clone(),
                error: record.status.error.clone(),
                error_type: record.status.error_type.clone(),
                health: record.status.health.clone(),
                expiry: record.status.expiry.clone(),
            })
            .collect();
        sections::session_list::render(&rows);
    }
    ui::footer(&menu);
}

pub fn prompt_choice() {
    println!();
    println!();
    print!("{}your Provider is not working, [D]elete / [R]escan > ", ui::MARGIN);
    let _ = std::io::stdout().flush();
}

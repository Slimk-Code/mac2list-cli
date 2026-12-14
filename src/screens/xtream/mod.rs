pub mod episodes;
pub mod export;
pub mod fetch;
pub mod media;
pub mod new_session;
pub mod picker;
pub mod provider;
pub mod resolve;
pub mod scan;
pub mod watch;

use std::io::Write;

use crate::core::session_store;
use crate::sections;
use crate::ui;

pub const PAGE_SIZE: usize = 15;

pub fn render(page: usize) -> usize {
    draw(page)
}

pub fn draw(page: usize) -> usize {
    let sessions = session_store::list("xtream").unwrap_or_default();
    let count = sessions.len();
    let pages = count.div_ceil(PAGE_SIZE).max(1);
    let page = page.min(pages - 1);

    let start = page * PAGE_SIZE;
    let end = (start + PAGE_SIZE).min(count);
    let shown = end - start;

    let page_label = format!("Page {}/{}", page + 1, pages);
    let menu = if count == 0 {
        "[N] New session | [M] More".to_string()
    } else if pages > 1 {
        format!(
            "[Enter] Next page | [1-{shown}] # | [N] New session | [M] More | [Q] Quit"
        )
    } else {
        format!("[1-{shown}] # | [N] New session | [M] More")
    };

    ui::clear();
    ui::header("Sessions", &page_label);
    if sessions.is_empty() {
        sections::session_empty::render();
    } else {
        let rows: Vec<sections::session_list::Row> = sessions[start..end]
            .iter()
            .map(|record| sections::session_list::Row {
                kind: record.session.kind.clone(),
                portal: record.session.portal.clone(),
                mac: record.session.mac.clone(),
                scraped: record.status.scraped.clone(),
                error: record.status.error.clone(),
                error_type: record.status.error_type.clone(),
                speed: record.status.speed.clone(),
                lifetime: record.status.lifetime.clone(),
                expiry: record.status.expiry.clone(),
            })
            .collect();
        sections::session_list::render(&rows);
    }
    let used = if sessions.is_empty() { 1 } else { 2 + shown };
    ui::pad_body(used);
    if count == 0 || pages == 1 {
        ui::footer_right(&menu, "[Q] Quit");
    } else {
        ui::footer(&menu);
    }

    page
}

/// Next page index, wrapping back to the first page.
pub fn next_page(page: usize) -> usize {
    let count = session_store::list("xtream")
        .map(|list| list.len())
        .unwrap_or(0);
    let pages = count.div_ceil(PAGE_SIZE).max(1);

    if pages <= 1 {
        0
    } else {
        (page + 1) % pages
    }
}

pub fn prompt_choice(reason: &str) {
    println!();
    println!();
    print!("{}{reason}, [D]elete / [R]escan > ", ui::MARGIN);
    let _ = std::io::stdout().flush();
}

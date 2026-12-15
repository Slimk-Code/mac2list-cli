use crate::core::session_store::{self, SessionRecord};
use crate::sections;
use crate::ui::{self, FRAME_WIDTH, MARGIN};

const MAX_ROWS: usize = 15;

pub fn render() {
    let mut records = session_store::list("mac").unwrap_or_default();
    records.extend(session_store::list("xtream").unwrap_or_default());

    let count = records.len();

    ui::clear();
    ui::header("More / Refresh providers", &format!("{count} providers"));

    let header = format!(
        "{:<22}  {:<9}  {:<8}  {:<8}  {}",
        "Provider", "Status", "Health", "Lifetime", "Speed"
    );
    println!("{MARGIN}{header}");
    println!("{MARGIN}{}", "-".repeat(FRAME_WIDTH));

    let shown = count.min(MAX_ROWS);
    for record in records.iter().take(shown) {
        print_row(record);
    }

    if records.is_empty() {
        println!();
        println!("{MARGIN}No saved sessions yet — add one from Sessions.");
    }

    let extra = count.saturating_sub(shown);
    if extra > 0 {
        println!("{MARGIN}+ {extra} more");
    }

    let empty_lines = if records.is_empty() { 2 } else { 0 };
    let extra_lines = usize::from(extra > 0);
    ui::pad_body(2 + shown + empty_lines + extra_lines);
    ui::footer_back("[S] Start");
}

fn print_row(record: &SessionRecord) {
    let status = if record.status.error == "Yes" {
        "Failed"
    } else if record.status.scraped == "Yes" {
        "Scanned"
    } else {
        "Pending"
    };

    let provider = sections::session_list::provider_label_fit(
        &record.session.portal,
        &record.session.kind,
        &record.session.mac,
        22,
    );

    let line = format!(
        "{:<22}  {:<9}  {:<8}  {:<8}  {}",
        provider,
        status,
        clip(value(&record.status.health), 8),
        clip(value(&record.status.lifetime), 8),
        clip(value(&record.status.speed), 9)
    );
    println!("{MARGIN}{line}");
}

fn value(text: &str) -> &str {
    if text.trim().is_empty() { "-" } else { text }
}

fn clip(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        return text.to_string();
    }

    let mut clipped: String = text.chars().take(width.saturating_sub(1)).collect();
    clipped.push('…');
    clipped
}

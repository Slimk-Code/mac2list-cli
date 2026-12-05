use std::io::Write;
use std::thread::sleep;
use std::time::Duration;

use crate::core::fetch::{self, Update};
use crate::ui::{FRAME_WIDTH, MARGIN};

use super::media::MediaKind;
use super::picker;

const PAUSE_MS: u64 = 1500;
const LINE_WIDTH: usize = FRAME_WIDTH;

pub fn run(kind: MediaKind, portal: &str, username: &str) {
    let mut page = 0usize;
    let section = core_kind(kind);
    let label = item_label(kind);

    loop {
        let Some(selection) = picker::select(kind, portal, username, page) else {
            return;
        };
        page = selection.page;

        if selection.keys.is_empty() {
            continue;
        }

        // The picker has already repainted itself so the typed selection is
        // gone; keep it on screen while the counter updates underneath. Two
        // newlines: one closes the "> " prompt, one leaves a blank line.
        println!();
        println!();

        // Show progress immediately — the handshake happens after this.
        counter(1, selection.keys.len(), 0);

        let mut index = 0usize;
        let mut total = 0usize;
        let mut failed_total = 0usize;

        let outcome = {
            let mut update = |event: Update| match event {
                Update::Start {
                    index: current_index,
                    total: current_total,
                } => {
                    index = current_index;
                    total = current_total;
                    counter(index, total, failed_total);
                }
                Update::Done { failed_pages } => {
                    failed_total += failed_pages;
                    counter(index, total, failed_total);
                }
            };

            fetch::run(section, portal, username, &selection.keys, &mut update)
        };

        // Finish the counter line, leave one blank line, then print the result.
        println!();
        println!();

        match outcome {
            Ok(summary) => {
                println!(
                    "{MARGIN}-> [OK] {} fetched, {} failed — {} {label}.",
                    summary.ok, summary.failed, summary.items
                );
            }
            Err(reason) => {
                println!("{MARGIN}[!] {reason}");
            }
        }

        let _ = std::io::stdout().flush();
        sleep(Duration::from_millis(PAUSE_MS));
    }
}

fn counter(index: usize, total: usize, failed: usize) {
    let mut text = format!("  Fetching: [{index}/{total}]");
    if failed > 0 {
        text.push_str(&format!("  |  {failed} pages failed"));
    }

    let clipped: String = text.chars().take(LINE_WIDTH).collect();
    print!("\r{:<width$}", clipped, width = LINE_WIDTH);
    let _ = std::io::stdout().flush();
}

fn core_kind(kind: MediaKind) -> fetch::Kind {
    match kind {
        MediaKind::Live => fetch::Kind::Live,
        MediaKind::Vod => fetch::Kind::Vod,
        MediaKind::Series => fetch::Kind::Series,
    }
}

fn item_label(kind: MediaKind) -> &'static str {
    match kind {
        MediaKind::Live => "channels",
        MediaKind::Vod => "movies",
        MediaKind::Series => "series",
    }
}

use std::io::Write;
use std::thread::sleep;
use std::time::Duration;

use crate::core::fetch::{self, Update};
use crate::ui::MARGIN;

use super::media::MediaKind;
use super::picker;

const PAUSE_MS: u64 = 1500;
const LINE_WIDTH: usize = 80;

pub fn run(kind: MediaKind, portal: &str, mac: &str) {
    let mut page = 0usize;

    loop {
        let Some(selection) = picker::select(kind, portal, mac, page) else {
            return;
        };
        page = selection.page;

        if selection.ids.is_empty() {
            continue;
        }

        // Repaint the picker so the typed selection disappears, then keep it
        // on screen while the fetch counter updates underneath.
        picker::draw(kind, portal, mac, page);
        println!();

        let mut index = 0usize;
        let mut total = 0usize;
        let mut failed_total = 0usize;
        let mut printed = false;

        let outcome = {
            let mut update = |event: Update| match event {
                Update::Start {
                    index: current_index,
                    total: current_total,
                } => {
                    index = current_index;
                    total = current_total;
                }
                Update::Done { failed_pages } => {
                    failed_total += failed_pages;
                    printed = true;

                    let mut line = format!("  Fetching: [{index}/{total}]");
                    if failed_total > 0 {
                        line.push_str(&format!("  |  {failed_total} pages failed"));
                    }
                    counter(&line);
                }
            };

            fetch::live(portal, mac, &selection.ids, &mut update)
        };

        if printed {
            clear_counter();
        } else {
            println!();
        }

        match outcome {
            Ok(summary) => {
                println!(
                    "{MARGIN}-> [OK] {} fetched, {} failed — {} channels.",
                    summary.ok, summary.failed, summary.channels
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

fn counter(text: &str) {
    let clipped: String = text.chars().take(LINE_WIDTH).collect();
    print!("\r{:<width$}", clipped, width = LINE_WIDTH);
    let _ = std::io::stdout().flush();
}

fn clear_counter() {
    print!("\r{}\r", " ".repeat(LINE_WIDTH));
    let _ = std::io::stdout().flush();
}

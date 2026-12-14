use std::io::Write;
use std::thread::sleep;
use std::time::Duration;

use crate::core::scrape;
use crate::core::session_store::{self, Data};
use crate::sections;
use crate::ui::{self, MARGIN};

const MENU: &str = "[R] Rescan  |  [D] Delete";

pub fn render(portal: &str, username: &str) {
    let data = load_data(portal, username);

    show(portal, username, &data);
}

pub fn scraped_at(portal: &str, username: &str) -> i64 {
    load_data(portal, username).scraped_at
}

pub fn prompt_rescrape() {
    println!();
    println!();
    print!("{MARGIN}Provider already scraped. Do you want to re-scrape? [y/n] > ");
    let _ = std::io::stdout().flush();
}

pub fn coming_soon(feature: &str) {
    println!();
    println!();
    println!("{MARGIN}[i] {feature} — will be coded next time.");
    let _ = std::io::stdout().flush();
    sleep(Duration::from_millis(1500));
}

pub fn scrape_first() {
    println!();
    println!();
    println!("{MARGIN}[!] Scrape first — press [1].");
    let _ = std::io::stdout().flush();
    sleep(Duration::from_millis(1500));
}

pub fn skipped(scraped_at: i64) {
    println!();
    println!(
        "{MARGIN}-> [i] Already scraped {} — nothing changed.",
        scrape::time_ago(scraped_at)
    );
    let _ = std::io::stdout().flush();
    sleep(Duration::from_millis(1500));
}

pub fn run_scrape(portal: &str, username: &str) {
    let data = load_data(portal, username);

    show(portal, username, &data);

    println!();
    println!();
    println!("{MARGIN}Scrape categories");
    println!();

    let mut any = false;
    let mut bar = |label: &'static str, done: usize, total: usize| {
        any = true;

        let step = match label {
            "Live" => 1,
            "VOD" => 2,
            _ => 3,
        };

        let line = if total == 0 {
            format!("{MARGIN}-> step {step}/3 — {label} categories: fetching…")
        } else {
            format!("{MARGIN}-> step {step}/3 — {label} categories: [{done}/{total}]")
        };

        print!("\r{line:<110.110}");
        let _ = std::io::stdout().flush();
    };

    let result = scrape::run(portal, username, &mut bar);

    drop(bar);
    if any {
        println!();
        println!();
    }

    match result {
        Ok(report) => {
            for (label, reason) in &report.failed {
                println!("{MARGIN}-> [!] {label} failed — {reason}.");
            }

            match session_store::save_data(portal, username, &report.data) {
                Ok(_) => {
                    let _ = session_store::mark_exported(portal, username, 0);
                    println!(
                        "{MARGIN}-> [OK] {}/3 sections scraped — {} ch, {} movies, {} series.",
                        report.data.scraped_sections(),
                        report.data.live.grand_total,
                        report.data.vod.grand_total,
                        report.data.series.grand_total
                    )
                }
                Err(err) => println!("{MARGIN}-> [!] Could not save data — {err}."),
            }
        }
        Err(reason) => println!("{MARGIN}-> [!] Scrape failed — {reason}."),
    }

    let _ = std::io::stdout().flush();
    sleep(Duration::from_millis(3000));
}

fn load_data(portal: &str, username: &str) -> Data {
    session_store::load(portal, username)
        .map(|record| record.data)
        .unwrap_or_default()
}

fn page(portal: &str, username: &str, data: &Data) {
    ui::clear();
    let (left, right) = context_of(portal, username);
    ui::header(&left, &right);
    sections::provider_menu::render(&info_of(data));
}

fn show(portal: &str, username: &str, data: &Data) {
    page(portal, username, data);
    ui::pad_body(10);
    ui::footer_back(MENU);
}

fn info_of(data: &Data) -> sections::provider_menu::Info {
    let scraped_sections = data.scraped_sections();
    let updated = if data.scraped_at > 0 {
        scrape::time_ago(data.scraped_at)
    } else {
        String::new()
    };

    let live_resolved = data.live.resolved_channels();
    let vod_resolved = data.vod.resolved_items();
    let series_resolved = data.series.resolved_series();

    sections::provider_menu::Info {
        scraped_sections,
        updated,
        live_resolved,
        live_total: data.live.grand_total,
        vod_resolved,
        vod_total: data.vod.grand_total,
        series_resolved,
        series_total: data.series.grand_total,
    }
}

fn context_of(portal: &str, username: &str) -> (String, String) {
    let provider = sections::session_list::provider_label(portal, "xtream", username);
    let health = session_store::load(portal, username)
        .map(|record| record.status.health)
        .unwrap_or_else(|| "-".to_string());

    (provider, format!("Health {health}"))
}

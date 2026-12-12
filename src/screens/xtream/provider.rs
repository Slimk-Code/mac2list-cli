use std::io::Write;
use std::thread::sleep;
use std::time::Duration;

use crate::core::scrape;
use crate::core::session_store::{self, Data};
use crate::sections;
use crate::ui::{self, MARGIN};

const MENU: &str = "[H] Health scan  |  [S] Setting  |  [B] Back";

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
    println!("{MARGIN}Executing: Scrape categories");
    println!();

    let mut bar = |label: &'static str, done: usize, total: usize| {
        let line = if total == 0 {
            format!("{MARGIN}-> {label}: fetching categories…")
        } else {
            format!("{MARGIN}-> {label}: [{done}/{total}]")
        };

        print!("\r{:<60}", line);
        let _ = std::io::stdout().flush();
    };

    let result = scrape::run(portal, username, &mut bar);

    print!("\r{}\r", " ".repeat(80));
    let _ = std::io::stdout().flush();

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
    ui::header(&title_of(portal, username));
    sections::provider_menu::render(&info_of(portal, username, data));
}

fn show(portal: &str, username: &str, data: &Data) {
    page(portal, username, data);
    ui::footer(MENU);
}

pub(crate) fn draw(portal: &str, username: &str) {
    show(portal, username, &load_data(portal, username));
}

fn info_of(portal: &str, username: &str, data: &Data) -> sections::provider_menu::Info {
    let scraped_sections = data.scraped_sections();
    let updated = if data.scraped_at > 0 {
        scrape::time_ago(data.scraped_at)
    } else {
        String::new()
    };

    let live_resolved = data.live.resolved_channels();
    let vod_resolved = data.vod.resolved_items();
    let series_resolved = data.series.resolved_series();
    let exported = session_store::load(portal, username)
        .map(|record| record.status.exported_at > 0)
        .unwrap_or(false);

    sections::provider_menu::Info {
        scraped_sections,
        updated,
        live_resolved,
        live_total: data.live.grand_total,
        vod_resolved,
        vod_total: data.vod.grand_total,
        series_resolved,
        series_total: data.series.grand_total,
        watch_live: live_resolved,
        watch_vod: vod_resolved,
        watch_series: series_resolved,
        exported,
    }
}

fn title_of(portal: &str, username: &str) -> String {
    let provider = sections::session_list::provider_label(portal, "xtream", username);
    let health = session_store::load(portal, username)
        .map(|record| record.status.health)
        .unwrap_or_else(|| "-".to_string());

    format!("{} — {} — Health: {}", ui::APP_NAME, provider, health)
}

use std::io::Write;
use std::thread::sleep;
use std::time::Duration;

use crate::core::session_store::{self, Category, Data, Section};
use crate::sections;
use crate::ui::{self, MARGIN};

use super::media::MediaKind;

const PAGE_SIZE: usize = 15;
const PAUSE_MS: u64 = 1500;

pub struct Selection {
    pub ids: Vec<String>,
    pub page: usize,
}

/// Placeholder loop for sections whose fetch engine is not built yet:
/// picks categories, shows what would be fetched, and reopens the picker.
pub fn run(kind: MediaKind, portal: &str, mac: &str) {
    let mut page = 0usize;

    while let Some(selection) = select(kind, portal, mac, page) {
        page = selection.page;

        if selection.ids.is_empty() {
            continue;
        }

        draw(kind, portal, mac, page);
        println!();
        println!(
            "{MARGIN}-> [i] {} categories selected — fetch comes next.",
            selection.ids.len()
        );
        let _ = std::io::stdout().flush();
        sleep(Duration::from_millis(PAUSE_MS));
    }
}

/// Paged pending-first category picker. Returns the selected category IDs,
/// or None when the user presses B (or there is nothing to list).
pub fn select(
    kind: MediaKind,
    portal: &str,
    mac: &str,
    start_page: usize,
) -> Option<Selection> {
    let mut page = start_page;

    loop {
        let data = session_store::load(portal, mac)
            .map(|record| record.data)
            .unwrap_or_default();
        let categories = ordered(section_of(kind, &data));

        let (painted_page, pages) = paint(kind, &categories, page);
        page = painted_page;

        if pages == 0 {
            sleep(Duration::from_millis(PAUSE_MS));
            return None;
        }

        let start = page * PAGE_SIZE;
        let end = (start + PAGE_SIZE).min(categories.len());

        let mut input = String::new();
        if std::io::stdin().read_line(&mut input).unwrap_or(0) == 0 {
            return None;
        }

        let choice = input.trim().to_uppercase();

        match choice.as_str() {
            "B" => return None,
            "" => {
                page = if page + 1 < pages { page + 1 } else { 0 };
            }
            "A" => {
                let ids: Vec<String> = categories
                    .iter()
                    .filter(|category| !category.fetched)
                    .map(|category| category.id.clone())
                    .collect();

                if !ids.is_empty() {
                    return Some(Selection { ids, page });
                }
            }
            _ => {
                let picked = parse_numbers(&choice, end - start);

                if picked.is_empty() {
                    println!("{MARGIN}Invalid choice.");
                    let _ = std::io::stdout().flush();
                    sleep(Duration::from_millis(500));
                } else {
                    let ids = picked
                        .iter()
                        .map(|number| categories[start + number - 1].id.clone())
                        .collect();
                    return Some(Selection { ids, page });
                }
            }
        }
    }
}

/// Repaint the picker on a given page without reading input. Used to erase
/// the typed selection before work starts underneath the same frame.
pub fn draw(kind: MediaKind, portal: &str, mac: &str, page: usize) {
    let data = session_store::load(portal, mac)
        .map(|record| record.data)
        .unwrap_or_default();
    let categories = ordered(section_of(kind, &data));

    paint(kind, &categories, page);
}

pub fn title_of(kind: MediaKind) -> &'static str {
    match kind {
        MediaKind::Live => "Fetch Channels",
        MediaKind::Vod => "VOD Categories",
        MediaKind::Series => "Series Categories",
    }
}

fn paint(kind: MediaKind, categories: &[&Category], page: usize) -> (usize, usize) {
    if categories.is_empty() {
        ui::clear();
        ui::header(&format!("{} — Page 1/1 — 0 of 0 pending", title_of(kind)));
        println!();
        println!("{MARGIN}No categories available.");
        let _ = std::io::stdout().flush();
        return (0, 0);
    }

    let total = categories.len();
    let pages = total.div_ceil(PAGE_SIZE);
    let page = page.min(pages - 1);

    let start = page * PAGE_SIZE;
    let end = (start + PAGE_SIZE).min(total);
    let pending = categories
        .iter()
        .filter(|category| !category.fetched && !category.failed)
        .count();

    let rows: Vec<sections::picker_menu::Row> = categories[start..end]
        .iter()
        .enumerate()
        .map(|(index, category)| sections::picker_menu::Row {
            number: index + 1,
            status: status_of(category),
            name: category.title.chars().take(38).collect(),
            items: category.total_items,
        })
        .collect();

    let title = format!(
        "{} — Page {}/{} — {} of {} pending",
        title_of(kind),
        page + 1,
        pages,
        pending,
        total
    );

    let footer = if pending > 0 {
        format!(
            "[Enter] Next page  |  [A] Fetch ALL  |  [1-{}] Select #  |  [B] Back",
            end - start
        )
    } else {
        format!(
            "[Enter] Next page  |  [1-{}] Select #  |  [B] Back",
            end - start
        )
    };

    ui::clear();
    ui::header(&title);
    sections::picker_menu::render(&rows);
    ui::footer(&footer);

    (page, pages)
}

fn section_of<'a>(kind: MediaKind, data: &'a Data) -> &'a Section {
    match kind {
        MediaKind::Live => &data.live,
        MediaKind::Vod => &data.vod,
        MediaKind::Series => &data.series,
    }
}

/// Failed first, then pending, then fetched — so retries stay on top and
/// finished work sinks to the bottom.
fn ordered(section: &Section) -> Vec<&Category> {
    let mut failed = Vec::new();
    let mut pending = Vec::new();
    let mut fetched = Vec::new();

    for category in section.categories.iter().filter(|category| category.id != "*") {
        if category.failed {
            failed.push(category);
        } else if category.fetched {
            fetched.push(category);
        } else {
            pending.push(category);
        }
    }

    failed.into_iter().chain(pending).chain(fetched).collect()
}

fn status_of(category: &Category) -> &'static str {
    if category.failed {
        "[!]"
    } else if category.fetched {
        "[x]"
    } else {
        "[]"
    }
}

fn parse_numbers(choice: &str, limit: usize) -> Vec<usize> {
    let mut numbers = Vec::new();

    for part in choice.split(|character: char| character == ',' || character.is_whitespace()) {
        let Ok(number) = part.parse::<usize>() else {
            continue;
        };

        if (1..=limit).contains(&number) && !numbers.contains(&number) {
            numbers.push(number);
        }
    }

    numbers
}

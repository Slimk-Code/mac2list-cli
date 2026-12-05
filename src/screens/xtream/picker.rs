use std::io::Write;
use std::thread::sleep;
use std::time::Duration;

use crate::core::session_store::{self, Category, Data, Section};
use crate::sections;
use crate::ui::{self, MARGIN};

use super::media::MediaKind;

const PAGE_SIZE: usize = 15;
const PAUSE_MS: u64 = 1500;

pub struct Selection<T> {
    pub keys: Vec<T>,
    pub page: usize,
}

pub struct Entry<T> {
    pub key: T,
    pub status: &'static str,
    pub name: String,
    pub right: String,
    /// Counts toward the header's pending number.
    pub pending: bool,
    /// Selected by [A].
    pub select_all: bool,
    /// Draw an empty slot row before this entry.
    pub gap_before: bool,
}

pub struct Picker<'a> {
    pub title: &'a str,
    pub right_label: &'a str,
    pub action: &'a str,
    pub empty_message: &'a str,
}

struct Painted<T> {
    page: usize,
    pages: usize,
    keys: Vec<T>,
}

/// Paged pending-first picker. `prepare` rebuilds the entries from the session
/// on every loop, so resolved/fetched state is fresh after each batch.
/// Returns the selected keys, or None when the user presses B (or there is
/// nothing to list).
pub fn choose<T: Clone>(
    picker: &Picker,
    prepare: &mut dyn FnMut() -> Vec<Entry<T>>,
    start_page: usize,
) -> Option<Selection<T>> {
    let mut page = start_page;

    loop {
        let entries = prepare();
        let painted = paint(picker, &entries, page);
        page = painted.page;

        if painted.pages == 0 {
            sleep(Duration::from_millis(PAUSE_MS));
            return None;
        }

        let mut input = String::new();
        if std::io::stdin().read_line(&mut input).unwrap_or(0) == 0 {
            return None;
        }

        let choice = input.trim().to_uppercase();

        match choice.as_str() {
            "B" => return None,
            "" => {
                page = if page + 1 < painted.pages {
                    page + 1
                } else {
                    0
                };
            }
            "A" => {
                let keys: Vec<T> = entries
                    .iter()
                    .filter(|entry| entry.select_all)
                    .map(|entry| entry.key.clone())
                    .collect();

                if !keys.is_empty() {
                    paint(picker, &entries, page);
                    return Some(Selection { keys, page });
                }
            }
            _ => {
                let picked = parse_numbers(&choice, painted.keys.len());

                if picked.is_empty() {
                    println!("{MARGIN}Invalid choice.");
                    let _ = std::io::stdout().flush();
                    sleep(Duration::from_millis(500));
                } else {
                    let keys = picked
                        .iter()
                        .map(|number| painted.keys[number - 1].clone())
                        .collect();
                    paint(picker, &entries, page);
                    return Some(Selection { keys, page });
                }
            }
        }
    }
}

/// Category picker used by the fetch screens.
pub fn select(
    kind: MediaKind,
    portal: &str,
    mac: &str,
    start_page: usize,
) -> Option<Selection<String>> {
    let picker = Picker {
        title: title_of(kind),
        right_label: "Items",
        action: "Fetch",
        empty_message: "No categories available.",
    };

    let mut prepare = || {
        let data = session_store::load(portal, mac)
            .map(|record| record.data)
            .unwrap_or_default();
        category_entries(kind, &data)
    };

    choose(&picker, &mut prepare, start_page)
}

pub fn title_of(kind: MediaKind) -> &'static str {
    match kind {
        MediaKind::Live => "Fetch Channels",
        MediaKind::Vod => "VOD Categories",
        MediaKind::Series => "Series Categories",
    }
}

fn category_entries(kind: MediaKind, data: &Data) -> Vec<Entry<String>> {
    let mut entries: Vec<Entry<String>> = ordered(section_of(kind, data))
        .into_iter()
        .map(|category| Entry {
            key: category.id.clone(),
            status: status_of(category),
            name: category.title.chars().take(38).collect(),
            right: category.total_items.to_string(),
            pending: !category.fetched && !category.failed,
            select_all: !category.fetched,
            gap_before: false,
        })
        .collect();

    mark_gap(&mut entries);
    entries
}

/// Put one empty row between the pending/failed block and the first fetched
/// entry. The gap takes one of the 15 row slots on the page where it lands.
pub fn mark_gap<T>(entries: &mut [Entry<T>]) {
    if let Some(position) = entries.iter().position(|entry| entry.status == "[x]") {
        if position > 0 {
            entries[position].gap_before = true;
        }
    }
}

fn paint<T: Clone>(picker: &Picker, entries: &[Entry<T>], page: usize) -> Painted<T> {
    if entries.is_empty() {
        ui::clear();
        ui::header(&format!("{} — Page 1/1 — 0 of 0 pending", picker.title));
        println!();
        println!("{MARGIN}{}", picker.empty_message);
        let _ = std::io::stdout().flush();
        return Painted {
            page: 0,
            pages: 0,
            keys: Vec::new(),
        };
    }

    enum Slot<'a, T> {
        Item(&'a Entry<T>),
        Gap,
    }

    let mut slots: Vec<Slot<T>> = Vec::with_capacity(entries.len() + 1);
    for entry in entries {
        if entry.gap_before {
            slots.push(Slot::Gap);
        }
        slots.push(Slot::Item(entry));
    }

    let total = slots.len();
    let pages = total.div_ceil(PAGE_SIZE);
    let page = page.min(pages - 1);

    let start = page * PAGE_SIZE;
    let end = (start + PAGE_SIZE).min(total);
    let pending = entries.iter().filter(|entry| entry.pending).count();

    let mut rows = Vec::with_capacity(end - start);
    let mut keys = Vec::new();

    for slot in &slots[start..end] {
        match slot {
            Slot::Item(entry) => {
                keys.push(entry.key.clone());
                rows.push(sections::picker_menu::Row::Item {
                    number: keys.len(),
                    status: entry.status,
                    name: entry.name.clone(),
                    right: entry.right.clone(),
                });
            }
            Slot::Gap => rows.push(sections::picker_menu::Row::Gap),
        }
    }

    let selectable = keys.len();

    let title = format!(
        "{} — Page {}/{} — {} of {} pending",
        picker.title,
        page + 1,
        pages,
        pending,
        entries.len()
    );

    let footer = if pending > 0 {
        format!(
            "[Enter] Next page  |  [A] {} ALL  |  [1-{selectable}] Select #  |  [B] Back",
            picker.action
        )
    } else {
        format!("[Enter] Next page  |  [1-{selectable}] Select #  |  [B] Back")
    };

    ui::clear();
    ui::header(&title);
    sections::picker_menu::render(&rows, picker.right_label);
    ui::footer(&footer);

    Painted { page, pages, keys }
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

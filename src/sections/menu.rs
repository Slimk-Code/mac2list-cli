use crate::ui::{FRAME_WIDTH, MARGIN};

const KEY_WIDTH: usize = 4;
const LABEL_WIDTH: usize = 36;
const VALUE_WIDTH: usize = FRAME_WIDTH - KEY_WIDTH - LABEL_WIDTH;

enum Kind {
    Item,
    Section,
}

pub struct Row {
    kind: Kind,
    key: &'static str,
    label: String,
    value: String,
    gap_before: bool,
}

impl Row {
    pub fn item(key: &'static str, label: &str, value: &str) -> Self {
        Self {
            kind: Kind::Item,
            key,
            label: label.to_string(),
            value: value.to_string(),
            gap_before: false,
        }
    }

    pub fn section(label: &str) -> Self {
        Self {
            kind: Kind::Section,
            key: "",
            label: label.to_string(),
            value: String::new(),
            gap_before: false,
        }
    }

    pub fn gap(mut self) -> Self {
        self.gap_before = true;
        self
    }
}

/// Shared menu grid: key column, label, and right-aligned value column.
pub fn render(rows: &[Row], label_header: &str, value_header: &str) {
    let header = format!(
        "{:<KEY_WIDTH$}{:<LABEL_WIDTH$}{:>VALUE_WIDTH$}",
        "[#]", label_header, value_header
    );
    println!("{MARGIN}{header}");
    println!("{MARGIN}{}", "-".repeat(FRAME_WIDTH));

    for row in rows {
        if row.gap_before {
            println!();
        }

        match row.kind {
            Kind::Section => println!("{MARGIN}{}", row.label),
            Kind::Item => {
                let key = if row.key.is_empty() {
                    String::new()
                } else {
                    format!("[{}]", row.key)
                };
                let line = format!(
                    "{:<KEY_WIDTH$}{:<LABEL_WIDTH$}{:>VALUE_WIDTH$}",
                    key,
                    fit(&row.label, LABEL_WIDTH),
                    fit(&row.value, VALUE_WIDTH)
                );
                println!("{MARGIN}{line}");
            }
        }
    }
}

fn fit(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        return text.to_string();
    }

    let mut clipped: String = text.chars().take(width.saturating_sub(1)).collect();
    clipped.push('…');
    clipped
}

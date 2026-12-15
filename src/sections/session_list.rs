use crate::core::utils::domain_of;
use crate::ui::{FRAME_WIDTH, MARGIN};

const COL_NUMBER: usize = 4;
const COL_PROVIDER: usize = 33;
const COL_LIFETIME: usize = 10;
const COL_SPEED: usize = 10;

pub struct Row {
    pub kind: String,
    pub portal: String,
    pub mac: String,
    pub scraped: String,
    pub error: String,
    pub error_type: String,
    pub speed: String,
    pub lifetime: String,
    pub expiry: String,
}

pub fn render(rows: &[Row]) {
    let header = format!(
        "{:<n$}{:<p$}{:<i$}{:<h$}{}",
        "#",
        "Provider",
        "Lifetime",
        "Speed",
        "Expiry",
        n = COL_NUMBER,
        p = COL_PROVIDER,
        i = COL_LIFETIME,
        h = COL_SPEED
    );
    println!("{MARGIN}{header}");
    println!("{MARGIN}{}", "-".repeat(FRAME_WIDTH));

    for (index, row) in rows.iter().enumerate() {
        let provider = provider_label(&row.portal, &row.kind, &row.mac);
        let expiry = if row.error == "Yes" {
            row.error_type.as_str()
        } else if row.scraped == "No" {
            "pending"
        } else if row.expiry == "-" {
            "unknown"
        } else {
            row.expiry.as_str()
        };
        let line = format!(
            "{:<n$}{:<p$}{:<i$}{:<h$}{}",
            index + 1,
            provider,
            row.lifetime.as_str(),
            row.speed.as_str(),
            expiry,
            n = COL_NUMBER,
            p = COL_PROVIDER,
            i = COL_LIFETIME,
            h = COL_SPEED
        );
        println!("{MARGIN}{line}");
    }
}

/// `domain_account`, trimmed so the account suffix stays visible inside the column.
pub(crate) fn provider_label(portal: &str, kind: &str, account: &str) -> String {
    provider_label_fit(portal, kind, account, COL_PROVIDER)
}

pub(crate) fn provider_label_fit(portal: &str, kind: &str, account: &str, width: usize) -> String {
    let suffix = account_suffix(kind, account);
    let suffix_len = suffix.chars().count();

    if suffix.is_empty() {
        return domain_of(portal).chars().take(width).collect();
    }

    // No room for the domain: keep the account alone rather than a stray "_".
    if suffix_len + 1 >= width {
        return suffix.chars().take(width).collect();
    }

    let domain_room = width - suffix_len - 1;
    let domain: String = domain_of(portal).chars().take(domain_room).collect();

    format!("{domain}_{suffix}")
}

/// MAC sessions show the last 6 hex digits ("00:1A:79:AA:BB:CC" -> "AABBCC");
/// Xtream sessions show the username unchanged.
fn account_suffix(kind: &str, account: &str) -> String {
    if kind == "xtream" {
        return account.trim().to_string();
    }

    let digits: Vec<char> = account.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    let start = digits.len().saturating_sub(6);

    digits[start..].iter().collect::<String>().to_uppercase()
}

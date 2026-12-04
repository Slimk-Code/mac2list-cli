use super::Scan;

pub fn run(scan: &mut Scan) -> String {
    let phone = scan
        .portal
        .fetch_json("type=account_info&action=get_main_info&JsHttpRequest=1-xml")
        .ok()
        .and_then(|data| {
            data.get("js")
                .and_then(|js| js.get("phone"))
                .and_then(|phone| phone.as_str())
                .map(str::to_string)
        })
        .unwrap_or_default();

    match format_expiry(&phone) {
        Some(expiry) => {
            scan.expiry = expiry.clone();
            format!("[OK] expiry {expiry}.")
        }
        None => {
            scan.expiry = "unknown".to_string();
            "[!] expiry unknown.".to_string()
        }
    }
}

fn format_expiry(phone: &str) -> Option<String> {
    let mut parts = phone.split_whitespace();
    let month = parts.next()?;
    let day = parts.next()?.trim_end_matches(',');
    let year = parts.next()?.trim_end_matches(',');

    let month = match month {
        "January" => "01",
        "February" => "02",
        "March" => "03",
        "April" => "04",
        "May" => "05",
        "June" => "06",
        "July" => "07",
        "August" => "08",
        "September" => "09",
        "October" => "10",
        "November" => "11",
        "December" => "12",
        _ => return None,
    };

    let day: u32 = day.parse().ok()?;
    let year: u32 = year.parse().ok()?;

    if !(1..=31).contains(&day) {
        return None;
    }

    Some(format!("{day:02}/{month}/{year}"))
}

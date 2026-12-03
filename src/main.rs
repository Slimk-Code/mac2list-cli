mod core;
mod screens;
mod sections;
mod ui;

#[cfg(windows)]
fn use_utf8_console() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetConsoleOutputCP(code_page: u32) -> i32;
    }

    unsafe {
        SetConsoleOutputCP(65001);
    }
}

#[cfg(not(windows))]
fn use_utf8_console() {}

enum Screen {
    Mac,
    MacProvider { portal: String, mac: String },
    Xtream,
}

fn main() {
    use_utf8_console();
    let mut screen = Screen::Mac;

    loop {
        match &screen {
            Screen::Mac => screens::mac::render(),
            Screen::MacProvider { portal, mac } => screens::mac::provider::render(portal, mac),
            Screen::Xtream => screens::xtream::render(),
        }

        let mut input = String::new();
        if std::io::stdin().read_line(&mut input).unwrap_or(0) == 0 {
            break;
        }

        let choice = input.trim().to_uppercase();
        let mut next_screen = None;

        match &screen {
            Screen::Mac => match choice.as_str() {
                "N" => {
                    if let Some((portal, mac)) = screens::mac::new_session::run() {
                        let record = crate::core::session_store::SessionRecord::new(&portal, &mac);
                        if let Err(err) = crate::core::session_store::save(&record) {
                            println!("  [!] Could not save session: {err}");
                        }
                    }
                }
                "X" => next_screen = Some(Screen::Xtream),
                "Q" => break,
                other => next_screen = open_session(other),
            },
            Screen::MacProvider { .. } => match choice.as_str() {
                "B" => next_screen = Some(Screen::Mac),
                "Q" => break,
                _ => {}
            },
            Screen::Xtream => match choice.as_str() {
                "M" => next_screen = Some(Screen::Mac),
                "Q" => break,
                _ => {}
            },
        }

        if let Some(next) = next_screen {
            screen = next;
        }
    }
}

fn open_session(choice: &str) -> Option<Screen> {
    let index = choice.parse::<usize>().ok()?;
    if index == 0 {
        return None;
    }

    let sessions = crate::core::session_store::list().ok()?;
    let record = sessions.get(index - 1)?;
    let portal = record.session.portal.clone();
    let mac = record.session.mac.clone();

    if record.status.scraped == "Yes" {
        if record.status.error != "Yes" {
            return Some(provider_screen(portal, mac));
        }
        return Some(choice_screen(portal, mac));
    }

    run_scan(&portal, &mac);
    Some(Screen::Mac)
}

fn run_scan(portal: &str, mac: &str) {
    match screens::mac::scan::run(portal, mac) {
        Ok(()) => {
            let _ = crate::core::session_store::save_status(portal, mac, "Yes", "No", "-");
        }
        Err(error_type) => {
            let _ =
                crate::core::session_store::save_status(portal, mac, "Yes", "Yes", &error_type);
        }
    }
}

fn choice_screen(portal: String, mac: String) -> Screen {
    loop {
        screens::mac::draw();
        screens::mac::prompt_choice();

        let mut input = String::new();
        if std::io::stdin().read_line(&mut input).unwrap_or(0) == 0 {
            break;
        }

        match input.trim().to_uppercase().as_str() {
            "D" => {
                let _ = crate::core::session_store::delete(&portal, &mac);
                break;
            }
            "R" => {
                run_scan(&portal, &mac);
                break;
            }
            _ => break,
        }
    }

    Screen::Mac
}

fn provider_screen(portal: String, mac: String) -> Screen {
    Screen::MacProvider { portal, mac }
}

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
    MacProvider {
        portal: String,
        mac: String,
    },
    MacMedia {
        portal: String,
        mac: String,
        kind: screens::mac::media::MediaKind,
    },
    More {
        from_mac: bool,
        page: screens::more::Page,
    },
    Xtream,
    XtreamProvider {
        portal: String,
        username: String,
    },
    XtreamMedia {
        portal: String,
        username: String,
        kind: screens::xtream::media::MediaKind,
    },
}

fn main() {
    use_utf8_console();
    ui::set_window_title(ui::APP_NAME);
    let mut screen = Screen::Mac;
    let mut list_page = 0usize;

    loop {
        match &screen {
            Screen::Mac => {
                list_page = screens::mac::render(list_page);
            }
            Screen::More { from_mac, page } => screens::more::render(*from_mac, *page),
            Screen::MacProvider { portal, mac } => screens::mac::provider::render(portal, mac),
            Screen::MacMedia { portal, mac, kind } => {
                screens::mac::media::render(*kind, portal, mac)
            }
            Screen::Xtream => {
                list_page = screens::xtream::render(list_page);
            }
            Screen::XtreamProvider { portal, username } => {
                screens::xtream::provider::render(portal, username)
            }
            Screen::XtreamMedia {
                portal,
                username,
                kind,
            } => screens::xtream::media::render(*kind, portal, username),
        }

        let mut input = String::new();
        if std::io::stdin().read_line(&mut input).unwrap_or(0) == 0 {
            break;
        }

        let choice = input.trim().to_uppercase();
        let mut next_screen = None;

        match &screen {
            Screen::Mac => match choice.as_str() {
                "" => list_page = screens::mac::next_page(list_page),
                "N" => {
                    if let Some((portal, mac)) = screens::mac::new_session::run() {
                        let record = crate::core::session_store::SessionRecord::new(&portal, &mac);
                        match crate::core::session_store::save(&record) {
                            Ok(_) => {
                                run_scan(&portal, &mac);
                                list_page = 0;
                            }
                            Err(err) => println!("  [!] Could not save session: {err}"),
                        }
                    }
                }
                "M" => next_screen = Some(open_more(true, screens::more::Page::Hub)),
                "Q" => break,
                other => next_screen = open_session(other, &mut list_page),
            },
            Screen::More { from_mac, page } => match page {
                screens::more::Page::Hub => match choice.as_str() {
                    "1" => next_screen = Some(open_more(*from_mac, screens::more::Page::Search)),
                    "2" => next_screen = Some(open_more(*from_mac, screens::more::Page::Refresh)),
                    "3" => next_screen = Some(open_more(*from_mac, screens::more::Page::Settings)),
                    "4" => next_screen = Some(open_more(*from_mac, screens::more::Page::About)),
                    "X" if *from_mac => {
                        list_page = 0;
                        next_screen = Some(Screen::Xtream);
                    }
                    "M" if !*from_mac => {
                        list_page = 0;
                        next_screen = Some(Screen::Mac);
                    }
                    "B" => {
                        list_page = 0;
                        next_screen = Some(if *from_mac {
                            Screen::Mac
                        } else {
                            Screen::Xtream
                        });
                    }
                    _ => {}
                },
                screens::more::Page::Search => match choice.as_str() {
                    "" => screens::more::notice("Search categories"),
                    "B" => next_screen = Some(open_more(*from_mac, screens::more::Page::Hub)),
                    _ => {}
                },
                screens::more::Page::Refresh => match choice.as_str() {
                    "S" => screens::more::notice("Refresh providers"),
                    "B" => next_screen = Some(open_more(*from_mac, screens::more::Page::Hub)),
                    _ => {}
                },
                screens::more::Page::Settings => match choice.as_str() {
                    "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "D" => {
                        screens::more::notice("Settings")
                    }
                    "B" => next_screen = Some(open_more(*from_mac, screens::more::Page::Hub)),
                    _ => {}
                },
                screens::more::Page::About => {
                    if choice.as_str() == "B" {
                        next_screen = Some(open_more(*from_mac, screens::more::Page::Hub));
                    }
                }
            },
            Screen::MacProvider { portal, mac } => match choice.as_str() {
                "1" => {
                    let scraped_at = screens::mac::provider::scraped_at(portal, mac);

                    if scraped_at > 0 {
                        screens::mac::provider::render(portal, mac);
                        screens::mac::provider::prompt_rescrape();

                        let mut answer = String::new();
                        if std::io::stdin().read_line(&mut answer).unwrap_or(0) == 0 {
                            break;
                        }

                        let answer = answer.trim().to_lowercase();
                        if answer == "y" || answer == "yes" {
                            screens::mac::provider::run_scrape(portal, mac);
                        } else {
                            screens::mac::provider::skipped(scraped_at);
                        }
                    } else {
                        screens::mac::provider::run_scrape(portal, mac);
                    }
                }
                "2" | "3" | "4" => {
                    if screens::mac::provider::scraped_at(portal, mac) == 0 {
                        screens::mac::provider::scrape_first();
                    } else {
                        let kind = match choice.as_str() {
                            "2" => screens::mac::media::MediaKind::Live,
                            "3" => screens::mac::media::MediaKind::Vod,
                            _ => screens::mac::media::MediaKind::Series,
                        };

                        next_screen = Some(Screen::MacMedia {
                            portal: portal.clone(),
                            mac: mac.clone(),
                            kind,
                        });
                    }
                }
                "5" => {
                    screens::mac::provider::render(portal, mac);
                    screens::mac::provider::coming_soon("Download");
                }
                "6" => {
                    screens::mac::provider::render(portal, mac);
                    screens::mac::export::run(portal, mac);
                }
                "R" => {
                    run_scan(portal, mac);
                    list_page = 0;
                    next_screen = Some(Screen::Mac);
                }
                "D" => {
                    let _ = crate::core::session_store::delete(portal, mac);
                    list_page = 0;
                    next_screen = Some(Screen::Mac);
                }
                "B" => next_screen = Some(Screen::Mac),
                _ => {}
            },
            Screen::MacMedia { portal, mac, kind } => match choice.as_str() {
                "1" => screens::mac::fetch::run(*kind, portal, mac),
                "2" => match *kind {
                    screens::mac::media::MediaKind::Live | screens::mac::media::MediaKind::Vod => {
                        screens::mac::resolve::run(*kind, portal, mac)
                    }
                    screens::mac::media::MediaKind::Series => {
                        screens::mac::episodes::fetch(portal, mac)
                    }
                },
                "3" => match *kind {
                    screens::mac::media::MediaKind::Live | screens::mac::media::MediaKind::Vod => {
                        screens::watch::run(*kind, portal, mac, screens::watch::Provider::Mac)
                    }
                    screens::mac::media::MediaKind::Series => {
                        screens::mac::episodes::resolve(portal, mac)
                    }
                },
                "4" => {
                    if let screens::mac::media::MediaKind::Series = *kind {
                        screens::watch::run(*kind, portal, mac, screens::watch::Provider::Mac)
                    }
                }
                "B" => {
                    next_screen = Some(Screen::MacProvider {
                        portal: portal.clone(),
                        mac: mac.clone(),
                    })
                }
                _ => {}
            },
            Screen::Xtream => match choice.as_str() {
                "" => list_page = screens::xtream::next_page(list_page),
                "N" => {
                    if let Some((portal, username, password)) = screens::xtream::new_session::run()
                    {
                        let record = crate::core::session_store::SessionRecord::new_xtream(
                            &portal, &username, &password,
                        );
                        match crate::core::session_store::save(&record) {
                            Ok(_) => {
                                run_xtream_scan(&portal, &username);
                                list_page = 0;
                            }
                            Err(err) => println!("  [!] Could not save session: {err}"),
                        }
                    }
                }
                "M" => next_screen = Some(open_more(false, screens::more::Page::Hub)),
                "Q" => break,
                other => next_screen = open_xtream_session(other, &mut list_page),
            },
            Screen::XtreamProvider { portal, username } => match choice.as_str() {
                "1" => {
                    let scraped_at = screens::xtream::provider::scraped_at(portal, username);

                    if scraped_at > 0 {
                        screens::xtream::provider::render(portal, username);
                        screens::xtream::provider::prompt_rescrape();

                        let mut answer = String::new();
                        if std::io::stdin().read_line(&mut answer).unwrap_or(0) == 0 {
                            break;
                        }

                        let answer = answer.trim().to_lowercase();
                        if answer == "y" || answer == "yes" {
                            screens::xtream::provider::run_scrape(portal, username);
                        } else {
                            screens::xtream::provider::skipped(scraped_at);
                        }
                    } else {
                        screens::xtream::provider::run_scrape(portal, username);
                    }
                }
                "2" | "3" | "4" => {
                    if screens::xtream::provider::scraped_at(portal, username) == 0 {
                        screens::xtream::provider::scrape_first();
                    } else {
                        let kind = match choice.as_str() {
                            "2" => screens::xtream::media::MediaKind::Live,
                            "3" => screens::xtream::media::MediaKind::Vod,
                            _ => screens::xtream::media::MediaKind::Series,
                        };

                        next_screen = Some(Screen::XtreamMedia {
                            portal: portal.clone(),
                            username: username.clone(),
                            kind,
                        });
                    }
                }
                "5" => {
                    screens::xtream::provider::render(portal, username);
                    screens::xtream::provider::coming_soon("Download");
                }
                "6" => {
                    screens::xtream::provider::render(portal, username);
                    screens::xtream::export::run(portal, username);
                }
                "R" => {
                    run_xtream_scan(portal, username);
                    list_page = 0;
                    next_screen = Some(Screen::Xtream);
                }
                "D" => {
                    let _ = crate::core::session_store::delete(portal, username);
                    list_page = 0;
                    next_screen = Some(Screen::Xtream);
                }
                "B" => next_screen = Some(Screen::Xtream),
                _ => {}
            },
            Screen::XtreamMedia {
                portal,
                username,
                kind,
            } => match choice.as_str() {
                "B" => {
                    next_screen = Some(Screen::XtreamProvider {
                        portal: portal.clone(),
                        username: username.clone(),
                    })
                }
                "1" => screens::xtream::fetch::run(*kind, portal, username),
                "2" => match *kind {
                    screens::xtream::media::MediaKind::Live
                    | screens::xtream::media::MediaKind::Vod => {
                        screens::xtream::resolve::run(*kind, portal, username)
                    }
                    screens::xtream::media::MediaKind::Series => {
                        screens::xtream::episodes::fetch(portal, username)
                    }
                },
                "3" => match *kind {
                    screens::xtream::media::MediaKind::Live
                    | screens::xtream::media::MediaKind::Vod => screens::watch::run(
                        *kind,
                        portal,
                        username,
                        screens::watch::Provider::Xtream,
                    ),
                    screens::xtream::media::MediaKind::Series => {
                        screens::xtream::episodes::resolve(portal, username)
                    }
                },
                "4" => {
                    if let screens::xtream::media::MediaKind::Series = *kind {
                        screens::watch::run(
                            *kind,
                            portal,
                            username,
                            screens::watch::Provider::Xtream,
                        )
                    }
                }
                _ => {}
            },
        }

        if let Some(next) = next_screen {
            screen = next;
        }
    }
}

fn open_session(choice: &str, list_page: &mut usize) -> Option<Screen> {
    let local = choice.parse::<usize>().ok()?;
    if local == 0 {
        return None;
    }

    let sessions = crate::core::session_store::list("mac").ok()?;
    let start = *list_page * screens::mac::PAGE_SIZE;
    if start >= sessions.len() {
        return None;
    }

    let shown = (sessions.len() - start).min(screens::mac::PAGE_SIZE);
    if local > shown {
        return None;
    }

    let record = sessions.get(start + local - 1)?;
    let portal = record.session.portal.clone();
    let mac = record.session.mac.clone();

    let failed = record.status.error == "Yes";
    let pending = record.status.scraped != "Yes";

    if failed || pending {
        let reason = if failed {
            "your Provider is not working"
        } else {
            "this session has not been scanned"
        };
        return Some(choice_screen(portal, mac, *list_page, reason));
    }

    Some(provider_screen(portal, mac))
}

fn run_scan(portal: &str, mac: &str) {
    let outcome = screens::mac::scan::run(portal, mac);
    match &outcome.error {
        None => {
            let _ = crate::core::session_store::save_status(
                portal,
                mac,
                crate::core::session_store::StatusUpdate {
                    scraped: "Yes",
                    error: "No",
                    error_type: "-",
                    health: &outcome.health,
                    lifetime: &outcome.lifetime,
                    speed: &outcome.speed,
                    expiry: &outcome.expiry,
                },
            );
        }
        Some(error_type) => {
            let _ = crate::core::session_store::save_status(
                portal,
                mac,
                crate::core::session_store::StatusUpdate {
                    scraped: "Yes",
                    error: "Yes",
                    error_type,
                    health: &outcome.health,
                    lifetime: "-",
                    speed: "-",
                    expiry: "-",
                },
            );
        }
    }
}

fn choice_screen(portal: String, mac: String, page: usize, reason: &str) -> Screen {
    screens::mac::draw(page);
    screens::mac::prompt_choice(reason);

    let mut input = String::new();
    std::io::stdin().read_line(&mut input).unwrap();

    match input.trim().to_uppercase().as_str() {
        "D" => {
            let _ = crate::core::session_store::delete(&portal, &mac);
        }
        "R" => {
            run_scan(&portal, &mac);
        }
        _ => {}
    }

    Screen::Mac
}

fn open_more(from_mac: bool, page: screens::more::Page) -> Screen {
    Screen::More { from_mac, page }
}

fn provider_screen(portal: String, mac: String) -> Screen {
    Screen::MacProvider { portal, mac }
}

fn open_xtream_session(choice: &str, list_page: &mut usize) -> Option<Screen> {
    let local = choice.parse::<usize>().ok()?;
    if local == 0 {
        return None;
    }

    let sessions = crate::core::session_store::list("xtream").ok()?;
    let start = *list_page * screens::xtream::PAGE_SIZE;
    if start >= sessions.len() {
        return None;
    }

    let shown = (sessions.len() - start).min(screens::xtream::PAGE_SIZE);
    if local > shown {
        return None;
    }

    let record = sessions.get(start + local - 1)?;
    let portal = record.session.portal.clone();
    let username = record.session.mac.clone();

    let failed = record.status.error == "Yes";
    let pending = record.status.scraped != "Yes";

    if failed || pending {
        let reason = if failed {
            "your Provider is not working"
        } else {
            "this session has not been scanned"
        };
        return Some(xtream_choice_screen(portal, username, *list_page, reason));
    }

    Some(xtream_provider_screen(portal, username))
}

fn xtream_provider_screen(portal: String, username: String) -> Screen {
    Screen::XtreamProvider { portal, username }
}

fn run_xtream_scan(portal: &str, username: &str) {
    let outcome = screens::xtream::scan::run(portal, username);

    match &outcome.error {
        None => {
            let _ = crate::core::session_store::save_status(
                portal,
                username,
                crate::core::session_store::StatusUpdate {
                    scraped: "Yes",
                    error: "No",
                    error_type: "-",
                    health: &outcome.health,
                    lifetime: &outcome.lifetime,
                    speed: &outcome.speed,
                    expiry: &outcome.expiry,
                },
            );
        }
        Some(error_type) => {
            let _ = crate::core::session_store::save_status(
                portal,
                username,
                crate::core::session_store::StatusUpdate {
                    scraped: "Yes",
                    error: "Yes",
                    error_type,
                    health: &outcome.health,
                    lifetime: "-",
                    speed: "-",
                    expiry: "-",
                },
            );
        }
    }
}

fn xtream_choice_screen(portal: String, username: String, page: usize, reason: &str) -> Screen {
    screens::xtream::draw(page);
    screens::xtream::prompt_choice(reason);

    let mut input = String::new();
    std::io::stdin().read_line(&mut input).unwrap();

    match input.trim().to_uppercase().as_str() {
        "D" => {
            let _ = crate::core::session_store::delete(&portal, &username);
        }
        "R" => {
            run_xtream_scan(&portal, &username);
        }
        _ => {}
    }

    Screen::Xtream
}

use serde_json::Value;

use super::mac_portal::MacPortal;
use super::session_store;
use super::xtream_portal::XtreamPortal;

pub enum Client {
    Mac(MacPortal),
    Xtream(XtreamPortal),
}

impl Client {
    pub fn new(portal: &str, account: &str) -> Self {
        match session_store::load(portal, account) {
            Some(record) if record.session.kind == "xtream" => Client::Xtream(XtreamPortal::new(
                portal,
                &record.session.mac,
                &record.session.password,
            )),
            _ => Client::Mac(MacPortal::new(portal, account)),
        }
    }

    pub fn handshake(&mut self) -> Result<(), String> {
        match self {
            Client::Mac(portal) => portal.handshake(),
            Client::Xtream(portal) => portal.handshake(),
        }
    }

    pub fn fetch_json(&self, query: &str) -> Result<Value, String> {
        match self {
            Client::Mac(portal) => portal.fetch_json(query),
            Client::Xtream(portal) => portal.fetch_json(query),
        }
    }

    pub fn fetch_json_pairs(&self, params: &[(&str, &str)]) -> Result<Value, String> {
        match self {
            Client::Mac(portal) => portal.fetch_json_pairs(params),
            Client::Xtream(portal) => portal.fetch_json_pairs(params),
        }
    }
}

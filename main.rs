#![allow(dead_code)] // VLC status helpers are kept for later use but no longer drive reconnects.

use axum::{
    body::Body,
    extract::State,
    response::Response,
    routing::get,
    Router,
};
use bytes::Bytes;
use futures_util::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    io::{self, Write},
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use tokio::{
    fs::File,
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    process::{Child, Command},
    sync::watch,
    time::sleep,
};

const LOCAL_URL: &str = "http://127.0.0.1:8765/live.ts";

const VLC_HTTP_URL: &str = "http://127.0.0.1:8080/requests/status.json";
const VLC_HTTP_PASSWORD: &str = "stream_reconnector_local_4212";

const FORWARDER_CHECK_INTERVAL: u64 = 1;
const STABLE_TIME_LIMIT: u64 = 2;

const PLAYLIST_NAME: &str = "playlist.m3u8";

// Re-stamping: each saved file continues the timeline of the previous one,
// separated by this gap (27 MHz ticks, 40 ms).
const RESTAMP_GAP_TICKS: u64 = 1_080_000;

const PCR_MODULUS: u64 = (1u64 << 33) * 300;
const TS_MASK_33: u64 = (1u64 << 33) - 1;

// ---------------------------------------------------------------------------
// Settings (settings.json next to the exe, read once at startup)
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
struct Settings {
    // Gap between connections: wait this long after a connection closes, then connect again.
    wait_after_end_seconds: f64,
    // Trim: a new file may repeat at most this many seconds of the previous one.
    max_overlap_seconds: f64,
    // live.ts starts sending this long after the first saved byte of file 1.
    start_delay_seconds: u64,
    // If no keyframe shows up this long after the cut point, cut at the next packet.
    keyframe_fallback_seconds: f64,
    // Pause before retrying after a connection that saved nothing.
    retry_delay_seconds: u64,
    // Adaptive file rotation: base wall-clock interval for each file.
    rotate_base_seconds: f64,
    // If PCR/wall factor is above this, grow the file longer than base.
    rotate_factor_threshold: f64,
    // Extra multiplier applied when factor is high.
    rotate_growth_multiplier: f64,
    // Hard caps for adaptive rotation.
    rotate_min_seconds: f64,
    rotate_max_seconds: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            wait_after_end_seconds: 3.0,
            max_overlap_seconds: 3.0,
            start_delay_seconds: 5,
            keyframe_fallback_seconds: 5.0,
            retry_delay_seconds: 2,
            rotate_base_seconds: 30.0,
            rotate_factor_threshold: 1.0,
            rotate_growth_multiplier: 1.2,
            rotate_min_seconds: 10.0,
            rotate_max_seconds: 90.0,
        }
    }
}

fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn check_setting(name: &str, value: &mut f64, default: f64) {
    if !(value.is_finite() && *value >= 0.0) {
        println!("[WARN] settings: {name} is invalid -> using the default ({default})");
        *value = default;
    }
}

fn load_settings() -> Settings {
    let path = exe_dir().join("settings.json");
    let defaults = Settings::default();

    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(_) => {
            // First run: write the defaults so they can be edited.
            if let Ok(json) = serde_json::to_string_pretty(&defaults) {
                match std::fs::write(&path, json) {
                    Ok(()) => println!("[INFO] Created {} with the default settings", path.display()),
                    Err(error) => println!("[WARN] Cannot create {}: {error}", path.display()),
                }
            }

            return defaults;
        }
    };

    let mut settings: Settings = match serde_json::from_str(&text) {
        Ok(settings) => settings,
        Err(error) => {
            println!(
                "[WARN] {} is not valid ({error}) -> using the default settings",
                path.display()
            );
            return defaults;
        }
    };

    check_setting("wait_after_end_seconds", &mut settings.wait_after_end_seconds, defaults.wait_after_end_seconds);
    check_setting("max_overlap_seconds", &mut settings.max_overlap_seconds, defaults.max_overlap_seconds);
    check_setting("keyframe_fallback_seconds", &mut settings.keyframe_fallback_seconds, defaults.keyframe_fallback_seconds);
    check_setting("rotate_base_seconds", &mut settings.rotate_base_seconds, defaults.rotate_base_seconds);
    check_setting("rotate_factor_threshold", &mut settings.rotate_factor_threshold, defaults.rotate_factor_threshold);
    check_setting("rotate_growth_multiplier", &mut settings.rotate_growth_multiplier, defaults.rotate_growth_multiplier);
    check_setting("rotate_min_seconds", &mut settings.rotate_min_seconds, defaults.rotate_min_seconds);
    check_setting("rotate_max_seconds", &mut settings.rotate_max_seconds, defaults.rotate_max_seconds);

    settings
}

#[derive(Clone, Copy, PartialEq)]
enum FileStatus {
    Writing,
    Done,
    Abandoned,
}

struct FileEntry {
    name: String,
    status: FileStatus,
}

struct Shared {
    dir: PathBuf,
    settings: Settings,
    request_count: AtomicU64,
    // Bumped whenever data is written, a file changes status or live.ts is opened again,
    // so waiting live.ts streams wake up.
    signal_tx: watch::Sender<u64>,
    // Files in download order; live.ts follows them while they are still growing.
    files: Mutex<Vec<FileEntry>>,
    // When the very first byte was saved (used for the start delay).
    first_byte_at: Mutex<Option<Instant>>,
}

type AppState = Arc<Shared>;

impl Shared {
    fn new(dir: PathBuf, settings: Settings) -> Self {
        let (signal_tx, _) = watch::channel(0u64);
        Self {
            dir,
            settings,
            request_count: AtomicU64::new(0),
            signal_tx,
            files: Mutex::new(Vec::new()),
            first_byte_at: Mutex::new(None),
        }
    }

    fn notify(&self) {
        self.signal_tx.send_modify(|v| *v = v.wrapping_add(1));
    }

    fn mark_first_byte(&self) {
        let mut at = self.first_byte_at.lock().unwrap();

        if at.is_none() {
            *at = Some(Instant::now());
        }
    }
}

fn playlist_path(dir: &PathBuf) -> PathBuf {
    dir.join(PLAYLIST_NAME)
}

// Writes the playlist through a temp file so live.ts never reads a half-written playlist.
// Each entry is (file name, duration in seconds from PCR).
async fn write_playlist(dir: &PathBuf, files: &[(String, f64)]) -> io::Result<()> {
    let longest = files.iter().map(|(_, d)| *d).fold(0.0f64, f64::max);
    let target = (longest.ceil() as u64).max(1);

    let mut text = String::from("#EXTM3U\n#EXT-X-VERSION:3\n");
    text.push_str(&format!("#EXT-X-TARGETDURATION:{target}\n"));
    text.push_str("#EXT-X-MEDIA-SEQUENCE:0\n#EXT-X-PLAYLIST-TYPE:VOD\n");

    for (name, duration) in files {
        text.push_str(&format!("#EXTINF:{duration:.3},\n{name}\n"));
    }

    text.push_str("#EXT-X-ENDLIST\n");

    let tmp = dir.join(format!("{PLAYLIST_NAME}.tmp"));
    tokio::fs::write(&tmp, text).await?;
    tokio::fs::rename(&tmp, playlist_path(dir)).await
}

async fn read_playlist(dir: &PathBuf) -> Vec<String> {
    match tokio::fs::read_to_string(playlist_path(dir)).await {
        Ok(text) => text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .map(String::from)
            .collect(),
        Err(_) => Vec::new(),
    }
}

async fn stream_handler(State(state): State<AppState>) -> Response {
    let my_id = state.request_count.fetch_add(1, Ordering::SeqCst) + 1;

    if my_id > 1 {
        println!();
        println!("[INFO] live.ts opened again -> playing from the first file...");
        // Wake the previous live.ts stream so it can see it was replaced.
        state.notify();
    }

    let mut signal_rx = state.signal_tx.subscribe();

    let stream = async_stream::stream! {
        let mut buffer = vec![0u8; 64 * 1024];
        let mut next_index = 0usize;
        let mut open_file: Option<File> = None;

        // Head start: send nothing until start_delay_seconds after the first saved byte of file 1
        // (no wait at all when that moment is already long past).
        let mut head_start_done = false;

        loop {
            if state.request_count.load(Ordering::SeqCst) != my_id {
                break;
            }

            if !head_start_done {
                let ready = match *state.first_byte_at.lock().unwrap() {
                    Some(at) => at.elapsed() >= Duration::from_secs(state.settings.start_delay_seconds),
                    None => false,
                };

                if ready {
                    head_start_done = true;
                } else {
                    tokio::select! {
                        _ = signal_rx.changed() => {}
                        _ = sleep(Duration::from_millis(100)) => {}
                    }
                }

                continue;
            }

            // The file to play now (it may still be downloading).
            let entry = {
                let files = state.files.lock().unwrap();
                files.get(next_index).map(|f| (f.name.clone(), f.status))
            };

            let (name, status) = match entry {
                Some(entry) => entry,
                None => {
                    tokio::select! {
                        _ = signal_rx.changed() => {}
                        _ = sleep(Duration::from_millis(100)) => {}
                    }
                    continue;
                }
            };

            if status == FileStatus::Abandoned {
                open_file = None;
                next_index += 1;
                continue;
            }

            if open_file.is_none() {
                let path = state.dir.join(&name);

                let has_data = tokio::fs::metadata(&path)
                    .await
                    .map(|m| m.len() > 0)
                    .unwrap_or(false);

                if !has_data {
                    if status == FileStatus::Done {
                        next_index += 1;
                    } else {
                        tokio::select! {
                            _ = signal_rx.changed() => {}
                            _ = sleep(Duration::from_millis(100)) => {}
                        }
                    }
                    continue;
                }

                match File::open(&path).await {
                    Ok(file) => {
                        println!("[PLAY] Sending {name} to VLC");
                        open_file = Some(file);
                    }
                    Err(error) => {
                        println!("[ERROR] Cannot open {}: {error}", path.display());
                        break;
                    }
                }
            }

            // `status` was read before this read: if it was Done and nothing is left, the file is finished.
            if let Some(file) = open_file.as_mut() {
                match file.read(&mut buffer).await {
                    Ok(0) => {
                        if status == FileStatus::Done {
                            open_file = None;
                            next_index += 1;
                        } else {
                            tokio::select! {
                                _ = signal_rx.changed() => {}
                                _ = sleep(Duration::from_millis(100)) => {}
                            }
                        }
                    }
                    Ok(n) => {
                        yield Ok::<Bytes, io::Error>(Bytes::copy_from_slice(&buffer[..n]));
                    }
                    Err(error) => {
                        yield Err(error);
                        break;
                    }
                }
            }
        }
    };

    Response::builder()
        .header("Content-Type", "video/mp2t")
        .header("Cache-Control", "no-cache")
        .body(Body::from_stream(stream))
        .unwrap()
}


fn adaptive_rotate_target_seconds(settings: &Settings, wall_seconds: f64, pcr_seconds: f64) -> f64 {
    if wall_seconds <= 0.0 {
        return settings.rotate_base_seconds.clamp(settings.rotate_min_seconds, settings.rotate_max_seconds);
    }

    let factor = pcr_seconds / wall_seconds;

    if factor <= settings.rotate_factor_threshold {
        return settings.rotate_base_seconds.clamp(settings.rotate_min_seconds, settings.rotate_max_seconds);
    }

    let grown = settings.rotate_base_seconds * settings.rotate_growth_multiplier * factor;
    grown.clamp(settings.rotate_min_seconds, settings.rotate_max_seconds)
}

fn to_mb(bytes: u64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

// PCR tracking only. It never modifies the bytes forwarded to VLC.
struct PcrTracker {
    pending: Vec<u8>,
    pcr_pid: Option<u16>,
    previous_pcr: Option<u64>,
    elapsed_ticks: u64,
    samples: u64,
}

impl PcrTracker {
    fn new() -> Self {
        Self {
            pending: Vec::new(),
            pcr_pid: None,
            previous_pcr: None,
            elapsed_ticks: 0,
            samples: 0,
        }
    }

    fn feed(&mut self, data: &[u8]) {
        self.pending.extend_from_slice(data);

        loop {
            if self.pending.len() < 376 {
                break;
            }

            let sync_position = match self.pending.iter().position(|&b| b == 0x47) {
                Some(position) => position,
                None => {
                    let keep = self.pending.len().saturating_sub(187);
                    self.pending.drain(..keep);
                    break;
                }
            };

            if sync_position > 0 {
                self.pending.drain(..sync_position);
            }

            if self.pending.len() < 376 {
                break;
            }

            if self.pending[188] != 0x47 {
                self.pending.drain(..1);
                continue;
            }

            let packet = self.pending[..188].to_vec();
            self.process_packet(&packet);
            self.pending.drain(..188);
        }
    }

    fn process_packet(&mut self, packet: &[u8]) {
        if packet.len() != 188 || packet[0] != 0x47 {
            return;
        }

        let pid = (((packet[1] & 0x1F) as u16) << 8)
            | packet[2] as u16;

        let adaptation_control = (packet[3] >> 4) & 0x03;

        if adaptation_control != 2 && adaptation_control != 3 {
            return;
        }

        let adaptation_length = packet[4] as usize;

        if adaptation_length < 7 || adaptation_length > 183 {
            return;
        }

        let flags = packet[5];

        if flags & 0x10 == 0 {
            return;
        }

        if let Some(selected_pid) = self.pcr_pid {
            if pid != selected_pid {
                return;
            }
        } else {
            self.pcr_pid = Some(pid);
        }

        let b = &packet[6..12];

        let base = ((b[0] as u64) << 25)
            | ((b[1] as u64) << 17)
            | ((b[2] as u64) << 9)
            | ((b[3] as u64) << 1)
            | ((b[4] as u64) >> 7);

        let extension = (((b[4] & 0x01) as u64) << 8)
            | b[5] as u64;

        let current_pcr = base * 300 + extension;

        const PCR_MODULUS: u64 = (1u64 << 33) * 300;

        // Handle an MPEG-TS discontinuity without counting it as content time.
        if flags & 0x80 != 0 {
            self.previous_pcr = Some(current_pcr);
            self.samples += 1;
            return;
        }

        if let Some(previous) = self.previous_pcr {
            let difference = if current_pcr >= previous {
                current_pcr - previous
            } else {
                PCR_MODULUS - previous + current_pcr
            };

            self.elapsed_ticks += difference;
        }

        self.previous_pcr = Some(current_pcr);
        self.samples += 1;
    }

    fn content_seconds(&self) -> Option<f64> {
        if self.samples < 2 {
            return None;
        }

        Some(self.elapsed_ticks as f64 / 27_000_000.0)
    }
}

// Rewrites PCR, PTS/DTS and continuity counters so each saved file continues
// exactly where the previous one ended. No decoding or encoding: only a few bytes
// inside the packets are changed. The first file is saved untouched.
struct Restamper {
    pending: Vec<u8>,
    held: Vec<u8>,
    synced: bool,
    rewrite: bool,
    offset_ticks: u64,
    pcr_pid: Option<u16>,
    last_in_pcr: Option<u64>,
    prev_last_in_pcr: Option<u64>,
    last_out_pcr: Option<u64>,
    join_seconds: Option<f64>,
    continuity: HashMap<u16, u8>,
    skipping: bool,
    skip_threshold: u64,
    cur_pcr: Option<u64>,
    first_seen_pcr: Option<u64>,
    trimmed_ticks: u64,
    max_overlap_ticks: u64,
    fallback_ticks: i64,
}

impl Restamper {
    fn new(max_overlap_seconds: f64, keyframe_fallback_seconds: f64) -> Self {
        Self {
            pending: Vec::new(),
            held: Vec::new(),
            synced: true,
            rewrite: false,
            offset_ticks: 0,
            pcr_pid: None,
            last_in_pcr: None,
            prev_last_in_pcr: None,
            last_out_pcr: None,
            join_seconds: None,
            continuity: HashMap::new(),
            skipping: false,
            skip_threshold: 0,
            cur_pcr: None,
            first_seen_pcr: None,
            trimmed_ticks: 0,
            max_overlap_ticks: (max_overlap_seconds * 27_000_000.0) as u64,
            fallback_ticks: (keyframe_fallback_seconds * 27_000_000.0) as i64,
        }
    }

    // Call at the start of every connection.
    fn start_file(&mut self) {
        self.pending.clear();
        self.held.clear();
        self.offset_ticks = 0;
        self.prev_last_in_pcr = self.last_in_pcr;
        self.join_seconds = None;
        self.skipping = false;
        self.cur_pcr = None;
        self.first_seen_pcr = None;
        self.trimmed_ticks = 0;
        // Files after the first wait for their first PCR to compute the offset.
        self.synced = self.last_out_pcr.is_none();
    }

    // Original first PCR minus original last PCR of the previous file:
    // positive = gap (content skipped), negative = overlap (content repeated).
    // After the trim, so it is never below -max_overlap_seconds (unless no keyframe was found in time).
    fn join_seconds(&self) -> Option<f64> {
        self.join_seconds
    }

    // Seconds dropped from the head of this file because they repeated the previous file.
    fn trimmed_seconds(&self) -> f64 {
        self.trimmed_ticks as f64 / 27_000_000.0
    }

    fn feed(&mut self, data: &[u8]) -> Vec<u8> {
        self.pending.extend_from_slice(data);

        let mut out = Vec::with_capacity(data.len());
        let mut pos = 0usize;

        while self.pending.len() - pos >= 376 {
            if self.pending[pos] != 0x47 || self.pending[pos + 188] != 0x47 {
                pos += 1;
                continue;
            }

            let mut packet = [0u8; 188];
            packet.copy_from_slice(&self.pending[pos..pos + 188]);
            pos += 188;

            self.process_packet(&mut packet, &mut out);
        }

        self.pending.drain(..pos);

        out
    }

    // Call when the connection ends: flushes the last whole packets.
    fn finish(&mut self) -> Vec<u8> {
        let mut out = Vec::new();

        let mut pos = 0usize;

        while self.pending.len() - pos >= 188 {
            if self.pending[pos] != 0x47 {
                pos += 1;
                continue;
            }

            let mut packet = [0u8; 188];
            packet.copy_from_slice(&self.pending[pos..pos + 188]);
            pos += 188;

            self.process_packet(&mut packet, &mut out);
        }

        self.pending.clear();

        // The file ended before any PCR was seen: write what was held, unchanged offset.
        if !self.synced {
            self.synced = true;

            let held = std::mem::take(&mut self.held);

            for chunk in held.chunks_exact(188) {
                let mut packet = [0u8; 188];
                packet.copy_from_slice(chunk);
                self.emit(&mut packet, &mut out);
            }
        }

        out
    }

    fn process_packet(&mut self, packet: &mut [u8; 188], out: &mut Vec<u8>) {
        if self.synced {
            self.emit(packet, out);
            return;
        }

        if self.skipping {
            self.skip_packet(packet, out);
            return;
        }

        match self.packet_pcr(packet) {
            Some(first_pcr) => {
                self.first_seen_pcr = Some(first_pcr);
                self.cur_pcr = Some(first_pcr);

                let max_overlap = self.max_overlap_ticks;

                let too_much_overlap = match self.prev_last_in_pcr {
                    Some(previous) => signed_ticks(first_pcr, previous) < -(max_overlap as i64),
                    None => false,
                };

                if too_much_overlap {
                    // Drop the head until the overlap is down to max_overlap_seconds.
                    let previous = self.prev_last_in_pcr.unwrap_or(0);
                    self.skip_threshold = (previous + PCR_MODULUS - max_overlap) % PCR_MODULUS;
                    self.skipping = true;
                    self.held.clear();
                    self.skip_packet(packet, out);
                    return;
                }

                self.sync(first_pcr);

                let held = std::mem::take(&mut self.held);

                for chunk in held.chunks_exact(188) {
                    let mut held_packet = [0u8; 188];
                    held_packet.copy_from_slice(chunk);
                    self.emit(&mut held_packet, out);
                }

                self.emit(packet, out);
            }

            None => self.held.extend_from_slice(packet),
        }
    }

    // Drops packets until the cut point is reached, then starts the file on a video keyframe.
    fn skip_packet(&mut self, packet: &mut [u8; 188], out: &mut Vec<u8>) {
        if let Some(pcr) = self.packet_pcr(packet) {
            self.cur_pcr = Some(pcr);
        }

        let current = match self.cur_pcr {
            Some(pcr) => pcr,
            None => return,
        };

        let past = signed_ticks(current, self.skip_threshold);

        if past < 0 {
            return;
        }

        let fallback = self.fallback_ticks;

        if is_keyframe_start(packet) || past > fallback {
            let first = self.first_seen_pcr.unwrap_or(current);

            self.trimmed_ticks = signed_ticks(current, first).max(0) as u64;
            self.skipping = false;

            self.sync(current);
            self.emit(packet, out);
        }
    }

    fn sync(&mut self, first_pcr: u64) {
        let target = (self.last_out_pcr.unwrap_or(0) + RESTAMP_GAP_TICKS) % PCR_MODULUS;
        let offset = (target + PCR_MODULUS - first_pcr) % PCR_MODULUS;

        // Multiple of 300 so PCR base (90 kHz) and PTS/DTS can use the same shift.
        self.offset_ticks = offset / 300 * 300;
        self.rewrite = true;
        self.synced = true;

        if let Some(previous) = self.prev_last_in_pcr {
            let difference = (first_pcr + PCR_MODULUS - previous) % PCR_MODULUS;

            let signed = if difference > PCR_MODULUS / 2 {
                -((PCR_MODULUS - difference) as f64)
            } else {
                difference as f64
            };

            self.join_seconds = Some(signed / 27_000_000.0);
        }
    }

    // Returns the original PCR if this packet carries one on the PCR PID.
    fn packet_pcr(&mut self, packet: &[u8; 188]) -> Option<u64> {
        let adaptation = (packet[3] >> 4) & 0x03;

        if adaptation != 2 && adaptation != 3 {
            return None;
        }

        if packet[4] < 7 || packet[5] & 0x10 == 0 {
            return None;
        }

        let pid = (((packet[1] & 0x1F) as u16) << 8) | packet[2] as u16;

        match self.pcr_pid {
            Some(selected) if selected != pid => return None,
            None => self.pcr_pid = Some(pid),
            _ => {}
        }

        let b = &packet[6..12];

        let base = ((b[0] as u64) << 25)
            | ((b[1] as u64) << 17)
            | ((b[2] as u64) << 9)
            | ((b[3] as u64) << 1)
            | ((b[4] as u64) >> 7);

        let extension = (((b[4] & 0x01) as u64) << 8) | b[5] as u64;

        Some(base * 300 + extension)
    }

    fn emit(&mut self, packet: &mut [u8; 188], out: &mut Vec<u8>) {
        let pid = (((packet[1] & 0x1F) as u16) << 8) | packet[2] as u16;
        let adaptation = (packet[3] >> 4) & 0x03;
        let shift = self.offset_ticks / 300;

        // PCR
        if let Some(original) = self.packet_pcr(packet) {
            self.last_in_pcr = Some(original);

            if self.rewrite {
                let base = original / 300;
                let extension = original % 300;
                let new_base = (base + shift) & TS_MASK_33;

                let b = &mut packet[6..12];
                b[0] = (new_base >> 25) as u8;
                b[1] = (new_base >> 17) as u8;
                b[2] = (new_base >> 9) as u8;
                b[3] = (new_base >> 1) as u8;
                b[4] = (b[4] & 0x7E) | (((new_base & 1) as u8) << 7) | ((extension >> 8) as u8 & 0x01);
                b[5] = extension as u8;

                self.last_out_pcr = Some(new_base * 300 + extension);
            } else {
                self.last_out_pcr = Some(original);
            }
        }

        // PTS / DTS
        if self.rewrite && packet[1] & 0x40 != 0 && adaptation & 0x01 != 0 {
            let start = if adaptation == 3 { 5 + packet[4] as usize } else { 4 };

            if start + 9 <= 188
                && packet[start] == 0
                && packet[start + 1] == 0
                && packet[start + 2] == 1
            {
                let stream_id = packet[start + 3];

                if (0xC0..=0xEF).contains(&stream_id) || stream_id == 0xBD {
                    let flags = packet[start + 7] >> 6;

                    if flags & 0x02 != 0 && start + 14 <= 188 {
                        shift_timestamp(&mut packet[start + 9..start + 14], shift);
                    }

                    if flags == 0x03 && start + 19 <= 188 {
                        shift_timestamp(&mut packet[start + 14..start + 19], shift);
                    }
                }
            }
        }

        // Continuity counter
        if pid != 0x1FFF {
            let has_payload = adaptation & 0x01 != 0;

            let counter = if self.rewrite {
                match self.continuity.get(&pid).copied() {
                    Some(last) => {
                        let next = if has_payload { (last + 1) & 0x0F } else { last };
                        packet[3] = (packet[3] & 0xF0) | next;
                        next
                    }
                    None => packet[3] & 0x0F,
                }
            } else {
                packet[3] & 0x0F
            };

            self.continuity.insert(pid, counter);
        }

        out.extend_from_slice(packet);
    }
}

// a - b on the 27 MHz PCR clock, wrap-around aware (negative = a is before b).
fn signed_ticks(a: u64, b: u64) -> i64 {
    let difference = (a + PCR_MODULUS - b) % PCR_MODULUS;

    if difference > PCR_MODULUS / 2 {
        -((PCR_MODULUS - difference) as i64)
    } else {
        difference as i64
    }
}

// A video PES start with the random-access flag = the first packet of a keyframe.
fn is_keyframe_start(packet: &[u8; 188]) -> bool {
    if packet[1] & 0x40 == 0 {
        return false;
    }

    if (packet[3] >> 4) & 0x03 != 0x03 {
        return false;
    }

    if packet[4] == 0 || packet[5] & 0x40 == 0 {
        return false;
    }

    let start = 5 + packet[4] as usize;

    if start + 4 > 188 {
        return false;
    }

    packet[start] == 0
        && packet[start + 1] == 0
        && packet[start + 2] == 1
        && (0xE0..=0xEF).contains(&packet[start + 3])
}

// Adds `shift` (90 kHz ticks) to a 5-byte PES timestamp, keeping its marker bits.
fn shift_timestamp(b: &mut [u8], shift: u64) {
    let value = (((b[0] >> 1) & 0x07) as u64) << 30
        | (b[1] as u64) << 22
        | ((b[2] >> 1) as u64) << 15
        | (b[3] as u64) << 7
        | (b[4] >> 1) as u64;

    let new_value = (value + shift) & TS_MASK_33;

    b[0] = (b[0] & 0xF0) | ((((new_value >> 30) & 0x07) as u8) << 1) | 1;
    b[1] = (new_value >> 22) as u8;
    b[2] = ((((new_value >> 15) & 0x7F) as u8) << 1) | 1;
    b[3] = (new_value >> 7) as u8;
    b[4] = (((new_value & 0x7F) as u8) << 1) | 1;
}

fn extract_json_number(body: &str, key: &str) -> Option<f64> {
    let pattern = format!("\"{}\"", key);
    let (_, remaining) = body.split_once(&pattern)?;
    let (_, remaining) = remaining.split_once(':')?;

    let value = remaining.trim_start();

    let number: String = value
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .collect();

    number.parse::<f64>().ok()
}

fn extract_json_string(body: &str, key: &str) -> Option<String> {
    let pattern = format!("\"{}\"", key);
    let (_, remaining) = body.split_once(&pattern)?;
    let (_, remaining) = remaining.split_once(':')?;

    let value = remaining.trim_start().strip_prefix('"')?;
    let (text, _) = value.split_once('"')?;

    Some(text.to_string())
}

struct VlcStatus {
    time: f64,
    state: Option<String>,
}

async fn get_vlc_status(client: &Client) -> Option<VlcStatus> {
    let response = client
        .get(VLC_HTTP_URL)
        .basic_auth("", Some(VLC_HTTP_PASSWORD))
        .send()
        .await
        .ok()?;

    if !response.status().is_success() {
        return None;
    }

    let body = response.text().await.ok()?;

    Some(VlcStatus {
        time: extract_json_number(&body, "time")?,
        state: extract_json_string(&body, "state"),
    })
}

fn has_started_playing(
    initial_status: Option<&VlcStatus>,
    current: &VlcStatus,
    previous_time: Option<f64>,
) -> bool {
    if current.state.as_deref() != Some("playing") {
        return false;
    }

    if let Some(prev) = previous_time {
        if current.time != prev {
            return true;
        }
    }

    match initial_status {
        None => true,
        Some(initial) => {
            initial.state.as_deref() != Some("playing") || current.time != initial.time
        }
    }
}

fn format_time(seconds: f64) -> String {
    let seconds = seconds.max(0.0) as u64;
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    let seconds = seconds % 60;

    format!("{:02}:{:02}:{:02}", hours, minutes, seconds)
}

async fn wait_for_vlc_to_stop(
    client: &Client,
    initial_status: Option<&VlcStatus>,
    mut saw_playing: bool,
) {
    println!();
    println!("[INFO] Waiting for VLC playback to finish...");
    println!("[INFO] Checking VLC time every second.");
    println!();

    let mut previous_time: Option<f64> = None;
    let mut unchanged_seconds = 0u64;

    loop {
        sleep(Duration::from_secs(FORWARDER_CHECK_INTERVAL)).await;

        match get_vlc_status(client).await {
            Some(status) => {
                if !saw_playing && has_started_playing(initial_status, &status, previous_time) {
                    saw_playing = true;
                    unchanged_seconds = 0;
                    previous_time = Some(status.time);
                    println!(
                        "[VLC] Playback started (State: {} | Time: {})",
                        status.state.as_deref().unwrap_or("unknown"),
                        format_time(status.time),
                    );
                    continue;
                }

                if !saw_playing {
                    println!(
                        "[VLC] State: {} | Time: {} | Not playing yet (waiting to start)...",
                        status.state.as_deref().unwrap_or("unknown"),
                        format_time(status.time),
                    );
                    previous_time = Some(status.time);
                    unchanged_seconds = 0;
                    continue;
                }

                if let Some(previous) = previous_time {
                    if status.time == previous {
                        unchanged_seconds += 1;

                        println!(
                            "[VLC] Time: {} | Unchanged: {}/{} sec",
                            format_time(status.time),
                            unchanged_seconds,
                            STABLE_TIME_LIMIT
                        );
                    } else {
                        unchanged_seconds = 0;
                    }
                } else {
                    unchanged_seconds = 0;
                }

                previous_time = Some(status.time);

                if unchanged_seconds >= STABLE_TIME_LIMIT {
                    break;
                }
            }

            None => {
                previous_time = None;
                unchanged_seconds = 0;
            }
        }
    }
}


fn print_line(label: &str, value: impl std::fmt::Display) {
    println!("{:<18} : {}", label, value);
}

fn print_header() {
    println!("{:<18}   {}", "", "now/avg");
}

// "label : now/avg unit"
fn print_pair(label: &str, now: String, avg: String, unit: &str) {
    println!("{:<18} : {}/{} {}", label, now, avg, unit);
}

fn format_number(value: Option<f64>) -> String {
    match value {
        Some(number) => format!("{number:.2}"),
        None => "N/A".to_string(),
    }
}

fn format_hms(seconds: f64) -> String {
    let total = seconds.max(0.0) as u64;
    format!("{:02}:{:02}:{:02}", total / 3600, (total % 3600) / 60, total % 60)
}

async fn upstream_loop(url: String, state: AppState, client: Client) {
    let mut connection_number = 0u64;
    let mut total_data_time = 0.0f64;
    let mut total_received_all = 0u64;
    let mut total_pcr = 0.0f64;
    let mut pcr_count = 0u64;
    let mut ready_files: Vec<(String, f64)> = Vec::new();
    let mut total_saved_bytes = 0u64;
    let mut restamper = Restamper::new(
        state.settings.max_overlap_seconds,
        state.settings.keyframe_fallback_seconds,
    );

    loop {
        connection_number += 1;

        println!();
        println!("[INFO] Connection #{connection_number} Started");

        let start = Instant::now();
        let mut first_chunk_at: Option<Instant> = None;
        let mut last_chunk_at: Option<Instant> = None;
        let mut connection_received = 0u64;
        let mut connection_pcr_total = 0.0f64;

        restamper.start_file();
        let mut pcr_tracker = PcrTracker::new();

        match client.get(&url).send().await {
            Ok(response) if response.status().is_success() => {
                let mut source = response.bytes_stream();
                let mut current_file_name = format!("conn_{:04}.ts", connection_number);
                let mut current_file_path = state.dir.join(&current_file_name);
                let mut current_entry_index: Option<usize> = None;
                let mut current_saved_bytes = 0u64;
                let mut current_file_start = Instant::now();
                let mut current_pcr_seconds = 0.0f64;
                let mut current_target_seconds = adaptive_rotate_target_seconds(&state.settings, 0.0, 0.0);
                let mut current_file_count = 0u64;

                match File::create(&current_file_path).await {
                    Ok(mut out) => {
                        {
                            let mut files = state.files.lock().unwrap();
                            files.push(FileEntry {
                                name: current_file_name.clone(),
                                status: FileStatus::Writing,
                            });
                            current_entry_index = Some(files.len() - 1);
                        }

                        while let Some(item) = source.next().await {
                            match item {
                                Ok(chunk) => {
                                    let now = Instant::now();

                                    if first_chunk_at.is_none() {
                                        first_chunk_at = Some(now);
                                        current_file_start = now;
                                    }

                                    last_chunk_at = Some(now);

                                    connection_received += chunk.len() as u64;
                                    total_received_all += chunk.len() as u64;

                                    pcr_tracker.feed(&chunk);
                                    current_pcr_seconds = pcr_tracker.content_seconds().unwrap_or(current_pcr_seconds);

                                    let data = restamper.feed(&chunk);

                                    if !data.is_empty() {
                                        if let Err(error) = out.write_all(&data).await {
                                            println!("[ERROR] Disk write failed: {error}");
                                            break;
                                        }
                                        if let Err(error) = out.flush().await {
                                            println!("[ERROR] Disk flush failed: {error}");
                                            break;
                                        }

                                        if current_saved_bytes == 0 {
                                            state.mark_first_byte();
                                        }

                                        current_saved_bytes += data.len() as u64;
                                        state.notify();
                                    }

                                    let wall_seconds = current_file_start.elapsed().as_secs_f64();
                                    current_target_seconds = adaptive_rotate_target_seconds(
                                        &state.settings,
                                        wall_seconds,
                                        current_pcr_seconds,
                                    );

                                    if wall_seconds >= current_target_seconds {
                                        let tail = restamper.finish();
                                        if !tail.is_empty() {
                                            if out.write_all(&tail).await.is_ok() && out.flush().await.is_ok() {
                                                current_saved_bytes += tail.len() as u64;
                                                state.notify();
                                            }
                                        }

                                        if current_saved_bytes > 0 {
                                            if let Some(index) = current_entry_index {
                                                state.files.lock().unwrap()[index].status = FileStatus::Done;
                                            }

                                            let saved_duration =
                                                (current_pcr_seconds - restamper.trimmed_seconds()).max(0.0);
                                            ready_files.push((current_file_name.clone(), saved_duration));
                                            total_saved_bytes += current_saved_bytes;
                                            connection_pcr_total += current_pcr_seconds;

                                            if let Err(error) = write_playlist(&state.dir, &ready_files).await {
                                                println!("[ERROR] Cannot update {PLAYLIST_NAME}: {error}");
                                            } else {
                                                state.signal_tx.send_modify(|v| *v = v.wrapping_add(1));
                                            }

                                            println!();
                                            println!("---------- FILE ROTATION ----------");
                                            print_line("Closed file", &current_file_name);
                                            print_line("Wall time", format!("{:.2} s", wall_seconds));
                                            print_line("PCR time", format!("{:.2} s", current_pcr_seconds));
                                            print_line("Target next", format!("{:.2} s", current_target_seconds));
                                            println!("---------------------------------------");
                                        } else {
                                            let _ = tokio::fs::remove_file(&current_file_path).await;
                                            if let Some(index) = current_entry_index {
                                                state.files.lock().unwrap()[index].status = FileStatus::Abandoned;
                                            }
                                        }

                                        current_file_count += 1;
                                        current_file_name = format!(
                                            "conn_{:04}_{:03}.ts",
                                            connection_number,
                                            current_file_count + 1
                                        );
                                        current_file_path = state.dir.join(&current_file_name);
                                        current_saved_bytes = 0;
                                        current_pcr_seconds = 0.0;
                                        current_file_start = Instant::now();
                                        pcr_tracker = PcrTracker::new();
                                        restamper.start_file();

                                        match File::create(&current_file_path).await {
                                            Ok(next_out) => {
                                                out = next_out;
                                                let mut files = state.files.lock().unwrap();
                                                files.push(FileEntry {
                                                    name: current_file_name.clone(),
                                                    status: FileStatus::Writing,
                                                });
                                                current_entry_index = Some(files.len() - 1);
                                            }
                                            Err(error) => {
                                                println!("[ERROR] Cannot create {}: {error}", current_file_path.display());
                                                break;
                                            }
                                        }
                                    }
                                }

                                Err(_) => break,
                            }
                        }

                        let tail = restamper.finish();
                        if !tail.is_empty() {
                            if out.write_all(&tail).await.is_ok() && out.flush().await.is_ok() {
                                current_saved_bytes += tail.len() as u64;
                                state.notify();
                            }
                        }

                        if current_saved_bytes > 0 {
                            if let Some(index) = current_entry_index {
                                state.files.lock().unwrap()[index].status = FileStatus::Done;
                            }

                            let saved_duration =
                                (current_pcr_seconds - restamper.trimmed_seconds()).max(0.0);
                            ready_files.push((current_file_name.clone(), saved_duration));
                            total_saved_bytes += current_saved_bytes;
                            connection_pcr_total += current_pcr_seconds;

                            if let Err(error) = write_playlist(&state.dir, &ready_files).await {
                                println!("[ERROR] Cannot update {PLAYLIST_NAME}: {error}");
                            } else {
                                state.signal_tx.send_modify(|v| *v = v.wrapping_add(1));
                            }
                        } else {
                            let _ = tokio::fs::remove_file(&current_file_path).await;
                            if let Some(index) = current_entry_index {
                                state.files.lock().unwrap()[index].status = FileStatus::Abandoned;
                            }
                        }
                    }

                    Err(error) => {
                        println!("[ERROR] Cannot create {}: {error}", current_file_path.display());
                    }
                }
            }

            Ok(response) => {
                println!("[WARN] Source answered HTTP {}", response.status());
            }

            Err(error) => {
                println!("[WARN] Connection failed: {error}");
            }
        }

        let end = Instant::now();

        let (connection_time, data_time, _closing_time) =
            match (first_chunk_at, last_chunk_at) {
                (Some(first), Some(last)) => (
                    first.duration_since(start).as_secs_f64(),
                    last.duration_since(first).as_secs_f64(),
                    end.duration_since(last).as_secs_f64(),
                ),
                _ => (end.duration_since(start).as_secs_f64(), 0.0, 0.0),
            };

        total_data_time += data_time;

        let average_data_time = total_data_time / connection_number as f64;

        let average_received =
            total_received_all as f64 / connection_number as f64;

        let content_duration = if connection_pcr_total > 0.0 {
            Some(connection_pcr_total)
        } else {
            None
        };

        if let Some(seconds) = content_duration {
            total_pcr += seconds;
            pcr_count += 1;
        }

        let average_pcr = if pcr_count > 0 {
            Some(total_pcr / pcr_count as f64)
        } else {
            None
        };

        println!();
        println!("---------- CONNECTION #{connection_number} REPORT ----------");
        print_line("Connection time", format!("{:.2} s", connection_time));
        println!();
        print_header();
        print_pair(
            "Data time",
            format!("{:.2}", data_time),
            format!("{:.2}", average_data_time),
            "s",
        );
        print_pair(
            "Data received",
            format!("{:.2}", to_mb(connection_received)),
            format!("{:.2}", to_mb(average_received as u64)),
            "MB",
        );
        print_pair(
            "PCR",
            format_number(content_duration),
            format_number(average_pcr),
            "s",
        );
        println!("---------------------------------------");

        if ready_files.is_empty() {
            sleep(Duration::from_secs(state.settings.retry_delay_seconds)).await;
        } else {
            let wait = Duration::from_secs_f64(state.settings.wait_after_end_seconds).saturating_sub(end.elapsed());
            if !wait.is_zero() {
                sleep(wait).await;
            }
        }
    }
}

fn vlc_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();

    if let Some(program_files) = std::env::var_os("ProgramFiles") {
        paths.push(
            PathBuf::from(program_files)
                .join("VideoLAN")
                .join("VLC")
                .join("vlc.exe"),
        );
    }

    if let Some(program_files) = std::env::var_os("ProgramFiles(x86)") {
        paths.push(
            PathBuf::from(program_files)
                .join("VideoLAN")
                .join("VLC")
                .join("vlc.exe"),
        );
    }

    paths
}

fn launch_vlc() -> io::Result<Child> {
    for path in vlc_paths() {
        if path.exists() {
            return Command::new(path)
                .arg("--no-one-instance")
                .arg("--extraintf=http")
                .arg("--http-host=127.0.0.1")
                .arg("--http-port=8080")
                .arg(format!("--http-password={}", VLC_HTTP_PASSWORD))
                .arg(LOCAL_URL)
                .spawn();
        }
    }

    Command::new("vlc")
        .arg("--no-one-instance")
        .arg("--extraintf=http")
        .arg("--http-host=127.0.0.1")
        .arg("--http-port=8080")
        .arg(format!("--http-password={}", VLC_HTTP_PASSWORD))
        .arg(LOCAL_URL)
        .spawn()
}

#[tokio::main]
async fn main() {
    println!("================================");
    println!("     STREAM RECONNECTOR v1.0");
    println!("================================");

    let settings = load_settings();

    println!(
        "[INFO] Settings: wait after end {} s | max overlap {} s | start delay {} s | keyframe fallback {} s | retry delay {} s",
        settings.wait_after_end_seconds,
        settings.max_overlap_seconds,
        settings.start_delay_seconds,
        settings.keyframe_fallback_seconds,
        settings.retry_delay_seconds
    );
    println!();

    print!("Enter IPTV stream URL: ");
    io::stdout().flush().unwrap();

    let mut url = String::new();
    io::stdin().read_line(&mut url).unwrap();

    let url = url.trim().to_string();

    if url.is_empty() {
        return;
    }

    let recordings_dir = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("recordings")))
        .unwrap_or_else(|| PathBuf::from("recordings"));

    if let Err(error) = tokio::fs::create_dir_all(&recordings_dir).await {
        println!("[ERROR] Cannot create recordings folder: {error}");
        return;
    }

    // Start with an empty playlist so files from an earlier run are never played.
    if let Err(error) = write_playlist(&recordings_dir, &[]).await {
        println!("[ERROR] Cannot create {PLAYLIST_NAME}: {error}");
        return;
    }

    let state = Arc::new(Shared::new(recordings_dir.clone(), settings));

    let client = Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .build()
        .unwrap();

    let listener = match TcpListener::bind("127.0.0.1:8765").await {
        Ok(listener) => listener,
        Err(error) => {
            println!("[ERROR] Cannot start local server: {error}");
            return;
        }
    };

    let app = Router::new()
        .route("/live.ts", get(stream_handler))
        .with_state(state.clone());

    let server_task = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    println!();
    println!("================================");
    println!("[INFO] Local server started");
    println!("[INFO] Recordings folder: {}", recordings_dir.display());

    let upstream_state = state.clone();
    let upstream_client = client.clone();

    let upstream_task = tokio::spawn(async move {
        upstream_loop(url, upstream_state, upstream_client).await;
    });

    sleep(Duration::from_millis(500)).await;

    let mut vlc = match launch_vlc() {
        Ok(child) => {
            println!("[INFO] VLC started.");
            child
        }

        Err(error) => {
            println!("[ERROR] Could not launch VLC: {error}");
            upstream_task.abort();
            server_task.abort();
            return;
        }
    };

    println!("[INFO] Relay running at {LOCAL_URL}");
    println!("================================");

    let _ = vlc.wait().await;

    upstream_task.abort();
    server_task.abort();
}

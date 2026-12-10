
use axum::{
    body::Body,
    extract::{Path, State},
    http::StatusCode,
    response::Response,
    routing::get,
    Router,
};
use futures_util::StreamExt;
use reqwest::Client;
use std::{
    io::{self, Write},
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    fs::File,
    io::AsyncWriteExt,
    net::TcpListener,
    process::{Child, Command},
    sync::{Mutex, Notify},
};

const LOCAL_URL: &str = "http://127.0.0.1:8765/live.m3u8";
const RECORDING_DIR: &str = "recording";

struct Shared {
    playlist: Mutex<String>,
    first_ready: Notify,
    recording_dir: PathBuf,
}

type AppState = Arc<Shared>;

impl Shared {
    fn new(recording_dir: PathBuf) -> Self {
        Self {
            playlist: Mutex::new(playlist_header()),
            first_ready: Notify::new(),
            recording_dir,
        }
    }
}

fn playlist_header() -> String {
    concat!(
        "#EXTM3U\n",
        "#EXT-X-VERSION:3\n",
        "#EXT-X-TARGETDURATION:30\n",
        "#EXT-X-MEDIA-SEQUENCE:0\n",
        "#EXT-X-PLAYLIST-TYPE:EVENT\n",
    )
    .to_string()
}

async fn playlist_handler(State(state): State<AppState>) -> Response {
    let playlist = state.playlist.lock().await.clone();

    Response::builder()
        .header("Content-Type", "application/vnd.apple.mpegurl")
        .header("Cache-Control", "no-cache")
        .body(Body::from(playlist))
        .unwrap()
}

async fn segment_handler(
    Path(name): Path<String>,
    State(state): State<AppState>,
) -> Response {
    if !name.starts_with("conn_") || !name.ends_with(".ts") || name.contains("..") {
        return Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Body::empty())
            .unwrap();
    }

    let path = state.recording_dir.join(&name);

    match tokio::fs::read(&path).await {
        Ok(bytes) => Response::builder()
            .header("Content-Type", "video/mp2t")
            .header("Cache-Control", "no-cache")
            .body(Body::from(bytes))
            .unwrap(),

        Err(_) => Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Body::empty())
            .unwrap(),
    }
}

fn to_mb(bytes: u64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

// PCR tracking only. It never modifies the bytes written to disk.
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

async fn upstream_loop(url: String, state: AppState, client: Client) {
    let mut connection_number = 0u64;
    let mut total_data_time = 0.0f64;
    let mut total_received_all = 0u64;
    let mut total_pcr = 0.0f64;
    let mut pcr_count = 0u64;

    loop {
        connection_number += 1;

        println!();
        println!("[INFO] Connection #{connection_number} Started");

        let file_name = format!("conn_{:06}.ts", connection_number);
        let file_path = state.recording_dir.join(&file_name);

        let mut file = match File::create(&file_path).await {
            Ok(file) => Some(file),
            Err(error) => {
                println!(
                    "[ERROR] Cannot create {}: {error}",
                    file_path.display()
                );
                None
            }
        };

        let mut first_chunk_at: Option<Instant> = None;
        let mut last_chunk_at: Option<Instant> = None;
        let mut pcr_tracker = PcrTracker::new();

        if let Ok(response) = client.get(&url).send().await {
            if response.status().is_success() {
                println!("[INFO] Source connected");

                let mut source = response.bytes_stream();

                while let Some(item) = source.next().await {
                    match item {
                        Ok(chunk) => {
                            let now = Instant::now();

                            if first_chunk_at.is_none() {
                                first_chunk_at = Some(now);
                            }

                            last_chunk_at = Some(now);

                            total_received_all += chunk.len() as u64;

                            pcr_tracker.feed(&chunk);

                            if let Some(file) = file.as_mut() {
                                if let Err(error) = file.write_all(&chunk[..]).await {
                                    println!("[ERROR] Write failed: {error}");
                                }
                            }
                        }

                        Err(_) => break,
                    }
                }
            }
        }

        if let Some(mut file) = file {
            let _ = file.flush().await;
        }

        let data_time = match (first_chunk_at, last_chunk_at) {
            (Some(first), Some(last)) => last.duration_since(first).as_secs_f64(),
            _ => 0.0,
        };

        let content_duration = pcr_tracker.content_seconds();
        let segment_duration = content_duration.unwrap_or(data_time);

        total_data_time += data_time;

        let average_data_time = total_data_time / connection_number as f64;

        let average_received =
            total_received_all as f64 / connection_number as f64;

        if let Some(seconds) = content_duration {
            total_pcr += seconds;
            pcr_count += 1;
        }

        let average_pcr = if pcr_count > 0 {
            Some(total_pcr / pcr_count as f64)
        } else {
            None
        };

        // A connection only gets a playlist entry if it actually received data.
        if last_chunk_at.is_some() {
            let playlist_snapshot = {
                let mut playlist = state.playlist.lock().await;

                playlist.push_str(&format!(
                    "#EXTINF:{:.2},\nseg/{}\n",
                    segment_duration, file_name
                ));

                playlist.clone()
            };

            let playlist_path = state.recording_dir.join("live.m3u8");
            let _ = tokio::fs::write(&playlist_path, playlist_snapshot).await;

            state.first_ready.notify_one();
        }

        println!();
        println!("---------- CONNECTION #{connection_number} REPORT ----------");
        println!("Data time            : {:.2} seconds", data_time);
        println!("Average              : {:.2} seconds", average_data_time);
        println!();
        println!("Average data received : {:.2} MB", to_mb(average_received as u64));
        println!();

        match average_pcr {
            Some(seconds) => {
                println!("Average PCR          : {:.2} seconds", seconds);
            }
            None => {
                println!("Average PCR          : N/A");
            }
        }

        println!("---------------------------------------");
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
                .arg(LOCAL_URL)
                .spawn();
        }
    }

    Command::new("vlc").arg("--no-one-instance").arg(LOCAL_URL).spawn()
}

#[tokio::main]
async fn main() {
    println!("================================");
    println!("     STREAM RECONNECTOR v1.0");
    println!("================================");

    print!("Enter IPTV stream URL: ");
    io::stdout().flush().unwrap();

    let mut url = String::new();
    io::stdin().read_line(&mut url).unwrap();

    let url = url.trim().to_string();

    if url.is_empty() {
        return;
    }

    let recording_dir = PathBuf::from(RECORDING_DIR);

    if let Err(error) = std::fs::create_dir_all(&recording_dir) {
        println!("[ERROR] Cannot create recording folder: {error}");
        return;
    }

    let state = Arc::new(Shared::new(recording_dir.clone()));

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
        .route("/live.m3u8", get(playlist_handler))
        .route("/seg/:name", get(segment_handler))
        .with_state(state.clone());

    let server_task = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    println!();
    println!("================================");
    println!("[INFO] Local server started");

    let upstream_state = state.clone();
    let upstream_client = client.clone();

    let upstream_task = tokio::spawn(async move {
        upstream_loop(url, upstream_state, upstream_client).await;
    });

    println!("[INFO] Waiting for the first connection to finish...");

    state.first_ready.notified().await;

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

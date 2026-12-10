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
use std::{
    io::{self, Write},
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    process::{Child, Command},
    sync::{mpsc, Mutex, Notify},
};

const LOCAL_URL: &str = "http://127.0.0.1:8765/live.ts";
const VLC_HTTP_PASSWORD: &str = "stream_reconnector_local_4212";
const RECORDING_DIR: &str = "recording";

// Completed files are published only after their file handles are closed.
// live.ts serves these files sequentially as one continuous MPEG-TS response.
struct Shared {
    completed_files: Mutex<Vec<PathBuf>>,
    notify: Notify,
}

type AppState = Arc<Shared>;

impl Shared {
    fn new() -> Self {
        Self {
            completed_files: Mutex::new(Vec::new()),
            notify: Notify::new(),
        }
    }
}

async fn publish_completed_file(state: &AppState, path: PathBuf) {
    state.completed_files.lock().await.push(path);
    state.notify.notify_waiters();
    state.notify.notify_one();
}

async fn wait_for_first_file(state: &AppState) {
    loop {
        let notified = state.notify.notified();
        tokio::pin!(notified);
        if !state.completed_files.lock().await.is_empty() {
            return;
        }
        notified.await;
    }
}

// A single VLC request reads file 1, then file 2, and so on. When it reaches
// the latest completed file, it waits here until another recording is closed.
async fn stream_handler(State(state): State<AppState>) -> Response {
    let stream = async_stream::stream! {
        let mut file_index = 0usize;
        let mut buffer = vec![0u8; 64 * 1024];

        loop {
            let notified = state.notify.notified();
            tokio::pin!(notified);

            let path = {
                let files = state.completed_files.lock().await;
                files.get(file_index).cloned()
            };

            if let Some(path) = path {
                match tokio::fs::File::open(&path).await {
                    Ok(mut file) => {
                        loop {
                            match file.read(&mut buffer).await {
                                Ok(0) => break,
                                Ok(count) => {
                                    yield Ok::<Bytes, io::Error>(Bytes::copy_from_slice(&buffer[..count]));
                                }
                                Err(error) => {
                                    yield Err(error);
                                    break;
                                }
                            }
                        }
                        file_index += 1;
                    }
                    Err(error) => {
                        yield Err(error);
                        file_index += 1;
                    }
                }
            } else {
                notified.await;
            }
        }
    };

    Response::builder()
        .header("Content-Type", "video/mp2t")
        .header("Cache-Control", "no-cache, no-store")
        .header("Pragma", "no-cache")
        .body(Body::from_stream(stream))
        .unwrap()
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

struct RecordedSegment {
    filename: String,
    duration: f64,
}

enum RecorderMessage {
    StartConnection { number: u64 },
    Data { number: u64, bytes: Bytes },
    EndConnection { number: u64, duration: f64 },
}

struct ActiveRecording {
    number: u64,
    filename: String,
    path: PathBuf,
    file: tokio::fs::File,
    bytes_written: u64,
    started: Instant,
}

fn format_time(seconds: f64) -> String {
    let seconds = seconds.max(0.0) as u64;
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    let seconds = seconds % 60;
    format!("{:02}:{:02}:{:02}", hours, minutes, seconds)
}

async fn write_playlist(
    playlist_path: &PathBuf,
    segments: &[RecordedSegment],
    finished: bool,
) -> io::Result<()> {
    let max_duration = segments
        .iter()
        .map(|segment| segment.duration)
        .fold(0.0_f64, f64::max);
    let target_duration = max_duration.ceil().max(1.0) as u64;

    let temporary_path = playlist_path.with_extension("m3u8.tmp");
    let mut playlist = tokio::fs::File::create(&temporary_path).await?;
    use tokio::io::AsyncWriteExt;
    playlist.write_all(b"#EXTM3U\n#EXT-X-VERSION:3\n").await?;
    playlist
        .write_all(format!("#EXT-X-TARGETDURATION:{target_duration}\n#EXT-X-MEDIA-SEQUENCE:0\n").as_bytes())
        .await?;

    for segment in segments {
        playlist
            .write_all(format!("#EXTINF:{:.3},\n{}\n", segment.duration, segment.filename).as_bytes())
            .await?;
    }

    if finished {
        playlist.write_all(b"#EXT-X-ENDLIST\n").await?;
    }
    playlist.flush().await?;
    drop(playlist);
    // Windows does not replace an existing destination with rename().
    let _ = tokio::fs::remove_file(playlist_path).await;
    tokio::fs::rename(temporary_path, playlist_path).await?;
    Ok(())
}

async fn finish_recording(
    active: ActiveRecording,
    duration: f64,
    segments: &mut Vec<RecordedSegment>,
    playlist_path: &PathBuf,
    state: &AppState,
) -> io::Result<()> {
    let mut file = active.file;
    file.flush().await?;
    drop(file); // Close the file before publishing it to the playback stream.

    if active.bytes_written == 0 {
        let _ = tokio::fs::remove_file(&active.path).await;
        return Ok(());
    }

    segments.push(RecordedSegment {
        filename: active.filename.clone(),
        duration,
    });
    write_playlist(playlist_path, segments, false).await?;

    println!();
    println!("[RECORDER] Recording saved");
    println!("[RECORDER] File     : {}", active.filename);
    println!("[RECORDER] Duration : {}", format_time(duration));
    println!("[RECORDER] Size     : {:.2} MB", to_mb(active.bytes_written));

    // VLC can see this file only after it is fully flushed and closed.
    publish_completed_file(state, active.path).await;
    Ok(())
}

async fn recording_loop(
    mut receiver: mpsc::Receiver<RecorderMessage>,
    state: AppState,
) -> io::Result<()> {
    let directory = PathBuf::from(RECORDING_DIR);
    tokio::fs::create_dir_all(&directory).await?;
    let playlist_path = directory.join("playlist.m3u8");
    let mut segments: Vec<RecordedSegment> = Vec::new();
    let mut active: Option<ActiveRecording> = None;

    write_playlist(&playlist_path, &segments, false).await?;
    println!("[RECORDER] Saving recordings in: {}", directory.display());

    while let Some(message) = receiver.recv().await {
        match message {
            RecorderMessage::StartConnection { number } => {
                if let Some(previous) = active.take() {
                    finish_recording(previous, 0.0, &mut segments, &playlist_path, &state).await?;
                }

                let base = format!("connection_{number:04}");
                let (filename, path, file) = {
                    let mut suffix = 1u64;
                    loop {
                        let filename = if suffix == 1 {
                            format!("{base}.ts")
                        } else {
                            format!("{base}_{suffix:02}.ts")
                        };
                        let path = directory.join(&filename);
                        match tokio::fs::OpenOptions::new()
                            .write(true)
                            .create_new(true)
                            .open(&path)
                            .await
                        {
                            Ok(file) => break (filename, path, file),
                            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                                suffix += 1;
                            }
                            Err(error) => return Err(error),
                        }
                    }
                };
                println!("[RECORDER] Started: {filename}");
                active = Some(ActiveRecording {
                    number,
                    filename,
                    path,
                    file,
                    bytes_written: 0,
                    started: Instant::now(),
                });
            }
            RecorderMessage::Data { number, bytes } => {
                if let Some(recording) = active.as_mut() {
                    if recording.number == number {
                        use tokio::io::AsyncWriteExt;
                        recording.file.write_all(&bytes).await?;
                        recording.bytes_written += bytes.len() as u64;
                    }
                }
            }
            RecorderMessage::EndConnection { number, duration } => {
                if active.as_ref().is_some_and(|recording| recording.number == number) {
                    if let Some(recording) = active.take() {
                        finish_recording(recording, duration, &mut segments, &playlist_path, &state).await?;
                    }
                }
            }
        }
    }

    if let Some(recording) = active.take() {
        let duration = recording.started.elapsed().as_secs_f64();
        finish_recording(recording, duration, &mut segments, &playlist_path, &state).await?;
    }
    write_playlist(&playlist_path, &segments, true).await?;
    println!("[RECORDER] Recording finished. Playlist: {}", playlist_path.display());
    Ok(())
}

async fn upstream_loop(
    url: String,
    client: Client,
    recorder: mpsc::Sender<RecorderMessage>,
) {
    let mut connection_number = 0u64;
    let mut total_connection_duration = 0.0f64;
    let mut total_received_all = 0u64;

    loop {
        connection_number += 1;
        println!();
        println!("[INFO] Connection #{connection_number} Started");

        let attempt_start = Instant::now();
        let mut connection_received = 0u64;
        let mut pcr_tracker = PcrTracker::new();
        let mut receiving_duration = 0.0f64;
        let mut recording_started = false;

        match client.get(&url).send().await {
            Ok(response) if response.status().is_success() => {
                println!("[INFO] Source connected");
                let receive_start = Instant::now();
                recording_started = recorder
                    .send(RecorderMessage::StartConnection { number: connection_number })
                    .await
                    .is_ok();

                let mut source = response.bytes_stream();
                while let Some(item) = source.next().await {
                    match item {
                        Ok(chunk) => {
                            connection_received += chunk.len() as u64;
                            total_received_all += chunk.len() as u64;
                            pcr_tracker.feed(&chunk);
                            if recording_started {
                                if recorder
                                    .send(RecorderMessage::Data {
                                        number: connection_number,
                                        bytes: chunk,
                                    })
                                    .await
                                    .is_err()
                                {
                                    println!("[ERROR] Recorder stopped receiving data.");
                                    break;
                                }
                            }
                        }
                        Err(error) => {
                            println!("[INFO] Source error: {error}");
                            break;
                        }
                    }
                }
                receiving_duration = receive_start.elapsed().as_secs_f64();
                println!("[INFO] Source disconnected.");
            }
            Ok(response) => println!("[INFO] HTTP status: {}", response.status()),
            Err(error) => println!("[INFO] Connection failed: {error}"),
        }

        let connection_duration = attempt_start.elapsed().as_secs_f64();
        if recording_started {
            let _ = recorder
                .send(RecorderMessage::EndConnection {
                    number: connection_number,
                    duration: receiving_duration,
                })
                .await;
        }

        total_connection_duration += connection_duration;
        let average_duration = total_connection_duration / connection_number as f64;
        let average_received = total_received_all as f64 / connection_number as f64;
        let content_duration = pcr_tracker.content_seconds();

        println!();
        println!("---------- CONNECTION #{connection_number} REPORT ----------");
        println!("Duration         : {:.2} seconds", connection_duration);
        println!("Receiving time   : {:.2} seconds", receiving_duration);
        println!("Average          : {:.2} seconds", average_duration);
        println!();
        println!("Data received    : {:.2} MB", to_mb(connection_received));
        println!("Average received : {:.2} MB", average_received / (1024.0 * 1024.0));
        println!();
        match content_duration {
            Some(seconds) => println!("Content (PCR)    : {:.2} seconds", seconds),
            None => println!("Content (PCR)    : N/A"),
        }
        println!("---------------------------------------");
        println!("[INFO] Reconnecting...");

        // No VLC wait here: upstream capture is independent from playback.
        // Each completed source connection becomes the next disk-backed item.
    }
}

fn vlc_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Some(program_files) = std::env::var_os("ProgramFiles") {
        paths.push(PathBuf::from(program_files).join("VideoLAN").join("VLC").join("vlc.exe"));
    }
    if let Some(program_files) = std::env::var_os("ProgramFiles(x86)") {
        paths.push(PathBuf::from(program_files).join("VideoLAN").join("VLC").join("vlc.exe"));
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
                .arg(format!("--http-password={VLC_HTTP_PASSWORD}"))
                .arg(LOCAL_URL)
                .spawn();
        }
    }
    Command::new("vlc")
        .arg("--no-one-instance")
        .arg("--extraintf=http")
        .arg("--http-host=127.0.0.1")
        .arg("--http-port=8080")
        .arg(format!("--http-password={VLC_HTTP_PASSWORD}"))
        .arg(LOCAL_URL)
        .spawn()
}

#[tokio::main]
async fn main() {
    println!("================================");
    println!(" STREAM RECONNECTOR - DISK PLAYBACK");
    println!("================================");

    print!("Enter IPTV stream URL: ");
    io::stdout().flush().unwrap();
    let mut url = String::new();
    io::stdin().read_line(&mut url).unwrap();
    let url = url.trim().to_string();
    if url.is_empty() {
        println!("[ERROR] No URL provided.");
        return;
    }

    let state = Arc::new(Shared::new());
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
        if let Err(error) = axum::serve(listener, app).await {
            println!("[ERROR] Local server: {error}");
        }
    });
    println!("[INFO] Local server started at {LOCAL_URL}");

    let (recorder_sender, recorder_receiver) = mpsc::channel::<RecorderMessage>(128);
    let recorder_state = state.clone();
    let mut recorder_task = tokio::spawn(async move {
        recording_loop(recorder_receiver, recorder_state).await
    });

    let upstream_client = client.clone();
    let upstream_task = tokio::spawn(async move {
        upstream_loop(url, upstream_client, recorder_sender).await;
    });

    println!("[INFO] Waiting for the first recording to finish before starting VLC...");
    tokio::select! {
        _ = wait_for_first_file(&state) => {}
        result = &mut recorder_task => {
            match result {
                Ok(Ok(())) => println!("[ERROR] Recorder stopped before the first file was ready."),
                Ok(Err(error)) => println!("[ERROR] Recorder error: {error}"),
                Err(error) => println!("[ERROR] Recorder task failed: {error}"),
            }
            upstream_task.abort();
            let _ = upstream_task.await;
            server_task.abort();
            return;
        }
    }
    println!("[INFO] First recording is ready.");
    println!("[INFO] Starting VLC...");

    let mut vlc = match launch_vlc() {
        Ok(child) => {
            println!("[INFO] VLC started.");
            child
        }
        Err(error) => {
            println!("[ERROR] Could not launch VLC: {error}");
            upstream_task.abort();
            let _ = upstream_task.await;
            server_task.abort();
            let _ = recorder_task.await;
            return;
        }
    };

    println!("[INFO] VLC is reading completed recordings through {LOCAL_URL}");
    println!("[INFO] New recordings will be appended to the same playback stream.");
    println!("[INFO] Close VLC to stop the application.");

    match vlc.wait().await {
        Ok(status) => println!("[INFO] VLC closed: {status}"),
        Err(error) => println!("[ERROR] VLC process error: {error}"),
    }

    println!("[INFO] Shutting down...");
    upstream_task.abort();
    let _ = upstream_task.await; // Drop the recorder sender after queued chunks are settled.
    server_task.abort();
    match recorder_task.await {
        Ok(Ok(())) => {}
        Ok(Err(error)) => println!("[ERROR] Recorder shutdown: {error}"),
        Err(error) => println!("[ERROR] Recorder task: {error}"),
    }
    println!("[INFO] Stream Reconnector stopped.");
}

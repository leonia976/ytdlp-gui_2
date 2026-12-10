use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::Command;


struct AppState {
    current_pid: Mutex<Option<u32>>,
    stop_requested: AtomicBool,
}

#[derive(Clone, Serialize)]
struct SniffedStream {
    url: String,
    referer: String,
    stream_type: String,
}

#[derive(Clone, Serialize, Deserialize)]
struct DownloadMetadata {
    url: String,
    title: String,
    thumbnail: String,
    extractor: String,
    uploader: String,
    duration: String,
    format: String,
    filesize: String,
    #[serde(default)]
    dynamic_range: String,
}

#[derive(Clone, Serialize, Deserialize)]
struct HistoryEntry {
    id: String,
    url: String,
    title: String,
    thumbnail: String,
    extractor: String,
    uploader: String,
    duration: String,
    format: String,
    timestamp: String,
	filesize: String,
}
fn get_history_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    if !dir.exists() {
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    }
    Ok(dir.join("history.json"))
}

fn read_history_file(app: &AppHandle) -> Vec<HistoryEntry> {
    let Ok(path) = get_history_path(app) else {
        return Vec::new();
    };
    if !path.exists() {
        return Vec::new();
    }
    fs::read_to_string(path)
        .ok()
        .and_then(|content| serde_json::from_str::<Vec<HistoryEntry>>(&content).ok())
        .unwrap_or_default()
}

fn append_history_file(app: &AppHandle, entry: HistoryEntry) {
    let Ok(path) = get_history_path(app) else {
        return;
    };
    let mut list = read_history_file(app);
    list.insert(0, entry);
    if list.len() > 200 {
        list.truncate(200);
    }
    if let Ok(json) = serde_json::to_string_pretty(&list) {
        let _ = fs::write(path, json);
    }
}

#[tauri::command]
async fn load_history(app: AppHandle) -> Result<Vec<HistoryEntry>, String> {
    Ok(read_history_file(&app))
}

#[tauri::command]
async fn clear_history_cmd(app: AppHandle) -> Result<(), String> {
    let path = get_history_path(&app)?;
    if path.exists() {
        let _ = fs::remove_file(path);
    }
    Ok(())
}

#[tauri::command]
async fn remove_history_item_cmd(app: AppHandle, id: String) -> Result<(), String> {
    let mut entries = read_history_file(&app);
    entries.retain(|item| item.id != id);

    let path = get_history_path(&app)?;
    let json = serde_json::to_string_pretty(&entries).map_err(|e| e.to_string())?;
    fs::write(path, json).map_err(|e| e.to_string())?;

    Ok(())
}


fn get_bin_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_local_data_dir()
        .map_err(|e| e.to_string())?
        .join("bin");
    if !dir.exists() {
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    }
    Ok(dir)
}

async fn download_file(app: &AppHandle, url: &str, dest: &PathBuf, label: &str) -> Result<(), String> {
    let _ = app.emit("setup-status", format!("Download di {} in corso...", label));
    let response = reqwest::get(url).await.map_err(|e| e.to_string())?;
    if !response.status().is_success() {
        return Err(format!("Errore HTTP {} scaricando {}", response.status(), label));
    }

    let mut file = File::create(dest).map_err(|e| e.to_string())?;
    let mut stream = response.bytes_stream();

    while let Some(chunk) = stream.next().await {
        let data = chunk.map_err(|e| e.to_string())?;
        file.write_all(&data).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn extract_exe_from_zip(zip_path: &PathBuf, target_suffix: &str, dest_exe: &PathBuf) -> Result<(), String> {
    let zip_file = File::open(zip_path).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(zip_file).map_err(|e| e.to_string())?;

    for i in 0..archive.len() {
        let mut file = archive.by_index(i).map_err(|e| e.to_string())?;
        if file.name().ends_with(target_suffix) {
            let mut out_file = File::create(dest_exe).map_err(|e| e.to_string())?;
            io::copy(&mut file, &mut out_file).map_err(|e| e.to_string())?;
            return Ok(());
        }
    }
    Err(format!("File {} non trovato nell'archivio ZIP", target_suffix))
}

fn decode_ytdlp_bytes(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => bytes
            .iter()
            .map(|&b| match b {
                0x80 => '€',
                0x85 => '…',
                0x91 => '‘',
                0x92 => '’',
                0x93 => '“',
                0x94 => '”',
                0x96 => '–',
                0x97 => '—',
                _ => b as char,
            })
            .collect(),
    }
}
async fn stream_output<R: AsyncRead + Unpin>(app: AppHandle, mut reader: R) {
    let mut buf = [0u8; 512];
    let mut current_line = Vec::new();

    while let Ok(n) = reader.read(&mut buf).await {
        if n == 0 {
            break;
        }
        for &b in &buf[..n] {
            if b == b'\n' || b == b'\r' {
                if !current_line.is_empty() {
                    let line = decode_ytdlp_bytes(&current_line);
                    let _ = app.emit("download-progress", line);
                    current_line.clear();
                }
            } else {
                current_line.push(b);
            }
        }
    }

    if !current_line.is_empty() {
        let line = decode_ytdlp_bytes(&current_line);
        let _ = app.emit("download-progress", line);
    }
}
fn format_bytes(raw: &str) -> String {
    let Ok(bytes) = raw.trim().parse::<f64>() else {
        return String::new();
    };
    if bytes <= 0.0 {
        return String::new();
    }
    let mb = bytes / (1024.0 * 1024.0);
    if mb >= 1024.0 {
        format!("{:.2} GB", mb / 1024.0)
    } else {
        format!("{:.1} MB", mb)
    }
}
async fn fetch_video_metadata(
    ytdlp_path: &PathBuf,
    deno_path: &PathBuf,
    url: &str,
    referer: Option<&str>,
    format_label: &str,
) -> Option<DownloadMetadata> {
    #[cfg(target_os = "windows")]
    const CREATE_NO_WINDOW: u32 = 0x08000000;

    let mut cmd = Command::new(ytdlp_path);
    cmd.env("PYTHONIOENCODING", "utf-8");
    cmd.env("PYTHONUTF8", "1");
    cmd.args([
        "--encoding",
        "utf-8",
        "--no-playlist",
        "--playlist-items",
        "1",
        "--js-runtimes",
        &format!("deno:{}", deno_path.to_string_lossy()),
        "--print",
        "%(title)s|||%(thumbnail)s|||%(extractor_key)s|||%(uploader)s|||%(duration_string)s|||%(filesize,filesize_approx)s|||%(dynamic_range)s",
        "--skip-download",
    ]);

    if let Some(r) = referer {
        if !r.is_empty() {
            cmd.args(["--referer", r]);
        }
    }
    cmd.arg(url);

    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = cmd.output().await.ok()?;
    if !output.status.success() {
        return None;
    }

    let stdout = decode_ytdlp_bytes(&output.stdout);
    let line = stdout.lines().next()?.trim();
    let parts: Vec<&str> = line.split("|||").collect();
    if parts.len() < 5 {
        return None;
    }

    Some(DownloadMetadata {
        url: url.to_string(),
        title: if parts[0] == "NA" { url.to_string() } else { parts[0].to_string() },
        thumbnail: if parts[1] == "NA" { String::new() } else { parts[1].to_string() },
        extractor: if parts[2] == "NA" { "Web".to_string() } else { parts[2].to_string() },
        uploader: if parts[3] == "NA" { "Sconosciuto".to_string() } else { parts[3].to_string() },
        duration: if parts[4] == "NA" { "--:--".to_string() } else { parts[4].to_string() },
        format: format_label.to_string(),
        filesize: format_bytes(parts.get(5).unwrap_or(&"")),
        dynamic_range: parts.get(6).unwrap_or(&"NA").to_string(),
    })
}

#[tauri::command]
async fn preview_metadata(app: AppHandle, raw_entry: String) -> Result<DownloadMetadata, String> {
    let bin_dir = get_bin_dir(&app)?;
    let ytdlp_path = bin_dir.join("yt-dlp.exe");
    let deno_path = bin_dir.join("deno.exe");

    let (url, referer) = match raw_entry.split_once('|') {
        Some((u, r)) => (u.trim().to_string(), Some(r.trim().to_string())),
        None => (raw_entry.trim().to_string(), None),
    };

    if url.is_empty() {
        return Err("URL vuoto".into());
    }

    fetch_video_metadata(&ytdlp_path, &deno_path, &url, referer.as_deref(), "Anteprima")
        .await
        .ok_or_else(|| "Metadati non disponibili".to_string())
}
#[tauri::command]
async fn run_ytdlp_info(app: AppHandle, flag: String) -> Result<String, String> {
    if flag != "--help" && flag != "--list-extractors" {
        return Err("Parametro non consentito.".into());
    }

    #[cfg(target_os = "windows")]
    const CREATE_NO_WINDOW: u32 = 0x08000000;

    let bin_dir = get_bin_dir(&app)?;
    let ytdlp_path = bin_dir.join("yt-dlp.exe");

    let mut cmd = Command::new(ytdlp_path);
    cmd.env("PYTHONIOENCODING", "utf-8");
    cmd.env("PYTHONUTF8", "1");
    cmd.args(["--encoding", "utf-8", &flag]);

    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = cmd.output().await.map_err(|e| e.to_string())?;
    let stdout = decode_ytdlp_bytes(&output.stdout);
    let stderr = decode_ytdlp_bytes(&output.stderr);

    if stdout.trim().is_empty() && !stderr.trim().is_empty() {
        return Err(stderr);
    }
    Ok(stdout)
}

#[derive(Clone, Serialize, Deserialize)]
struct PlaylistVideoItem {
    index: usize,
    id: String,
    title: String,
    url: String,
    duration: String,
    thumbnail: String,
	filesize: String,
}

#[tauri::command]
async fn fetch_playlist_items(app: AppHandle, url: String) -> Result<Vec<PlaylistVideoItem>, String> {
    let bin_dir = get_bin_dir(&app)?;
    let ytdlp_path = bin_dir.join("yt-dlp.exe");
    let deno_path = bin_dir.join("deno.exe");

    #[cfg(target_os = "windows")]
    const CREATE_NO_WINDOW: u32 = 0x08000000;

    let mut cmd = Command::new(&ytdlp_path);
    cmd.env("PYTHONIOENCODING", "utf-8");
    cmd.env("PYTHONUTF8", "1");
    cmd.args([
        "--encoding",
        "utf-8",
        "--flat-playlist",
        "--js-runtimes",
        &format!("deno:{}", deno_path.to_string_lossy()),
        "--print",
        "%(playlist_index)s|||%(id)s|||%(title)s|||%(webpage_url)s|||%(duration_string)s|||%(thumbnails.0.url)s|||%(filesize_approx)s",
        url.trim(),
    ]);

    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = cmd.output().await.map_err(|e| e.to_string())?;
    let stdout = decode_ytdlp_bytes(&output.stdout);

    let mut items = Vec::new();
    for (i, line) in stdout.lines().enumerate() {
        let parts: Vec<&str> = line.trim().split("|||").collect();
        if parts.len() >= 4 {
            let idx = parts[0].parse::<usize>().unwrap_or(i + 1);
            let vid_id = parts[1].to_string();
            let title = if parts[2] == "NA" { format!("Video {}", idx) } else { parts[2].to_string() };
            let vid_url = if parts[3] == "NA" || parts[3].is_empty() {
                format!("https://youtube.com/vi/{}", vid_id)
            } else {
                parts[3].to_string()
            };
            let duration = parts.get(4).filter(|&&s| s != "NA").unwrap_or(&"--:--").to_string();
            let thumbnail = parts.get(5).filter(|&&s| s != "NA").unwrap_or(&"").to_string();
            let filesize = format_bytes(parts.get(6).unwrap_or(&""));

            items.push(PlaylistVideoItem {
                index: idx,
                id: vid_id,
                title,
                url: vid_url,
                duration,
                thumbnail,
                filesize,
            });
        }
    }

    if items.is_empty() {
        return Err("Nessun video trovato nella playlist.".into());
    }

    Ok(items)
}

#[tauri::command]
async fn ensure_dependencies(app: AppHandle) -> Result<String, String> {
    let bin_dir = get_bin_dir(&app)?;
    let ytdlp_path = bin_dir.join("yt-dlp.exe");
    let ffmpeg_path = bin_dir.join("ffmpeg.exe");
    let ffprobe_path = bin_dir.join("ffprobe.exe");
    let deno_path = bin_dir.join("deno.exe");
    let atomic_path = bin_dir.join("AtomicParsley.exe");

    if !ytdlp_path.exists() {
        let url = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe";
        download_file(&app, url, &ytdlp_path, "yt-dlp.exe").await?;
    }

    if !deno_path.exists() {
        let zip_path = bin_dir.join("deno.zip");
        let url = "https://github.com/denoland/deno/releases/latest/download/deno-x86_64-pc-windows-msvc.zip";
        download_file(&app, url, &zip_path, "Deno JS Runtime").await?;
        let _ = app.emit("setup-status", "Estrazione di deno.exe...");
        extract_exe_from_zip(&zip_path, "deno.exe", &deno_path)?;
        let _ = fs::remove_file(zip_path);
    }

    if !atomic_path.exists() {
        let zip_path = bin_dir.join("atomicparsley.zip");
        let url = "https://github.com/wez/atomicparsley/releases/latest/download/AtomicParsleyWindows.zip";
        download_file(&app, url, &zip_path, "AtomicParsley").await?;
        let _ = app.emit("setup-status", "Estrazione di AtomicParsley.exe...");
        extract_exe_from_zip(&zip_path, "AtomicParsley.exe", &atomic_path)?;
        let _ = fs::remove_file(zip_path);
    }

    if !ffmpeg_path.exists() || !ffprobe_path.exists() {
        let zip_path = bin_dir.join("ffmpeg.zip");
        let url = "https://github.com/yt-dlp/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip";
        download_file(&app, url, &zip_path, "FFmpeg e FFprobe").await?;
        let _ = app.emit("setup-status", "Estrazione di ffmpeg.exe e ffprobe.exe...");
        extract_exe_from_zip(&zip_path, "bin/ffmpeg.exe", &ffmpeg_path)?;
        extract_exe_from_zip(&zip_path, "bin/ffprobe.exe", &ffprobe_path)?;
        let _ = fs::remove_file(zip_path);
    }

    let _ = app.emit("setup-status", "Pronto! Controllo aggiornamenti...");
    Ok("Dipendenze pronte".into())
}

#[tauri::command]
async fn auto_update_tools(app: AppHandle) -> Result<String, String> {
    let bin_dir = get_bin_dir(&app)?;
    let ytdlp_path = bin_dir.join("yt-dlp.exe");
    let deno_path = bin_dir.join("deno.exe");

    #[cfg(target_os = "windows")]
    const CREATE_NO_WINDOW: u32 = 0x08000000;

    if ytdlp_path.exists() {
        let _ = app.emit("setup-status", "Pronto • Verifica aggiornamenti yt-dlp...");
        let mut cmd = Command::new(&ytdlp_path);
        cmd.arg("-U");
        #[cfg(target_os = "windows")]
        cmd.creation_flags(CREATE_NO_WINDOW);
        let _ = cmd.output().await;
    }

    if deno_path.exists() {
        let _ = app.emit("setup-status", "Pronto • Verifica aggiornamenti Deno...");
        let mut cmd = Command::new(&deno_path);
        cmd.arg("upgrade");
        #[cfg(target_os = "windows")]
        cmd.creation_flags(CREATE_NO_WINDOW);
        let _ = cmd.output().await;
    }

    let _ = app.emit("setup-status", "Tutti i componenti sono aggiornati e pronti!");
    Ok("Aggiornamento completato".into())
}
fn detect_default_browser() -> Option<&'static str> {
    #[cfg(target_os = "windows")]
    {
        if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
            let base = PathBuf::from(&local_app_data);
            if base.join("Google\\Chrome\\User Data").exists() {
                return Some("chrome");
            }
            if base.join("BraveSoftware\\Brave-Browser\\User Data").exists() {
                return Some("brave");
            }
            if base.join("Microsoft\\Edge\\User Data").exists() {
                return Some("edge");
            }
        }
        if let Ok(app_data) = std::env::var("APPDATA") {
            if PathBuf::from(app_data).join("Mozilla\\Firefox\\Profiles").exists() {
                return Some("firefox");
            }
        }
    }
    None
}

#[tauri::command]
async fn start_download(
    app: AppHandle,
    state: State<'_, AppState>,
    urls: Vec<String>,
    format: String,
    quality: String,
    audio_bitrate: String,
    prefer_italian: bool,
    custom_dir: String,
    embed_subs: bool,
    auto_cookies: bool,
    rate_limit: String,
) -> Result<String, String> {
    if urls.is_empty() {
        return Err("Nessun link valido inserito.".into());
    }

    state.stop_requested.store(false, Ordering::SeqCst);

    let bin_dir = get_bin_dir(&app)?;
    let ytdlp_path = bin_dir.join("yt-dlp.exe");
    let deno_path = bin_dir.join("deno.exe");

    if !ytdlp_path.exists() {
        return Err("yt-dlp.exe non trovato!".into());
    }

    let download_dir = if custom_dir.trim().is_empty() {
        app.path()
            .download_dir()
            .map_err(|e| e.to_string())?
    } else {
        PathBuf::from(custom_dir.trim())
    };

    std::fs::create_dir_all(&download_dir)
        .map_err(|e| format!("Errore cartella destinazione: {}", e))?;

    let total_urls = urls.len();
    let mut completed = 0usize;
    let mut failed = 0usize;

    for (idx, raw_entry) in urls.iter().enumerate() {
        if state.stop_requested.load(Ordering::SeqCst) {
            return Err(format!(
                "Download interrotto. Completati: {}, falliti: {}",
                completed, failed
            ));
        }

        let (url, referer) = match raw_entry.split_once('|') {
            Some((u, r)) => (
                u.trim().to_string(),
                Some(r.trim().to_string()),
            ),
            None => (raw_entry.trim().to_string(), None),
        };

        if url.is_empty() {
            failed += 1;
            continue;
        }

        let _ = app.emit(
            "download-progress",
            format!("[QUEUE]|{}|{}|{}", idx + 1, total_urls, url),
        );

        let meta = fetch_video_metadata(
            &ytdlp_path,
            &deno_path,
            &url,
            referer.as_deref(),
            &format,
        )
        .await;

        let mut args = vec![
            "--encoding".to_string(),
            "utf-8".to_string(),
            "--newline".to_string(),
            "--progress".to_string(),
            "--progress-template".to_string(),
            "download:[PROGRESS]|%(progress._percent_str)s|%(progress._speed_str)s|%(progress._eta_str)s".to_string(),
            "--no-playlist".to_string(),
            "--windows-filenames".to_string(),
            "-o".to_string(),
            "%(title)s.%(ext)s".to_string(),
            "--ffmpeg-location".to_string(),
            bin_dir.to_string_lossy().to_string(),
            "--js-runtimes".to_string(),
            format!("deno:{}", deno_path.to_string_lossy()),
            "-P".to_string(),
            download_dir.to_string_lossy().to_string(),
        ];

        if !format.starts_with("mp4_compat") {
            args.push("--embed-thumbnail".to_string());
            args.push("--embed-metadata".to_string());
        }


        if auto_cookies {
            if let Some(browser) = detect_default_browser() {
                args.push("--cookies-from-browser".to_string());
                args.push(browser.to_string());
            }
        }
        if !rate_limit.trim().is_empty() && rate_limit != "unlimited" {
            args.push("--limit-rate".to_string());
            args.push(rate_limit.trim().to_string());
        }

        let is_audio_only = matches!(
            format.as_str(),
            "mp3" | "m4a" | "opus" | "wav" | "flac" | "audio"
        );

        if embed_subs && !is_audio_only {
            args.extend([
                "--write-subs".to_string(),
                "--write-auto-subs".to_string(),
                "--sub-langs".to_string(),
                "it.*,en.*".to_string(),
                "--embed-subs".to_string(),
            ]);
        }

        // REFERER
        if let Some(ref ref_url) = referer {
            if !ref_url.is_empty() {
                args.push("--referer".to_string());
                args.push(ref_url.clone());
            }
        }

        // MODALITA AUDIO
        if is_audio_only {
            args.push("-x".to_string());
            args.push("--audio-format".to_string());
            args.push(
                if format == "audio" {
                    "mp3".to_string()
                } else {
                    format.clone()
                }
            );

            if !audio_bitrate.is_empty() && audio_bitrate != "best" {
                args.push("--audio-quality".to_string());
                args.push(audio_bitrate.clone());
            }

            if prefer_italian {
                args.push("-S".to_string());
                args.push("lang:it".to_string());
            }
        } else {
            // COMPATIBILITA MP4
            let is_compatible = format.starts_with("mp4_compat");

            // QUALITA VIDEO
            let format_selector = match quality.as_str() {
                "4320" | "8k" => "bestvideo[height<=4320]+bestaudio/best[height<=4320]",
                "2160" | "4k" => "bestvideo[height<=2160]+bestaudio/best[height<=2160]",
                "1440" | "2k" => "bestvideo[height<=1440]+bestaudio/best[height<=1440]",
                "1080" => "bestvideo[height<=1080]+bestaudio/best[height<=1080]",
                "720" => "bestvideo[height<=720]+bestaudio/best[height<=720]",
                "480" => "bestvideo[height<=480]+bestaudio/best[height<=480]",
                "360" => "bestvideo[height<=360]+bestaudio/best[height<=360]",
                "240" => "bestvideo[height<=240]+bestaudio/best[height<=240]",
                "144" => "bestvideo[height<=144]+bestaudio/best[height<=144]",
                _ => "bestvideo+bestaudio/best",
            };

            // PRIORITA CODEC E LINGUA
            let sort_order = match (prefer_italian, is_compatible) {
                (true, true) => "lang:it,res,vcodec:h264,acodec:aac,ext:mp4:m4a",
                (false, true) => "res,vcodec:h264,acodec:aac,ext:mp4:m4a",
                (true, false) => "lang:it,res,fps,vcodec:av01:vp9:h264",
                (false, false) => "res,fps,vcodec:av01:vp9:h264",
            };

            args.push("-f".to_string());
            args.push(format_selector.to_string());

            args.push("-S".to_string());
            args.push(sort_order.to_string());

            // FORMATO OUTPUT
        if is_compatible {
            let ffmpeg_exe = bin_dir.join("ffmpeg.exe");
            let ps_script = bin_dir.join("recode_41.ps1");
            let script_content = format!(
                "$f = $args[0]\r\n$tmp = $f + '.tmp.mp4'\r\n& '{}' -y -i $f -c:v libx264 -profile:v high -level:v 4.1 -refs 5 -coder 1 -crf 18 -preset slow -pix_fmt yuv420p -c:a aac -b:a 160k -map_metadata -1 -movflags +faststart $tmp\r\nif ($LASTEXITCODE -eq 0) {{ Move-Item -LiteralPath $tmp -Destination $f -Force }}\r\n",
                ffmpeg_exe.to_string_lossy()
            );
            let _ = std::fs::write(&ps_script, script_content);

            args.push("--merge-output-format".to_string());
            args.push("mp4".to_string());
            args.push("--exec".to_string());
            args.push(format!(
                "after_move:powershell -NoProfile -ExecutionPolicy Bypass -File \"{}\" %(filepath)q",
                ps_script.to_string_lossy()
            ));
        } else {
            args.push("--merge-output-format".to_string());
            args.push("mkv".to_string());
        }


		}

        // URL
        args.push(url.clone());

        // AVVIO PROCESSO
        #[cfg(target_os = "windows")]
        const CREATE_NO_WINDOW: u32 = 0x08000000;

        let mut cmd = Command::new(&ytdlp_path);

        if let Ok(current_path) = std::env::var("PATH") {
            cmd.env(
                "PATH",
                format!(
                    "{};{}",
                    bin_dir.to_string_lossy(),
                    current_path
                ),
            );
        }

        cmd.env("PYTHONUNBUFFERED", "1");
        cmd.env("PYTHONIOENCODING", "utf-8");
        cmd.env("PYTHONUTF8", "1");

        cmd.args(&args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        #[cfg(target_os = "windows")]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let mut child = match cmd.spawn() {

            Ok(process) => process,

            Err(e) => {
                failed += 1;

                let _ = app.emit(
                    "download-progress",
                    format!(
                        "[ERRORE] Avvio yt-dlp fallito: {}",
                        e
                    ),
                );

                continue;
            }
        };

        if let Some(pid) = child.id() {
            *state.current_pid.lock().unwrap() = Some(pid);
        }

        let stdout = child.stdout.take()
            .ok_or("Errore apertura stdout")?;

        let stderr = child.stderr.take()
            .ok_or("Errore apertura stderr")?;

        let app_out = app.clone();

        let out_task = tokio::spawn(async move {
            stream_output(app_out, stdout).await;
        });

        let app_err = app.clone();

        let err_task = tokio::spawn(async move {
            stream_output(app_err, stderr).await;
        });

        // ATTESA FINE DOWNLOAD
        let status_result = child.wait().await;

        let _ = tokio::join!(out_task, err_task);

        *state.current_pid.lock().unwrap() = None;

        if state.stop_requested.load(Ordering::SeqCst) {
            return Err(format!(
                "Download interrotto. Completati: {}, falliti: {}",
                completed, failed
            ));
        }

        let status = match status_result {

            Ok(s) => s,

            Err(e) => {
                failed += 1;

                let _ = app.emit(
                    "download-progress",
                    format!("[ERRORE] Attesa processo: {}", e),
                );

                continue;
            }
        };

        // DOWNLOAD COMPLETATO
        if status.success() {

            completed += 1;

            let item_meta = meta.unwrap_or(DownloadMetadata {
                url: url.clone(),
                title: url.clone(),
                thumbnail: String::new(),
                extractor: "Web".to_string(),
                uploader: "Sconosciuto".to_string(),
                duration: "--:--".to_string(),
                format: format.clone(),
				dynamic_range: "NA".to_string(),
				filesize: String::new(),
            });

            let unique_id = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis()
                .to_string();

            let entry = HistoryEntry {
                id: unique_id,
                url: item_meta.url,
                title: item_meta.title,
                thumbnail: item_meta.thumbnail,
                extractor: item_meta.extractor,
                uploader: item_meta.uploader,
                duration: item_meta.duration,
                format: item_meta.format,
				filesize: item_meta.filesize,
                timestamp: "Completato".to_string(),
            };

            append_history_file(&app, entry.clone());

            let _ = app.emit(
                "download-completed-item",
                entry,
            );

        } else {

            failed += 1;

            let _ = app.emit(
                "download-progress",
                format!(
                    "[AVVISO] Download fallito {}/{}. Passo al successivo...",
                    idx + 1,
                    total_urls
                ),
            );
        }
    }

    Ok(format!(
        "Download terminati! Completati: {} - Falliti: {} - Cartella: {}",
        completed,
        failed,
        download_dir.to_string_lossy()
    ))
}

#[tauri::command]
async fn start_playlist_download(
    app: AppHandle,
    state: State<'_, AppState>,
    url: String,
    format: String,
    quality: String,
    audio_bitrate: String,
    prefer_italian: bool,
    custom_dir: String,
    playlist_items: String,
    embed_subs: bool,
    auto_cookies: bool,
    rate_limit: String,
) -> Result<String, String> {
    let clean_url = url.trim();
    if clean_url.is_empty() {
        return Err("Inserisci il link della playlist.".into());
    }
    if clean_url.contains(char::is_whitespace) {
        return Err("Inserisci un solo link alla volta.".into());
    }
    state.stop_requested.store(false, Ordering::SeqCst);

    let bin_dir = get_bin_dir(&app)?;
    let ytdlp_path = bin_dir.join("yt-dlp.exe");
    let deno_path = bin_dir.join("deno.exe");
    let download_dir = if custom_dir.trim().is_empty() {
        app.path().download_dir().map_err(|e| e.to_string())?
    } else {
        PathBuf::from(custom_dir.trim())
    };

    let meta = fetch_video_metadata(&ytdlp_path, &deno_path, clean_url, None, &format).await;

    let is_audio_only = matches!(
        format.as_str(),
        "mp3" | "m4a" | "opus" | "wav" | "flac" | "audio"
    );
    let is_compatible = !is_audio_only && format.starts_with("mp4_compat");

        let mut args = vec![
            "--encoding".to_string(),
            "utf-8".to_string(),
            "--newline".to_string(),
            "--progress".to_string(),
            "--progress-template".to_string(),
            "download:[PROGRESS]|%(progress._percent_str)s|%(progress._speed_str)s|%(progress._eta_str)s".to_string(),
            "--no-playlist".to_string(),
            "--windows-filenames".to_string(),
            "-o".to_string(),
            "%(title)s.%(ext)s".to_string(),
            "--ffmpeg-location".to_string(),
            bin_dir.to_string_lossy().to_string(),
            "--js-runtimes".to_string(),
            format!("deno:{}", deno_path.to_string_lossy()),
            "-P".to_string(),
            download_dir.to_string_lossy().to_string(),
        ];

        if !format.starts_with("mp4_compat") {
            args.push("--embed-thumbnail".to_string());
            args.push("--embed-metadata".to_string());
        }


    if auto_cookies {
        if let Some(browser) = detect_default_browser() {
            args.push("--cookies-from-browser".to_string());
            args.push(browser.to_string());
        }
    }
    if !rate_limit.trim().is_empty() && rate_limit != "unlimited" {
        args.push("--limit-rate".to_string());
        args.push(rate_limit.trim().to_string());
    }

    if embed_subs && !is_audio_only {
        args.extend([
            "--write-subs".to_string(),
            "--write-auto-subs".to_string(),
            "--sub-langs".to_string(),
            "it.*,en.*".to_string(),
            "--embed-subs".to_string(),
        ]);
    }
    if !playlist_items.trim().is_empty() {
        args.extend([
            "--playlist-items".to_string(),
            playlist_items.trim().to_string(),
        ]);
    }

    let format_selector = match quality.as_str() {
        "1080" => "bestvideo[height<=1080]+bestaudio/best[height<=1080]",
        "720" => "bestvideo[height<=720]+bestaudio/best[height<=720]",
        "480" => "bestvideo[height<=480]+bestaudio/best[height<=480]",
        _ => "bestvideo+bestaudio/best",
    };

    let sort_order = match (prefer_italian, is_compatible) {
        (true, true) => "lang:it,res,vext:mp4,aext:m4a",
        (true, false) => "lang:it,res",
        (false, true) => "res,vext:mp4,aext:m4a",
        (false, false) => "res",
    };

    let ffmpeg_exe = bin_dir.join("ffmpeg.exe");
    let compat_exec_cmd = format!(
        "after_move:powershell -NoProfile -Command \"$f = %(filepath)q; $tmp = $f + '.tmp.mp4'; & '{}' -y -i $f -c:v libx264 -profile:v high -level:v 4.1 -refs 5 -coder 1 -crf 18 -preset slow -pix_fmt yuv420p -c:a aac -b:a 160k -map_metadata -1 -movflags +faststart $tmp; if ($LASTEXITCODE -eq 0) {{ Move-Item -LiteralPath $tmp -Destination $f -Force }}\"",
        ffmpeg_exe.to_string_lossy()
    );

    match format.as_str() {
        "mp3" | "m4a" | "flac" | "opus" => {
            if prefer_italian {
                args.extend(["-S".to_string(), "lang:it".to_string()]);
            }
            args.extend([
                "-x".to_string(),
                "--audio-format".to_string(),
                format.clone(),
                "--audio-quality".to_string(),
                audio_bitrate.clone(),
            ]);
        }
        "mp4_plus_mp3" | "mp4_compat_plus_mp3" => {
            let mp3_q = if audio_bitrate.is_empty() || audio_bitrate == "best" {
                "192k".to_string()
            } else {
                audio_bitrate.to_lowercase()
            };

            args.extend([
                "-f".to_string(),
                format_selector.to_string(),
                "-S".to_string(),
                sort_order.to_string(),
                "--merge-output-format".to_string(),
                "mp4".to_string(),
            ]);

            if is_compatible {
                args.extend(["--exec".to_string(), compat_exec_cmd]);
            }

            args.extend([
                "--exec".to_string(),
                format!(
                    "after_move:powershell -NoProfile -Command \"$f = %(filepath)q; $mp3 = [System.IO.Path]::ChangeExtension($f, '.mp3'); & '{}' -y -i $f -vn -ab {} -ar 44100 $mp3\"",
                    ffmpeg_exe.to_string_lossy(),
                    mp3_q
                ),
            ]);
        }
        _ => {
            args.extend([
                "-f".to_string(),
                format_selector.to_string(),
                "-S".to_string(),
                sort_order.to_string(),
                "--merge-output-format".to_string(),
                "mp4".to_string(),
            ]);

            if is_compatible {
                args.extend(["--exec".to_string(), compat_exec_cmd]);
            }
        }
    }

    args.push(clean_url.to_string());

        
   
    #[cfg(target_os = "windows")]
    const CREATE_NO_WINDOW: u32 = 0x08000000;

    let mut cmd = Command::new(&ytdlp_path);
    if let Ok(current_path) = std::env::var("PATH") {
        cmd.env("PATH", format!("{};{}", bin_dir.to_string_lossy(), current_path));
    }
    cmd.env("PYTHONUNBUFFERED", "1");
    cmd.env("PYTHONIOENCODING", "utf-8");
    cmd.env("PYTHONUTF8", "1");
    cmd.args(&args).stdout(Stdio::piped()).stderr(Stdio::piped());

    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let mut child = cmd.spawn().map_err(|e| format!("Errore avvio yt-dlp: {}", e))?;

    if let Some(pid) = child.id() {
        *state.current_pid.lock().unwrap() = Some(pid);
    }

    let stdout = child.stdout.take().ok_or("Errore stdout")?;
    let stderr = child.stderr.take().ok_or("Errore stderr")?;

    let app_out = app.clone();
    let out_task = tokio::spawn(async move {
        stream_output(app_out, stdout).await;
    });

    let app_err = app.clone();
    let err_task = tokio::spawn(async move {
        stream_output(app_err, stderr).await;
    });

    let status = child.wait().await.map_err(|e| e.to_string())?;
    let _ = tokio::join!(out_task, err_task);
    *state.current_pid.lock().unwrap() = None;

    if state.stop_requested.load(Ordering::SeqCst) {
        return Err("Download playlist interrotto dall'utente.".into());
    }

    if status.success() {
        let item_meta = meta.unwrap_or(DownloadMetadata {
            url: clean_url.to_string(),
            title: format!("Playlist: {}", clean_url),
            thumbnail: String::new(),
            extractor: "Playlist".to_string(),
            uploader: "Sconosciuto".to_string(),
			dynamic_range: "NA".to_string(),
            duration: "Playlist".to_string(),
            format: format.clone(),
			filesize: String::new(),
        });

        let unique_id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis()
            .to_string();

        let entry = HistoryEntry {
            id: unique_id,
            url: item_meta.url,
            title: item_meta.title,
            thumbnail: item_meta.thumbnail,
            extractor: item_meta.extractor,
            uploader: item_meta.uploader,
            duration: item_meta.duration,
            format: item_meta.format,
			filesize: item_meta.filesize, 
            timestamp: "Playlist".to_string(),
        };

        append_history_file(&app, entry.clone());
        let _ = app.emit("download-completed-item", entry);

        Ok("Download della playlist completato nella cartella dedicata!".into())
    } else {
        Err("Playlist completata con alcuni errori (controlla il log).".into())
    }
}
#[tauri::command]
async fn start_section_download(
    app: AppHandle,
    state: State<'_, AppState>,
    url: String,
    section_range: String,
    force_keyframes: bool,
    format: String,
    quality: String,
    audio_bitrate: String,
    prefer_italian: bool,
    custom_dir: String,
) -> Result<String, String> {
    let clean_url = url.trim();
    if clean_url.is_empty() {
        return Err("Inserisci il link del video.".into());
    }
    let clean_section = section_range.trim();
    if clean_section.is_empty() {
        return Err("Inserisci l'intervallo da scaricare (es. 00:01:00-00:02:30).".into());
    }

    // Se l'utente scrive solo "00:01:00-00:02:30" senza asterisco, lo aggiungiamo in automatico
    let formatted_section = if clean_section.starts_with('*') {
        clean_section.to_string()
    } else {
        format!("*{}", clean_section)
    };

    state.stop_requested.store(false, Ordering::SeqCst);

    let bin_dir = get_bin_dir(&app)?;
    let ytdlp_path = bin_dir.join("yt-dlp.exe");
    let deno_path = bin_dir.join("deno.exe");
    let download_dir = if custom_dir.trim().is_empty() {
        app.path().download_dir().map_err(|e| e.to_string())?
    } else {
        PathBuf::from(custom_dir.trim())
    };

    std::fs::create_dir_all(&download_dir)
        .map_err(|e| format!("Errore cartella destinazione: {}", e))?;

    let (real_url, referer) = match clean_url.split_once('|') {
        Some((u, r)) => (u.trim().to_string(), Some(r.trim().to_string())),
        None => (clean_url.to_string(), None),
    };

    let meta = fetch_video_metadata(&ytdlp_path, &deno_path, &real_url, referer.as_deref(), &format).await;

    let is_audio_only = matches!(format.as_str(), "mp3" | "m4a" | "opus" | "wav" | "flac" | "audio");
    let is_compatible = !is_audio_only && format.starts_with("mp4_compat");

    let mut args = vec![
        "--encoding".to_string(),
        "utf-8".to_string(),
        "--newline".to_string(),
        "--progress".to_string(),
        "--progress-template".to_string(),
        "download:[PROGRESS]|%(progress._percent_str)s|%(progress._speed_str)s|%(progress._eta_str)s".to_string(),
        "--no-playlist".to_string(),
        "--windows-filenames".to_string(),
        "--download-sections".to_string(),
        formatted_section,
        "-o".to_string(),
        "%(title)s [%(section_start)s-%(section_end)s].%(ext)s".to_string(),
        "--ffmpeg-location".to_string(),
        bin_dir.to_string_lossy().to_string(),
        "--js-runtimes".to_string(),
        format!("deno:{}", deno_path.to_string_lossy()),
        "-P".to_string(),
        download_dir.to_string_lossy().to_string(),
    ];

    if !is_compatible {
        args.push("--embed-metadata".to_string());
    }



    // Evita doppie ricodifiche: se is_compatible è true, FFmpeg ricodificherà già tutto
    if force_keyframes && !is_compatible {
        args.push("--force-keyframes-at-cuts".to_string());
    }

    if let Some(ref ref_url) = referer {
        if !ref_url.is_empty() {
            args.push("--referer".to_string());
            args.push(ref_url.clone());
        }
    }

    if is_audio_only {
        args.push("-x".to_string());
        args.push("--audio-format".to_string());
        args.push(format.clone());
        if !audio_bitrate.is_empty() && audio_bitrate != "best" {
            args.push("--audio-quality".to_string());
            args.push(audio_bitrate.clone());
        }
    } else {
        let format_selector = match quality.as_str() {
            "4320" | "8k" => "bestvideo[height<=4320]+bestaudio/best[height<=4320]",
            "2160" | "4k" => "bestvideo[height<=2160]+bestaudio/best[height<=2160]",
            "1440" | "2k" => "bestvideo[height<=1440]+bestaudio/best[height<=1440]",
            "1080" => "bestvideo[height<=1080]+bestaudio/best[height<=1080]",
            "720" => "bestvideo[height<=720]+bestaudio/best[height<=720]",
            "480" => "bestvideo[height<=480]+bestaudio/best[height<=480]",
            "360" => "bestvideo[height<=360]+bestaudio/best[height<=360]",
            _ => "bestvideo+bestaudio/best",
        };

        let sort_order = match (prefer_italian, is_compatible) {
            (true, true) => "lang:it,res,vcodec:h264,acodec:aac,ext:mp4:m4a",
            (false, true) => "res,vcodec:h264,acodec:aac,ext:mp4:m4a",
            (true, false) => "lang:it,res,fps,vcodec:av01:vp9:h264",
            (false, false) => "res,fps,vcodec:av01:vp9:h264",
        };
        args.extend([
            "-f".to_string(),
            format_selector.to_string(),
            "-S".to_string(),
            sort_order.to_string(),
        ]);

        if is_compatible {
            let ffmpeg_exe = bin_dir.join("ffmpeg.exe");
            let ps_script = bin_dir.join("recode_41.ps1");
            let script_content = format!(
                "$f = $args[0]\r\n$tmp = $f + '.tmp.mp4'\r\n& '{}' -y -i $f -c:v libx264 -profile:v high -level:v 4.1 -refs 5 -coder 1 -crf 18 -preset slow -pix_fmt yuv420p -c:a aac -b:a 160k -map_metadata -1 -movflags +faststart $tmp\r\nif ($LASTEXITCODE -eq 0) {{ Move-Item -LiteralPath $tmp -Destination $f -Force }}\r\n",
                ffmpeg_exe.to_string_lossy()
            );
            let _ = std::fs::write(&ps_script, script_content);

            args.push("--merge-output-format".to_string());
            args.push("mp4".to_string());
            args.push("--exec".to_string());
            args.push(format!(
                "after_move:powershell -NoProfile -ExecutionPolicy Bypass -File \"{}\" %(filepath)q",
                ps_script.to_string_lossy()
            ));
        } else {
            args.push("--merge-output-format".to_string());
            args.push("mkv".to_string());
        }

    }



    args.push(real_url.clone());

    #[cfg(target_os = "windows")]
    const CREATE_NO_WINDOW: u32 = 0x08000000;

    let mut cmd = Command::new(&ytdlp_path);
    if let Ok(current_path) = std::env::var("PATH") {
        cmd.env("PATH", format!("{};{}", bin_dir.to_string_lossy(), current_path));
    }
    cmd.env("PYTHONUNBUFFERED", "1");
    cmd.env("PYTHONIOENCODING", "utf-8");
    cmd.env("PYTHONUTF8", "1");
    cmd.args(&args).stdout(Stdio::piped()).stderr(Stdio::piped());

    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let mut child = cmd.spawn().map_err(|e| format!("Errore avvio yt-dlp: {}", e))?;

    if let Some(pid) = child.id() {
        *state.current_pid.lock().unwrap() = Some(pid);
    }

    let stdout = child.stdout.take().ok_or("Errore stdout")?;
    let stderr = child.stderr.take().ok_or("Errore stderr")?;

    let app_out = app.clone();
    let out_task = tokio::spawn(async move {
        stream_output(app_out, stdout).await;
    });

    let app_err = app.clone();
    let err_task = tokio::spawn(async move {
        stream_output(app_err, stderr).await;
    });

    let status = child.wait().await.map_err(|e| e.to_string())?;
    let _ = tokio::join!(out_task, err_task);
    *state.current_pid.lock().unwrap() = None;

    if state.stop_requested.load(Ordering::SeqCst) {
        return Err("Download sezione interrotto dall'utente.".into());
    }

    if status.success() {
        let item_meta = meta.unwrap_or(DownloadMetadata {
            url: real_url.clone(),
            title: format!("Sezione ({}): {}", clean_section, real_url),
            thumbnail: String::new(),
            dynamic_range: "NA".to_string(),
            extractor: "Sezione".to_string(),
            uploader: "Sconosciuto".to_string(),
            duration: clean_section.to_string(),
            format: format.clone(),
            filesize: String::new(),
        });

        let unique_id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis()
            .to_string();

        let entry = HistoryEntry {
            id: unique_id,
            url: item_meta.url,
            title: format!("{} [{}]", item_meta.title, clean_section),
            thumbnail: item_meta.thumbnail,
            extractor: item_meta.extractor,
            uploader: item_meta.uploader,
            duration: clean_section.to_string(),
            format: item_meta.format,
            filesize: item_meta.filesize,
            timestamp: "Sezione".to_string(),
        };

        append_history_file(&app, entry.clone());
        let _ = app.emit("download-completed-item", entry);

        Ok("Sezione video scaricata con successo!".into())
    } else {
        Err("Errore durante il download della sezione (controlla il log).".into())
    }
}


#[tauri::command]
async fn stop_download(state: State<'_, AppState>) -> Result<(), String> {
    state.stop_requested.store(true, Ordering::SeqCst);

    let pid = {
        let mut guard = state.current_pid.lock().unwrap();
        guard.take()
    };

    if let Some(pid) = pid {
        #[cfg(target_os = "windows")]
        {
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            let _ = tokio::process::Command::new("taskkill")
                .args(["/F", "/T", "/PID", &pid.to_string()])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .await;
        }
    }
    Ok(())
}


#[tauri::command]
async fn get_default_download_dir(app: AppHandle) -> Result<String, String> {
    let dir = app.path().download_dir().map_err(|e| e.to_string())?;
    Ok(dir.to_string_lossy().replace("/", "\\"))
}

#[tauri::command]
async fn open_download_dir(app: AppHandle, custom_dir: String) -> Result<(), String> {
    let target = if custom_dir.trim().is_empty() {
        app.path().download_dir().map_err(|e| e.to_string())?
    } else {
        PathBuf::from(custom_dir.trim())
    };
    let path_str = target.to_string_lossy().replace("/", "\\");

    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer.exe")
            .arg(&path_str)
            .spawn()
            .map_err(|e| format!("Impossibile aprire la cartella: {}", e))?;
    }
    Ok(())
}
#[tauri::command]
async fn open_external_url(url: String) -> Result<(), String> {
    let clean = url.trim();
    if !clean.starts_with("http://") && !clean.starts_with("https://") {
        return Err("URL non valido".into());
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        std::process::Command::new("cmd")
            .args(["/C", "start", "", clean])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Impossibile aprire il browser: {}", e))?;
    }
    Ok(())
}

#[tauri::command]
async fn open_sniffer(app: AppHandle, target_url: String) -> Result<(), String> {
    if let Some(existing) = app.get_webview_window("sniffer") {
        let _ = existing.close();
    }

    let parsed_url: url::Url = target_url
        .parse()
        .map_err(|_| "URL non valido per lo sniffer (includi https://)".to_string())?;

    let sniffer_window = WebviewWindowBuilder::new(&app, "sniffer", WebviewUrl::External(parsed_url))
        .visible(false)
        .build()
        .map_err(|e| format!("Errore avvio browser sniffer: {}", e))?;

    #[cfg(target_os = "windows")]
    {
        let app_handle = app.clone();
        let _ = sniffer_window.with_webview(move |webview| {
            use webview2_com::Microsoft::Web::WebView2::Win32::*;
            use webview2_com::WebResourceRequestedEventHandler;
            use windows_core::{Interface, PCWSTR, PWSTR};

            unsafe {
                let core = webview.controller().CoreWebView2().unwrap();

                if let Ok(core8) = core.cast::<ICoreWebView2_8>() {
                    let _ = core8.SetIsMuted(true);
                }

                let filter: Vec<u16> = "*\0".encode_utf16().collect();
                let _ = core.AddWebResourceRequestedFilter(
                    PCWSTR(filter.as_ptr()),
                    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                );

                let mut token = 0i64;
                let handler = WebResourceRequestedEventHandler::create(Box::new(
                    move |_, args| {
                        if let Some(args) = args {
                            if let Ok(req) = args.Request() {
                                let mut uri_pwstr = PWSTR::null();
                                if req.Uri(&mut uri_pwstr).is_ok() && !uri_pwstr.is_null() {
                                    let req_url = uri_pwstr.to_string().unwrap_or_default();
                                    let lower = req_url.to_lowercase();

                                    let stream_type = if lower.contains(".m3u8") {
                                        Some("HLS (.m3u8)")
                                    } else if lower.contains(".mpd") {
                                        Some("DASH (.mpd)")
                                    } else if lower.contains(".mp4") && !lower.contains("init.mp4") {
                                        Some("MP4")
                                    } else if lower.contains(".webm") {
                                        Some("WebM")
                                    } else {
                                        None
                                    };

                                    if let Some(stype) = stream_type {
                                        let mut referer = String::new();
                                        if let Ok(headers) = req.Headers() {
                                            let ref_name: Vec<u16> = "Referer\0".encode_utf16().collect();
                                            let mut ref_val = PWSTR::null();
                                            if headers.GetHeader(PCWSTR(ref_name.as_ptr()), &mut ref_val).is_ok()
                                                && !ref_val.is_null()
                                            {
                                                referer = ref_val.to_string().unwrap_or_default();
                                            }
                                        }

                                        let _ = app_handle.emit(
                                            "stream-sniffed",
                                            SniffedStream {
                                                url: req_url,
                                                referer,
                                                stream_type: stype.to_string(),
                                            },
                                        );
                                    }
                                }
                            }
                        }
                        Ok(())
                    },
                ));

                let _ = core.add_WebResourceRequested(&handler, &mut token);
            }
        });
    }

    let app_cleanup = app.clone();
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(20)).await;
        if let Some(win) = app_cleanup.get_webview_window("sniffer") {
            let _ = win.close();
        }
    });

    Ok(())
}
#[tauri::command]
async fn pick_folder() -> Result<Option<String>, String> {
    let folder = rfd::AsyncFileDialog::new()
        .set_title("Seleziona la cartella di destinazione")
        .pick_folder()
        .await;

    Ok(folder.map(|f| f.path().to_string_lossy().to_string()))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState {
            current_pid: Mutex::new(None),
            stop_requested: AtomicBool::new(false),
        })
        .invoke_handler(tauri::generate_handler![
            ensure_dependencies,
            auto_update_tools,
            start_download,
            start_playlist_download,
			start_section_download,
            stop_download,
            open_download_dir,
            get_default_download_dir,
            open_sniffer,
            pick_folder,
            load_history,
            clear_history_cmd,
            remove_history_item_cmd, 
            preview_metadata,
			fetch_playlist_items,
			open_external_url,
			run_ytdlp_info,
        ])

        .run(tauri::generate_context!())
        .expect("errore durante l'avvio di tauri");
}

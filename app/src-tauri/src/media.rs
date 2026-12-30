// Dyllo Agent - giong doc Windows (SAPI), sua anh co ban (System.Drawing), video tu anh (ffmpeg).

use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

static SEQ: AtomicU64 = AtomicU64::new(1);

// Bo tien to \\?\ (Windows long path) vi PowerShell/System.Drawing/ffmpeg khong nhan.
fn plain_path(p: &Path) -> String {
    let s = p.to_string_lossy().to_string();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        s
    }
}

fn temp_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "dyllo-{}-{}-{}",
        name,
        std::process::id(),
        SEQ.fetch_add(1, Ordering::SeqCst)
    ))
}

fn emit_artifact(app: Option<&AppHandle>, root: &Path, full: &Path, kind: &str) {
    let rel = full
        .strip_prefix(root)
        .map(|r| r.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|_| full.to_string_lossy().replace('\\', "/"));
    let size = fs::metadata(full).map(|m| m.len()).unwrap_or(0);
    if let Some(a) = app {
        let _ = a.emit("dyllo-event", json!({"type": "artifact", "path": rel, "kind": kind, "size": size}));
    }
}

fn rel_of(root: &Path, full: &Path, fallback: &str) -> String {
    full.strip_prefix(root)
        .map(|r| r.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|_| fallback.replace('\\', "/"))
}

// Chay script PowerShell (thuan ASCII, ghi ra tep tam) voi tham so dang chuoi.
fn run_ps(script: &str, args: &[String], timeout_secs: u64) -> Result<(bool, String, String), String> {
    let file = temp_path("ps").with_extension("ps1");
    fs::write(&file, script).map_err(|e| format!("Không ghi được script tạm: {e}"))?;
    let mut cmd = Command::new("powershell");
    cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&file)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            let _ = fs::remove_file(&file);
            return Err(format!("Không chạy được PowerShell: {e}"));
        }
    };
    let deadline = Instant::now() + Duration::from_secs(timeout_secs);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {}
            Err(e) => {
                let _ = fs::remove_file(&file);
                return Err(format!("Lỗi chờ PowerShell: {e}"));
            }
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            let _ = fs::remove_file(&file);
            return Err(format!("PowerShell chạy quá lâu (quá {timeout_secs} giây)."));
        }
        std::thread::sleep(Duration::from_millis(60));
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let _ = fs::remove_file(&file);
    Ok((
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).to_string(),
        String::from_utf8_lossy(&out.stderr).to_string(),
    ))
}

// ---------------------------------------------------------------------------
// Giong doc Windows (System.Speech)
// ---------------------------------------------------------------------------

const PS_VOICES: &str = r#"Add-Type -AssemblyName System.Speech
$s = New-Object System.Speech.Synthesis.SpeechSynthesizer
$items = @()
foreach ($v in $s.GetInstalledVoices()) {
  if ($v.Enabled) {
    $i = $v.VoiceInfo
    $items += [pscustomobject]@{ name = $i.Name; culture = $i.Culture.Name; gender = [string]$i.Gender }
  }
}
$s.Dispose()
ConvertTo-Json -InputObject @($items) -Compress
"#;

const PS_TTS: &str = r#"param([string]$TextFile, [string]$OutFile, [string]$Voice)
Add-Type -AssemblyName System.Speech
$text = [System.IO.File]::ReadAllText($TextFile, [System.Text.Encoding]::UTF8)
$s = New-Object System.Speech.Synthesis.SpeechSynthesizer
if ($Voice) { $s.SelectVoice($Voice) }
if ($OutFile) { $s.SetOutputToWaveFile($OutFile) } else { $s.SetOutputToDefaultAudioDevice() }
$s.Speak($text)
$s.Dispose()
"#;

pub fn tts_voices() -> Value {
    match run_ps(PS_VOICES, &[], 25) {
        Ok((true, out, _)) => {
            let v: Value = serde_json::from_str(out.trim()).unwrap_or_else(|_| json!([]));
            let arr = match v {
                Value::Array(a) => a,
                Value::Object(o) => vec![Value::Object(o)],
                _ => vec![],
            };
            json!({"ok": true, "voices": arr})
        }
        Ok((false, _, err)) => json!({"ok": false, "voices": [], "error": err.trim().chars().take(300).collect::<String>()}),
        Err(e) => json!({"ok": false, "voices": [], "error": e}),
    }
}

// Doc van ban bang giong Windows. out_path = None: doc tren loa; Some: ghi tep WAV.
pub fn tts_speak_to(text: &str, voice: &str, out_path: Option<&Path>) -> Result<(), String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("Thiếu nội dung cần đọc.".into());
    }
    if text.chars().count() > 12_000 {
        return Err("Văn bản quá dài để đọc (tối đa 12.000 ký tự).".into());
    }
    let tf = temp_path("tts.txt");
    fs::write(&tf, text.as_bytes()).map_err(|e| format!("Không ghi được tệp tạm: {e}"))?;
    let args = vec![
        tf.to_string_lossy().to_string(),
        out_path.map(plain_path).unwrap_or_default(),
        voice.trim().to_string(),
    ];
    let res = run_ps(PS_TTS, &args, 180);
    let _ = fs::remove_file(&tf);
    match res {
        Ok((true, _, _)) => Ok(()),
        Ok((false, out, err)) => {
            let msg = if err.trim().is_empty() { out.trim() } else { err.trim() };
            Err(format!("Giọng đọc Windows báo lỗi: {}", msg.chars().take(300).collect::<String>()))
        }
        Err(e) => Err(e),
    }
}

pub fn tool_tts(app: Option<&AppHandle>, root: &Path, args: &Value) -> String {
    let text = args.get("text").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let voice = args.get("voice").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    if text.is_empty() {
        return "LỖI: thiếu text (nội dung cần đọc).".into();
    }
    if path.is_empty() {
        return match tts_speak_to(&text, &voice, None) {
            Ok(()) => format!(
                "Đã đọc {} ký tự bằng giọng Windows{} trên loa của máy.",
                text.chars().count(),
                if voice.is_empty() { " mặc định".to_string() } else { format!(" '{voice}'") }
            ),
            Err(e) => format!("LỖI: {e}"),
        };
    }
    if !path.to_lowercase().ends_with(".wav") {
        return "LỖI: đường dẫn tệp giọng nói phải kết thúc bằng .wav.".into();
    }
    let full = match crate::resolve_for_write(root, &path) {
        Ok(p) => p,
        Err(e) => return format!("LỖI: {e}"),
    };
    if let Some(parent) = full.parent() {
        let _ = fs::create_dir_all(parent);
    }
    match tts_speak_to(&text, &voice, Some(&full)) {
        Ok(()) => {
            if !full.is_file() {
                return "LỖI: Windows không tạo được tệp WAV.".into();
            }
            let size = fs::metadata(&full).map(|m| m.len()).unwrap_or(0);
            emit_artifact(app, root, &full, "wav");
            format!(
                "Đã tạo tệp giọng nói {} ({} bytes, {} ký tự, giọng Windows{}).",
                rel_of(root, &full, &path),
                size,
                text.chars().count(),
                if voice.is_empty() { " mặc định".to_string() } else { format!(" '{voice}'") }
            )
        }
        Err(e) => format!("LỖI: {e}"),
    }
}

// ---------------------------------------------------------------------------
// Sua anh co ban (System.Drawing)
// ---------------------------------------------------------------------------

const PS_IMAGE: &str = r#"param([string]$Src,[string]$Dst,[string]$Action,[int]$W,[int]$H,[int]$X,[int]$Y,[int]$Angle)
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing
$src_img = [System.Drawing.Image]::FromFile($Src)
$sw = $src_img.Width
$sh = $src_img.Height
$out = $null
try {
  if ($Action -eq "resize") {
    if ($W -le 0 -and $H -le 0) { throw "resize can bra width hoac height" }
    if ($W -gt 0 -and $H -le 0) { $H = [int][Math]::Max(1, [Math]::Round($sh * $W / $sw)) }
    if ($H -gt 0 -and $W -le 0) { $W = [int][Math]::Max(1, [Math]::Round($sw * $H / $sh)) }
    if ($W -gt 4096) { $W = 4096 }
    if ($H -gt 4096) { $H = 4096 }
    if ($W -lt 1) { $W = 1 }
    if ($H -lt 1) { $H = 1 }
    $out = New-Object System.Drawing.Bitmap $W, $H
    $g = [System.Drawing.Graphics]::FromImage($out)
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $g.DrawImage($src_img, 0, 0, $W, $H)
    $g.Dispose()
  } elseif ($Action -eq "crop") {
    if ($W -le 0 -or $H -le 0) { throw "crop can width va height" }
    if ($X -lt 0) { $X = 0 }
    if ($Y -lt 0) { $Y = 0 }
    if ($X -ge $sw -or $Y -ge $sh) { throw "diem bat dau crop nam ngoai anh" }
    if ($X + $W -gt $sw) { $W = $sw - $X }
    if ($Y + $H -gt $sh) { $H = $sh - $Y }
    $out = New-Object System.Drawing.Bitmap $W, $H
    $g = [System.Drawing.Graphics]::FromImage($out)
    $srcRect = New-Object System.Drawing.Rectangle $X, $Y, $W, $H
    $dstRect = New-Object System.Drawing.Rectangle 0, 0, $W, $H
    $g.DrawImage($src_img, $dstRect, $srcRect, [System.Drawing.GraphicsUnit]::Pixel)
    $g.Dispose()
  } elseif ($Action -eq "rotate") {
    $a = (($Angle % 360) + 360) % 360
    if ($a -eq 90) { $src_img.RotateFlip([System.Drawing.RotateFlipType]::Rotate90FlipNone) }
    elseif ($a -eq 180) { $src_img.RotateFlip([System.Drawing.RotateFlipType]::Rotate180FlipNone) }
    elseif ($a -eq 270) { $src_img.RotateFlip([System.Drawing.RotateFlipType]::Rotate270FlipNone) }
    else { throw "angle phai la 90, 180 hoac 270" }
    $out = New-Object System.Drawing.Bitmap $src_img
  } elseif ($Action -eq "grayscale") {
    $out = New-Object System.Drawing.Bitmap $sw, $sh
    $g = [System.Drawing.Graphics]::FromImage($out)
    $cm = New-Object System.Drawing.Imaging.ColorMatrix
    $cm.Matrix00 = 0.299; $cm.Matrix01 = 0.299; $cm.Matrix02 = 0.299
    $cm.Matrix10 = 0.587; $cm.Matrix11 = 0.587; $cm.Matrix12 = 0.587
    $cm.Matrix20 = 0.114; $cm.Matrix21 = 0.114; $cm.Matrix22 = 0.114
    $cm.Matrix33 = 1; $cm.Matrix44 = 1
    $ia = New-Object System.Drawing.Imaging.ImageAttributes
    $ia.SetColorMatrix($cm)
    $rect = New-Object System.Drawing.Rectangle 0, 0, $sw, $sh
    $g.DrawImage($src_img, $rect, 0, 0, $sw, $sh, [System.Drawing.GraphicsUnit]::Pixel, $ia)
    $g.Dispose()
  } else { throw "action khong ho tro" }
  $ext = [System.IO.Path]::GetExtension($Dst).ToLower()
  if ($ext -eq ".jpg" -or $ext -eq ".jpeg") {
    $codec = [System.Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq "image/jpeg" }
    $ep = New-Object System.Drawing.Imaging.EncoderParameters 1
    $ep.Param[0] = New-Object System.Drawing.Imaging.EncoderParameter ([System.Drawing.Imaging.Encoder]::Quality, [long]92)
    $out.Save($Dst, $codec, $ep)
  } else {
    $out.Save($Dst, [System.Drawing.Imaging.ImageFormat]::Png)
  }
  Write-Output ("OK " + $out.Width + "x" + $out.Height)
} finally {
  if ($out -ne $null) { $out.Dispose() }
  $src_img.Dispose()
}
"#;

pub fn tool_edit_image(app: Option<&AppHandle>, root: &Path, args: &Value) -> String {
    let src_rel = args.get("path").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let out_rel = args.get("output").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let action = args
        .get("action")
        .and_then(|v| v.as_str())
        .unwrap_or("resize")
        .trim()
        .to_lowercase();
    if src_rel.is_empty() {
        return "LỖI: thiếu path (ảnh gốc).".into();
    }
    if out_rel.is_empty() {
        return "LỖI: thiếu output (ảnh kết quả).".into();
    }
    if !["resize", "crop", "rotate", "grayscale"].contains(&action.as_str()) {
        return "LỖI: action phải là resize, crop, rotate hoặc grayscale.".into();
    }
    let src = match crate::resolve_in_root(root, &src_rel) {
        Ok(p) => p,
        Err(e) => return format!("LỖI: {e}"),
    };
    if !src.is_file() {
        return format!("LỖI: không tìm thấy ảnh gốc '{src_rel}'.");
    }
    let low = out_rel.to_lowercase();
    if !(low.ends_with(".png") || low.ends_with(".jpg") || low.ends_with(".jpeg")) {
        return "LỖI: output phải kết thúc bằng .png, .jpg hoặc .jpeg.".into();
    }
    let dst = match crate::resolve_for_write(root, &out_rel) {
        Ok(p) => p,
        Err(e) => return format!("LỖI: {e}"),
    };
    if dst == src {
        return "LỖI: output phải khác ảnh gốc (giữ ảnh gốc để so sánh). Hãy đặt tên tệp mới.".into();
    }
    if let Some(parent) = dst.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let w = args.get("width").and_then(|v| v.as_i64()).unwrap_or(0);
    let h = args.get("height").and_then(|v| v.as_i64()).unwrap_or(0);
    let x = args.get("x").and_then(|v| v.as_i64()).unwrap_or(0);
    let y = args.get("y").and_then(|v| v.as_i64()).unwrap_or(0);
    let angle = args.get("angle").and_then(|v| v.as_i64()).unwrap_or(90);
    let argv = vec![
        plain_path(&src),
        plain_path(&dst),
        action.clone(),
        w.to_string(),
        h.to_string(),
        x.to_string(),
        y.to_string(),
        angle.to_string(),
    ];
    match run_ps(PS_IMAGE, &argv, 60) {
        Ok((true, out, _)) => {
            if !dst.is_file() {
                return "LỖI: không tạo được ảnh kết quả.".into();
            }
            let size = fs::metadata(&dst).map(|m| m.len()).unwrap_or(0);
            let dims = out.trim().trim_start_matches("OK ").trim().to_string();
            let kind = if low.ends_with(".png") { "png" } else { "jpg" };
            emit_artifact(app, root, &dst, kind);
            format!(
                "Đã sửa ảnh ({action}) và lưu tại {} ({} bytes{}). Ảnh gốc giữ nguyên tại {}.",
                rel_of(root, &dst, &out_rel),
                size,
                if dims.is_empty() { String::new() } else { format!(", {dims}") },
                src_rel
            )
        }
        Ok((false, out, err)) => {
            let msg = if err.trim().is_empty() { out.trim() } else { err.trim() };
            format!("LỖI: không sửa được ảnh: {}", msg.chars().take(400).collect::<String>())
        }
        Err(e) => format!("LỖI: {e}"),
    }
}

// ---------------------------------------------------------------------------
// Video co ban tu anh (ffmpeg)
// ---------------------------------------------------------------------------

fn ffmpeg_names() -> &'static [&'static str] {
    // Tren Windows chi nhan .exe (bo qua launcher script khong co duoi).
    #[cfg(windows)]
    {
        &["ffmpeg.exe"]
    }
    #[cfg(not(windows))]
    {
        &["ffmpeg"]
    }
}

fn find_ffmpeg() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("DYLLO_FFMPEG") {
        let pb = PathBuf::from(p);
        if pb.is_file() {
            return Some(pb);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for n in ffmpeg_names() {
                let p = dir.join(n);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let p = Path::new(&local).join("Dyllo Agent").join("ffmpeg.exe");
        if p.is_file() {
            return Some(p);
        }
    }
    if let Ok(paths) = std::env::var("PATH") {
        for dir in std::env::split_paths(&paths) {
            for n in ffmpeg_names() {
                let p = dir.join(n);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    if let Ok(up) = std::env::var("USERPROFILE") {
        let p = Path::new(&up).join(".config/freebuff-desktop/runtimes/ffmpeg/launchers/ffmpeg.exe");
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

pub fn tool_create_video(app: Option<&AppHandle>, root: &Path, args: &Value) -> String {
    let images_in: Vec<String> = match args.get("images").and_then(|v| v.as_array()) {
        Some(a) if !a.is_empty() => a
            .iter()
            .filter_map(|x| x.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect(),
        _ => return "LỖI: thiếu images (mảng đường dẫn ảnh, ít nhất 1 ảnh).".into(),
    };
    if images_in.is_empty() {
        return "LỖI: thiếu images (mảng đường dẫn ảnh, ít nhất 1 ảnh).".into();
    }
    if images_in.len() > 40 {
        return "LỖI: tối đa 40 ảnh cho một video.".into();
    }
    let out_rel = args.get("output").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    if out_rel.is_empty() {
        return "LỖI: thiếu output (ví dụ video.mp4).".into();
    }
    if !out_rel.to_lowercase().ends_with(".mp4") {
        return "LỖI: output phải kết thúc bằng .mp4.".into();
    }
    let dst = match crate::resolve_for_write(root, &out_rel) {
        Ok(p) => p,
        Err(e) => return format!("LỖI: {e}"),
    };
    let secs = args
        .get("seconds_per_image")
        .and_then(|v| v.as_f64())
        .unwrap_or(3.0)
        .clamp(1.0, 10.0);
    let w = args.get("width").and_then(|v| v.as_u64()).unwrap_or(1280).clamp(320, 1920);
    let w = (w / 2 * 2) as u32;
    let h = args.get("height").and_then(|v| v.as_u64()).unwrap_or(720).clamp(240, 1080);
    let h = (h / 2 * 2) as u32;
    let ffmpeg = match find_ffmpeg() {
        Some(p) => p,
        None => {
            return "LỖI: chưa có ffmpeg trên máy. Cài ffmpeg (https://ffmpeg.org/download.html) và thêm vào PATH, hoặc chép ffmpeg.exe vào thư mục cài Dyllo Agent (%LOCALAPPDATA%\\Dyllo Agent) rồi thử lại.".into()
        }
    };
    let mut files: Vec<PathBuf> = Vec::new();
    for rel in &images_in {
        match crate::resolve_in_root(root, rel) {
            Ok(p) if p.is_file() => files.push(p),
            Ok(_) => return format!("LỖI: không tìm thấy ảnh '{rel}'."),
            Err(e) => return format!("LỖI: {e}"),
        }
    }
    if let Some(parent) = dst.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let mut argv: Vec<String> = vec!["-y".into(), "-hide_banner".into(), "-loglevel".into(), "error".into()];
    for f in &files {
        argv.push("-loop".into());
        argv.push("1".into());
        argv.push("-t".into());
        argv.push(format!("{secs:.2}"));
        argv.push("-i".into());
        argv.push(plain_path(f));
    }
    let mut fc = String::new();
    for i in 0..files.len() {
        fc.push_str(&format!(
            "[{i}:v]scale={w}:{h}:force_original_aspect_ratio=decrease,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2:color=black,setsar=1,fps=30,format=yuv420p[v{i}];"
        ));
    }
    let ins: Vec<String> = (0..files.len()).map(|i| format!("[v{i}]")).collect();
    fc.push_str(&format!("{}concat=n={}:v=1:a=0[outv]", ins.join(""), files.len()));
    argv.push("-filter_complex".into());
    argv.push(fc);
    argv.push("-map".into());
    argv.push("[outv]".into());
    argv.push("-c:v".into());
    argv.push("libx264".into());
    argv.push("-preset".into());
    argv.push("medium".into());
    argv.push("-pix_fmt".into());
    argv.push("yuv420p".into());
    argv.push("-movflags".into());
    argv.push("+faststart".into());
    argv.push(plain_path(&dst));

    let mut cmd = Command::new(&ffmpeg);
    cmd.args(&argv).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return format!("LỖI: không chạy được ffmpeg ({}): {e}", ffmpeg.display()),
    };
    let deadline = Instant::now() + Duration::from_secs(300);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {}
            Err(e) => return format!("LỖI: lỗi chờ ffmpeg: {e}"),
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            return "LỖI: ffmpeg chạy quá lâu (quá 5 phút). Thử giảm số ảnh hoặc độ phân giải.".into();
        }
        std::thread::sleep(Duration::from_millis(120));
    }
    let out = match child.wait_with_output() {
        Ok(o) => o,
        Err(e) => return format!("LỖI: không đọc được kết quả ffmpeg: {e}"),
    };
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return format!("LỖI: ffmpeg không tạo được video: {}", err.trim().chars().take(500).collect::<String>());
    }
    if !dst.is_file() {
        return "LỖI: ffmpeg chạy xong nhưng không thấy tệp video.".into();
    }
    let size = fs::metadata(&dst).map(|m| m.len()).unwrap_or(0);
    let total = secs * files.len() as f64;
    emit_artifact(app, root, &dst, "mp4");
    format!(
        "Đã tạo video tại {} ({} bytes, {w}x{h}, {} ảnh, khoảng {:.0} giây, H.264 MP4).",
        rel_of(root, &dst, &out_rel),
        size,
        files.len(),
        total
    )
}

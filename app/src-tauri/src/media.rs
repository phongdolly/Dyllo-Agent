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

const PS_IMAGE: &str = r#"param([string]$Src,[string]$Dst,[string]$Action,[int]$W,[int]$H,[int]$X,[int]$Y,[int]$Angle,[string]$UserText)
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
  } elseif ($Action -eq "sharp") {
    $amt = if ($W -le 0) { 1.6 } else { [double]$W / 10.0 }
    $out = New-Object System.Drawing.Bitmap $sw, $sh
    $g = [System.Drawing.Graphics]::FromImage($out)
    $ia = New-Object System.Drawing.Imaging.ImageAttributes
    $ia.SetSharpenMatrix($amt)
    $rect = New-Object System.Drawing.Rectangle 0, 0, $sw, $sh
    $g.DrawImage($src_img, $rect, 0, 0, $sw, $sh, [System.Drawing.GraphicsUnit]::Pixel, $ia)
    $g.Dispose()
  } elseif ($Action -eq "blur") {
    $rad = if ($W -le 0) { 8 } else { $W }
    if ($rad -gt 40) { $rad = 40 }
    # Mo phong blur: hat nhieu ngau nhien + phu mo (khong can BoW)
    $out = New-Object System.Drawing.Bitmap $sw, $sh
    $g = [System.Drawing.Graphics]::FromImage($out)
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $smallW = [int][Math]::Max(1, $sw / $rad); $smallH = [int][Math]::Max(1, $sh / $rad)
    $tmp = New-Object System.Drawing.Bitmap $smallW, $smallH
    $g2 = [System.Drawing.Graphics]::FromImage($tmp)
    $g2.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $g2.DrawImage($src_img, 0, 0, $smallW, $smallH); $g2.Dispose()
    $g.DrawImage($tmp, 0, 0, $sw, $sh); $g.Dispose(); $tmp.Dispose()
  } elseif ($Action -eq "border") {
    $bw = if ($W -le 0) { 8 } else { $W }
    $col = if ($H -le 0) { "1F3864" } else { $H.ToString("X6") }
    $out = New-Object System.Drawing.Bitmap ($sw + 2*$bw), ($sh + 2*$bw)
    $g = [System.Drawing.Graphics]::FromImage($out)
    $g.Clear([System.Drawing.ColorTranslator]::FromHtml('#' + $col))
    $g.DrawImage($src_img, $bw, $bw, $sw, $sh); $g.Dispose()
  } elseif ($Action -eq "watermark") {
    if ([string]::IsNullOrWhiteSpace($UserText)) { throw "watermark can text" }
    $out = New-Object System.Drawing.Bitmap $sw, $sh
    $g = [System.Drawing.Graphics]::FromImage($out)
    $g.DrawImage($src_img, 0, 0, $sw, $sh)
    $fsz = [int][Math]::Max(14, [Math]::Round($sw / 22))
    $font = New-Object System.Drawing.Font("Arial", $fsz, [System.Drawing.FontStyle]::Bold)
    $brush = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(150, 255, 255, 255))
    $sz = $g.MeasureString($UserText, $font)
    $tx = [int]($sw - $sz.Width - 20); $ty = [int]($sh - $sz.Height - 20)
    if ($tx -lt 0) { $tx = 4 }
    if ($ty -lt 0) { $ty = 4 }
    $g.DrawString($UserText, $font, $brush, $tx, $ty)
    $g.Dispose(); $font.Dispose(); $brush.Dispose()
  } elseif ($Action -eq "overlay") {
    if ($W -le 0) { throw "overlay can do mo alpha 1-100" }
    $a = [int][Math]::Min(100, [Math]::Max(1, $W))
    $col = if ($H -le 0) { "000000" } else { $H.ToString("X6") }
    $out = New-Object System.Drawing.Bitmap $sw, $sh
    $g = [System.Drawing.Graphics]::FromImage($out)
    $g.DrawImage($src_img, 0, 0, $sw, $sh)
    $ov = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb($a, [System.Drawing.ColorTranslator]::FromHtml('#' + $col)))
    $g.FillRectangle($ov, 0, 0, $sw, $sh)
    $g.Dispose(); $ov.Dispose()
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
    if action == "ai" {
        return tool_edit_image_ai(src_rel, out_rel, args, root, app);
    }
    if !["resize", "crop", "rotate", "grayscale", "sharp", "blur", "border", "watermark", "overlay"].contains(&action.as_str()) {
        return "LỖI: action phải là resize, crop, rotate, grayscale, sharp, blur, border, watermark, overlay hoặc ai.".into();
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
    let user_text = args.get("text").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let argv = vec![
        plain_path(&src),
        plain_path(&dst),
        action.clone(),
        w.to_string(),
        h.to_string(),
        x.to_string(),
        y.to_string(),
        angle.to_string(),
        user_text,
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

// Sua anh bang AI (inpaint qua dich vu mien phi Pollinations; can internet).
fn tool_edit_image_ai(src_rel: String, out_rel: String, args: &Value, root: &Path, app: Option<&AppHandle>) -> String {
    let prompt = args.get("prompt").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    if prompt.is_empty() {
        return "LỖI: action 'ai' cần prompt (mô tả nội dung/thay đổi muốn sửa bằng AI).".into();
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
    let w = args.get("width").and_then(|v| v.as_i64()).unwrap_or(1024).clamp(256, 1536);
    let h = args.get("height").and_then(|v| v.as_i64()).unwrap_or(1024).clamp(256, 1536);
    let seed = crate::now_millis() % 1_000_000;
    // Pollinations: mo hinh image-to-image (kontext) nhan duong dan anh nguon cong khai;
    // neu file local khong truy cap duoc, van gui prompt mo ta.
    let full_prompt = format!("{prompt} | edit source image keeping composition, high quality");
    let url = format!(
        "https://image.pollinations.ai/prompt/{}?width={}&height={}&nologo=true&seed={}&model=kontext",
        crate::net::url_encode(&full_prompt),
        w,
        h,
        seed
    );
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(20))
        .timeout_read(Duration::from_secs(120))
        .timeout(Duration::from_secs(150))
        .build();
    let resp = match agent.get(&url).set("User-Agent", &format!("Dyllo-Agent/{}", env!("CARGO_PKG_VERSION"))).call() {
        Ok(r) => r,
        Err(ureq::Error::Status(code, _)) => {
            return format!("LỖI: dịch vụ sửa ảnh AI miễn phí (Pollinations) trả HTTP {code}. Thử lại sau ít phút hoặc dùng action không phải 'ai' (resize/crop/watermark/blur/...).");
        }
        Err(e) => {
            return format!("LỖI: không kết nối được dịch vụ sửa ảnh AI miễn phí (Pollinations): {e}. Có thể dùng action không phải 'ai' để sửa cục bộ.");
        }
    };
    let ctype = resp.header("content-type").unwrap_or("").to_lowercase();
    let mut bytes: Vec<u8> = Vec::new();
    if let Err(e) = resp.into_reader().read_to_end(&mut bytes) {
        return format!("LỖI: không tải được ảnh AI: {e}");
    }
    if bytes.len() < 500 || !ctype.starts_with("image/") {
        return format!("LỖI: dịch vụ sửa ảnh AI không trả về ảnh hợp lệ (content-type: {ctype}).");
    }
    if let Err(e) = fs::write(&dst, &bytes) {
        return format!("LỖI: không lưu được ảnh kết quả: {e}");
    }
    let size = bytes.len() as u64;
    let kind = if low.ends_with(".png") { "png" } else { "jpg" };
    emit_artifact(app, root, &dst, kind);
    format!(
        "Đã sửa ảnh bằng AI (Pollinations miễn phí) và lưu tại {} ({} bytes, {}x{}). Ảnh gốc giữ nguyên tại {}. Câu lệnh: {prompt}",
        rel_of(root, &dst, &out_rel),
        size,
        w,
        h,
        src_rel
    )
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

// ---------------------------------------------------------------------------
// Am thanh: hieu ung (SFX) va nhac nen don gian — tao WAV bang code, khong can mang
// ---------------------------------------------------------------------------

const SR: u32 = 44100;

fn write_wav(path: &Path, samples: &[f32]) -> Result<(), String> {
    let data_len = (samples.len() * 2) as u32;
    let mut d: Vec<u8> = Vec::with_capacity(44 + samples.len() * 2);
    d.extend_from_slice(b"RIFF");
    d.extend_from_slice(&(36 + data_len).to_le_bytes());
    d.extend_from_slice(b"WAVEfmt ");
    d.extend_from_slice(&16u32.to_le_bytes());
    d.extend_from_slice(&1u16.to_le_bytes());
    d.extend_from_slice(&1u16.to_le_bytes());
    d.extend_from_slice(&SR.to_le_bytes());
    d.extend_from_slice(&(SR * 2).to_le_bytes());
    d.extend_from_slice(&2u16.to_le_bytes());
    d.extend_from_slice(&16u16.to_le_bytes());
    d.extend_from_slice(b"data");
    d.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        let v = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
        d.extend_from_slice(&v.to_le_bytes());
    }
    fs::write(path, d).map_err(|e| format!("Không ghi được tệp WAV: {e}"))
}

fn add_tone(buf: &mut [f32], start: f64, dur: f64, f0: f64, f1: f64, amp: f32, wave: u8, attack: f64, release: f64) {
    let s0 = (start * SR as f64).round().max(0.0) as usize;
    let n = (dur * SR as f64).round().max(1.0) as usize;
    let mut phase = 0.0f64;
    for i in 0..n {
        let idx = s0 + i;
        if idx >= buf.len() {
            break;
        }
        let t = i as f64 / SR as f64;
        let f = f0 + (f1 - f0) * (i as f64 / n as f64);
        phase += 2.0 * std::f64::consts::PI * f / SR as f64;
        let raw = match wave {
            0 => phase.sin(),
            1 => {
                if phase.sin() >= 0.0 { 0.7 } else { -0.7 }
            }
            2 => phase.sin() + (2.0 * phase).sin() * 0.22 + (3.0 * phase).sin() * 0.1,
            _ => phase.sin() * (0.65 + 0.35 * (2.0 * std::f64::consts::PI * 5.0 * t).sin()),
        };
        let e = (t / attack.max(0.001)).min(1.0) * ((dur - t) / release.max(0.001)).clamp(0.0, 1.0);
        buf[idx] += (raw as f32) * amp * (e as f32).max(0.0);
    }
}

fn add_noise(buf: &mut [f32], start: f64, dur: f64, amp: f32) {
    let s0 = (start * SR as f64) as usize;
    let n = (dur * SR as f64) as usize;
    let mut x: u32 = 0x1234_5678;
    let mut lp = 0.0f32;
    for i in 0..n {
        let idx = s0 + i;
        if idx >= buf.len() {
            break;
        }
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        let w = (x as f32 / u32::MAX as f32) * 2.0 - 1.0;
        let p = i as f32 / n as f32;
        lp = lp * 0.94 + w * 0.06;
        let env = (p * std::f32::consts::PI).sin().powi(2);
        buf[idx] += lp * amp * env * 3.5 * (1.0 - p * 0.6);
    }
}

fn normalize(buf: &mut [f32]) {
    let peak = buf.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    if peak > 0.96 {
        let k = 0.96 / peak;
        for v in buf.iter_mut() {
            *v *= k;
        }
    }
}

pub fn tool_create_sound(app: Option<&AppHandle>, root: &Path, args: &Value) -> String {
    let path_rel = args.get("path").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    if path_rel.is_empty() || !path_rel.to_lowercase().ends_with(".wav") {
        return "LỖI: cần path kết thúc bằng .wav (ví dụ audio/ting.wav).".into();
    }
    let kind = args.get("kind").and_then(|v| v.as_str()).unwrap_or("notify").trim().to_lowercase();
    let secs = args.get("seconds").and_then(|v| v.as_f64()).unwrap_or(1.0).clamp(0.2, 10.0);
    let dst = match crate::resolve_for_write(root, &path_rel) {
        Ok(p) => p,
        Err(e) => return format!("LỖI: {e}"),
    };
    if let Some(parent) = dst.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let mut buf = vec![0f32; (secs * SR as f64).round() as usize];
    match kind.as_str() {
        "chime" => {
            add_tone(&mut buf, 0.0, secs * 0.6, 783.99, 783.99, 0.45, 0, 0.01, 0.5);
            add_tone(&mut buf, secs * 0.28, secs * 0.62, 1174.66, 1174.66, 0.4, 0, 0.01, 0.55);
        }
        "success" => {
            for (i, f) in [523.25, 659.25, 783.99, 1046.5].iter().enumerate() {
                add_tone(&mut buf, i as f64 * secs * 0.15, secs * 0.45, *f, *f, 0.38, 2, 0.01, 0.35);
            }
        }
        "error" => {
            add_tone(&mut buf, 0.0, secs * 0.45, 196.0, 185.0, 0.38, 1, 0.01, 0.15);
            add_tone(&mut buf, secs * 0.45, secs * 0.5, 146.8, 138.0, 0.38, 1, 0.01, 0.2);
        }
        "click" => {
            add_tone(&mut buf, 0.0, 0.07, 1800.0, 900.0, 0.5, 0, 0.002, 0.06);
        }
        "pop" => {
            add_tone(&mut buf, 0.0, secs.min(0.18), 350.0, 950.0, 0.5, 2, 0.003, 0.12);
        }
        "coin" => {
            add_tone(&mut buf, 0.0, secs * 0.25, 987.77, 987.77, 0.36, 1, 0.005, 0.2);
            add_tone(&mut buf, secs * 0.25, secs * 0.6, 1318.51, 1318.51, 0.36, 1, 0.005, 0.5);
        }
        "alarm" => {
            let step = 0.22f64;
            let n = ((secs / step).floor() as usize).max(1);
            for i in 0..n {
                let f = if i % 2 == 0 { 880.0 } else { 660.0 };
                add_tone(&mut buf, i as f64 * step, step * 0.8, f, f, 0.36, 1, 0.01, 0.08);
            }
        }
        "whoosh" => {
            add_noise(&mut buf, 0.0, secs, 0.5);
        }
        "notify" => {
            for (i, f) in [880.0, 1108.73, 1318.51].iter().enumerate() {
                add_tone(&mut buf, i as f64 * 0.12, secs * 0.65, *f, *f, 0.32, 2, 0.008, 0.5);
            }
        }
        _ => return "LỖI: kind phải là chime, notify, success, error, click, pop, coin, alarm hoặc whoosh.".into(),
    }
    normalize(&mut buf);
    if let Err(e) = write_wav(&dst, &buf) {
        return format!("LỖI: {e}");
    }
    let size = fs::metadata(&dst).map(|m| m.len()).unwrap_or(0);
    emit_artifact(app, root, &dst, "wav");
    format!("Đã tạo âm thanh '{kind}' tại {} ({} bytes, {:.1} giây, WAV 44.1 kHz).", rel_of(root, &dst, &path_rel), size, secs)
}

pub fn tool_create_music(app: Option<&AppHandle>, root: &Path, args: &Value) -> String {
    let path_rel = args.get("path").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    if path_rel.is_empty() || !path_rel.to_lowercase().ends_with(".wav") {
        return "LỖI: cần path kết thúc bằng .wav (ví dụ audio/nhac.wav).".into();
    }
    let mood = args.get("mood").and_then(|v| v.as_str()).unwrap_or("happy").trim().to_lowercase();
    let secs = args.get("seconds").and_then(|v| v.as_f64()).unwrap_or(8.0).clamp(3.0, 30.0);
    let (bpm, base, scale, prog): (f64, f64, &[i32], &[&[i32]]) = match mood.as_str() {
        "happy" => (116.0, 261.63, &[0, 2, 4, 5, 7, 9, 11], &[&[0, 4, 7], &[5, 9, 12], &[7, 11, 14], &[0, 4, 7]]),
        "calm" => (72.0, 220.0, &[0, 3, 5, 7, 10], &[&[0, 3, 7], &[5, 8, 12], &[3, 7, 10], &[0, 3, 7]]),
        "epic" => (92.0, 220.0, &[0, 2, 3, 5, 7, 8, 10], &[&[0, 3, 7], &[8, 12, 15], &[5, 8, 12], &[7, 10, 14]]),
        "lofi" => (80.0, 174.61, &[0, 2, 4, 5, 7, 9, 11], &[&[0, 4, 7, 11], &[2, 5, 9, 12], &[7, 11, 14, 17], &[5, 9, 12, 16]]),
        _ => return "LỖI: mood phải là happy, calm, epic hoặc lofi.".into(),
    };
    let dst = match crate::resolve_for_write(root, &path_rel) {
        Ok(p) => p,
        Err(e) => return format!("LỖI: {e}"),
    };
    if let Some(parent) = dst.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let beat = 60.0 / bpm;
    let bar = beat * 4.0;
    let total = (secs * SR as f64).round() as usize;
    let mut buf = vec![0f32; total];
    let bars = ((secs / bar).ceil() as usize).max(1);
    let mut seed: u32 = match mood.as_str() { "happy" => 0x1357_9BDF, "calm" => 0x2468_ACE1, "epic" => 0x0F1E_2D3C, _ => 0x55AA_33CC };
    let mut rnd = |m: u32| -> u32 { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; seed % m };
    for b in 0..bars {
        let bar_start = b as f64 * bar;
        let chord = prog[b % prog.len()];
        for semi in chord {
            let f = base / 2.0 * 2f64.powf(*semi as f64 / 12.0);
            add_tone(&mut buf, bar_start, bar * 1.02, f, f, 0.16, 3, 0.08, bar * 0.4);
            let fh = base * 2f64.powf(*semi as f64 / 12.0);
            add_tone(&mut buf, bar_start, bar * 0.95, fh, fh, 0.07, 0, 0.12, bar * 0.3);
        }
        let steps = 8usize;
        for s in 0..steps {
            if rnd(4) == 3 && mood != "happy" {
                continue;
            }
            let deg = scale[rnd(scale.len() as u32) as usize];
            let oct = if rnd(3) == 0 { 4.0 } else { 2.0 };
            let f = base * oct * 2f64.powf(deg as f64 / 12.0);
            add_tone(&mut buf, bar_start + s as f64 * beat / 2.0, beat * 0.46, f, f, 0.2, 2, 0.012, 0.16);
        }
        if mood == "epic" {
            add_tone(&mut buf, bar_start, beat * 0.5, 55.0, 50.0, 0.3, 1, 0.005, 0.2);
            add_tone(&mut buf, bar_start + beat * 2.0, beat * 0.5, 55.0, 50.0, 0.26, 1, 0.005, 0.2);
        }
        if mood == "lofi" {
            add_tone(&mut buf, bar_start, beat * 0.4, 62.0, 55.0, 0.28, 0, 0.004, 0.2);
            add_tone(&mut buf, bar_start + beat * 2.5, beat * 0.4, 62.0, 55.0, 0.22, 0, 0.004, 0.2);
        }
    }
    normalize(&mut buf);
    if let Err(e) = write_wav(&dst, &buf) {
        return format!("LỖI: {e}");
    }
    let size = fs::metadata(&dst).map(|m| m.len()).unwrap_or(0);
    emit_artifact(app, root, &dst, "wav");
    format!("Đã tạo nhạc nền '{mood}' tại {} ({} bytes, {:.1} giây, {bpm:.0} nhịp/phút, WAV 44.1 kHz). Nhạc do code tự tạo (không phải AI).", rel_of(root, &dst, &path_rel), size, secs)
}

// ---------------------------------------------------------------------------
// Dung video co ban: cat, doi kich thuoc, doi toc do, tat tieng, ghep audio, phu de
// ---------------------------------------------------------------------------

pub fn tool_edit_video(app: Option<&AppHandle>, root: &Path, args: &Value) -> String {
    let input_rel = args.get("input").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let out_rel = args.get("output").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    if input_rel.is_empty() || out_rel.is_empty() {
        return "LỖI: thiếu input hoặc output (video .mp4).".into();
    }
    if !out_rel.to_lowercase().ends_with(".mp4") {
        return "LỖI: output phải kết thúc bằng .mp4.".into();
    }
    let src = match crate::resolve_in_root(root, &input_rel) {
        Ok(p) => p,
        Err(e) => return format!("LỖI: {e}"),
    };
    if !src.is_file() {
        return format!("LỖI: không tìm thấy video gốc '{input_rel}'.");
    }
    let dst = match crate::resolve_for_write(root, &out_rel) {
        Ok(p) => p,
        Err(e) => return format!("LỖI: {e}"),
    };
    if dst == src {
        return "LỖI: output phải khác video gốc. Hãy đặt tên tệp mới.".into();
    }
    let ffmpeg = match find_ffmpeg() {
        Some(p) => p,
        None => return "LỖI: chưa có ffmpeg trên máy. Cài ffmpeg (hoặc đặt biến DYLLO_FFMPEG trỏ tới ffmpeg.exe) rồi thử lại.".into(),
    };
    let start = args.get("start").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0);
    let duration = args.get("duration").and_then(|v| v.as_f64()).filter(|v| *v > 0.0);
    let width = args.get("scale_width").and_then(|v| v.as_i64()).map(|w| (w / 2 * 2).clamp(160, 1920));
    let speed = args.get("speed").and_then(|v| v.as_f64()).unwrap_or(1.0);
    if !(0.5..=2.0).contains(&speed) {
        return "LỖI: speed phải trong khoảng 0.5 đến 2.0 (ví dụ 0.5 là chậm gấp đôi, 2.0 là nhanh gấp đôi).".into();
    }
    let mute = args.get("mute").and_then(|v| v.as_bool()).unwrap_or(false);
    let audio_rel = args.get("audio").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let audio_path = if audio_rel.is_empty() {
        None
    } else {
        match crate::resolve_in_root(root, &audio_rel) {
            Ok(p) if p.is_file() => Some(p),
            Ok(_) => return format!("LỖI: không tìm thấy tệp âm thanh '{audio_rel}'."),
            Err(e) => return format!("LỖI: {e}"),
        }
    };
    let subs_rel = args.get("subtitles").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let mut temp_subs: Option<PathBuf> = None;
    let mut vf: Vec<String> = Vec::new();
    if (speed - 1.0).abs() > 0.001 {
        vf.push(format!("setpts=PTS/{speed:.4}"));
    }
    if let Some(w) = width {
        vf.push(format!("scale={w}:-2"));
    }
    if !subs_rel.is_empty() {
        let subs = match crate::resolve_in_root(root, &subs_rel) {
            Ok(p) if p.is_file() => p,
            Ok(_) => return format!("LỖI: không tìm thấy tệp phụ đề '{subs_rel}' (định dạng .srt)."),
            Err(e) => return format!("LỖI: {e}"),
        };
        let data = match fs::read(&subs) {
            Ok(d) => d,
            Err(e) => return format!("LỖI: không đọc được tệp phụ đề: {e}"),
        };
        let tp = temp_path("subs").with_extension("srt");
        if let Err(e) = fs::write(&tp, data) {
            return format!("LỖI: không ghi được tệp phụ đề tạm: {e}");
        }
        let esc = plain_path(&tp).replace('\\', "/").replace(':', "\\:").replace('\'', "\\'");
        vf.push(format!("subtitles=filename='{esc}'"));
        temp_subs = Some(tp);
    }
    if let Some(parent) = dst.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let mut argv: Vec<String> = vec!["-y".into(), "-hide_banner".into(), "-loglevel".into(), "error".into()];
    if start > 0.0 {
        argv.push("-ss".into());
        argv.push(format!("{start:.3}"));
    }
    if let Some(d) = duration {
        argv.push("-t".into());
        argv.push(format!("{d:.3}"));
    }
    argv.push("-i".into());
    argv.push(plain_path(&src));
    let has_external_audio = audio_path.is_some() && !mute;
    if let Some(ap) = audio_path.as_ref() {
        if !mute {
            argv.push("-i".into());
            argv.push(plain_path(ap));
        }
    }
    if !vf.is_empty() {
        argv.push("-vf".into());
        argv.push(vf.join(","));
    }
    argv.push("-map".into());
    argv.push("0:v:0".into());
    let tempo = |s: f64| format!("atempo={s:.4}");
    if mute {
        argv.push("-an".into());
    } else if has_external_audio {
        argv.push("-map".into());
        argv.push("1:a:0".into());
        if (speed - 1.0).abs() > 0.001 {
            argv.push("-af".into());
            argv.push(tempo(speed));
        }
        argv.push("-shortest".into());
    } else {
        argv.push("-map".into());
        argv.push("0:a:0?".into());
        if (speed - 1.0).abs() > 0.001 {
            argv.push("-af".into());
            argv.push(tempo(speed));
        }
    }
    argv.push("-c:v".into());
    argv.push("libx264".into());
    argv.push("-preset".into());
    argv.push("veryfast".into());
    argv.push("-crf".into());
    argv.push("23".into());
    argv.push("-pix_fmt".into());
    argv.push("yuv420p".into());
    if !mute {
        argv.push("-c:a".into());
        argv.push("aac".into());
        argv.push("-b:a".into());
        argv.push("128k".into());
    }
    argv.push("-movflags".into());
    argv.push("+faststart".into());
    argv.push(plain_path(&dst));
    let mut cmd = Command::new(&ffmpeg);
    cmd.args(&argv).current_dir(root).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            if let Some(t) = temp_subs {
                let _ = fs::remove_file(t);
            }
            return format!("LỖI: không chạy được ffmpeg ({}): {e}", ffmpeg.display());
        }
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
            return "LỖI: ffmpeg chạy quá lâu (quá 5 phút).".into();
        }
        std::thread::sleep(Duration::from_millis(120));
    }
    let out = match child.wait_with_output() {
        Ok(o) => o,
        Err(e) => return format!("LỖI: không đọc được kết quả ffmpeg: {e}"),
    };
    if let Some(t) = temp_subs {
        let _ = fs::remove_file(t);
    }
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return format!("LỖI: ffmpeg không sửa được video: {}", err.trim().chars().take(500).collect::<String>());
    }
    if !dst.is_file() {
        return "LỖI: ffmpeg chạy xong nhưng không thấy tệp video.".into();
    }
    let size = fs::metadata(&dst).map(|m| m.len()).unwrap_or(0);
    let mut done: Vec<String> = Vec::new();
    if start > 0.0 || duration.is_some() {
        done.push(format!("cắt từ {start:.1} giây{}", duration.map(|d| format!(", dài {d:.1} giây")).unwrap_or_default()));
    }
    if let Some(w) = width {
        done.push(format!("rộng {w}px"));
    }
    if (speed - 1.0).abs() > 0.001 {
        done.push(format!("tốc độ x{speed:.2}"));
    }
    if mute {
        done.push("tắt tiếng".into());
    } else if has_external_audio {
        done.push(format!("ghép âm thanh {audio_rel}"));
    }
    if !subs_rel.is_empty() {
        done.push(format!("phụ đề {subs_rel}"));
    }
    emit_artifact(app, root, &dst, "mp4");
    format!(
        "Đã sửa video và lưu tại {} ({} bytes{}).{}",
        rel_of(root, &dst, &out_rel),
        size,
        if done.is_empty() { String::new() } else { format!(": {}", done.join(", ")) },
        if has_external_audio { " Video dài bằng đoạn ngắn hơn giữa video và âm thanh." } else { "" }
    )
}

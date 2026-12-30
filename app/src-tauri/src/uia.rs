// Dieu khien may tinh qua cay dieu khien Windows (UI Automation): doc nut/ô nhập, bấm theo phần tử, nhập chữ.
// Va chay lenh voi quyen quan tri (UAC).
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

static SEQ: AtomicU64 = AtomicU64::new(0);

fn temp_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "dyllo-{}-{}-{}",
        name,
        std::process::id(),
        SEQ.fetch_add(1, Ordering::SeqCst)
    ))
}

fn snap_path() -> PathBuf {
    crate::config_dir().join("uia_snapshot.json")
}

const PS_UIA: &str = r#"param([string]$Mode, [string]$A1, [string]$A2, [string]$A3)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class DylloWin {
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, uint d, int e);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
}
"@
$AE = [System.Windows.Automation.AutomationElement]
$TS = [System.Windows.Automation.TreeScope]
$CT = [System.Windows.Automation.ControlType]
$TW = [System.Windows.Automation.TreeWalker]::ControlViewWalker
$snap = $env:DYLLO_UIA_SNAP
function Pats($el) {
  $names = @()
  try {
    foreach ($p in $el.GetSupportedPatterns()) {
      $n = $p.ProgrammaticName
      if ($n -match '^Invoke') { $names += 'invoke' }
      elseif ($n -match '^Toggle') { $names += 'toggle' }
      elseif ($n -match '^SelectionItem') { $names += 'select' }
      elseif ($n -match '^ExpandCollapse') { $names += 'expand' }
      elseif ($n -match '^Value') { $names += 'value' }
      elseif ($n -match '^ScrollItem') { $names += 'scroll' }
    }
  } catch {}
  return ($names | Select-Object -Unique)
}
function Walk($el, [string]$path, [int]$depth, [int]$max, $out) {
  if ($out.Count -ge $max -or $depth -gt 8) { return }
  $child = $TW.GetFirstChild($el)
  $i = 0
  while ($child -ne $null -and $out.Count -lt $max) {
    $cpath = if ($path -eq '') { "$i" } else { "$path,$i" }
    $ct = ''; $nm = ''; $id = ''; $en = $true; $x = 0; $y = 0; $w = 0; $h = 0
    try { $ct = $child.Current.ControlType.ProgrammaticName -replace '^ControlType\.', '' } catch {}
    try { $nm = $child.Current.Name } catch {}
    try { $id = $child.Current.AutomationId } catch {}
    try { $en = $child.Current.IsEnabled } catch {}
    try {
      $r = $child.Current.BoundingRectangle
      if ($r -ne $null -and -not [double]::IsInfinity($r.X) -and -not [double]::IsInfinity($r.Y) -and -not [double]::IsInfinity($r.Width)) {
        $x = [int]$r.X; $y = [int]$r.Y; $w = [int]$r.Width; $h = [int]$r.Height
      }
    } catch {}
    $skipType = ($ct -in @('Pane','Group','Custom','Image','Text','Thumb','ScrollBar','Separator','TitleBar'))
    $include = $false
    if (-not $skipType -and ($nm -or $id)) { $include = $true }
    elseif ($ct -in @('Pane','Group','Custom') -and $nm) { $include = $true }
    if ($include -and $w -gt 0 -and $h -gt 0) {
      $pats = @(Pats $child)
      $val = ''
      if ($pats -contains 'value') { try { $val = $child.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).Current.Value } catch {} }
      if ($val.Length -gt 80) { $val = $val.Substring(0, 80) + '...' }
      [void]$out.Add([pscustomobject]@{ i = $out.Count; path = $cpath; type = $ct; name = "$nm"; id = "$id"; x = $x; y = $y; w = $w; h = $h; enabled = $en; pats = ($pats -join ','); value = "$val" })
    }
    $i++
    Walk $child $cpath ($depth + 1) $max $out
    $child = $TW.GetNextSibling($child)
  }
}
function FindWin($text) {
  $wins = $AE::RootElement.FindAll($TS::Children, [System.Windows.Automation.Condition]::TrueCondition)
  $first = $null
  foreach ($w in $wins) {
    try {
      if ($w.Current.ControlType -ne $CT::Window) { continue }
      $nm = $w.Current.Name
      if (-not $nm) { continue }
      if ($first -eq $null) { $first = $w }
      if ($text -ne '' -and $nm.ToLower().Contains($text.ToLower())) { return $w }
    } catch {}
  }
  if ($text -eq '') { return $first }
  return $null
}
if ($Mode -eq 'windows') {
  $wins = $AE::RootElement.FindAll($TS::Children, [System.Windows.Automation.Condition]::TrueCondition)
  $fgH = [DylloWin]::GetForegroundWindow(); $fgPid = 0
  [void][DylloWin]::GetWindowThreadProcessId($fgH, [ref]$fgPid)
  $arr = @()
  foreach ($w in $wins) {
    try {
      if ($w.Current.ControlType -ne $CT::Window) { continue }
      $nm = $w.Current.Name; if (-not $nm) { continue }
      $r = $w.Current.BoundingRectangle
      $arr += [pscustomobject]@{ title = "$nm"; pid = $w.Current.ProcessId; x = [int]$r.X; y = [int]$r.Y; w = [int]$r.Width; h = [int]$r.Height; fg = ($w.Current.ProcessId -eq $fgPid) }
    } catch {}
  }
  ConvertTo-Json -InputObject @($arr) -Compress -Depth 4
  exit 0
}
if ($Mode -eq 'activate') {
  $win = FindWin $A1
  if ($win -eq $null) { Write-Output 'ERR:khong tim thay cua so'; exit 1 }
  $h = [IntPtr]$win.Current.NativeWindowHandle
  try { [void][DylloWin]::ShowWindow($h, 9) } catch {}
  [void][DylloWin]::SetForegroundWindow($h)
  Write-Output ("OK:da dua cua so len truoc (" + $win.Current.Name + ")")
  exit 0
}
if ($Mode -eq 'tree') {
  $win = $null
  if ($A1 -ne '') { $win = FindWin $A1 }
  if ($win -eq $null -and $A1 -eq '') {
    $h = [DylloWin]::GetForegroundWindow()
    try { $win = $AE::FromHandle($h) } catch {}
  }
  if ($win -eq $null) { Write-Output 'ERR:khong tim thay cua so'; exit 1 }
  $max = 140
  try { $max = [int]$A2 } catch {}
  if ($max -lt 10) { $max = 10 }; if ($max -gt 200) { $max = 200 }
  $out = New-Object System.Collections.ArrayList
  $title = ''; try { $title = $win.Current.Name } catch {}
  Walk $win '' 0 $max $out
  $obj = [pscustomobject]@{ title = "$title"; pid = $win.Current.ProcessId; elements = @($out) }
  [System.IO.File]::WriteAllText($snap, ($obj | ConvertTo-Json -Depth 6 -Compress), [System.Text.Encoding]::UTF8)
  Write-Output ("OK:" + $out.Count)
  exit 0
}
if ($Mode -eq 'act') {
  if (-not (Test-Path -LiteralPath $snap)) { Write-Output 'ERR:chua co cay giao dien, hay goi ui_tree truoc'; exit 1 }
  $obj = Get-Content -Raw -Encoding UTF8 -LiteralPath $snap | ConvertFrom-Json
  $idx = -1; try { $idx = [int]$A1 } catch {}
  $target = $null
  foreach ($e in @($obj.elements)) { if ([int]$e.i -eq $idx) { $target = $e; break } }
  if ($target -eq $null) { Write-Output 'ERR:chi so khong co trong cay, hay goi ui_tree lai'; exit 1 }
  $wins = $AE::RootElement.FindAll($TS::Children, [System.Windows.Automation.Condition]::TrueCondition)
  $win = $null
  foreach ($w in $wins) {
    try { if ($w.Current.ProcessId -eq [int]$obj.pid -and $w.Current.Name -eq $obj.title) { $win = $w; break } } catch {}
  }
  if ($win -eq $null) { Write-Output 'ERR:cua so da dong hoac doi ten, hay goi ui_tree lai'; exit 1 }
  $cur = $win
  foreach ($seg in ("$($target.path)" -split ',')) {
    $n = 0; try { $n = [int]$seg } catch {}
    $child = $TW.GetFirstChild($cur)
    for ($k = 0; $k -lt $n -and $child -ne $null; $k++) { $child = $TW.GetNextSibling($child) }
    if ($child -eq $null) { Write-Output 'ERR:cay giao dien da thay doi, hay goi ui_tree lai'; exit 1 }
    $cur = $child
  }
  $nm = "$($target.name)"
  if ($A3 -eq 'settext') {
    $vp = $null
    try { $vp = $cur.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern) } catch {}
    $ro = $true
    try { $ro = $cur.Current.IsReadOnly } catch {}
    if ($vp -ne $null -and -not $ro) {
      $vp.SetValue($A2)
      Write-Output ("OK:da nhap chu vao [" + $idx + "] " + $nm)
      exit 0
    }
    # Fallback cho o khong ho tro ValuePattern (vd Notepad): dua cua so len, chon het roi dan tu bo nho tam.
    $h = [IntPtr]$win.Current.NativeWindowHandle
    try { [void][DylloWin]::ShowWindow($h, 9) } catch {}
    try { [void][DylloWin]::SetForegroundWindow($h) } catch {}
    try { $cur.SetFocus() } catch {}
    Start-Sleep -Milliseconds 250
    Set-Clipboard -Value $A2
    Add-Type -AssemblyName System.Windows.Forms
    [System.Windows.Forms.SendKeys]::SendWait('^a')
    Start-Sleep -Milliseconds 100
    [System.Windows.Forms.SendKeys]::SendWait('^v')
    Start-Sleep -Milliseconds 300
    Write-Output ("OK:da nhap chu vao [" + $idx + "] " + $nm + " (dan tu bo nho tam)")
    exit 0
  }
  $h = [IntPtr]$win.Current.NativeWindowHandle
  try { [void][DylloWin]::ShowWindow($h, 9) } catch {}
  try { [void][DylloWin]::SetForegroundWindow($h) } catch {}
  try { $cur.SetFocus() } catch {}
  Start-Sleep -Milliseconds 150
  $done = $false
  if (-not $done) { try { $p = $cur.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern); $p.Invoke(); $done = $true } catch {} }
  if (-not $done) { try { $p = $cur.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern); $p.Toggle(); $done = $true } catch {} }
  if (-not $done) { try { $p = $cur.GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern); $p.Select(); $done = $true } catch {} }
  if (-not $done) { try { $p = $cur.GetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern); $p.Expand(); $done = $true } catch {} }
  if (-not $done) {
    $cx = [int]([int]$target.x + [int]$target.w / 2); $cy = [int]([int]$target.y + [int]$target.h / 2)
    [void][DylloWin]::SetCursorPos($cx, $cy)
    Start-Sleep -Milliseconds 90
    [DylloWin]::mouse_event(2, 0, 0, 0, 0); Start-Sleep -Milliseconds 50; [DylloWin]::mouse_event(4, 0, 0, 0, 0)
    $done = $true
  }
  if ($done) { Write-Output ("OK:da bam [" + $idx + "] " + $nm) } else { Write-Output 'ERR:khong bam duoc phan tu nay' }
  exit 0
}
Write-Output 'ERR:mode khong hop le'
exit 1
"#;

fn run_uia(mode: &str, args: &[&str], timeout_secs: u64) -> Result<(bool, String, String), String> {
    let script = temp_path("uia").with_extension("ps1");
    fs::write(&script, PS_UIA).map_err(|e| format!("Không ghi được tệp tạm: {e}"))?;
    let mut cmd = Command::new("powershell.exe");
    cmd.arg("-NoProfile")
        .arg("-NonInteractive")
        .arg("-ExecutionPolicy")
        .arg("Bypass")
        .arg("-File")
        .arg(&script)
        .arg(mode)
        .args(args)
        .env("DYLLO_UIA_SNAP", snap_path())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd.spawn().map_err(|e| format!("Không chạy được PowerShell: {e}"))?;
    let deadline = Instant::now() + Duration::from_secs(timeout_secs);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {}
            Err(e) => return Err(format!("Lỗi chờ PowerShell: {e}")),
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("UI Automation chạy quá lâu (quá {timeout_secs} giây)"));
        }
        std::thread::sleep(Duration::from_millis(60));
    }
    let out = child.wait_with_output().map_err(|e| format!("Lỗi đọc kết quả: {e}"))?;
    let _ = fs::remove_file(&script);
    Ok((
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).trim().to_string(),
        String::from_utf8_lossy(&out.stderr).trim().to_string(),
    ))
}

fn first_err(out: &str, err: &str) -> String {
    let t = if !out.trim().is_empty() { out.trim() } else { err.trim() };
    t.lines().next().unwrap_or("").chars().take(300).collect()
}

pub fn windows() -> String {
    match run_uia("windows", &[], 30) {
        Ok((true, out, _)) => {
            let v: Value = serde_json::from_str(&out).unwrap_or(json!([]));
            let arr = v.as_array().cloned().unwrap_or_default();
            if arr.is_empty() {
                return "Không thấy cửa sổ nào đang mở.".into();
            }
            let mut lines: Vec<String> = Vec::new();
            for w in arr.iter().take(40) {
                let title = w.get("title").and_then(|x| x.as_str()).unwrap_or("").chars().take(90).collect::<String>();
                let pid = w.get("pid").and_then(|x| x.as_i64()).unwrap_or(0);
                let fg = w.get("fg").and_then(|x| x.as_bool()).unwrap_or(false);
                let b = format!(
                    "{}x{}",
                    w.get("w").and_then(|x| x.as_i64()).unwrap_or(0),
                    w.get("h").and_then(|x| x.as_i64()).unwrap_or(0)
                );
                lines.push(format!("{}- \"{}\" (pid {pid}, {b}){}", if fg { "* " } else { "" }, title, if fg { " [đang ở trước]" } else { "" }));
            }
            format!("Cửa sổ đang mở (dấu * là cửa sổ đang ở trước):\n{}", lines.join("\n"))
        }
        Ok((false, out, err)) => format!("LỖI: {}", first_err(&out, &err)),
        Err(e) => format!("LỖI: {e}"),
    }
}

pub fn tree(args: &Value) -> String {
    let filter = args.get("window").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let max = args.get("max").and_then(|v| v.as_i64()).unwrap_or(60).clamp(10, 120);
    let filter_el = args.get("filter").and_then(|v| v.as_str()).unwrap_or("").trim().to_lowercase();
    let snap = snap_path();
    let _ = fs::remove_file(&snap);
    match run_uia("tree", &[filter.as_str(), "140"], 40) {
        Ok((true, _, _)) => {
            let raw = match fs::read_to_string(&snap) {
                Ok(r) => r,
                Err(e) => return format!("LỖI: không đọc được cây giao diện: {e}"),
            };
            let v: Value = match serde_json::from_str(raw.trim_start_matches('\u{feff}')) {
                Ok(x) => x,
                Err(e) => return format!("LỖI: cây giao diện không hợp lệ: {e}"),
            };
            let title = v.get("title").and_then(|x| x.as_str()).unwrap_or("");
            let pid = v.get("pid").and_then(|x| x.as_i64()).unwrap_or(0);
            let arr = v.get("elements").and_then(|x| x.as_array()).cloned().unwrap_or_default();
            let mut lines: Vec<String> = Vec::new();
            for e in arr.iter() {
                let idx = e.get("i").and_then(|x| x.as_i64()).unwrap_or(0);
                let ty = e.get("type").and_then(|x| x.as_str()).unwrap_or("");
                let name = e.get("name").and_then(|x| x.as_str()).unwrap_or("");
                let id = e.get("id").and_then(|x| x.as_str()).unwrap_or("");
                let pats = e.get("pats").and_then(|x| x.as_str()).unwrap_or("");
                let val = e.get("value").and_then(|x| x.as_str()).unwrap_or("");
                let enabled = e.get("enabled").and_then(|x| x.as_bool()).unwrap_or(true);
                if !filter_el.is_empty() {
                    let hay = format!("{ty} {name} {id} {val}").to_lowercase();
                    if !hay.contains(&filter_el) {
                        continue;
                    }
                }
                let nm: String = name.chars().take(70).collect();
                let mut s = format!("[{idx}] {ty} \"{nm}\"");
                if !id.is_empty() {
                    s.push_str(&format!(" id={id}"));
                }
                let w = e.get("w").and_then(|x| x.as_i64()).unwrap_or(0);
                let h = e.get("h").and_then(|x| x.as_i64()).unwrap_or(0);
                let x = e.get("x").and_then(|x| x.as_i64()).unwrap_or(0);
                let y = e.get("y").and_then(|x| x.as_i64()).unwrap_or(0);
                s.push_str(&format!(" @{x},{y} {w}x{h}"));
                if !pats.is_empty() {
                    s.push_str(&format!(" [{pats}]"));
                }
                if !val.is_empty() {
                    s.push_str(&format!(" value=\"{}\"", val.replace('\n', " ")));
                }
                if !enabled {
                    s.push_str(" (tắt)");
                }
                lines.push(s);
                if lines.len() >= max as usize {
                    break;
                }
            }
            if lines.is_empty() {
                return format!("Cửa sổ \"{title}\" (pid {pid}): không có phần tử nào khớp.");
            }
            format!(
                "Cửa sổ \"{title}\" (pid {pid}) — {} phần tử{}:\n{}\nDùng ui_click(index) hoặc ui_set_text(index, text). Tối đa {max} dòng; thêm filter để lọc.",
                arr.len(),
                if filter_el.is_empty() { String::new() } else { format!(", lọc theo '{filter_el}'") },
                lines.join("\n")
            )
        }
        Ok((false, out, err)) => format!("LỖI: {}", first_err(&out, &err)),
        Err(e) => format!("LỖI: {e}"),
    }
}

pub fn click(args: &Value) -> String {
    let idx = match args.get("index").and_then(|v| v.as_i64()) {
        Some(v) => v,
        None => return "LỖI: thiếu index (lấy từ ui_tree).".into(),
    };
    match run_uia("act", &[&idx.to_string(), "", "click"], 30) {
        Ok((true, out, _)) => out,
        Ok((false, out, err)) => format!("LỖI: {}", first_err(&out, &err)),
        Err(e) => format!("LỖI: {e}"),
    }
}

pub fn set_text(args: &Value) -> String {
    let idx = match args.get("index").and_then(|v| v.as_i64()) {
        Some(v) => v,
        None => return "LỖI: thiếu index (lấy từ ui_tree).".into(),
    };
    let text = args.get("text").and_then(|v| v.as_str()).unwrap_or("");
    match run_uia("act", &[&idx.to_string(), text, "settext"], 30) {
        Ok((true, out, _)) => out,
        Ok((false, out, err)) => format!("LỖI: {}", first_err(&out, &err)),
        Err(e) => format!("LỖI: {e}"),
    }
}

pub fn activate(args: &Value) -> String {
    let title = args.get("title").and_then(|v| v.as_str()).unwrap_or("").trim();
    if title.is_empty() {
        return "LỖI: thiếu title (tên cửa sổ, lấy từ ui_windows).".into();
    }
    match run_uia("activate", &[title], 30) {
        Ok((true, out, _)) => out,
        Ok((false, out, err)) => format!("LỖI: {}", first_err(&out, &err)),
        Err(e) => format!("LỖI: {e}"),
    }
}

pub fn describe_action(name: &str, args: &Value) -> String {
    let idx = args.get("index").and_then(|v| v.as_i64()).unwrap_or(-1);
    match name {
        "ui_click" => format!("Bấm vào phần tử [{idx}] trong cửa sổ đang dùng (theo cây nút/ô nhập)"),
        "ui_set_text" => format!(
            "Nhập chữ \"{}\" vào ô [{idx}] trong cửa sổ đang dùng (theo cây nút/ô nhập)",
            args.get("text").and_then(|v| v.as_str()).unwrap_or("").chars().take(60).collect::<String>()
        ),
        "run_as_admin" => format!(
            "Chạy lệnh với quyền quản trị (Windows sẽ hiện cửa sổ xác nhận UAC): {}",
            args.get("command").and_then(|v| v.as_str()).unwrap_or("").chars().take(200).collect::<String>()
        ),
        _ => format!("Thao tác {name}"),
    }
}

// Chay lenh PowerShell voi quyen quan tri qua UAC (Start-Process -Verb RunAs).
pub fn run_as_admin(command: &str, timeout_secs: u64) -> String {
    let command = command.trim();
    if command.is_empty() {
        return "LỖI: thiếu command.".into();
    }
    let ts = format!("{}-{}", std::process::id(), SEQ.fetch_add(1, Ordering::SeqCst));
    let dir = std::env::temp_dir();
    let script = dir.join(format!("dyllo-admin-{ts}.ps1"));
    let out_f = dir.join(format!("dyllo-admin-{ts}.out"));
    let err_f = dir.join(format!("dyllo-admin-{ts}.err"));
    let wrap = dir.join(format!("dyllo-admin-{ts}-run.ps1"));
    let mut content: Vec<u8> = vec![0xEF, 0xBB, 0xBF];
    content.extend_from_slice(command.as_bytes());
    content.push(b'\n');
    if let Err(e) = fs::write(&script, content) {
        return format!("LỖI: không ghi được tệp tạm: {e}");
    }
    let wrapper = r#"param([string]$Script, [string]$Out, [string]$Err)
try {
  $p = Start-Process -FilePath 'powershell.exe' -Verb RunAs -PassThru -Wait -ArgumentList @('-NoProfile','-NonInteractive','-ExecutionPolicy','Bypass','-File', $Script) -RedirectStandardOutput $Out -RedirectStandardError $Err
  Write-Output ("EXIT:" + $p.ExitCode)
} catch {
  Write-Output ("UACERR:" + $_.Exception.Message)
  exit 1
}
"#;
    if let Err(e) = fs::write(&wrap, wrapper) {
        return format!("LỖI: không ghi được tệp tạm: {e}");
    }
    let mut cmd = Command::new("powershell.exe");
    cmd.arg("-NoProfile")
        .arg("-NonInteractive")
        .arg("-ExecutionPolicy")
        .arg("Bypass")
        .arg("-File")
        .arg(&wrap)
        .arg(&script)
        .arg(&out_f)
        .arg(&err_f)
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
            let _ = fs::remove_file(&script);
            let _ = fs::remove_file(&wrap);
            return format!("LỖI: không chạy được PowerShell: {e}");
        }
    };
    let deadline = Instant::now() + Duration::from_secs(timeout_secs.clamp(5, 600));
    let mut timed_out = false;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {}
            Err(_) => break,
        }
        if Instant::now() > deadline {
            timed_out = true;
            let _ = child.kill();
            break;
        }
        std::thread::sleep(Duration::from_millis(120));
    }
    let wout = child.wait_with_output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    let stdout = fs::read(&out_f).map(|b| String::from_utf8_lossy(&b).to_string()).unwrap_or_default();
    let stderr = fs::read(&err_f).map(|b| String::from_utf8_lossy(&b).to_string()).unwrap_or_default();
    let _ = fs::remove_file(&script);
    let _ = fs::remove_file(&out_f);
    let _ = fs::remove_file(&err_f);
    let _ = fs::remove_file(&wrap);
    if timed_out {
        return format!("LỖI: lệnh quyền quản trị chạy quá {timeout_secs} giây (đã bỏ chờ; tiến trình có thể vẫn đang chạy).");
    }
    let first = wout.lines().next().unwrap_or("").trim().to_string();
    if let Some(msg) = first.strip_prefix("UACERR:") {
        return format!("LỖI: không nâng được quyền (bạn bấm Huỷ cửa sổ UAC hoặc không có quyền quản trị): {msg}");
    }
    let code = first.strip_prefix("EXIT:").and_then(|c| c.trim().parse::<i32>().ok()).unwrap_or(-1);
    let clip = |s: &str| -> String { s.replace("\r\n", "\n").chars().take(10_000).collect::<String>() };
    let mut res = format!("[quyền quản trị | exit code {code}]");
    if !stdout.trim().is_empty() {
        res.push_str(&format!("\n{}", clip(stdout.trim())));
    }
    if !stderr.trim().is_empty() {
        res.push_str(&format!("\n[stderr]\n{}", clip(stderr.trim())));
    }
    if stdout.trim().is_empty() && stderr.trim().is_empty() {
        res.push_str("\n(không có output)");
    }
    res
}

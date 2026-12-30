// Dyllo Agent - dieu khien chuot, ban phim va chup man hinh Windows.
use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

#[cfg(windows)]
mod win {
    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct KeybdInput {
        pub w_vk: u16,
        pub w_scan: u16,
        pub dw_flags: u32,
        pub time: u32,
        pub dw_extra: usize,
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct Input {
        pub kind: u32,
        pub pad: u32,
        pub ki: KeybdInput,
        pub pad2: u64,
    }
    const _: () = assert!(std::mem::size_of::<Input>() == 40);
    const _: () = assert!(std::mem::size_of::<KeybdInput>() == 24);

    #[link(name = "user32")]
    extern "system" {
        pub fn SetCursorPos(x: i32, y: i32) -> i32;
        pub fn mouse_event(flags: u32, dx: u32, dy: u32, data: u32, extra: usize);
        pub fn SendInput(count: u32, inputs: *const Input, size: i32) -> u32;
        pub fn GetSystemMetrics(index: i32) -> i32;
        pub fn MapVirtualKeyW(code: u32, map_type: u32) -> u32;
    }
}

#[cfg(windows)]
pub fn screen_size() -> (i32, i32) {
    unsafe { (win::GetSystemMetrics(0), win::GetSystemMetrics(1)) }
}

#[cfg(not(windows))]
pub fn screen_size() -> (i32, i32) {
    (0, 0)
}

fn stamp() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

// Chup man hinh chinh (man hinh 1) thanh PNG de agent tu xem.
pub fn screenshot() -> String {
    #[cfg(not(windows))]
    {
        return "LỖI: chụp màn hình chỉ hỗ trợ trên Windows.".into();
    }
    #[cfg(windows)]
    {
        let dir: PathBuf = crate::config_dir().join("screenshots");
        if let Err(e) = fs::create_dir_all(&dir) {
            return format!("LỖI: không tạo được thư mục ảnh chụp: {e}");
        }
        let path = dir.join(format!("pc-{}.png", stamp()));
        let ps_path = path.to_string_lossy().replace('\'', "''");
        let script = format!(
            "Add-Type -AssemblyName System.Windows.Forms; Add-Type -AssemblyName System.Drawing; \
             $b=[System.Windows.Forms.Screen]::PrimaryScreen.Bounds; \
             $bmp=New-Object System.Drawing.Bitmap $b.Width,$b.Height; \
             $g=[System.Drawing.Graphics]::FromImage($bmp); \
             $g.CopyFromScreen($b.Left,$b.Top,0,0,$b.Size); \
             $bmp.Save('{ps_path}',[System.Drawing.Imaging.ImageFormat]::Png); \
             $g.Dispose(); $bmp.Dispose()"
        );
        let mut cmd = std::process::Command::new("powershell.exe");
        cmd.args(["-NoProfile", "-NonInteractive", "-STA", "-Command", &script])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        match cmd.output() {
            Ok(out) if out.status.success() => {}
            Ok(out) => {
                let err = String::from_utf8_lossy(&out.stderr);
                return format!("LỖI: không chụp được màn hình: {}", err.chars().take(300).collect::<String>());
            }
            Err(e) => return format!("LỖI: không chạy được PowerShell để chụp màn hình: {e}"),
        }
        match fs::metadata(&path) {
            Ok(m) if m.len() > 500 => {}
            _ => return "LỖI: ảnh chụp màn hình không được tạo.".into(),
        }
        let (w, h) = screen_size();
        format!(
            "ẢNH CHỤP: {}\nĐã chụp màn hình chính ({}x{}). Toạ độ chuột hợp lệ: x từ 0 đến {}, y từ 0 đến {}.",
            path.display(),
            w,
            h,
            w.saturating_sub(1),
            h.saturating_sub(1)
        )
    }
}

fn cursor() -> (i32, i32) {
    #[cfg(windows)]
    {
        #[repr(C)]
        struct Point {
            x: i32,
            y: i32,
        }
        #[link(name = "user32")]
        extern "system" {
            fn GetCursorPos(p: *mut Point) -> i32;
        }
        let mut p = Point { x: 0, y: 0 };
        unsafe {
            if GetCursorPos(&mut p) != 0 {
                return (p.x, p.y);
            }
        }
    }
    (0, 0)
}

fn norm_button(button: &str) -> Result<u32, String> {
    match button.trim().to_lowercase().as_str() {
        "" | "left" | "l" | "trai" | "trái" | "1" => Ok(0),
        "right" | "r" | "phai" | "phải" | "2" => Ok(1),
        "middle" | "m" | "giua" | "giữa" | "3" => Ok(2),
        other => Err(format!("LỖI: nút chuột không hợp lệ '{other}' (dùng left, right hoặc middle).")),
    }
}

fn button_name(b: u32) -> &'static str {
    match b {
        1 => "phải",
        2 => "giữa",
        _ => "trái",
    }
}

fn button_flags(b: u32) -> (u32, u32) {
    // (down, up)
    match b {
        1 => (0x0008, 0x0010),
        2 => (0x0020, 0x0040),
        _ => (0x0002, 0x0004),
    }
}

pub fn mouse_move(x: i32, y: i32) -> String {
    #[cfg(not(windows))]
    {
        let _ = (x, y);
        return "LỖI: điều khiển chuột chỉ hỗ trợ trên Windows.".into();
    }
    #[cfg(windows)]
    {
        let ok = unsafe { win::SetCursorPos(x, y) };
        if ok == 0 {
            return format!("LỖI: không di chuyển được chuột tới ({x}, {y}).");
        }
        let (cx, cy) = cursor();
        format!("Đã di chuyển chuột tới ({cx}, {cy}).")
    }
}

pub fn mouse_click(x: Option<i32>, y: Option<i32>, button: &str, clicks: u32) -> String {
    #[cfg(not(windows))]
    {
        let _ = (x, y, button, clicks);
        return "LỖI: điều khiển chuột chỉ hỗ trợ trên Windows.".into();
    }
    #[cfg(windows)]
    {
        let b = match norm_button(button) {
            Ok(v) => v,
            Err(e) => return e,
        };
        if let (Some(px), Some(py)) = (x, y) {
            if unsafe { win::SetCursorPos(px, py) } == 0 {
                return format!("LỖI: không di chuyển được chuột tới ({px}, {py}).");
            }
        }
        let n = clicks.clamp(1, 5);
        let (down, up) = button_flags(b);
        for i in 0..n {
            unsafe {
                win::mouse_event(down, 0, 0, 0, 0);
                win::mouse_event(up, 0, 0, 0, 0);
            }
            if i + 1 < n {
                thread::sleep(Duration::from_millis(90));
            }
        }
        let (cx, cy) = cursor();
        if n >= 2 {
            format!("Đã bấm đúp chuột {} tại ({cx}, {cy}).", button_name(b))
        } else {
            format!("Đã bấm chuột {} tại ({cx}, {cy}).", button_name(b))
        }
    }
}

pub fn mouse_scroll(direction: &str, amount: i32) -> String {
    #[cfg(not(windows))]
    {
        let _ = (direction, amount);
        return "LỖI: điều khiển chuột chỉ hỗ trợ trên Windows.".into();
    }
    #[cfg(windows)]
    {
        let dir = direction.trim().to_lowercase();
        let n = amount.clamp(1, 30);
        let step = 120i32;
        match dir.as_str() {
            "" | "down" | "xuong" | "xuống" => {
                for _ in 0..n {
                    unsafe { win::mouse_event(0x0800, 0, 0, (-step) as u32, 0) };
                    thread::sleep(Duration::from_millis(30));
                }
                format!("Đã cuộn chuột xuống {n} nấc.")
            }
            "up" | "len" | "lên" => {
                for _ in 0..n {
                    unsafe { win::mouse_event(0x0800, 0, 0, step as u32, 0) };
                    thread::sleep(Duration::from_millis(30));
                }
                format!("Đã cuộn chuột lên {n} nấc.")
            }
            "right" | "phai" | "phải" => {
                for _ in 0..n {
                    unsafe { win::mouse_event(0x01000, 0, 0, step as u32, 0) };
                    thread::sleep(Duration::from_millis(30));
                }
                format!("Đã cuộn ngang sang phải {n} nấc.")
            }
            "left" | "trai" | "trái" => {
                for _ in 0..n {
                    unsafe { win::mouse_event(0x01000, 0, 0, (-step) as u32, 0) };
                    thread::sleep(Duration::from_millis(30));
                }
                format!("Đã cuộn ngang sang trái {n} nấc.")
            }
            other => format!("LỖI: hướng cuộn '{other}' không hợp lệ (dùng down, up, left hoặc right)."),
        }
    }
}

pub fn mouse_drag(from_x: i32, from_y: i32, to_x: i32, to_y: i32, button: &str) -> String {
    #[cfg(not(windows))]
    {
        let _ = (from_x, from_y, to_x, to_y, button);
        return "LỖI: điều khiển chuột chỉ hỗ trợ trên Windows.".into();
    }
    #[cfg(windows)]
    {
        let b = match norm_button(button) {
            Ok(v) => v,
            Err(e) => return e,
        };
        if unsafe { win::SetCursorPos(from_x, from_y) } == 0 {
            return format!("LỖI: không di chuyển được chuột tới ({from_x}, {from_y}).");
        }
        let (down, up) = button_flags(b);
        unsafe { win::mouse_event(down, 0, 0, 0, 0) };
        let steps = 14;
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            let x = from_x + ((to_x - from_x) as f32 * t).round() as i32;
            let y = from_y + ((to_y - from_y) as f32 * t).round() as i32;
            unsafe { win::SetCursorPos(x, y) };
            thread::sleep(Duration::from_millis(16));
        }
        unsafe { win::mouse_event(up, 0, 0, 0, 0) };
        format!(
            "Đã kéo chuột {} từ ({from_x}, {from_y}) tới ({to_x}, {to_y}).",
            button_name(b)
        )
    }
}

#[cfg(windows)]
fn mod_vk(name: &str) -> Option<u16> {
    match name {
        "ctrl" | "control" | "ctl" => Some(0x11),
        "shift" => Some(0x10),
        "alt" | "menu" => Some(0x12),
        "win" | "windows" | "meta" | "super" | "lwin" => Some(0x5B),
        _ => None,
    }
}

#[cfg(windows)]
fn key_vk(name: &str) -> Result<(u16, bool), String> {
    let n = name.trim().to_lowercase();
    let simple = match n.as_str() {
        "enter" | "return" => Some((0x0D, false)),
        "esc" | "escape" => Some((0x1B, false)),
        "tab" => Some((0x09, false)),
        "space" | "spacebar" => Some((0x20, false)),
        "backspace" | "back" | "bksp" => Some((0x08, false)),
        "delete" | "del" => Some((0x2E, true)),
        "insert" | "ins" => Some((0x2D, true)),
        "home" => Some((0x24, true)),
        "end" => Some((0x23, true)),
        "pageup" | "pgup" => Some((0x21, true)),
        "pagedown" | "pgdn" => Some((0x22, true)),
        "up" | "arrowup" => Some((0x26, true)),
        "down" | "arrowdown" => Some((0x28, true)),
        "left" | "arrowleft" => Some((0x25, true)),
        "right" | "arrowright" => Some((0x27, true)),
        "printscreen" | "prtsc" => Some((0x2C, true)),
        "capslock" | "caps" => Some((0x14, false)),
        "plus" => Some((0xBB, false)),
        "minus" => Some((0xBD, false)),
        "comma" => Some((0xBC, false)),
        "period" | "dot" => Some((0xBE, false)),
        "slash" => Some((0xBF, false)),
        "semicolon" => Some((0xBA, false)),
        "quote" => Some((0xDE, false)),
        "bracketleft" => Some((0xDB, false)),
        "bracketright" => Some((0xDD, false)),
        "backslash" => Some((0xDC, false)),
        "backtick" => Some((0xC0, false)),
        _ => None,
    };
    if let Some(v) = simple {
        return Ok(v);
    }
    if let Some(f) = n.strip_prefix('f') {
        if let Ok(num) = f.parse::<u16>() {
            if (1..=24).contains(&num) {
                return Ok((0x70 + num - 1, false));
            }
        }
    }
    let mut chars = n.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            return Ok((c.to_ascii_uppercase() as u16, false));
        }
        let punctuation: Option<u16> = match c {
            '-' => Some(0xBD),
            '=' => Some(0xBB),
            ',' => Some(0xBC),
            '.' => Some(0xBE),
            '/' => Some(0xBF),
            ';' => Some(0xBA),
            '\'' => Some(0xDE),
            '[' => Some(0xDB),
            ']' => Some(0xDD),
            '\\' => Some(0xDC),
            '`' => Some(0xC0),
            '+' => Some(0xBB),
            _ => None,
        };
        if let Some(vk) = punctuation {
            return Ok((vk, false));
        }
    }
    Err(format!(
        "LỖI: không hiểu phím '{name}'. Dùng tên như enter, esc, tab, space, backspace, delete, up, down, left, right, home, end, pageup, pagedown, f1..f12, chữ/số hoặc tổ hợp như ctrl+s, alt+tab, ctrl+shift+t."
    ))
}

#[cfg(windows)]
fn send_key_event(vk: u16, extended: bool, up: bool) -> bool {
    let scan = unsafe { win::MapVirtualKeyW(vk as u32, 0) } as u16;
    let mut flags: u32 = 0;
    if extended {
        flags |= 0x0001;
    }
    if up {
        flags |= 0x0002;
    }
    let input = win::Input {
        kind: 1,
        pad: 0,
        ki: win::KeybdInput { w_vk: vk, w_scan: scan, dw_flags: flags, time: 0, dw_extra: 0 },
        pad2: 0,
    };
    unsafe { win::SendInput(1, &input, std::mem::size_of::<win::Input>() as i32) == 1 }
}

pub fn press_keys(keys: &str, times: u32) -> String {
    #[cfg(not(windows))]
    {
        let _ = (keys, times);
        return "LỖI: điều khiển bàn phím chỉ hỗ trợ trên Windows.".into();
    }
    #[cfg(windows)]
    {
        let raw = keys.trim();
        if raw.is_empty() {
            return "LỖI: thiếu keys (ví dụ enter, ctrl+s, alt+tab).".into();
        }
        let parts: Vec<&str> = raw.split('+').map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
        if parts.is_empty() {
            return "LỖI: thiếu keys.".into();
        }
        let mut mods: Vec<u16> = Vec::new();
        let main: Option<(u16, bool)>;
        if parts.len() == 1 {
            if let Some(v) = mod_vk(&parts[0].to_lowercase()) {
                main = Some((v, false));
            } else {
                match key_vk(parts[0]) {
                    Ok(v) => main = Some(v),
                    Err(e) => return e,
                }
            }
        } else {
            for p in &parts[..parts.len() - 1] {
                match mod_vk(&p.to_lowercase()) {
                    Some(v) => mods.push(v),
                    None => {
                        return format!(
                            "LỖI: '{p}' không phải phím bổ trợ hợp lệ. Chỉ dùng ctrl, shift, alt, win ở đầu tổ hợp."
                        )
                    }
                }
            }
            match key_vk(parts[parts.len() - 1]) {
                Ok(v) => main = Some(v),
                Err(e) => return e,
            }
        }
        let (vk, extended) = main.unwrap();
        let n = times.clamp(1, 50);
        for _ in 0..n {
            for m in &mods {
                send_key_event(*m, false, false);
                thread::sleep(Duration::from_millis(12));
            }
            send_key_event(vk, extended, false);
            thread::sleep(Duration::from_millis(28));
            send_key_event(vk, extended, true);
            for m in mods.iter().rev() {
                thread::sleep(Duration::from_millis(12));
                send_key_event(*m, false, true);
            }
            thread::sleep(Duration::from_millis(45));
        }
        if n > 1 {
            format!("Đã bấm phím {raw} {n} lần.")
        } else {
            format!("Đã bấm phím {raw}.")
        }
    }
}

pub fn type_text(text: &str) -> String {
    #[cfg(not(windows))]
    {
        let _ = text;
        return "LỖI: điều khiển bàn phím chỉ hỗ trợ trên Windows.".into();
    }
    #[cfg(windows)]
    {
        if text.is_empty() {
            return "LỖI: thiếu text.".into();
        }
        if text.chars().count() > 20_000 {
            return "LỖI: văn bản quá dài (tối đa 20.000 ký tự mỗi lần).".into();
        }
        let mut typed: usize = 0;
        for ch in text.chars() {
            if ch == '\r' {
                continue;
            }
            if ch == '\n' {
                let _ = press_keys("enter", 1);
                typed += 1;
                continue;
            }
            let mut buf = [0u16; 2];
            let units = ch.encode_utf16(&mut buf);
            for unit in units.iter() {
                let down = win::Input {
                    kind: 1,
                    pad: 0,
                    ki: win::KeybdInput { w_vk: 0, w_scan: *unit, dw_flags: 0x0004, time: 0, dw_extra: 0 },
                    pad2: 0,
                };
                let up = win::Input {
                    kind: 1,
                    pad: 0,
                    ki: win::KeybdInput { w_vk: 0, w_scan: *unit, dw_flags: 0x0004 | 0x0002, time: 0, dw_extra: 0 },
                    pad2: 0,
                };
                let arr = [down, up];
                unsafe {
                    if win::SendInput(2, arr.as_ptr(), std::mem::size_of::<win::Input>() as i32) != 2 {
                        return format!(
                            "LỖI: không gõ được ký tự tại vị trí {typed}. Hãy thử lại."
                        );
                    }
                }
            }
            typed += 1;
            // Notepad / EVKey tren Windows 11 lam sai chu khi nhan qua nhanh; nghi ngan giua cac ky tu.
            thread::sleep(Duration::from_millis(10));
        }
        format!("Đã gõ {} ký tự.", typed)
    }
}

// Mo ta thao tac de hien trong hop xac nhan truoc khi dieu khien may tinh.
pub fn describe_action(name: &str, args: &Value) -> String {
    let i = |k: &str| args.get(k).and_then(|v| v.as_i64()).map(|v| v as i32);
    let s = |k: &str| args.get(k).and_then(|v| v.as_str()).unwrap_or("");
    match name {
        "pc_mouse_move" => format!("Di chuyển chuột tới ({}, {})", i("x").unwrap_or(0), i("y").unwrap_or(0)),
        "pc_mouse_click" => {
            let btn = match s("button").to_lowercase().as_str() {
                "right" | "r" | "phai" | "phải" => "phải",
                "middle" | "m" | "giua" | "giữa" => "giữa",
                _ => "trái",
            };
            let clicks = args.get("clicks").and_then(|v| v.as_i64()).unwrap_or(1);
            let at = match (i("x"), i("y")) {
                (Some(x), Some(y)) => format!("tại ({x}, {y})"),
                _ => "tại vị trí chuột hiện tại".to_string(),
            };
            if clicks >= 2 {
                format!("Bấm đúp chuột {btn} {at}")
            } else {
                format!("Bấm chuột {btn} {at}")
            }
        }
        "pc_mouse_scroll" => {
            let dir = match s("direction").to_lowercase().as_str() {
                "up" | "len" | "lên" => "lên",
                "left" | "trai" | "trái" => "sang trái",
                "right" | "phai" | "phải" => "sang phải",
                _ => "xuống",
            };
            let amount = args.get("amount").and_then(|v| v.as_i64()).unwrap_or(3);
            format!("Cuộn chuột {dir} {amount} nấc")
        }
        "pc_mouse_drag" => format!(
            "Kéo chuột từ ({}, {}) tới ({}, {})",
            i("from_x").unwrap_or(0),
            i("from_y").unwrap_or(0),
            i("to_x").unwrap_or(0),
            i("to_y").unwrap_or(0)
        ),
        "pc_type" => {
            let t: String = s("text").chars().take(140).collect();
            let more = if s("text").chars().count() > 140 { "…" } else { "" };
            format!("Gõ văn bản: \"{t}{more}\"")
        }
        "pc_key" => {
            let times = args.get("times").and_then(|v| v.as_i64()).unwrap_or(1).max(1);
            if times > 1 {
                format!("Bấm phím {} ({times} lần)", s("keys"))
            } else {
                format!("Bấm phím {}", s("keys"))
            }
        }
        _ => format!("Thao tác điều khiển máy tính: {name}"),
    }
}

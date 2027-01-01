// Dyllo Agent - Tac vu dinh ky (chay nen theo interval phut hoac gio trong ngay).

use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static TASK_SEQ: AtomicU64 = AtomicU64::new(1);

fn config_dir() -> PathBuf {
    match std::env::var("APPDATA") {
        Ok(v) if !v.trim().is_empty() => PathBuf::from(v).join("Dyllo Agent"),
        _ => PathBuf::from("."),
    }
}

pub fn tasks_file() -> PathBuf {
    config_dir().join("scheduled_tasks.json")
}

pub fn load_tasks() -> Vec<Value> {
    match fs::read_to_string(tasks_file()) {
        Ok(raw) => match serde_json::from_str::<Value>(&raw) {
            Ok(Value::Array(a)) => a,
            Ok(v) => v.get("tasks").and_then(|t| t.as_array()).cloned().unwrap_or_default(),
            Err(_) => Vec::new(),
        },
        Err(_) => Vec::new(),
    }
}

pub fn save_tasks(tasks: &[Value]) -> Result<(), String> {
    let dir = config_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Không tạo được thư mục cấu hình: {e}"))?;
    let text = serde_json::to_string_pretty(&Value::Array(tasks.to_vec())).map_err(|e| e.to_string())?;
    fs::write(tasks_file(), text + "\n").map_err(|e| format!("Không ghi được scheduled_tasks.json: {e}"))
}

pub fn new_task_id() -> String {
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let seq = TASK_SEQ.fetch_add(1, Ordering::SeqCst);
    format!("task-{ms}-{seq}")
}

#[cfg(windows)]
#[repr(C)]
struct SystemTime {
    w_year: u16,
    w_month: u16,
    w_day_of_week: u16,
    w_day: u16,
    w_hour: u16,
    w_minute: u16,
    w_second: u16,
    w_milliseconds: u16,
}

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn GetLocalTime(lp_system_time: *mut SystemTime);
}

fn local_hms() -> (u32, u32, u32) {
    #[cfg(windows)]
    {
        let mut st = SystemTime {
            w_year: 0, w_month: 0, w_day_of_week: 0, w_day: 0,
            w_hour: 0, w_minute: 0, w_second: 0, w_milliseconds: 0,
        };
        unsafe {
            GetLocalTime(&mut st);
        }
        return (st.w_hour as u32, st.w_minute as u32, st.w_second as u32);
    }
    #[cfg(not(windows))]
    {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
            % 86400;
        ((secs / 3600) as u32, ((secs % 3600) / 60) as u32, (secs % 60) as u32)
    }
}

pub fn parse_hhmm(s: &str) -> Option<(u32, u32)> {
    let t = s.trim();
    let (h, m) = t.split_once(':')?;
    let h: u32 = h.trim().parse().ok()?;
    let m: u32 = m.trim().parse().ok()?;
    if h > 23 || m > 59 {
        return None;
    }
    Some((h, m))
}

// So giay tu bay gio den moc HH:MM tiep theo (1..86400).
pub fn secs_until_daily(h: u32, m: u32) -> u64 {
    let (lh, lm, ls) = local_hms();
    let now_s = lh * 3600 + lm * 60 + ls;
    let target_s = h * 3600 + m * 60;
    let mut delta = target_s as i64 - now_s as i64;
    if delta <= 0 {
        delta += 86400;
    }
    delta as u64
}

pub fn compute_next_run(task: &Value, now_ms: u64) -> u64 {
    let enabled = task.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true);
    if !enabled {
        return 0;
    }
    if let Some(daily) = task.get("daily_time").and_then(|v| v.as_str()).map(|s| s.trim()).filter(|s| !s.is_empty()) {
        if let Some((h, m)) = parse_hhmm(daily) {
            return now_ms + secs_until_daily(h, m) * 1000;
        }
    }
    let interval = task
        .get("interval_minutes")
        .and_then(|v| v.as_u64())
        .unwrap_or(0)
        .max(1);
    let base = task
        .get("last_run_at")
        .and_then(|v| v.as_u64())
        .filter(|v| *v > 0)
        .or_else(|| task.get("created_at").and_then(|v| v.as_u64()))
        .unwrap_or(now_ms);
    let mut next = base.saturating_add(interval * 60_000);
    if next <= now_ms {
        // Neu da qua han (vd app tat lau), hen lan toi ngay bay gio + interval de khong ban lien tuc.
        next = now_ms.saturating_add(interval * 60_000);
    }
    next
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn sanitize_time_fields(task: &mut Value, now: u64) {
    // Dam bao co id, created_at, enabled, interval/daily va next_run_at.
    if task.get("id").and_then(|v| v.as_str()).map(|s| s.trim().is_empty()).unwrap_or(true) {
        task["id"] = json!(new_task_id());
    }
    if task.get("created_at").and_then(|v| v.as_u64()).unwrap_or(0) == 0 {
        task["created_at"] = json!(now);
    }
    if task.get("enabled").is_none() {
        task["enabled"] = json!(true);
    }
    if task.get("interval_minutes").is_none() {
        task["interval_minutes"] = json!(60);
    }
    task["updated_at"] = json!(now);
    task["next_run_at"] = json!(compute_next_run(task, now));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hhmm_parse() {
        assert_eq!(parse_hhmm("08:30"), Some((8, 30)));
        assert_eq!(parse_hhmm(" 23:59 "), Some((23, 59)));
        assert_eq!(parse_hhmm("24:00"), None);
        assert_eq!(parse_hhmm("bad"), None);
    }

    #[test]
    fn interval_next_run() {
        let now = 1_000_000u64;
        let t = json!({"enabled": true, "interval_minutes": 15, "last_run_at": now - 60_000, "created_at": now - 600_000});
        let next = compute_next_run(&t, now);
        assert_eq!(next, now - 60_000 + 15 * 60_000);
        let disabled = json!({"enabled": false, "interval_minutes": 15});
        assert_eq!(compute_next_run(&disabled, now), 0);
    }

    #[test]
    fn daily_delay_in_range() {
        let d = secs_until_daily(23, 59);
        assert!(d >= 1 && d <= 86400);
    }
}

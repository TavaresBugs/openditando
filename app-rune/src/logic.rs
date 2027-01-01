//! Port of `app/ui/Logic.js` to pure, tested Rust.
//!
//! Zero UI framework coupling so it can be reused across Linux, macOS, and Windows.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub const RETENTION_OPTIONS: [&str; 5] = ["forever", "1y", "3m", "1m", "1w"];
const MOD_ORDER: [&str; 4] = ["SUPER", "CTRL", "ALT", "SHIFT"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub text: String,
    pub at: i64, // epoch ms
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seconds: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DayStats {
    #[serde(default)]
    pub count: u64,
    #[serde(default)]
    pub words: u64,
    #[serde(default)]
    pub seconds: f64,
    #[serde(default)]
    pub timed: u64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct YearStats {
    pub count: u64,
    pub words: u64,
    pub seconds: f64,
    pub wpm: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HeatmapCell {
    pub col: usize,
    pub row: usize,
    pub key: String,
    pub day: u32,
    pub month: u32, // 0..11
    pub future: bool,
    pub count: u64,
    pub words: u64,
    pub seconds: f64,
    pub metric: u64,
    pub level: u8, // 0..4
}

#[derive(Clone, Debug, PartialEq)]
pub struct HeatmapMonth {
    pub col: usize,
    pub label: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct YearHeatmap {
    pub weeks: usize,
    pub cells: Vec<HeatmapCell>,
    pub months: Vec<HeatmapMonth>,
    pub max_metric: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum FlatHistoryRow {
    Day {
        key: String,
        label: String,
    },
    Entry {
        index: usize,
        key: String,
        text: String,
        preview: String,
        at: i64,
        time: String,
        seconds: f64,
        words: u64,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShortcutValidation {
    pub ok: bool,
    pub keys: Vec<String>,
    pub text: String,
    pub error: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WordEntry {
    pub word: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub heard: Vec<String>,
}

/// Verbatim port of `daysFromHistory` in `app/ui/Logic.js:114-131` for `maybe_backfill_days()`.
pub fn days_from_history(history: &[HistoryEntry]) -> BTreeMap<String, DayStats> {
    let mut days: BTreeMap<String, DayStats> = BTreeMap::new();
    for entry in history {
        let key = local_day_key(entry.at);
        if key.is_empty() {
            continue;
        }
        let words = count_words(&entry.text);
        let slot = days.entry(key).or_default();
        slot.count += 1;
        slot.words += words;
        if let Some(secs) = entry.seconds {
            if secs.is_finite() && secs > 0.0 {
                slot.seconds = ((slot.seconds + secs) * 10.0).round() / 10.0;
                slot.timed += words;
            }
        }
    }
    days
}

/// Replace Qt-style `%1`, `%2`, `%3` placeholders sequentially.
pub fn arg_fmt(template: &str, args: &[&str]) -> String {
    let mut out = template.to_owned();
    for (i, val) in args.iter().enumerate() {
        let marker = format!("%{}", i + 1);
        out = out.replace(&marker, val);
    }
    out
}

pub fn format_number(
    value: f64,
    decimals: Option<usize>,
    group_sep: &str,
    dec_sep: &str,
) -> String {
    let n = if value.is_finite() { value } else { 0.0 };
    let sign = if n < 0.0 { "-" } else { "" };
    let abs = n.abs();
    let fixed = match decimals {
        Some(d) => format!("{abs:.d$}"),
        None => format!("{:.0}", abs.round()),
    };
    let (int_part, frac_part) = match fixed.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (fixed.as_str(), None),
    };
    let mut grouped = String::with_capacity(int_part.len() + int_part.len() / 3);
    for (idx, ch) in int_part.chars().enumerate() {
        if idx > 0 && (int_part.len() - idx) % 3 == 0 {
            grouped.push_str(group_sep);
        }
        grouped.push(ch);
    }
    match frac_part {
        Some(f) => format!("{sign}{grouped}{dec_sep}{f}"),
        None => format!("{sign}{grouped}"),
    }
}

pub fn format_mb(bytes: u64, group_sep: &str, dec_sep: &str) -> String {
    format_number(bytes as f64 / 1_000_000.0, Some(1), group_sep, dec_sep)
}

pub fn is_singular_duration(seconds: f64) -> bool {
    let total = seconds.max(0.0).round() as u64;
    if total < 60 {
        total == 1
    } else if total < 3600 {
        total / 60 == 1
    } else {
        total / 3600 == 1
    }
}

pub fn format_duration(
    seconds: f64,
    t: &dyn Fn(&str) -> String,
    fmt_num: &dyn Fn(f64) -> String,
) -> String {
    let total = if seconds.is_finite() {
        seconds.max(0.0).round() as u64
    } else {
        0
    };
    if total < 60 {
        return arg_fmt(&t("secondsShort"), &[&fmt_num(total as f64)]);
    }
    if total < 3600 {
        let mins = total / 60;
        let secs = total % 60;
        if secs == 0 {
            return arg_fmt(&t("minutesShort"), &[&fmt_num(mins as f64)]);
        }
        return arg_fmt(
            &t("minutesSecondsShort"),
            &[&fmt_num(mins as f64), &fmt_num(secs as f64)],
        );
    }
    let hrs = total / 3600;
    let rem_mins = (total % 3600) / 60;
    if rem_mins == 0 {
        return arg_fmt(&t("hoursShort"), &[&fmt_num(hrs as f64)]);
    }
    arg_fmt(
        &t("hoursMinutesShort"),
        &[&fmt_num(hrs as f64), &fmt_num(rem_mins as f64)],
    )
}

pub fn format_age(
    at_ms: i64,
    now_ms: i64,
    t: &dyn Fn(&str) -> String,
    fmt_num: &dyn Fn(f64) -> String,
) -> String {
    let minutes = (now_ms - at_ms) / 60_000;
    if minutes < 1 {
        t("now")
    } else if minutes < 60 {
        arg_fmt(&t("minutes"), &[&fmt_num(minutes as f64)])
    } else if minutes < 1440 {
        arg_fmt(&t("hours"), &[&fmt_num((minutes / 60) as f64)])
    } else {
        arg_fmt(&t("days"), &[&fmt_num((minutes / 1440) as f64)])
    }
}

fn is_cjk(ch: char) -> bool {
    let u = ch as u32;
    matches!(
        u,
        0x3040..=0x309F
            | 0x30A0..=0x30FF
            | 0x3100..=0x312F
            | 0x31F0..=0x31FF
            | 0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xF900..=0xFAFF
            | 0xFF66..=0xFF9F
    )
}

fn has_word_char(s: &str) -> bool {
    s.chars().any(|c| c.is_alphanumeric())
}

pub fn count_words(text: &str) -> u64 {
    if text.is_empty() {
        return 0;
    }
    let mut count = 0u64;
    let mut rest = String::with_capacity(text.len());
    for ch in text.chars() {
        if is_cjk(ch) {
            count += 1;
            rest.push(' ');
        } else {
            rest.push(ch);
        }
    }
    for part in rest.split(|c: char| {
        c.is_whitespace() || matches!(c, '\u{3000}' | '\u{00A0}' | '/' | '\\' | '|')
    }) {
        if !part.is_empty() && has_word_char(part) {
            count += 1;
        }
    }
    count
}

// --- Pure calendar helpers (Howard Hinnant civil-from-days, zero chrono dep) ---

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CivilDate {
    pub year: i32,
    pub month: u32, // 1..12
    pub day: u32,   // 1..31
}

impl CivilDate {
    pub fn to_days(self) -> i64 {
        let y = self.year as i64 - if self.month <= 2 { 1 } else { 0 };
        let era = if y >= 0 { y } else { y - 399 } / 400;
        let yoe = (y - era * 400) as u64;
        let m = self.month as u64;
        let d = self.day as u64;
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe as i64 - 719_468
    }

    pub fn from_days(z: i64) -> Self {
        let z = z + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = (z - era * 146_097) as u64;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let y = yoe as i64 + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = (y + if m <= 2 { 1 } else { 0 }) as i32;
        Self {
            year,
            month: m as u32,
            day: d as u32,
        }
    }

    /// 0 = Monday .. 6 = Sunday (matches Logic.js `(getDay() + 6) % 7`).
    pub fn weekday_mon0(self) -> usize {
        // 1970-01-01 (day 0) was Thursday (3).
        ((self.to_days() + 3).rem_euclid(7)) as usize
    }

    pub fn add_days(self, delta: i64) -> Self {
        Self::from_days(self.to_days() + delta)
    }

    pub fn key(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// Converts epoch ms to local civil date + (hour, minute) using `libc::localtime_r` on Unix.
pub fn epoch_ms_to_local(ms: i64) -> (CivilDate, u32, u32) {
    let secs = ms.div_euclid(1000);
    #[cfg(unix)]
    {
        let t = secs as libc::time_t;
        let mut tm: libc::tm = unsafe { std::mem::zeroed() };
        let ptr = unsafe { libc::localtime_r(&t, &mut tm) };
        if !ptr.is_null() {
            return (
                CivilDate {
                    year: tm.tm_year + 1900,
                    month: (tm.tm_mon + 1) as u32,
                    day: tm.tm_mday as u32,
                },
                tm.tm_hour as u32,
                tm.tm_min as u32,
            );
        }
    }
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    (
        CivilDate::from_days(days),
        (rem / 3600) as u32,
        ((rem % 3600) / 60) as u32,
    )
}

pub fn local_day_key(ms: i64) -> String {
    epoch_ms_to_local(ms).0.key()
}

pub fn format_time(ms: i64) -> String {
    let (_, h, m) = epoch_ms_to_local(ms);
    format!("{h:02}:{m:02}")
}

pub fn parse_day_key(key: &str) -> Option<CivilDate> {
    let mut parts = key.split('-');
    let y: i32 = parts.next()?.parse().ok()?;
    let m: u32 = parts.next()?.parse().ok()?;
    let d: u32 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    Some(CivilDate {
        year: y,
        month: m,
        day: d,
    })
}

pub fn valid_retention(value: &str) -> &'static str {
    RETENTION_OPTIONS
        .into_iter()
        .find(|&opt| opt == value)
        .unwrap_or("forever")
}

pub fn retention_cutoff_ms(retention: &str, now_ms: i64) -> i64 {
    const DAY: i64 = 86_400_000;
    match valid_retention(retention) {
        "1w" => now_ms - 7 * DAY,
        "1m" => now_ms - 30 * DAY,
        "3m" => now_ms - 90 * DAY,
        "1y" => now_ms - 365 * DAY,
        _ => 0,
    }
}

pub fn count_expired_history(history: &[HistoryEntry], retention: &str, now_ms: i64) -> usize {
    let cutoff = retention_cutoff_ms(retention, now_ms);
    if cutoff <= 0 {
        return 0;
    }
    history.iter().filter(|e| e.at < cutoff).count()
}

pub fn prune_history(history: &[HistoryEntry], retention: &str, now_ms: i64) -> Vec<HistoryEntry> {
    let cutoff = retention_cutoff_ms(retention, now_ms);
    if cutoff <= 0 {
        return history.to_vec();
    }
    history.iter().filter(|e| e.at >= cutoff).cloned().collect()
}

pub fn record_day(days: &mut BTreeMap<String, DayStats>, entry: &HistoryEntry) {
    let key = local_day_key(entry.at);
    let cur = days.entry(key).or_default();
    let w = count_words(&entry.text);
    let secs = entry
        .seconds
        .filter(|s| s.is_finite() && *s > 0.0)
        .unwrap_or(0.0);
    cur.count += 1;
    cur.words += w;
    cur.seconds = ((cur.seconds + secs) * 10.0).round() / 10.0;
    if secs > 0.0 {
        cur.timed += w;
    }
}

pub fn year_stats(days: &BTreeMap<String, DayStats>, now_ms: i64) -> YearStats {
    let (today, _, _) = epoch_ms_to_local(now_ms);
    let first = CivilDate {
        year: today.year - 1,
        month: today.month,
        day: today.day.min(28),
    }
    .key();
    let mut out = YearStats::default();
    let mut timed = 0u64;
    for (k, d) in days {
        if k.as_str() <= first.as_str() {
            continue;
        }
        out.count += d.count;
        out.words += d.words;
        out.seconds += d.seconds;
        timed += d.timed;
    }
    out.seconds = (out.seconds * 10.0).round() / 10.0;
    out.wpm = if out.seconds >= 1.0 {
        ((timed as f64 / out.seconds) * 60.0).round() as u64
    } else {
        0
    };
    out
}

pub fn split_list(s: &str) -> Vec<String> {
    s.split(',')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(str::to_owned)
        .collect()
}

pub fn format_date_label(day_key: &str, now_ms: i64, t: &dyn Fn(&str) -> String) -> String {
    let Some(d) = parse_day_key(day_key) else {
        return day_key.to_owned();
    };
    let (today, _, _) = epoch_ms_to_local(now_ms);
    let months = split_list(&t("monthsLower"));
    let month = months
        .get((d.month - 1) as usize)
        .cloned()
        .unwrap_or_else(|| d.month.to_string());
    if d.year == today.year {
        arg_fmt(&t("dateShort"), &[&d.day.to_string(), &month])
    } else {
        arg_fmt(
            &t("dateYear"),
            &[&d.day.to_string(), &month, &d.year.to_string()],
        )
    }
}

pub fn format_day_header(day_key: &str, now_ms: i64, t: &dyn Fn(&str) -> String) -> String {
    let (today, _, _) = epoch_ms_to_local(now_ms);
    if day_key == today.key() {
        return t("today");
    }
    if day_key == today.add_days(-1).key() {
        return t("yesterday");
    }
    format_date_label(day_key, now_ms, t)
}

pub fn format_count(
    count: u64,
    one_key: &str,
    many_key: &str,
    zero_key: Option<&str>,
    t: &dyn Fn(&str) -> String,
    fmt_num: &dyn Fn(f64) -> String,
) -> String {
    if count == 0 {
        if let Some(zk) = zero_key {
            return t(zk);
        }
    }
    let key = if count == 1 { one_key } else { many_key };
    arg_fmt(&t(key), &[&fmt_num(count as f64)])
}

pub fn format_day_tooltip(
    cell: &HeatmapCell,
    now_ms: i64,
    t: &dyn Fn(&str) -> String,
    fmt_num: &dyn Fn(f64) -> String,
) -> String {
    if cell.future {
        return String::new();
    }
    let date_str = format_date_label(&cell.key, now_ms, t);
    if cell.count == 0 {
        return format!("{date_str} · {}", t("noDictationsDay"));
    }
    let dict_str = format_count(
        cell.count,
        "dictationCountOne",
        "dictationCountMany",
        None,
        t,
        fmt_num,
    );
    let words_str = format_count(
        cell.words,
        "wordCountOne",
        "wordCountMany",
        None,
        t,
        fmt_num,
    );
    format!("{date_str} · {dict_str} · {words_str}")
}

pub fn format_wpm(wpm: u64, t: &dyn Fn(&str) -> String, fmt_num: &dyn Fn(f64) -> String) -> String {
    if wpm == 0 {
        t("wpmEmpty")
    } else {
        let key = if wpm == 1 { "wpmOne" } else { "wpm" };
        arg_fmt(&t(key), &[&fmt_num(wpm as f64)])
    }
}

pub fn build_year_heatmap(
    days: &BTreeMap<String, DayStats>,
    now_ms: i64,
    t: &dyn Fn(&str) -> String,
) -> YearHeatmap {
    let (today, _, _) = epoch_ms_to_local(now_ms);
    let this_monday = today.add_days(-(today.weekday_mon0() as i64));
    let weeks = 53usize;
    let start_monday = this_monday.add_days(-(((weeks - 1) * 7) as i64));

    let mut cells = Vec::with_capacity(weeks * 7);
    let mut max_metric = 0u64;

    for col in 0..weeks {
        for row in 0..7 {
            let dt = start_monday.add_days((col * 7 + row) as i64);
            let key = dt.key();
            let future = dt > today;
            let info = if !future { days.get(&key) } else { None };
            let c = info.map(|d| d.count).unwrap_or(0);
            let w = info.map(|d| d.words).unwrap_or(0);
            let s = info.map(|d| d.seconds).unwrap_or(0.0);
            let metric = if w > 0 { w } else { c };
            if metric > max_metric {
                max_metric = metric;
            }
            cells.push(HeatmapCell {
                col,
                row,
                key,
                day: dt.day,
                month: dt.month - 1,
                future,
                count: c,
                words: w,
                seconds: s,
                metric,
                level: 0,
            });
        }
    }

    if max_metric > 0 {
        for cell in &mut cells {
            if !cell.future && cell.metric > 0 {
                let ratio = cell.metric as f64 / max_metric as f64;
                cell.level = if ratio <= 0.25 {
                    1
                } else if ratio <= 0.50 {
                    2
                } else if ratio <= 0.75 {
                    3
                } else {
                    4
                };
            }
        }
    }

    let month_names = split_list(&t("months"));
    let mut months: Vec<HeatmapMonth> = Vec::new();
    let mut last_col: isize = -10;
    let mut last_month: isize = -1;

    for col in 0..weeks {
        let mut month_at_col: isize = -1;
        for row in 0..7 {
            let c = &cells[col * 7 + row];
            if !c.future && c.day == 1 {
                month_at_col = c.month as isize;
                break;
            }
        }
        if col == 0 && month_at_col < 0 {
            month_at_col = cells[0].month as isize;
        }
        if month_at_col >= 0 && month_at_col != last_month {
            if (col as isize) - last_col < 3
                && months.first().is_some_and(|m| m.col == 0)
                && months.len() == 1
            {
                months.pop();
            }
            if (col as isize) - last_col >= 3 || months.is_empty() {
                let label = month_names
                    .get(month_at_col as usize)
                    .cloned()
                    .unwrap_or_default();
                months.push(HeatmapMonth { col, label });
                last_col = col as isize;
                last_month = month_at_col;
            }
        }
    }

    YearHeatmap {
        weeks,
        cells,
        months,
        max_metric,
    }
}

pub fn flatten_history(
    history: &[HistoryEntry],
    query: &str,
    now_ms: i64,
    t: &dyn Fn(&str) -> String,
) -> (Vec<FlatHistoryRow>, usize) {
    let q = query.trim().to_lowercase();
    let mut rows = Vec::new();
    let mut last_day = String::new();
    let mut group_count = 0usize;

    for (i, entry) in history.iter().enumerate() {
        if !q.is_empty() && !entry.text.to_lowercase().contains(&q) {
            continue;
        }
        let day_key = local_day_key(entry.at);
        if day_key != last_day {
            last_day = day_key.clone();
            group_count += 1;
            rows.push(FlatHistoryRow::Day {
                key: format!("day_{day_key}"),
                label: format_day_header(&day_key, now_ms, t),
            });
        }
        let preview = entry.text.split_whitespace().collect::<Vec<_>>().join(" ");
        rows.push(FlatHistoryRow::Entry {
            index: i,
            key: format!("{}_{i}", entry.at),
            text: entry.text.clone(),
            preview,
            at: entry.at,
            time: format_time(entry.at),
            seconds: entry.seconds.unwrap_or(0.0),
            words: count_words(&entry.text),
        });
    }
    (rows, group_count)
}

pub fn sanitize_single_line(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn is_hugging_face_page(text: &str) -> bool {
    let target = sanitize_single_line(text);
    if target.is_empty() {
        return false;
    }
    let lower = target.to_ascii_lowercase();
    let path_no_q = lower.split(&['?', '#'][..]).next().unwrap_or("");
    if (lower.starts_with("http://") || lower.starts_with("https://"))
        && (path_no_q.ends_with(".gguf") || path_no_q.ends_with(".bin"))
    {
        return false;
    }
    let stripped = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
        .unwrap_or("");
    let stripped = stripped.strip_prefix("www.").unwrap_or(stripped);
    stripped.starts_with("huggingface.co/")
        || stripped == "huggingface.co"
        || stripped.starts_with("hf.co/")
        || stripped == "hf.co"
}

pub fn classify_model_target(text: &str) -> &'static str {
    let target = text.trim();
    if target.is_empty() {
        return "";
    }
    let lower = target.to_ascii_lowercase();
    let path_no_q = lower.split(&['?', '#'][..]).next().unwrap_or("");
    if (lower.starts_with("http://") || lower.starts_with("https://"))
        && (path_no_q.ends_with(".gguf") || path_no_q.ends_with(".bin"))
    {
        return "link";
    }
    if is_hugging_face_page(target) {
        return "hf-page";
    }
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return "server";
    }
    if lower.ends_with(".gguf") || lower.ends_with(".bin") {
        return "file";
    }
    "command"
}

pub fn derive_model_name(target_text: &str) -> String {
    let s = target_text.trim();
    if s.is_empty() {
        return String::new();
    }
    let clean = s
        .split(&['?', '#'][..])
        .next()
        .unwrap_or("")
        .trim_end_matches('/');
    let lower = clean.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        if lower.ends_with(".gguf") || lower.ends_with(".bin") {
            let seg = clean.rsplit('/').next().unwrap_or("");
            let stem = seg
                .strip_suffix(".gguf")
                .or_else(|| seg.strip_suffix(".bin"))
                .or_else(|| seg.strip_suffix(".GGUF"))
                .or_else(|| seg.strip_suffix(".BIN"))
                .unwrap_or(seg);
            return if stem.is_empty() {
                "Modelo".into()
            } else {
                stem.into()
            };
        }
        let rest = clean.split_once("://").map(|(_, r)| r).unwrap_or(clean);
        let host = rest.split('/').next().unwrap_or("");
        return if host.is_empty() {
            "Servidor".into()
        } else {
            host.into()
        };
    }
    if lower.ends_with(".gguf") || lower.ends_with(".bin") {
        let base = clean.rsplit('/').next().unwrap_or("");
        let stem = base
            .strip_suffix(".gguf")
            .or_else(|| base.strip_suffix(".bin"))
            .unwrap_or(base);
        return if stem.is_empty() {
            "Modelo".into()
        } else {
            stem.into()
        };
    }
    let first = s.split_whitespace().next().unwrap_or("");
    let last = first.rsplit('/').next().unwrap_or("");
    if last.is_empty() {
        "Modelo".into()
    } else {
        last.into()
    }
}

pub fn build_agent_model_prompt(
    target_text: &str,
    engine_path: &str,
    t: &dyn Fn(&str) -> String,
) -> String {
    let eng = sanitize_single_line(engine_path);
    let eng = if eng.is_empty() {
        "~/.local/bin/ditando"
    } else {
        &eng
    };
    let link = sanitize_single_line(target_text);
    let lower = link.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        arg_fmt(&t("form.agentPromptLink"), &[&link, eng])
    } else {
        arg_fmt(&t("form.agentPromptGeneric"), &[eng])
    }
}

pub fn build_model_recipe(
    name: &str,
    target_text: &str,
    model_name: &str,
    key: &str,
) -> serde_json::Value {
    let target = target_text.trim();
    let final_name = {
        let n = name.trim();
        if n.is_empty() {
            derive_model_name(target)
        } else {
            n.to_owned()
        }
    };
    match classify_model_target(target) {
        "link" => serde_json::json!({ "name": final_name, "url": target }),
        "file" => serde_json::json!({ "name": final_name, "file": target }),
        "server" => serde_json::json!({
            "name": final_name,
            "run": target,
            "model": model_name,
            "key": key,
        }),
        _ => serde_json::json!({
            "name": final_name,
            "run": target,
            "model": "",
            "key": "",
        }),
    }
}

pub fn parse_heard(text: &str) -> Vec<String> {
    text.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

pub fn is_function_key(key: &str) -> bool {
    if let Some(num) = key.strip_prefix('F') {
        if let Ok(n) = num.parse::<u32>() {
            return (1..=24).contains(&n);
        }
    }
    false
}

pub fn base_of(code: &str) -> String {
    code.split(&['-', '_'][..])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
}

pub fn language_name(code: &str, t: &dyn Fn(&str) -> String) -> String {
    let key = format!("language.{code}");
    let tr = t(&key);
    if tr == key {
        let base_key = format!("language.{}", base_of(code));
        let base_tr = t(&base_key);
        if base_tr == base_key {
            code.to_uppercase()
        } else {
            base_tr
        }
    } else {
        tr
    }
}

pub fn download_status_text(
    bytes: u64,
    total: u64,
    rate: f64,
    paused: bool,
    t: &dyn Fn(&str) -> String,
    fmt_num: &dyn Fn(f64) -> String,
) -> String {
    let got_mb = bytes as f64 / 1_000_000.0;
    let tot_mb = total as f64 / 1_000_000.0;
    let got_str = fmt_num(got_mb);
    let tot_str = fmt_num(tot_mb);
    let size_text = arg_fmt(&t("downloadOf"), &[&got_str, &tot_str]);
    if paused {
        return format!("{} · {size_text}", t("pausedLabel"));
    }
    if rate > 0.0 && total > bytes {
        let eta = ((total - bytes) as f64 / rate).ceil().max(1.0);
        let key = if is_singular_duration(eta) {
            "timeLeftOne"
        } else {
            "timeLeft"
        };
        let dur = format_duration(eta, t, fmt_num);
        return format!("{size_text} · {}", arg_fmt(&t(key), &[&dur]));
    }
    size_text
}

pub fn format_found_model_name(name: &str, t: &dyn Fn(&str) -> String) -> String {
    let s = name.trim();
    if s.is_empty() {
        return String::new();
    }
    let port = s
        .strip_prefix("Servidor local (porta ")
        .and_then(|r| r.strip_suffix(')'))
        .or_else(|| {
            s.strip_prefix("Local server (:")
                .and_then(|r| r.strip_suffix(')'))
        });
    if let Some(p) = port {
        if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) {
            let tmpl = t("localServerPort");
            if !tmpl.is_empty() && tmpl != "localServerPort" {
                return arg_fmt(&tmpl, &[p]);
            }
            return format!("Servidor Local (Porta {p})");
        }
    }
    s.to_owned()
}

pub fn format_found_model_detail(detail: &str, t: &dyn Fn(&str) -> String) -> String {
    let s = detail.trim();
    if s.is_empty() {
        return String::new();
    }
    s.split(" · ")
        .map(|part| {
            let p = part.trim();
            if p.is_empty() {
                return String::new();
            }
            let lower = p.to_ascii_lowercase();
            if lower.starts_with("http://")
                || lower.starts_with("https://")
                || p.starts_with('/')
                || p.starts_with("~/")
            {
                return p.to_owned();
            }
            if lower == "neste computador" || lower == "this computer" {
                return t("here");
            }
            if lower == "internet" {
                return t("internet");
            }
            let mut chars = p.chars();
            match chars.next() {
                Some(first) if first.is_lowercase() => {
                    first.to_uppercase().collect::<String>() + chars.as_str()
                }
                _ => p.to_owned(),
            }
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

pub fn shortcut_keys_from_binds(binds: &[serde_json::Value]) -> Vec<String> {
    let Some(bind) = binds.iter().find(|one| {
        let desc = one
            .get("description")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        desc.ends_with("ditando") || desc.ends_with("ditando)")
    }) else {
        return Vec::new();
    };
    let mask = bind
        .get("modmask")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0);
    let mut out = Vec::new();
    for (bit, name) in [(64, "SUPER"), (4, "CTRL"), (8, "ALT"), (1, "SHIFT")] {
        if mask & bit != 0 {
            out.push(name.to_owned());
        }
    }
    let key = bind
        .get("key")
        .and_then(serde_json::Value::as_str)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_ascii_uppercase())
        .unwrap_or_else(|| {
            let kc = bind
                .get("keycode")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0);
            format!("CODE:{kc}")
        });
    out.push(key);
    out
}

pub fn safe_lua_shortcut(keys: &[String]) -> String {
    let check = validate_shortcut_keys(keys);
    if !check.ok {
        return String::new();
    }
    let joined = check.keys.join(" + ");
    if joined
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b' ' | b'+'))
    {
        joined
    } else {
        String::new()
    }
}

pub fn equal_shortcut_keys(a: &[String], b: &[String]) -> bool {
    let ra = validate_shortcut_keys(a);
    let rb = validate_shortcut_keys(b);
    ra.ok && rb.ok && ra.keys == rb.keys
}

pub fn find_shortcut_conflict(
    keys: &[String],
    binds: &[serde_json::Value],
    t: &dyn Fn(&str) -> String,
) -> String {
    let check = validate_shortcut_keys(keys);
    if !check.ok || check.keys.is_empty() {
        return String::new();
    }
    let mut mask = 0u64;
    for m in &check.keys[..check.keys.len() - 1] {
        mask |= match m.as_str() {
            "SUPER" => 64,
            "CTRL" => 4,
            "ALT" => 8,
            "SHIFT" => 1,
            _ => 0,
        };
    }
    let main_key = &check.keys[check.keys.len() - 1];
    for b in binds {
        let submap = b
            .get("submap")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        if !submap.is_empty() {
            continue;
        }
        let desc = b
            .get("description")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        let desc_lower = desc.to_ascii_lowercase();
        if desc_lower.ends_with("ditando") || desc_lower.ends_with("ditando)") {
            continue;
        }
        let mut b_key = b
            .get("key")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .to_ascii_uppercase();
        if b_key == "PRIOR" {
            b_key = "PAGE_UP".into();
        } else if b_key == "NEXT" {
            b_key = "PAGE_DOWN".into();
        }
        let b_mask = b
            .get("modmask")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0);
        if b_mask == mask && b_key == *main_key {
            let label = desc.trim().to_owned();
            if !label.is_empty() {
                return label;
            }
            let arg = b
                .get("arg")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("")
                .trim();
            if !arg.is_empty() {
                return arg.to_owned();
            }
            let disp = b
                .get("dispatcher")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("")
                .trim();
            if !disp.is_empty() {
                return disp.to_owned();
            }
            return t("shortcutOtherCommand");
        }
    }
    String::new()
}

pub fn validate_shortcut_keys(keys: &[String]) -> ShortcutValidation {
    let mut mods: Vec<&'static str> = Vec::new();
    let mut main: Option<String> = None;
    for raw in keys {
        let k = raw.trim().to_ascii_uppercase();
        if k.is_empty() {
            continue;
        }
        if let Some(&m) = MOD_ORDER.iter().find(|&&m| m == k) {
            if !mods.contains(&m) {
                mods.push(m);
            }
        } else {
            main = Some(k);
        }
    }
    mods.sort_by_key(|m| MOD_ORDER.iter().position(|&x| x == *m).unwrap_or(99));
    let Some(main_key) = main else {
        return ShortcutValidation {
            ok: false,
            keys: Vec::new(),
            text: String::new(),
            error: "incomplete",
        };
    };
    if mods.is_empty() && !is_function_key(&main_key) && main_key != "PRINT" {
        return ShortcutValidation {
            ok: false,
            keys: Vec::new(),
            text: String::new(),
            error: "needModifier",
        };
    }
    if mods.len() == 1
        && mods[0] == "SHIFT"
        && main_key.len() == 1
        && main_key.as_bytes()[0].is_ascii_uppercase()
    {
        return ShortcutValidation {
            ok: false,
            keys: Vec::new(),
            text: String::new(),
            error: "shift-letter",
        };
    }
    let mut ordered: Vec<String> = mods.into_iter().map(str::to_owned).collect();
    ordered.push(main_key);
    let text = ordered.join("+");
    ShortcutValidation {
        ok: true,
        keys: ordered,
        text,
        error: "",
    }
}

pub fn format_shortcut_key(key: &str, t: &dyn Fn(&str) -> String) -> String {
    let upper = key.trim().to_ascii_uppercase();
    match upper.as_str() {
        "SPACE" => t("space"),
        "SUPER" => "Super".into(),
        "CTRL" => "Ctrl".into(),
        "ALT" => "Alt".into(),
        "SHIFT" => "Shift".into(),
        "RETURN" => "Enter".into(),
        "TAB" => "Tab".into(),
        "BACKSPACE" => "Backspace".into(),
        "DELETE" => "Delete".into(),
        "INSERT" => "Insert".into(),
        "HOME" => "Home".into(),
        "END" => "End".into(),
        "PAGE_UP" => "Page Up".into(),
        "PAGE_DOWN" => "Page Down".into(),
        "UP" => "Up".into(),
        "DOWN" => "Down".into(),
        "LEFT" => "Left".into(),
        "RIGHT" => "Right".into(),
        "PRINT" => "Print".into(),
        "PAUSE" => "Pause".into(),
        "MENU" => "Menu".into(),
        "ESCAPE" => "Esc".into(),
        "MINUS" => "-".into(),
        "EQUAL" => "=".into(),
        "COMMA" => ",".into(),
        "PERIOD" => ".".into(),
        "SLASH" => "/".into(),
        "SEMICOLON" => ";".into(),
        "APOSTROPHE" => "'".into(),
        "BRACKETLEFT" => "[".into(),
        "BRACKETRIGHT" => "]".into(),
        "BACKSLASH" => "\\".into(),
        "GRAVE" => "`".into(),
        _ => upper,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_numbers_and_counts_words_including_cjk() {
        assert_eq!(format_number(12345.67, Some(1), ".", ","), "12.345,7");
        assert_eq!(format_mb(85_400_000, ".", ","), "85,4");
        assert_eq!(count_words("hello world / foo"), 3);
        assert_eq!(count_words("日本語テスト"), 6);
    }

    #[test]
    fn builds_53_week_heatmap_and_flattens_history() {
        let mut days = BTreeMap::new();
        let now_ms = 1_798_750_000_000i64; // 2026-12-31
        let today_key = local_day_key(now_ms);
        days.insert(
            today_key.clone(),
            DayStats {
                count: 3,
                words: 42,
                seconds: 10.0,
                timed: 42,
            },
        );

        let t = |k: &str| match k {
            "months" => "Jan,Fev,Mar,Abr,Mai,Jun,Jul,Ago,Set,Out,Nov,Dez".into(),
            "monthsLower" => "jan,fev,mar,abr,mai,jun,jul,ago,set,out,nov,dez".into(),
            "today" => "Hoje".into(),
            "yesterday" => "Ontem".into(),
            _ => k.into(),
        };
        let hm = build_year_heatmap(&days, now_ms, &t);
        assert_eq!(hm.weeks, 53);
        assert_eq!(hm.cells.len(), 53 * 7);
        assert_eq!(hm.max_metric, 42);
        assert_eq!(
            hm.cells.iter().find(|c| c.key == today_key).unwrap().level,
            4
        );

        let hist = vec![
            HistoryEntry {
                text: "Primeiro ditado".into(),
                at: now_ms,
                seconds: Some(2.0),
            },
            HistoryEntry {
                text: "Segundo item".into(),
                at: now_ms - 86_400_000,
                seconds: None,
            },
        ];
        let (rows, groups) = flatten_history(&hist, "ditado", now_ms, &t);
        assert_eq!(groups, 1);
        assert_eq!(rows.len(), 2);
        assert!(matches!(&rows[0], FlatHistoryRow::Day { label, .. } if label == "Hoje"));
    }

    #[test]
    fn classifies_model_targets_and_builds_recipes() {
        assert_eq!(
            classify_model_target("https://huggingface.co/handy-computer/whisper-base-gguf"),
            "hf-page"
        );
        assert_eq!(
            classify_model_target("https://huggingface.co/a/b/resolve/main/m.gguf"),
            "link"
        );
        assert_eq!(classify_model_target("http://localhost:8000"), "server");
        assert_eq!(classify_model_target("~/models/whisper.bin"), "file");
        assert_eq!(classify_model_target("whisper-cli -f {audio}"), "command");
        assert_eq!(
            derive_model_name("~/models/whisper-tiny-Q4_K_M.gguf"),
            "whisper-tiny-Q4_K_M"
        );
        assert_eq!(
            build_model_recipe("", "https://example.com/a.gguf", "", ""),
            serde_json::json!({ "name": "a", "url": "https://example.com/a.gguf" })
        );
    }

    #[test]
    fn validates_shortcuts_and_retention() {
        let r = validate_shortcut_keys(&["alt".into(), "space".into()]);
        assert!(r.ok);
        assert_eq!(r.text, "ALT+SPACE");
        assert!(!validate_shortcut_keys(&["a".into()]).ok);
        assert!(validate_shortcut_keys(&["F9".into()]).ok);
        assert_eq!(
            validate_shortcut_keys(&["SHIFT".into(), "A".into()]).error,
            "shift-letter"
        );
        assert_eq!(
            safe_lua_shortcut(&["alt".into(), "space".into()]),
            "ALT + SPACE"
        );

        let binds = vec![
            serde_json::json!({ "modmask": 8, "key": "SPACE", "description": "Ditado (Ditando)" }),
            serde_json::json!({ "modmask": 64, "key": "T", "description": "Abrir Terminal" }),
        ];
        let t_simple = |k: &str| k.to_owned();
        assert_eq!(shortcut_keys_from_binds(&binds), vec!["ALT", "SPACE"]);
        assert_eq!(
            find_shortcut_conflict(&["SUPER".into(), "T".into()], &binds, &t_simple),
            "Abrir Terminal"
        );
        assert_eq!(
            find_shortcut_conflict(&["ALT".into(), "SPACE".into()], &binds, &t_simple),
            ""
        );

        let now = 100 * 86_400_000i64;
        let h = vec![
            HistoryEntry {
                text: "new".into(),
                at: now - 86_400_000,
                seconds: None,
            },
            HistoryEntry {
                text: "old".into(),
                at: now - 10 * 86_400_000,
                seconds: None,
            },
        ];
        assert_eq!(count_expired_history(&h, "1w", now), 1);
        assert_eq!(prune_history(&h, "1w", now).len(), 1);
    }
}

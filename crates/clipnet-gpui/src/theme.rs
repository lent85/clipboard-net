use clipnet_core::{config::ThemeMode, engine::OverallStatus};
use gpui::{rgb, rgba, Hsla, WindowAppearance};

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Hsla,
    pub header_bg: Hsla,
    pub sidebar: Hsla,
    pub panel: Hsla,
    pub card_subtle: Hsla,
    pub raised: Hsla,
    pub hover: Hsla,
    pub selected: Hsla,
    pub input_bg: Hsla,
    pub border: Hsla,
    pub border_strong: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub subtle: Hsla,
    pub accent: Hsla,
    pub accent_bg: Hsla,
    pub accent_fg: Hsla,
    pub sky: Hsla,
    pub sky_bg: Hsla,
    pub violet: Hsla,
    pub violet_bg: Hsla,
    pub success: Hsla,
    pub success_bg: Hsla,
    pub warning: Hsla,
    pub warning_bg: Hsla,
    pub orange: Hsla,
    pub danger: Hsla,
    pub danger_bg: Hsla,
    pub overlay: Hsla,
}

impl Palette {
    pub fn resolve(mode: ThemeMode, appearance: WindowAppearance) -> Self {
        let dark = match mode {
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
            ThemeMode::System => matches!(
                appearance,
                WindowAppearance::Dark | WindowAppearance::VibrantDark
            ),
        };
        if dark {
            Self::dark()
        } else {
            Self::light()
        }
    }

    pub fn dark() -> Self {
        Self {
            bg: rgb(0x020617).into(),        // slate-950
            header_bg: rgb(0x0b1222).into(), // slate-900/90
            sidebar: rgb(0x0a1120).into(),   // slate-900/70
            panel: rgb(0x0f172a).into(),     // slate-900
            card_subtle: rgb(0x09101f).into(),
            raised: rgb(0x1e293b).into(), // slate-800
            hover: rgb(0x273549).into(),
            selected: rgba(0x06b6d426).into(),
            input_bg: rgb(0x020617).into(),      // slate-950
            border: rgb(0x1e293b).into(),        // slate-800
            border_strong: rgb(0x334155).into(), // slate-700
            text: rgb(0xf1f5f9).into(),          // slate-100
            muted: rgb(0x94a3b8).into(),         // slate-400
            subtle: rgb(0x64748b).into(),        // slate-500
            accent: rgb(0x22d3ee).into(),        // cyan-400
            accent_bg: rgb(0x06b6d4).into(),     // cyan-500
            accent_fg: rgb(0x020617).into(),     // slate-950
            sky: rgb(0x38bdf8).into(),           // sky-400
            sky_bg: rgba(0x0ea5e924).into(),
            violet: rgb(0xc4b5fd).into(), // violet-300
            violet_bg: rgba(0x8b5cf626).into(),
            success: rgb(0x34d399).into(), // emerald-400
            success_bg: rgba(0x10b98124).into(),
            warning: rgb(0xfbbf24).into(), // amber-400
            warning_bg: rgba(0xf59e0b24).into(),
            orange: rgb(0xfb923c).into(), // orange-400
            danger: rgb(0xf87171).into(), // rose-400
            danger_bg: rgba(0xf43f5e24).into(),
            overlay: rgba(0x020617bf).into(),
        }
    }

    pub fn light() -> Self {
        Self {
            bg: rgb(0xf1f5f9).into(), // slate-100
            header_bg: rgb(0xffffff).into(),
            sidebar: rgb(0xf8fafc).into(), // slate-50
            panel: rgb(0xffffff).into(),
            card_subtle: rgb(0xf8fafc).into(),
            raised: rgb(0xe2e8f0).into(), // slate-200
            hover: rgb(0xcbd5e1).into(),  // slate-300
            selected: rgba(0x06b6d422).into(),
            input_bg: rgb(0xffffff).into(),
            border: rgb(0xe2e8f0).into(),        // slate-200
            border_strong: rgb(0xcbd5e1).into(), // slate-300
            text: rgb(0x0f172a).into(),          // slate-900
            muted: rgb(0x475569).into(),         // slate-600
            subtle: rgb(0x64748b).into(),        // slate-500
            accent: rgb(0x0e7490).into(),        // cyan-700
            accent_bg: rgb(0x06b6d4).into(),     // cyan-500
            accent_fg: rgb(0x020617).into(),
            sky: rgb(0x0369a1).into(), // sky-700
            sky_bg: rgba(0x0ea5e91c).into(),
            violet: rgb(0x6d28d9).into(), // violet-700
            violet_bg: rgba(0x8b5cf61c).into(),
            success: rgb(0x047857).into(), // emerald-700
            success_bg: rgba(0x10b9811c).into(),
            warning: rgb(0xb45309).into(), // amber-700
            warning_bg: rgba(0xf59e0b1c).into(),
            orange: rgb(0xc2410c).into(), // orange-700
            danger: rgb(0xe11d48).into(), // rose-600
            danger_bg: rgba(0xf43f5e1c).into(),
            overlay: rgba(0x02061780).into(),
        }
    }

    pub fn status_color(&self, status: OverallStatus) -> Hsla {
        match status {
            OverallStatus::Connected => self.success,
            OverallStatus::Syncing => self.accent,
            OverallStatus::Paused => self.warning,
            OverallStatus::Reconnecting => self.orange,
            OverallStatus::Error => self.danger,
            OverallStatus::Idle => self.sky,
        }
    }

    pub fn status_bg(&self, status: OverallStatus) -> Hsla {
        match status {
            OverallStatus::Connected => self.success_bg,
            OverallStatus::Syncing => self.selected,
            OverallStatus::Paused => self.warning_bg,
            OverallStatus::Reconnecting => self.orange.opacity(0.15),
            OverallStatus::Error => self.danger_bg,
            OverallStatus::Idle => self.sky_bg,
        }
    }

    pub fn kind_style(&self, kind: &str) -> (&'static str, &'static str, Hsla, Hsla) {
        match kind {
            "Text" => ("Text", "type", self.muted, self.raised),
            "HTML" => ("Rich HTML", "code", self.violet, self.violet_bg),
            "Image" => ("PNG Image", "image", self.accent, self.selected),
            "Files" => ("Files", "file", self.success, self.success_bg),
            _ => ("Item", "file", self.muted, self.raised),
        }
    }
}

pub fn status_label(status: OverallStatus) -> &'static str {
    match status {
        OverallStatus::Connected => "Connected",
        OverallStatus::Idle => "Ready",
        OverallStatus::Syncing => "Syncing",
        OverallStatus::Paused => "Paused",
        OverallStatus::Reconnecting => "Reconnecting",
        OverallStatus::Error => "Attention",
    }
}

pub fn os_label(os: &str) -> &str {
    if os.eq_ignore_ascii_case("ubuntu") {
        "Ubuntu"
    } else if os.eq_ignore_ascii_case("windows") {
        "Windows"
    } else if os.eq_ignore_ascii_case("linux") {
        "Linux"
    } else if os.eq_ignore_ascii_case("macos") {
        "macOS"
    } else {
        os
    }
}

pub fn format_bytes(value: u64) -> String {
    if value < 1024 {
        return format!("{value} B");
    }
    let units = ["KB", "MB", "GB", "TB"];
    let mut val = value as f64 / 1024.0;
    let mut idx = 0;
    while val >= 1024.0 && idx < units.len() - 1 {
        val /= 1024.0;
        idx += 1;
    }
    if val >= 100.0 {
        format!("{val:.0} {}", units[idx])
    } else {
        format!("{val:.1} {}", units[idx])
    }
}

pub fn format_relative_time(ts_ms: i64, now_ms: i64) -> String {
    let diff = (now_ms - ts_ms).max(0);
    let secs = diff / 1000;
    if secs < 5 {
        return "just now".into();
    }
    if secs < 60 {
        return format!("{secs}s ago");
    }
    let mins = secs / 60;
    if mins < 60 {
        return format!("{mins}m ago");
    }
    let hours = mins / 60;
    if hours < 24 {
        return format!("{hours}h ago");
    }
    format_date_ymd(ts_ms)
}

pub fn format_countdown(expires_at_ms: i64, now_ms: i64) -> String {
    let secs = ((expires_at_ms - now_ms).max(0) + 999) / 1000;
    let mins = secs / 60;
    let rem = secs % 60;
    format!("{mins}:{rem:02}")
}

pub fn format_time_hms(ts_ms: i64) -> String {
    let secs = ts_ms.div_euclid(1000).rem_euclid(86_400);
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    format!("{h:02}:{m:02}:{s:02}")
}

fn format_date_ymd(ts_ms: i64) -> String {
    // Howard Hinnant civil-from-days algorithm in UTC.
    let days = ts_ms.div_euclid(1000).div_euclid(86_400);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = y + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}")
}

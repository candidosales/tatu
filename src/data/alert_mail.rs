//! One alert, rendered for each channel: an email (HTML status card plus
//! plain text), a Slack message, and the JSON a webhook receives.
use std::fmt::Write;

use chrono::{DateTime, Utc};

/// One alert, before rendering.
pub struct Letter {
    /// `down`, `resolved`, `deploy_failed` or `test`.
    pub event: &'static str,
    /// One of `alerts::RULES`, empty for a test.
    pub rule: &'static str,
    /// The same for an alert and its resolution, so a receiver can pair them.
    pub key: String,
    pub subject: String,
    /// The gray line next to the subject in the inbox.
    pub preheader: String,
    /// Green when `true`, red otherwise.
    pub ok: bool,
    /// The label in the colored pill: "Down", "Resolved", "Failed".
    pub pill: &'static str,
    pub title: String,
    pub rows: Vec<(&'static str, String)>,
    /// Last log lines, shown in a terminal block.
    pub log: Vec<String>,
    /// A command or config line that fixes it.
    pub fix: Option<String>,
    /// `(label, url)` of the one button.
    pub button: Option<(&'static str, String)>,
    /// Footer: why this mail came, and where to change it.
    pub why: String,
    pub settings_url: String,
}

impl Letter {
    #[must_use]
    pub fn text(&self) -> String {
        let mut t = format!("{}\n\n", self.title);
        for (k, v) in &self.rows {
            let _ = writeln!(t, "{k}: {v}");
        }
        if !self.log.is_empty() {
            let _ = write!(t, "\n{}\n", self.log.join("\n"));
        }
        if let Some(fix) = &self.fix {
            let _ = write!(t, "\nfix: {fix}\n");
        }
        if let Some((label, url)) = &self.button {
            let _ = write!(t, "\n{label}:\n{url}\n");
        }
        let _ = write!(t, "\n--\n{}\n{}\n", self.why, self.settings_url);
        t
    }

    #[must_use]
    pub fn html(&self) -> String {
        let (color, tint) = if self.ok {
            ("#6b9a5b", "#eaf1e6")
        } else {
            ("#c25b45", "#f7e7e3")
        };
        let mut rows = String::new();
        for (k, v) in &self.rows {
            let _ = write!(
                rows,
                r#"<tr><td style="padding:8px 0;border-top:1px solid #e5dccd;color:#8a7f70;width:110px;vertical-align:top">{}</td><td style="padding:8px 0;border-top:1px solid #e5dccd">{}</td></tr>"#,
                esc(k),
                esc(v)
            );
        }
        let log = if self.log.is_empty() {
            String::new()
        } else {
            format!(
                r#"<div style="margin-top:20px;padding:14px 16px;border-radius:12px;background:#1f1b16;color:#d9cfbf;font:12px/20px {MONO};white-space:pre-wrap;overflow-wrap:anywhere">{}</div>"#,
                esc(&self.log.join("\n"))
            )
        };
        let fix = self.fix.as_ref().map_or_else(String::new, |f| {
            format!(
                r#"<p style="margin:18px 0 0">Fix: <code style="font:13px {MONO};background:#f4efe6;padding:2px 6px;border-radius:6px">{}</code></p>"#,
                esc(f)
            )
        });
        let button = self.button.as_ref().map_or_else(String::new, |(label, url)| {
            format!(
                r#"<p style="margin:24px 0 0"><a href="{}" style="display:inline-block;background:#2b2620;color:#f4efe6;text-decoration:none;padding:10px 20px;border-radius:999px;font-weight:600">{}</a></p>"#,
                esc(url),
                esc(label)
            )
        });
        format!(
            r#"<!doctype html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width"><meta name="color-scheme" content="light"></head>
<body style="margin:0;background:#f4efe6;color:#2b2620;font:14px/1.5 {SANS}">
<div style="display:none;max-height:0;overflow:hidden">{preheader}</div>
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" style="background:#f4efe6"><tr><td align="center" style="padding:32px 16px">
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" style="max-width:480px">
<tr><td style="padding:0 4px 14px;color:#8a7f70;font-size:12px">tatu</td></tr>
<tr><td style="background:#ffffff;border:1px solid #e5dccd;border-top:4px solid {color};border-radius:16px;padding:24px">
<span style="display:inline-block;background:{tint};color:{color};font-size:12px;font-weight:600;padding:3px 10px;border-radius:999px">&#9679; {pill}</span>
<h1 style="margin:12px 0 18px;font-size:22px;line-height:1.25">{title}</h1>
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" style="font-size:14px">{rows}</table>
{log}{fix}{button}
</td></tr>
<tr><td align="center" style="padding:18px 4px;color:#8a7f70;font-size:12px">{why} · <a href="{settings}" style="color:#8a7f70">Change alerts</a></td></tr>
</table></td></tr></table></body></html>"#,
            preheader = esc(&self.preheader),
            pill = self.pill,
            title = esc(&self.title),
            why = esc(&self.why),
            settings = esc(&self.settings_url),
        )
    }
}

impl Letter {
    /// A Slack message: a colored bar, the rows as fields, the log as a code
    /// block and the button. Discord reads it too at its `/slack` URL.
    #[must_use]
    pub fn slack(&self) -> serde_json::Value {
        let md = |t: String| serde_json::json!({ "type": "mrkdwn", "text": t });
        let mut blocks = vec![serde_json::json!({
            "type": "section",
            "text": md(format!("*{}* · {}", self.pill, mrkdwn(&self.title))),
        })];
        if !self.rows.is_empty() {
            // Slack takes up to 10 fields in a section.
            let fields: Vec<_> = self
                .rows
                .iter()
                .take(10)
                .map(|(k, v)| md(format!("*{k}*\n{}", mrkdwn(v))))
                .collect();
            blocks.push(serde_json::json!({ "type": "section", "fields": fields }));
        }
        if !self.log.is_empty() {
            // A text object holds 3000 characters; keep the newest lines.
            let log = self.log.join("\n");
            let start = log.len().saturating_sub(2900);
            let start = (start..log.len())
                .find(|&i| log.is_char_boundary(i))
                .unwrap_or(0);
            blocks.push(serde_json::json!({
                "type": "section",
                "text": md(format!("```{}```", mrkdwn(&log[start..]))),
            }));
        }
        if let Some(fix) = &self.fix {
            blocks.push(serde_json::json!({
                "type": "section", "text": md(format!("Fix: `{}`", mrkdwn(fix))),
            }));
        }
        if let Some((label, url)) = &self.button {
            blocks.push(serde_json::json!({
                "type": "actions",
                "elements": [{
                    "type": "button", "url": url,
                    "text": { "type": "plain_text", "text": label },
                }],
            }));
        }
        blocks.push(serde_json::json!({
            "type": "context",
            "elements": [md(format!("{} · <{}|Change alerts>", mrkdwn(&self.why), self.settings_url))],
        }));
        serde_json::json!({
            "text": self.subject,
            "attachments": [{
                "color": if self.ok { "#6b9a5b" } else { "#c25b45" },
                "blocks": blocks,
            }],
        })
    }

    /// The webhook body.
    #[must_use]
    pub fn json(&self, at: DateTime<Utc>) -> serde_json::Value {
        serde_json::json!({
            "event": self.event,
            "rule": self.rule,
            "key": self.key,
            "ok": self.ok,
            "title": self.title,
            "at": at.to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
            "rows": self.rows.iter().map(|(k, v)| ((*k).to_string(), serde_json::Value::from(v.as_str()))).collect::<serde_json::Map<_, _>>(),
            "log": self.log,
            "fix": self.fix,
            "url": self.button.as_ref().map(|b| &b.1),
        })
    }
}

/// Slack's three reserved characters.
fn mrkdwn(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

const SANS: &str = "-apple-system,'Segoe UI',Helvetica,Arial,sans-serif";
const MONO: &str = "ui-monospace,'SF Mono',Menlo,Consolas,monospace";

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// `14:02 UTC, 12 Dec 2026`
#[must_use]
pub fn when(t: DateTime<Utc>) -> String {
    t.format("%H:%M UTC, %-d %b %Y").to_string()
}

/// `13 min`, `2 h 5 min`, `under 1 min`
#[must_use]
pub fn lasted(from: DateTime<Utc>, to: DateTime<Utc>) -> String {
    let m = (to - from).num_minutes();
    match m {
        0 => "under 1 min".into(),
        1..60 => format!("{m} min"),
        _ => format!("{} h {} min", m / 60, m % 60),
    }
}

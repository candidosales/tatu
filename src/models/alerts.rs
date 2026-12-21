use loco_rs::prelude::*;

pub use super::_entities::alerts::{self, ActiveModel, Entity, Model};
use crate::{
    data::settings::{MailProvider, Settings},
    dtos::alerts::AlertsPatch,
};

#[async_trait::async_trait]
impl ActiveModelBehavior for ActiveModel {}

/// Every rule, in the order the panel lists them.
pub const RULES: [&str; 9] = [
    "cpu", "memory", "disk", "services", "apps", "deploy", "ports", "cron", "backup",
];

/// The alert settings in force: the row saved from the panel, else the
/// `alerts:` block of the config.
#[derive(Debug, Clone)]
pub struct Config {
    pub recipient: Option<String>,
    pub sender: Option<String>,
    pub provider: MailProvider,
    pub api_key: Option<String>,
    pub cloudflare_account: Option<String>,
    pub slack_url: Option<String>,
    pub webhook_url: Option<String>,
    pub webhook_secret: Option<String>,
    pub cpu_pct: i32,
    pub mem_pct: i32,
    pub off: Vec<String>,
}

impl Config {
    #[must_use]
    pub fn on(&self, rule: &str) -> bool {
        !self.off.iter().any(|r| r == rule)
    }

    /// Whether any channel is set.
    #[must_use]
    pub fn sends(&self) -> bool {
        self.recipient.is_some() || self.slack_url.is_some() || self.webhook_url.is_some()
    }

    /// What is missing or wrong, as the message the panel shows.
    ///
    /// # Errors
    /// When mail is on but cannot be sent, or a value is out of range.
    pub fn check(&self) -> std::result::Result<(), String> {
        let email = |v: &Option<String>| v.as_deref().is_none_or(|e| e.contains('@'));
        if !email(&self.recipient) || !email(&self.sender) {
            return Err("alerts.bad_email".into());
        }
        if self.recipient.is_some() {
            if self.sender.is_none() {
                return Err("alerts.need_sender".into());
            }
            if self.api_key.is_none() {
                return Err("alerts.need_key".into());
            }
            if matches!(self.provider, MailProvider::Cloudflare)
                && self.cloudflare_account.is_none()
            {
                return Err("alerts.need_account".into());
            }
        }
        let web = |v: &Option<String>| {
            v.as_deref().is_none_or(|u| {
                reqwest::Url::parse(u).is_ok_and(|u| matches!(u.scheme(), "http" | "https"))
            })
        };
        if !web(&self.slack_url) || !web(&self.webhook_url) {
            return Err("alerts.bad_url".into());
        }
        if self.webhook_url.is_some() && self.webhook_secret.is_none() {
            return Err("alerts.need_secret".into());
        }
        if ![self.cpu_pct, self.mem_pct]
            .iter()
            .all(|p| (1..=100).contains(p))
        {
            return Err("alerts.bad_pct".into());
        }
        if !self.off.iter().all(|r| RULES.contains(&r.as_str())) {
            return Err("alerts.bad_rule".into());
        }
        Ok(())
    }
}

/// `None` for a missing or blank value.
fn filled(v: Option<String>) -> Option<String> {
    v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

impl Model {
    /// # Errors
    /// On database errors.
    pub async fn config(db: &DatabaseConnection, settings: &Settings) -> ModelResult<Config> {
        let Some(m) = Entity::find().one(db).await? else {
            let a = settings.alerts.clone().unwrap_or_default();
            return Ok(Config {
                recipient: filled(a.to),
                sender: filled(a.from),
                provider: a.provider,
                api_key: filled(a.api_key),
                cloudflare_account: filled(a.cloudflare_account),
                slack_url: filled(a.slack_url),
                webhook_url: filled(a.webhook_url),
                webhook_secret: filled(a.webhook_secret),
                cpu_pct: a.cpu_pct,
                mem_pct: a.mem_pct,
                off: vec![],
            });
        };
        Ok(Config {
            recipient: m.recipient,
            sender: m.sender,
            provider: if m.provider == "cloudflare" {
                MailProvider::Cloudflare
            } else {
                MailProvider::Resend
            },
            api_key: m.api_key,
            cloudflare_account: m.cloudflare_account,
            slack_url: m.slack_url,
            webhook_url: m.webhook_url,
            webhook_secret: m.webhook_secret,
            cpu_pct: m.cpu_pct,
            mem_pct: m.mem_pct,
            off: m
                .off
                .split(',')
                .filter(|r| !r.is_empty())
                .map(String::from)
                .collect(),
        })
    }

    /// Applies the fields the panel sent over the settings in force and saves
    /// the result. A blank key keeps the stored one; a blank URL removes it.
    /// A new webhook URL gets a new signing secret.
    ///
    /// # Errors
    /// `BadRequest` with a message code when the result is invalid; database errors.
    pub async fn save(
        db: &DatabaseConnection,
        settings: &Settings,
        p: AlertsPatch,
    ) -> Result<Config> {
        let mut c = Self::config(db, settings).await?;
        if let Some(v) = p.recipient {
            c.recipient = filled(Some(v));
        }
        if let Some(v) = p.sender {
            c.sender = filled(Some(v));
        }
        if let Some(v) = p.provider {
            c.provider = match v.as_str() {
                "resend" => MailProvider::Resend,
                "cloudflare" => MailProvider::Cloudflare,
                _ => return Err(Error::BadRequest("alerts.bad_provider".into())),
            };
        }
        if let Some(v) = filled(p.api_key) {
            c.api_key = Some(v);
        }
        if let Some(v) = p.cloudflare_account {
            c.cloudflare_account = filled(Some(v));
        }
        if let Some(v) = p.slack_url {
            c.slack_url = filled(Some(v));
        }
        if let Some(v) = p.webhook_url {
            let v = filled(Some(v));
            if v != c.webhook_url {
                c.webhook_secret = v
                    .as_ref()
                    .map(|_| format!("whsec_{}", loco_rs::hash::random_string(32)));
            }
            c.webhook_url = v;
        }
        c.cpu_pct = p.cpu_pct.unwrap_or(c.cpu_pct);
        c.mem_pct = p.mem_pct.unwrap_or(c.mem_pct);
        if let Some(v) = p.off {
            c.off = v;
        }
        c.check().map_err(Error::BadRequest)?;

        let row = ActiveModel {
            recipient: ActiveValue::set(c.recipient.clone()),
            sender: ActiveValue::set(c.sender.clone()),
            provider: ActiveValue::set(
                match c.provider {
                    MailProvider::Resend => "resend",
                    MailProvider::Cloudflare => "cloudflare",
                }
                .into(),
            ),
            api_key: ActiveValue::set(c.api_key.clone()),
            cloudflare_account: ActiveValue::set(c.cloudflare_account.clone()),
            slack_url: ActiveValue::set(c.slack_url.clone()),
            webhook_url: ActiveValue::set(c.webhook_url.clone()),
            webhook_secret: ActiveValue::set(c.webhook_secret.clone()),
            cpu_pct: ActiveValue::set(c.cpu_pct),
            mem_pct: ActiveValue::set(c.mem_pct),
            off: ActiveValue::set(c.off.join(",")),
            ..Default::default()
        };
        if let Some(m) = Entity::find().one(db).await? {
            ActiveModel {
                id: ActiveValue::unchanged(m.id),
                ..row
            }
            .update(db)
            .await?;
        } else {
            row.insert(db).await?;
        }
        Ok(c)
    }
}

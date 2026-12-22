//! Fetching from the gateway. All three resources are read-only GETs that
//! need no login. Never call /apps_home/retrieve/: it makes the gateway pull
//! fresh usage from the carrier, which is an action, not a read.

use crate::metrics::Scrape;
use crate::parse::{parse_home, parse_status, parse_usage};
use std::time::{Duration, Instant};

#[derive(Clone)]
pub struct Device {
    base: String,
    client: reqwest::Client,
}

impl Device {
    pub fn new(base: &str, timeout: Duration) -> anyhow::Result<Self> {
        Ok(Self {
            base: base.trim_end_matches('/').to_string(),
            client: reqwest::Client::builder().timeout(timeout).build()?,
        })
    }

    async fn get(&self, path: &str) -> anyhow::Result<String> {
        let resp = self
            .client
            .get(format!("{}{path}", self.base))
            .send()
            .await?;
        Ok(resp.error_for_status()?.text().await?)
    }

    /// Fetch every source concurrently. A failing source is logged and left
    /// out; the others still report.
    pub async fn scrape(&self) -> Scrape {
        let started = Instant::now();
        let (status, home, usage) = tokio::join!(
            self.get("/srv/status"),
            self.get("/"),
            self.get("/apps_home/usageinfo/"),
        );
        let status = status.and_then(|b| parse_status(&b));
        let usage = usage.and_then(|b| parse_usage(&b));
        let home = home.map(|b| parse_home(&b));
        for (source, err) in [
            ("status", status.as_ref().err()),
            ("home", home.as_ref().err()),
            ("usage", usage.as_ref().err()),
        ] {
            if let Some(e) = err {
                tracing::warn!(source, error = %e, "scrape failed");
            }
        }
        Scrape {
            status: status.ok(),
            home: home.ok(),
            usage: usage.ok(),
            duration_seconds: started.elapsed().as_secs_f64(),
        }
    }
}

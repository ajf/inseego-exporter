//! Parsers for the three gateway resources. Every field is optional: a
//! firmware that drops or blanks a key leaves its metric out rather than
//! reporting a fake zero.

use serde_json::Value;

/// `/srv/status` — the status bar the web UI polls.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Status {
    pub active_sim_slot: Option<u32>,
    pub network_name: Option<String>,
    pub plmn: Option<String>,
    pub technology: Option<String>,
    pub band: Option<String>,
    pub bandwidth_hz: Option<f64>,
    pub pci: Option<f64>,
    pub snr_db: Option<f64>,
    pub signal_bars: Option<f64>,
    pub connected: Option<bool>,
    pub connection_duration_seconds: Option<f64>,
    pub sim_ready: Option<bool>,
    pub mobile_data_enabled: Option<bool>,
    pub airplane_mode: Option<bool>,
    pub gps_fix: Option<bool>,
    pub ethernet_connected: Option<bool>,
    pub clients_all: Option<f64>,
    pub clients_primary: Option<f64>,
    pub clients_guest: Option<f64>,
    pub clients_wifi: Option<f64>,
    pub sms_unread: Option<f64>,
    pub software_update_status: Option<f64>,
    /// statusBarBytesReceived/Transmitted. Unit unverified: over a 31 s
    /// sample they moved 98/209 while the switch port moved 35 MB/1 MB, so
    /// they are exported raw and must not be read as throughput.
    pub raw_rx: Option<f64>,
    pub raw_tx: Option<f64>,
}

/// The home page, which renders the radio detail server-side.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Home {
    pub ecgi: Option<String>,
    pub pci: Option<f64>,
    pub rsrp_dbm: Option<f64>,
    pub rsrq_db: Option<f64>,
    pub snr_db: Option<f64>,
    pub technology: Option<String>,
    pub band: Option<String>,
    pub bandwidth_hz: Option<f64>,
    pub connection_status: Option<String>,
    pub network_name: Option<String>,
    pub apn: Option<String>,
    pub wan_ip: Option<String>,
    pub firmware: Option<String>,
    pub mac: Option<String>,
}

/// `/apps_home/usageinfo/` — the plan's data usage for the current cycle.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Usage {
    pub available: Option<bool>,
    pub model: Option<String>,
    pub allowance_bytes: Option<f64>,
    pub used_bytes: Option<f64>,
    pub rx_bytes: Option<f64>,
    pub tx_bytes: Option<f64>,
    pub remaining_bytes: Option<f64>,
    pub days_left: Option<f64>,
}

/// The cell identity split out of an ECGI such as `0x3102600123405`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellId {
    pub plmn: String,
    /// The cell identity after the PLMN: a 28-bit LTE ECI, or a 36-bit NR NCI.
    pub cell_identity: u64,
    /// For a 28-bit ECI only: eNodeB id (top 20 bits) and sector (low 8).
    /// An NR NCI's gNB-id length is operator-chosen, so it is not split.
    pub enb_id: Option<u64>,
    pub sector: Option<u64>,
}

pub fn parse_status(body: &str) -> anyhow::Result<Status> {
    let root: Value = serde_json::from_str(body)?;
    let d = root
        .get("statusData")
        .ok_or_else(|| anyhow::anyhow!("no statusData in /srv/status"))?;
    let slot = num(d.get("statusBarActiveSimSlot")).map(|s| s as u32);
    // Slot 1 keys are unnumbered (statusBarNetwork), slot 2 numbered
    // (statusBarSim2Network). The SIM status key is irregular on both.
    let per_sim = |one: &str, two: &str| match slot {
        Some(2) => d.get(two),
        _ => d.get(one),
    };
    Ok(Status {
        active_sim_slot: slot,
        network_name: text(per_sim("statusBarNetwork", "statusBarSim2Network")),
        plmn: text(d.get("statusBarNetworkID")),
        technology: text(per_sim("statusBarTechnology", "statusBarSim2Technology")),
        band: text(d.get("statusBarBand")),
        bandwidth_hz: text(d.get("statusBarBandwidth")).and_then(|s| hertz(&s)),
        pci: num(d.get("statusBarPCI")),
        snr_db: num(d.get("statusBarSNR")),
        signal_bars: num(per_sim("statusBarSignalBars", "statusBarSim2SignalBars")),
        connected: text(per_sim(
            "statusBarConnectionState",
            "statusBarSim2ConnectionState",
        ))
        .map(|s| s == "Connected"),
        connection_duration_seconds: num(d.get("statusBarConnectionDuration")),
        sim_ready: text(per_sim("statusBarSimStatus", "statusBarSim2Status")).map(|s| s == "Ready"),
        mobile_data_enabled: num(d.get("statusBarMobileDataEnabled")).map(|v| v != 0.0),
        airplane_mode: text(d.get("statusBarAirplaneMode")).map(|s| s != "AirplaneModeOff"),
        gps_fix: text(d.get("statusBarGpsStatus")).map(|s| s == "GotFix"),
        ethernet_connected: text(d.get("statusBarEthernetPortEnabled")).map(|s| s == "connected"),
        clients_all: num(d.get("statusBarClientListSize")),
        clients_primary: num(d.get("statusBarPrimaryClientListSize")),
        clients_guest: num(d.get("statusBarGuestClientListSize")),
        clients_wifi: num(d.get("statusBarWiFiClientListSize")),
        sms_unread: num(d.get("statusBarSmsUnreadCount")),
        software_update_status: num(d.get("StatusBarSoftwareUpdateStatus")),
        raw_rx: num(d.get("statusBarBytesReceived")),
        raw_tx: num(d.get("statusBarBytesTransmitted")),
    })
}

pub fn parse_home(html: &str) -> Home {
    let field = |id: &str| element_text(html, id);
    Home {
        ecgi: field("internetStatusECGI"),
        pci: field("pci").and_then(|s| leading_number(&s)),
        rsrp_dbm: field("internetStatusRSRP").and_then(|s| leading_number(&s)),
        // The page labels RSRQ "dBm"; RSRQ is a ratio, so it is really dB.
        rsrq_db: field("internetStatusRSRQ").and_then(|s| leading_number(&s)),
        snr_db: field("snr").and_then(|s| leading_number(&s)),
        technology: field("internetStatusTechnology"),
        band: field("band"),
        bandwidth_hz: field("bandwidth").and_then(|s| hertz(&s)),
        connection_status: field("internetStatusConnectionStatus"),
        network_name: field("internetStatusNetworkName"),
        apn: field("internetAPN"),
        wan_ip: field("internetStatusIPAddress"),
        firmware: field("fwVersion").map(|s| s.split_whitespace().collect::<Vec<_>>().join(" ")),
        mac: field("macAddress"),
    }
}

pub fn parse_usage(body: &str) -> anyhow::Result<Usage> {
    let d: Value = serde_json::from_str(body)?;
    // Carrier "GB" is decimal. An unknown unit leaves the byte figures out.
    let scale = match text(d.get("unit")).as_deref() {
        Some("GB") => Some(1e9),
        Some("MB") => Some(1e6),
        Some("KB") => Some(1e3),
        _ => None,
    };
    let bytes = |k: &str| scale.and_then(|m| num(d.get(k)).map(|v| v * m));
    Ok(Usage {
        available: num(d.get("usageInformationAvailable")).map(|v| v != 0.0),
        model: text(d.get("gProductNumber")),
        allowance_bytes: bytes("allowance"),
        used_bytes: bytes("lineUsage"),
        rx_bytes: bytes("rxUsage"),
        tx_bytes: bytes("txUsage"),
        remaining_bytes: bytes("remainingUsage"),
        days_left: num(d.get("daysLeft")),
    })
}

/// Split an ECGI. `plmn_hint` is the device's own PLMN (statusBarNetworkID),
/// which settles whether the MNC has two digits or three.
pub fn split_ecgi(ecgi: &str, plmn_hint: Option<&str>) -> Option<CellId> {
    let hex = ecgi
        .trim()
        .trim_start_matches("0x")
        .trim_start_matches("0X");
    let plmn_len = match plmn_hint {
        Some(p) if hex.starts_with(p) && (p.len() == 5 || p.len() == 6) => p.len(),
        _ => 6,
    };
    if hex.len() <= plmn_len || !hex[..plmn_len].bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let cell_identity = u64::from_str_radix(&hex[plmn_len..], 16).ok()?;
    let lte = cell_identity < (1 << 28);
    Some(CellId {
        plmn: hex[..plmn_len].to_string(),
        cell_identity,
        enb_id: lte.then_some(cell_identity >> 8),
        sector: lte.then_some(cell_identity & 0xff),
    })
}

/// Text content of the element carrying `id="<id>"`, up to its first child
/// tag. The gateway's markup is flat for every field read here.
pub fn element_text(html: &str, id: &str) -> Option<String> {
    let start = html.find(&format!("id=\"{id}\""))?;
    let rest = &html[start..];
    let open_end = rest.find('>')? + 1;
    let body = &rest[open_end..];
    let end = body.find('<').unwrap_or(body.len());
    let s = decode_entities(body[..end].trim());
    (!s.is_empty()).then_some(s)
}

fn decode_entities(s: &str) -> String {
    s.replace("&#x2F;", "/")
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

/// A JSON value that may be a number or a numeric string ("1", " 42 ").
fn num(v: Option<&Value>) -> Option<f64> {
    match v? {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// A non-empty, trimmed string value (" n41" -> "n41").
fn text(v: Option<&Value>) -> Option<String> {
    match v? {
        Value::String(s) => {
            let s = decode_entities(s.trim());
            (!s.is_empty()).then_some(s)
        }
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// The number at the start of "-113 dBm", "1 dB", "312".
fn leading_number(s: &str) -> Option<f64> {
    s.split_whitespace().next()?.parse().ok()
}

/// "100 MHz" -> 1e8.
fn hertz(s: &str) -> Option<f64> {
    let mut parts = s.split_whitespace();
    let value: f64 = parts.next()?.parse().ok()?;
    let scale = match parts.next().map(str::to_ascii_lowercase).as_deref() {
        Some("ghz") => 1e9,
        Some("mhz") => 1e6,
        Some("khz") => 1e3,
        Some("hz") | None => 1.0,
        _ => return None,
    };
    Some(value * scale)
}

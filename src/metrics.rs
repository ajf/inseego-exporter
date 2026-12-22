//! Prometheus text rendering. Metric names are the stable API: renaming one
//! breaks dashboards.

use crate::parse::{Home, Status, Usage, split_ecgi};
use std::fmt::Write as _;

/// One scrape's worth of results. A source that failed is `None`, and its
/// metrics are left out; `inseego_scrape_success` says which.
#[derive(Debug, Default)]
pub struct Scrape {
    pub status: Option<Status>,
    pub home: Option<Home>,
    pub usage: Option<Usage>,
    pub duration_seconds: f64,
}

struct Out(String);

impl Out {
    fn family(&mut self, name: &str, kind: &str, help: &str) {
        let _ = writeln!(self.0, "# HELP {name} {help}");
        let _ = writeln!(self.0, "# TYPE {name} {kind}");
    }

    fn sample(&mut self, name: &str, labels: &[(&str, &str)], value: f64) {
        self.0.push_str(name);
        if !labels.is_empty() {
            self.0.push('{');
            for (i, (k, v)) in labels.iter().enumerate() {
                if i > 0 {
                    self.0.push(',');
                }
                let _ = write!(self.0, "{k}=\"{}\"", escape(v));
            }
            self.0.push('}');
        }
        let _ = writeln!(self.0, " {value}");
    }

    /// A single unlabelled gauge, written only when the value is known.
    fn gauge(&mut self, name: &str, help: &str, value: Option<f64>) {
        if let Some(v) = value {
            self.family(name, "gauge", help);
            self.sample(name, &[], v);
        }
    }

    fn flag(&mut self, name: &str, help: &str, value: Option<bool>) {
        self.gauge(name, help, value.map(|b| if b { 1.0 } else { 0.0 }));
    }
}

fn escape(v: &str) -> String {
    v.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
}

pub fn render(s: &Scrape) -> String {
    let mut o = Out(String::new());
    let st = s.status.clone().unwrap_or_default();
    let home = s.home.clone().unwrap_or_default();

    o.gauge(
        "inseego_up",
        "1 if the gateway's /srv/status answered and parsed.",
        Some(if s.status.is_some() { 1.0 } else { 0.0 }),
    );
    o.family(
        "inseego_scrape_success",
        "gauge",
        "1 if this source answered and parsed, per source.",
    );
    for (source, ok) in [
        ("status", s.status.is_some()),
        ("home", s.home.is_some()),
        ("usage", s.usage.is_some()),
    ] {
        o.sample(
            "inseego_scrape_success",
            &[("source", source)],
            if ok { 1.0 } else { 0.0 },
        );
    }
    o.gauge(
        "inseego_scrape_duration_seconds",
        "Time to fetch all sources from the gateway.",
        Some(s.duration_seconds),
    );

    // Device identity. Subscriber identifiers (ICCID, IMSI, IMEI, MDN) are
    // deliberately never exported.
    let model = s.usage.as_ref().and_then(|u| u.model.clone());
    if model.is_some() || home.firmware.is_some() || home.mac.is_some() {
        o.family(
            "inseego_device_info",
            "gauge",
            "Gateway model, firmware and MAC; value is always 1.",
        );
        o.sample(
            "inseego_device_info",
            &[
                ("model", model.as_deref().unwrap_or("")),
                ("firmware", home.firmware.as_deref().unwrap_or("")),
                ("mac", home.mac.as_deref().unwrap_or("")),
            ],
            1.0,
        );
    }
    if home.apn.is_some() || home.wan_ip.is_some() {
        o.family(
            "inseego_wan_info",
            "gauge",
            "Carrier-side addressing; value is always 1.",
        );
        o.sample(
            "inseego_wan_info",
            &[
                ("apn", home.apn.as_deref().unwrap_or("")),
                ("ip", home.wan_ip.as_deref().unwrap_or("")),
            ],
            1.0,
        );
    }

    // Serving cell. The home page is preferred (it is the fuller view);
    // /srv/status fills anything it lacks.
    let technology = home.technology.clone().or(st.technology.clone());
    let band = home.band.clone().or(st.band.clone());
    let network = home.network_name.clone().or(st.network_name.clone());
    let pci = home.pci.or(st.pci);
    let cell = home
        .ecgi
        .as_deref()
        .and_then(|e| split_ecgi(e, st.plmn.as_deref()));
    let plmn = cell.as_ref().map(|c| c.plmn.clone()).or(st.plmn.clone());
    if technology.is_some() || band.is_some() || pci.is_some() || cell.is_some() {
        let pci_s = pci.map(|p| p.to_string()).unwrap_or_default();
        let ci_s = cell
            .as_ref()
            .map(|c| c.cell_identity.to_string())
            .unwrap_or_default();
        let enb_s = cell
            .as_ref()
            .and_then(|c| c.enb_id)
            .map(|v| v.to_string())
            .unwrap_or_default();
        let sec_s = cell
            .as_ref()
            .and_then(|c| c.sector)
            .map(|v| v.to_string())
            .unwrap_or_default();
        o.family(
            "inseego_cell_info",
            "gauge",
            "Serving cell identity (tower identifiers); value is always 1. A change of labels is a handover.",
        );
        o.sample(
            "inseego_cell_info",
            &[
                ("network", network.as_deref().unwrap_or("")),
                ("plmn", plmn.as_deref().unwrap_or("")),
                ("technology", technology.as_deref().unwrap_or("")),
                ("band", band.as_deref().unwrap_or("")),
                ("ecgi", home.ecgi.as_deref().unwrap_or("")),
                ("cell_identity", &ci_s),
                ("enb_id", &enb_s),
                ("sector", &sec_s),
                ("pci", &pci_s),
            ],
            1.0,
        );
    }
    o.gauge("inseego_pci", "Physical cell id of the serving cell.", pci);
    o.gauge(
        "inseego_cell_identity",
        "Cell identity from the ECGI (28-bit LTE ECI or 36-bit NR NCI), as a number for graphing handovers.",
        cell.as_ref().map(|c| c.cell_identity as f64),
    );
    o.gauge(
        "inseego_enb_id",
        "eNodeB id (top 20 bits of a 28-bit ECI). Absent for an NR cell identity.",
        cell.as_ref().and_then(|c| c.enb_id).map(|v| v as f64),
    );

    // Signal.
    o.gauge(
        "inseego_rsrp_dbm",
        "Reference signal received power, dBm.",
        home.rsrp_dbm,
    );
    o.gauge(
        "inseego_rsrq_db",
        "Reference signal received quality, dB.",
        home.rsrq_db,
    );
    o.gauge(
        "inseego_snr_db",
        "Signal-to-noise ratio, dB.",
        home.snr_db.or(st.snr_db),
    );
    o.gauge(
        "inseego_signal_bars",
        "Signal bars shown by the gateway (0-5).",
        st.signal_bars,
    );
    o.gauge(
        "inseego_channel_bandwidth_hertz",
        "Serving channel bandwidth.",
        home.bandwidth_hz.or(st.bandwidth_hz),
    );

    // Connection.
    let connected = st
        .connected
        .or(home.connection_status.as_deref().map(|c| c == "Connected"));
    o.flag(
        "inseego_connected",
        "1 if the active SIM's data connection is up.",
        connected,
    );
    o.gauge(
        "inseego_connection_duration_seconds",
        "Seconds since the data connection was established.",
        st.connection_duration_seconds,
    );
    o.gauge(
        "inseego_active_sim_slot",
        "SIM slot in use.",
        st.active_sim_slot.map(f64::from),
    );
    o.flag(
        "inseego_sim_ready",
        "1 if the active SIM reports Ready.",
        st.sim_ready,
    );
    o.flag(
        "inseego_mobile_data_enabled",
        "1 if mobile data is enabled.",
        st.mobile_data_enabled,
    );
    o.flag(
        "inseego_airplane_mode",
        "1 if airplane mode is on.",
        st.airplane_mode,
    );
    o.flag("inseego_gps_fix", "1 if the GPS reports a fix.", st.gps_fix);
    o.flag(
        "inseego_ethernet_connected",
        "1 if the Ethernet port reports connected.",
        st.ethernet_connected,
    );

    let clients = [
        ("all", st.clients_all),
        ("primary", st.clients_primary),
        ("guest", st.clients_guest),
        ("wifi", st.clients_wifi),
    ];
    if clients.iter().any(|(_, v)| v.is_some()) {
        o.family("inseego_clients", "gauge", "Connected clients, by list.");
        for (kind, v) in clients {
            if let Some(v) = v {
                o.sample("inseego_clients", &[("list", kind)], v);
            }
        }
    }
    o.gauge(
        "inseego_sms_unread",
        "Unread SMS messages on the gateway.",
        st.sms_unread,
    );
    o.gauge(
        "inseego_software_update_status",
        "Raw StatusBarSoftwareUpdateStatus code (0 = idle).",
        st.software_update_status,
    );

    // The status bar's own byte counters, raw. Not throughput: see
    // parse::Status::raw_rx. Use the switch port counters for that.
    let raw = [("rx", st.raw_rx), ("tx", st.raw_tx)];
    if raw.iter().any(|(_, v)| v.is_some()) {
        o.family(
            "inseego_statusbar_traffic_raw",
            "gauge",
            "statusBarBytesReceived/Transmitted as reported; unit unverified and NOT throughput.",
        );
        for (dir, v) in raw {
            if let Some(v) = v {
                o.sample("inseego_statusbar_traffic_raw", &[("direction", dir)], v);
            }
        }
    }

    // Data plan.
    if let Some(u) = &s.usage {
        o.flag(
            "inseego_plan_usage_available",
            "1 if the carrier usage figures are available.",
            u.available,
        );
        o.gauge(
            "inseego_plan_allowance_bytes",
            "Plan allowance for this cycle.",
            u.allowance_bytes,
        );
        o.gauge(
            "inseego_plan_remaining_bytes",
            "Allowance remaining this cycle.",
            u.remaining_bytes,
        );
        o.gauge(
            "inseego_plan_days_left",
            "Days left in the billing cycle.",
            u.days_left,
        );
        let used = [
            ("total", u.used_bytes),
            ("rx", u.rx_bytes),
            ("tx", u.tx_bytes),
        ];
        if used.iter().any(|(_, v)| v.is_some()) {
            o.family(
                "inseego_plan_used_bytes",
                "gauge",
                "Carrier-reported usage this cycle (resets each cycle; refreshed by the gateway, not per scrape).",
            );
            for (dir, v) in used {
                if let Some(v) = v {
                    o.sample("inseego_plan_used_bytes", &[("direction", dir)], v);
                }
            }
        }
    }

    o.0
}

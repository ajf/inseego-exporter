//! Parsing against real FW2010e responses (firmware SDX55MOR-2.52.2.1),
//! captured 2026-12-22 with ICCID, IMSI, ECGI, MAC and WAN IP replaced.

use inseego_exporter::metrics::{Scrape, render};
use inseego_exporter::parse::{parse_home, parse_status, parse_usage, split_ecgi};

const STATUS: &str = include_str!("fixtures/status.json");
const HOME: &str = include_str!("fixtures/home.html");
const USAGE: &str = include_str!("fixtures/usageinfo.json");

#[test]
fn status_reads_the_active_sim_slot() {
    let s = parse_status(STATUS).unwrap();
    assert_eq!(s.active_sim_slot, Some(2));
    // Slot 1 is empty ("Not Found"); the slot-2 keys must win.
    assert_eq!(s.network_name.as_deref(), Some("T-Mobile"));
    assert_eq!(s.technology.as_deref(), Some("5G"));
    assert_eq!(s.connected, Some(true));
    assert_eq!(s.sim_ready, Some(true));
    assert_eq!(s.signal_bars, Some(2.0));
    assert_eq!(s.band.as_deref(), Some("n41"));
    assert_eq!(s.bandwidth_hz, Some(100e6));
    assert_eq!(s.plmn.as_deref(), Some("310260"));
    // 999 is a real NR PCI (range 0-1007), not a sentinel.
    assert_eq!(s.pci, Some(999.0));
    assert_eq!(s.snr_db, Some(11.0));
    assert_eq!(s.gps_fix, Some(true));
    assert_eq!(s.airplane_mode, Some(false));
    assert_eq!(s.clients_all, Some(1.0));
}

#[test]
fn home_page_has_the_radio_detail() {
    let h = parse_home(HOME);
    assert_eq!(h.ecgi.as_deref(), Some("0x3102600123405"));
    assert_eq!(h.rsrp_dbm, Some(-112.0));
    assert_eq!(h.rsrq_db, Some(-11.0));
    assert_eq!(h.snr_db, Some(12.0));
    assert_eq!(h.pci, Some(999.0));
    assert_eq!(h.technology.as_deref(), Some("5G Sub6"));
    assert_eq!(h.bandwidth_hz, Some(100e6));
    assert_eq!(
        h.firmware.as_deref(),
        Some("SDX55MOR-2.52.2.1 1 [2021-10-07 01:19:41]")
    );
    assert_eq!(h.mac.as_deref(), Some("02:00:00:00:00:01"));
}

#[test]
fn usage_is_scaled_to_bytes() {
    let u = parse_usage(USAGE).unwrap();
    assert_eq!(u.model.as_deref(), Some("FW2010e-1"));
    assert_eq!(u.allowance_bytes, Some(10.0e9));
    assert_eq!(u.used_bytes, Some(7.35e9));
    assert_eq!(u.days_left, Some(11.0));
}

#[test]
fn ecgi_splits_into_enb_and_sector() {
    let c = split_ecgi("0x3102600123405", Some("310260")).unwrap();
    assert_eq!(c.plmn, "310260");
    assert_eq!(c.cell_identity, 0x0123405);
    assert_eq!(c.enb_id, Some(0x01234));
    assert_eq!(c.sector, Some(0x05));
    // A 36-bit NR cell identity is not split: the gNB-id length is unknown.
    let nr = split_ecgi("0x310260123456789", Some("310260")).unwrap();
    assert_eq!(nr.enb_id, None);
    assert!(split_ecgi("garbage", None).is_none());
}

#[test]
fn rendering_never_leaks_subscriber_identifiers() {
    let out = render(&Scrape {
        status: parse_status(STATUS).ok(),
        home: Some(parse_home(HOME)),
        usage: parse_usage(USAGE).ok(),
        duration_seconds: 0.1,
    });
    for secret in ["8901260000000000000", "310260000000000", "ICCID", "IMSI"] {
        assert!(!out.contains(secret), "leaked {secret}");
    }
    assert!(out.contains("inseego_up 1"));
    assert!(out.contains("inseego_rsrp_dbm -112"));
    assert!(out.contains("inseego_pci 999"));
    assert!(out.contains("enb_id=\"4660\""));
    assert!(out.contains("inseego_plan_used_bytes{direction=\"total\"} 7350000000"));
}

#[test]
fn a_dead_gateway_still_renders_up_zero() {
    let out = render(&Scrape::default());
    assert!(out.contains("inseego_up 0"));
    assert!(out.contains("inseego_scrape_success{source=\"status\"} 0"));
    assert!(!out.contains("inseego_rsrp_dbm"));
}

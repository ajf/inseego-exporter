<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo-dark.svg">
    <img src="assets/logo.svg" alt="inseego-exporter" width="320" height="90">
  </picture>
</p>

<p align="center">Prometheus metrics for Inseego 5G gateways</p>

<p align="center">
  <a href="https://github.com/ajf/inseego-exporter/actions/workflows/container.yml"><img src="https://img.shields.io/github/actions/workflow/status/ajf/inseego-exporter/container.yml?branch=main&style=flat-square&label=build" alt="Build status"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0--or--later-blue?style=flat-square" alt="License: GPL-3.0-or-later"></a>
</p>

## Features

- Serving cell identity: PCI, ECGI, eNB and sector, band and bandwidth
- Signal quality: RSRP, RSRQ, SNR and bars
- Connection state, uptime and client counts
- Data plan usage and days left in the cycle
- No login needed, and subscriber identifiers are never exported

## Installation

    podman run --rm -p 9858:9858 \
      -e INSEEGO_URL=http://192.168.1.1 \
      ghcr.io/ajf/inseego-exporter:latest

Or from source:

    cargo build --release

## Configuration

| Variable | Default |
|---|---|
| `INSEEGO_URL` | `http://192.168.1.1` |
| `LISTEN_ADDR` | `0.0.0.0:9858` |
| `TIMEOUT_SECONDS` | `8` |

## Tested hardware

- Inseego FW2010e on T-Mobile, firmware SDX55MOR-2.52.2.1

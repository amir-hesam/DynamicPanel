# DynamicPanel

Multi-core VPN management panel written in **Rust** (with React + TypeScript + Vite embedded UI, Flutter client app, and Go `sudoku-node` core wrapper).

> پنل مدیریت سرویس VPN چندهسته‌ای (**Xray**، **WireGuard**، **Sudoku v1 & v2**) نوشته‌شده با **Rust**، همراه اپ اختصاصی **Flutter**، سیستم نمایندگی، کیف پول **TON** با تأیید خودکار، API ربات فروش و ایمپورت بک‌آپ `3x-ui` و `PasarGuard`.

---

## Features / قابلیت‌ها

- **Multi-Core Management:**
  - **Xray-core** (`v26.12.22`): VLESS (XTLS Vision, REALITY), VMess, Trojan, Shadowsocks/2022, Hysteria2, WireGuard, SOCKS, HTTP; raw JSON editor preserving unknown fields + `xray run -test` pre-flight validation; `HandlerService` & `StatsService` over `127.0.0.1`.
  - **WireGuard**: Kernel WireGuard (`wg` + `nftables` NAT/IP forwarding) + Xray WireGuard inbound option, conflict-free IPv4/IPv6 allocation, `.conf` export, per-peer stats & handshake tracking.
  - **Sudoku v1 & v2 (`tsudoku`)**: Powered by `sudoku-node` (`MetaCubeX/mihomo v1.19.36`) with live user add/remove without listener restart, immediate disconnection of removed users, and per-user traffic counting.
- **Security & Architecture:**
  - `panel` runs as non-root (`dynamicpanel`) with `CAP_NET_BIND_SERVICE` and communicates with privileged `node-agent` strictly over Unix domain socket (`0660`).
  - Argon2id password/PIN hashing, AES-256-GCM master key (`0600`), optional TOTP 2FA, CSRF protection, and login rate limiting.
  - Setup Wizard: Step 1 over HTTP (no secrets sent) with Let's Encrypt Domain, Let's Encrypt IP `shortlived`, or Self-Signed (SHA-256 fingerprint); Step 2 over HTTPS with 8-digit PIN; `/setup/*` permanently closed after completion.
- **Databases:** SQLite (default), PostgreSQL, MariaDB/MySQL with versioned migrations.
- **Resellers & Immutable Wallet Ledger:**
  - Strict data isolation (`/r/<slug>`), custom branding (name, colors, logo, support link, announcement), and atomic plan purchases (`int64` minor units, no floats).
- **TON Auto-Verification (`ton-watcher`):**
  - TON Center Streaming API v2 (`min_finality: "finalized"`) + paginated `getTransactions` (`lt/hash`) backfill, lowercase hex `UNIQUE` tx hash guard, Persian/Arabic memo normalization, exact received amount crediting, and manual review queue.
- **Sales Bot API (`/api/v1`):**
  - Scoped Bearer tokens (expiry, IP allowlist, revocation), mandatory `Idempotency-Key` for financial operations, OpenAPI (`/api/v1/openapi.json`), Swagger UI (`/api/v1/docs`), and HMAC-SHA256 signed webhooks.
- **Subscription (`/s/<token>`):**
  - Auto-detects format (`base64`, `xray`, `mihomo`, `singbox`, `wireguard`, or browser HTML status). Sudoku configs are strictly excluded from all public subscription outputs.
- **Dedicated Client App (`app/`):**
  - Flutter app for **Android**, **Windows**, and **Linux** running `xray-core` and `mihomo` as two separate processes with `tun2socks`, TLS fingerprint pinning for self-signed servers, encrypted local config storage, and dynamic reseller theming applied on login.
- **Backup Importer:**
  - Safe archive extraction (path traversal, symlink, and size guards), dry-run report, pre-import snapshot, and idempotent migration from `3x-ui` and `PasarGuard`.

---

## Quick Install (Ubuntu 22.04+ / Debian 12+)

Run as `root` on a clean `amd64` or `arm64` server:

```bash
bash <(curl -fsSL https://raw.githubusercontent.com/amir-hesam/DynamicPanel/main/deploy/install.sh)
```

After installation:
1. Confirm your server IP and choose the panel port (default `8443`).
2. Open the printed one-time `http://IP:PORT/setup/<token>` URL and note the **8-digit PIN**.
3. Issue a TLS certificate (Step 1), then complete DB & admin setup over HTTPS using the PIN (Step 2).

---

## `panelctl` CLI

```bash
panelctl status
panelctl new-setup-link --ip <IP> --port <PORT>
panelctl reset-password --username admin --password <NEW_PASS>
panelctl change-port --port <PORT>
panelctl renew-cert
panelctl backup --out /root/dp-backup.tar.gz
panelctl restore --input /root/dp-backup.tar.gz
panelctl uninstall [--purge]
```

---

## Repository Structure

```text
DynamicPanel/
├── crates/
│   ├── dp-common/        # Crypto (Argon2id, AES-256-GCM, TOTP), models, multi-DB migrations
│   ├── dp-panel/         # Web server, Setup Wizard, API v1, Sub, Reseller, Importer
│   ├── dp-node-agent/    # Privileged Unix-socket agent (Xray, WireGuard, sudoku-node)
│   ├── dp-ton-watcher/   # TON Streaming v2 & paginated transaction verifier
│   └── dp-panelctl/      # Management CLI
├── cmd/
│   └── sudoku-node/      # Go service wrapping mihomo v1.19.36 Sudoku v1 & v2
├── web/                  # React + TypeScript + Vite frontend (embedded in panel)
├── app/                  # Flutter client (Android, Windows, Linux)
├── deploy/               # Idempotent install.sh & systemd service setup
├── docs/adr/             # Architecture Decision Records
└── VERSIONS.md           # Pinned core & toolchain versions
```

---

## License

- Panel, `node-agent`, `ton-watcher`, `panelctl`, and `sudoku-node` are licensed under **GPL-3.0-or-later** (see [ADR-0001](docs/adr/0001-rust-backend-and-licensing.md)).
- Third-party core licenses: Xray-core (`MPL-2.0`), MetaCubeX/mihomo & Sudoku (`GPL-3.0`).

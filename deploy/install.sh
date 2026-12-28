#!/usr/bin/env bash
set -euo pipefail

# DynamicPanel One-Line Installer (INS-01..INS-06)
# Idempotent installer for Ubuntu 22.04/24.04/26.04 and Debian 12/13 (amd64/arm64)

DATA_DIR="/var/lib/dynamicpanel"
BIN_DIR="/usr/local/bin"
SERVICE_USER="dynamicpanel"
REPO_BASE="${DP_RELEASE_BASE:-https://github.com/OWNER/DynamicPanel/releases/latest/download}"

if [[ "${EUID}" -ne 0 ]]; then
  echo "Error: install.sh must be run as root." >&2
  exit 1
fi

# OS & Arch check (INS-02)
if [[ ! -f /etc/os-release ]]; then
  echo "Error: cannot detect OS (/etc/os-release missing)." >&2
  exit 1
fi
source /etc/os-release
case "${ID:-}:${VERSION_ID:-}" in
  ubuntu:22.04|ubuntu:24.04|ubuntu:26.04|debian:12|debian:13) ;;
  *)
    echo "Error: unsupported OS ${ID:-unknown} ${VERSION_ID:-unknown}. Supported: Ubuntu 22.04/24.04/26.04, Debian 12/13." >&2
    exit 1
    ;;
esac

ARCH="$(uname -m)"
case "${ARCH}" in
  x86_64) ARCH_TAG="amd64" ;;
  aarch64) ARCH_TAG="arm64" ;;
  *)
    echo "Error: unsupported architecture ${ARCH}. Supported: amd64, arm64." >&2
    exit 1
    ;;
esac

# Create non-root service user idempotently
if ! id -u "${SERVICE_USER}" >/dev/null 2>&1; then
  useradd --system --no-create-home --shell /usr/sbin/nologin "${SERVICE_USER}"
fi

mkdir -p "${DATA_DIR}"
chown -R "${SERVICE_USER}:${SERVICE_USER}" "${DATA_DIR}"
chmod 750 "${DATA_DIR}"

# Download binaries with SHA256 verification (INS-03)
download_verified() {
  local name="$1"
  local dest="${BIN_DIR}/${name}"
  local tmp_bin
  local tmp_sum
  tmp_bin="$(mktemp)"
  tmp_sum="$(mktemp)"
  curl -fsSL "${REPO_BASE}/${name}-linux-${ARCH_TAG}" -o "${tmp_bin}"
  curl -fsSL "${REPO_BASE}/${name}-linux-${ARCH_TAG}.sha256" -o "${tmp_sum}"
  local expected
  expected="$(awk '{print $1}' "${tmp_sum}")"
  local actual
  actual="$(sha256sum "${tmp_bin}" | awk '{print $1}')"
  if [[ "${expected}" != "${actual}" ]]; then
    rm -f "${tmp_bin}" "${tmp_sum}"
    echo "Error: SHA256 mismatch for ${name}" >&2
    exit 1
  fi
  install -m 0755 "${tmp_bin}" "${dest}"
  rm -f "${tmp_bin}" "${tmp_sum}"
}

if [[ "${DP_SKIP_DOWNLOAD:-0}" != "1" ]]; then
  download_verified "panel"
  download_verified "panelctl"
fi

# Detect public IP from at least two sources (INS-04)
IP1="$(curl -4 -fsS --max-time 5 https://api.ipify.org || true)"
IP2="$(curl -4 -fsS --max-time 5 https://ifconfig.me/ip || true)"
DETECTED_IP="${IP1:-$IP2}"
if [[ -z "${DETECTED_IP}" ]]; then
  DETECTED_IP="127.0.0.1"
fi

read -r -p "IP سرور شما ${DETECTED_IP} است؟ (Enter برای تایید یا IP جدید را وارد کنید): " INPUT_IP
SERVER_IP="${INPUT_IP:-$DETECTED_IP}"

# Ask panel port, verify free, open in firewall (INS-05)
read -r -p "پورت پنل را وارد کنید [8443]: " INPUT_PORT
PANEL_PORT="${INPUT_PORT:-8443}"

if ss -tuln | grep -qE ":${PANEL_PORT}\b"; then
  echo "Error: port ${PANEL_PORT} is already in use." >&2
  exit 1
fi

if command -v ufw >/dev/null 2>&1 && ufw status | grep -q "Status: active"; then
  ufw allow "${PANEL_PORT}/tcp" >/dev/null || true
  ufw allow 80/tcp >/dev/null || true
elif command -v nft >/dev/null 2>&1; then
  nft add rule inet filter input tcp dport "${PANEL_PORT}" accept 2>/dev/null || true
fi

# Generate one-time setup token & 8-digit PIN (INS-06)
"${BIN_DIR}/panelctl" --data-dir "${DATA_DIR}" new-setup-link --ip "${SERVER_IP}" --port "${PANEL_PORT}"

# Install systemd unit (non-root panel user with CAP_NET_BIND_SERVICE for port 80 ACME & privileged ports)
cat >/etc/systemd/system/dynamicpanel.service <<EOF
[Unit]
Description=DynamicPanel Web & API Service
After=network-online.target
Wants=network-online.target

[Service]
User=${SERVICE_USER}
Group=${SERVICE_USER}
ExecStart=${BIN_DIR}/panel --data-dir ${DATA_DIR}
Restart=on-failure
RestartSec=3
AmbientCapabilities=CAP_NET_BIND_SERVICE
CapabilityBoundingSet=CAP_NET_BIND_SERVICE
NoNewPrivileges=true

[Install]
WantedBy=multi-user.target
EOF

chown -R "${SERVICE_USER}:${SERVICE_USER}" "${DATA_DIR}"
systemctl daemon-reload
systemctl enable --now dynamicpanel

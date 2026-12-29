#!/usr/bin/env bash
set -euo pipefail

# DynamicPanel One-Line Installer (INS-01..INS-06)
# Idempotent installer for Ubuntu 22.04+ and Debian 12+ (amd64/arm64)
# Usage:
#   bash <(curl -fsSL https://raw.githubusercontent.com/amir-hesam/DynamicPanel/main/deploy/install.sh)

DATA_DIR="/var/lib/dynamicpanel"
RUN_DIR="/run/dynamicpanel"
BIN_DIR="/usr/local/bin"
SERVICE_USER="dynamicpanel"
REPO_SLUG="${DP_REPO:-amir-hesam/DynamicPanel}"
REPO_BASE="${DP_RELEASE_BASE:-https://github.com/${REPO_SLUG}/releases/latest/download}"

if [[ "${EUID}" -ne 0 ]]; then
  echo "Error: install.sh must be run as root (use sudo -i or root)." >&2
  exit 1
fi

# OS & Arch check (INS-02: Ubuntu 22.04+ or Debian 12+)
if [[ ! -f /etc/os-release ]]; then
  echo "Error: cannot detect OS (/etc/os-release missing)." >&2
  exit 1
fi
source /etc/os-release
OS_MAJOR="${VERSION_ID%%.*}"
case "${ID:-}" in
  ubuntu)
    if [[ -z "${OS_MAJOR}" || "${OS_MAJOR}" -lt 22 ]]; then
      echo "Error: Ubuntu 22.04+ is required (found ${VERSION_ID:-unknown})." >&2
      exit 1
    fi
    ;;
  debian)
    if [[ -z "${OS_MAJOR}" || "${OS_MAJOR}" -lt 12 ]]; then
      echo "Error: Debian 12+ is required (found ${VERSION_ID:-unknown})." >&2
      exit 1
    fi
    ;;
  *)
    echo "Error: unsupported OS ${ID:-unknown}. Supported: Ubuntu 22.04+, Debian 12+." >&2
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

# Install runtime dependencies idempotently
export DEBIAN_FRONTEND=noninteractive
export NEEDRESTART_MODE=a
echo "[1/4] Installing dependencies..."
apt-get update -qq
apt-get install -y -qq curl ca-certificates tar iproute2 nftables wireguard-tools python3 >/dev/null

# Create non-root service user idempotently
if ! id -u "${SERVICE_USER}" >/dev/null 2>&1; then
  useradd --system --no-create-home --shell /usr/sbin/nologin "${SERVICE_USER}"
fi

mkdir -p "${DATA_DIR}" "${DATA_DIR}/cores" "${RUN_DIR}"
chown -R "${SERVICE_USER}:${SERVICE_USER}" "${DATA_DIR}"
chown root:"${SERVICE_USER}" "${RUN_DIR}"
chmod 750 "${DATA_DIR}" "${RUN_DIR}"

# Download binaries with SHA256 verification (INS-03)
# Supports private repositories when DP_GH_TOKEN is set.
download_verified() {
  local name="$1"
  local asset_name="${name}-linux-${ARCH_TAG}"
  local dest="${BIN_DIR}/${name}"
  local tmp_bin
  local tmp_sum
  tmp_bin="$(mktemp)"
  tmp_sum="$(mktemp)"

  if [[ -n "${DP_GH_TOKEN:-}" ]]; then
    echo "Downloading ${asset_name} (authenticated)..."
    local rel_json urls
    rel_json="$(curl -fsSL -H "Authorization: Bearer ${DP_GH_TOKEN}" -H "Accept: application/vnd.github+json" "https://api.github.com/repos/${REPO_SLUG}/releases/latest")"
    urls="$(python3 -c "
import json, sys
d = json.load(sys.stdin)
assets = {a['name']: a['url'] for a in d.get('assets', [])}
print(assets.get('${asset_name}', ''))
print(assets.get('${asset_name}.sha256', ''))
" <<< "${rel_json}")"
    local bin_url sum_url
    bin_url="$(echo "${urls}" | sed -n '1p')"
    sum_url="$(echo "${urls}" | sed -n '2p')"
    if [[ -z "${bin_url}" || -z "${sum_url}" ]]; then
      rm -f "${tmp_bin}" "${tmp_sum}"
      echo "Error: asset ${asset_name} not found in latest release of ${REPO_SLUG}." >&2
      exit 1
    fi
    curl -fsSL -H "Authorization: Bearer ${DP_GH_TOKEN}" -H "Accept: application/octet-stream" "${bin_url}" -o "${tmp_bin}"
    curl -fsSL -H "Authorization: Bearer ${DP_GH_TOKEN}" -H "Accept: application/octet-stream" "${sum_url}" -o "${tmp_sum}"
  else
    if ! curl -fsSL "${REPO_BASE}/${asset_name}" -o "${tmp_bin}"; then
      rm -f "${tmp_bin}" "${tmp_sum}"
      echo "Error: failed to download ${asset_name} from ${REPO_BASE}." >&2
      echo "If the repo is private, export DP_GH_TOKEN=<PAT> before running install.sh." >&2
      exit 1
    fi
    curl -fsSL "${REPO_BASE}/${asset_name}.sha256" -o "${tmp_sum}"
  fi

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
  for bin in panel panelctl node-agent ton-watcher sudoku-node; do
    download_verified "${bin}"
  done

  # Install 'dy' interactive CLI manager
  tmp_dy="$(mktemp)"
  if [[ -n "${DP_GH_TOKEN:-}" ]]; then
    umask 077
    printf 'export DP_GH_TOKEN=%q\n' "${DP_GH_TOKEN}" > /root/.dynamicpanel_env
    chmod 600 /root/.dynamicpanel_env
    curl -fsSL -H "Authorization: Bearer ${DP_GH_TOKEN}" "https://raw.githubusercontent.com/${REPO_SLUG}/main/deploy/dy" -o "${tmp_dy}" || true
  else
    curl -fsSL "https://raw.githubusercontent.com/${REPO_SLUG}/main/deploy/dy" -o "${tmp_dy}" || true
  fi
  if [[ -s "${tmp_dy}" ]]; then
    install -m 0755 "${tmp_dy}" "${BIN_DIR}/dy"
  fi
  rm -f "${tmp_dy}"
fi

# Helper for reading from /dev/tty even when piped
prompt_tty() {
  local prompt_msg="$1"
  local var_name="$2"
  if [[ -t 0 ]]; then
    read -r -p "${prompt_msg}" "${var_name}"
  elif [[ -r /dev/tty ]]; then
    read -r -p "${prompt_msg}" "${var_name}" </dev/tty
  else
    printf -v "${var_name}" "%s" ""
  fi
}

# Detect public IP from at least two sources (INS-04)
IP1="$(curl -4 -fsS --max-time 5 https://api.ipify.org || true)"
IP2="$(curl -4 -fsS --max-time 5 https://ifconfig.me/ip || true)"
DETECTED_IP="${IP1:-$IP2}"
if [[ -z "${DETECTED_IP}" ]]; then
  DETECTED_IP="127.0.0.1"
fi

prompt_tty "Is your server IP ${DETECTED_IP}? (Press Enter to confirm or enter new IP): " INPUT_IP
SERVER_IP="${INPUT_IP:-$DETECTED_IP}"

# Ask panel port, verify free, open in firewall (INS-05)
prompt_tty "Enter panel port [8443]: " INPUT_PORT
PANEL_PORT="${INPUT_PORT:-8443}"

if ss -tuln | grep -qE ":${PANEL_PORT}\b"; then
  if ! systemctl is-active --quiet dynamicpanel 2>/dev/null; then
    echo "Error: port ${PANEL_PORT} is already in use." >&2
    exit 1
  fi
fi

if command -v ufw >/dev/null 2>&1 && ufw status | grep -q "Status: active"; then
  ufw allow "${PANEL_PORT}/tcp" >/dev/null || true
  ufw allow 80/tcp >/dev/null || true
elif command -v nft >/dev/null 2>&1; then
  nft add rule inet filter input tcp dport "${PANEL_PORT}" accept 2>/dev/null || true
fi

# Stop panel if upgrading, generate one-time setup token & 8-digit PIN if not yet configured (INS-06)
systemctl stop dynamicpanel 2>/dev/null || true
if [[ ! -f "${DATA_DIR}/panel.json" ]] || ! grep -q '"setup_completed": true' "${DATA_DIR}/panel.json"; then
  "${BIN_DIR}/panelctl" --data-dir "${DATA_DIR}" new-setup-link --ip "${SERVER_IP}" --port "${PANEL_PORT}"
else
  echo "Existing completed installation detected; preserving configuration."
fi

# Install systemd units
cat >/etc/systemd/system/dynamicpanel-sudoku-node.service <<EOF
[Unit]
Description=DynamicPanel Sudoku v1/v2 Core Service
After=network-online.target
Wants=network-online.target

[Service]
ExecStart=${BIN_DIR}/sudoku-node -control 127.0.0.1:19090
Restart=on-failure
RestartSec=3

[Install]
WantedBy=multi-user.target
EOF

cat >/etc/systemd/system/dynamicpanel-node-agent.service <<EOF
[Unit]
Description=DynamicPanel Privileged Node Agent
After=network-online.target dynamicpanel-sudoku-node.service
Wants=network-online.target

[Service]
RuntimeDirectory=dynamicpanel
RuntimeDirectoryMode=0750
ExecStart=${BIN_DIR}/node-agent --socket ${RUN_DIR}/node-agent.sock --cores-dir ${DATA_DIR}/cores
ExecStartPost=/bin/chown root:${SERVICE_USER} ${RUN_DIR}
Restart=on-failure
RestartSec=3

[Install]
WantedBy=multi-user.target
EOF

cat >/etc/systemd/system/dynamicpanel.service <<EOF
[Unit]
Description=DynamicPanel Web & API Service
After=network-online.target dynamicpanel-node-agent.service
Wants=network-online.target

[Service]
User=${SERVICE_USER}
Group=${SERVICE_USER}
ExecStart=${BIN_DIR}/panel --data-dir ${DATA_DIR} --agent-socket ${RUN_DIR}/node-agent.sock
Restart=on-failure
RestartSec=3
AmbientCapabilities=CAP_NET_BIND_SERVICE
CapabilityBoundingSet=CAP_NET_BIND_SERVICE
NoNewPrivileges=true

[Install]
WantedBy=multi-user.target
EOF

cat >/etc/systemd/system/dynamicpanel-ton-watcher.service <<EOF
[Unit]
Description=DynamicPanel TON Auto-Verification Watcher
After=network-online.target dynamicpanel.service
Wants=network-online.target

[Service]
User=${SERVICE_USER}
Group=${SERVICE_USER}
ExecStart=${BIN_DIR}/ton-watcher --data-dir ${DATA_DIR}
Restart=on-failure
RestartSec=5
NoNewPrivileges=true

[Install]
WantedBy=multi-user.target
EOF

chown -R "${SERVICE_USER}:${SERVICE_USER}" "${DATA_DIR}"
systemctl daemon-reload
systemctl enable --now dynamicpanel-sudoku-node
systemctl enable --now dynamicpanel-node-agent
systemctl enable --now dynamicpanel
systemctl enable --now dynamicpanel-ton-watcher

echo "DynamicPanel services are running. Check status with: panelctl status"
echo "Run 'dy' anytime to open the management & update menu."

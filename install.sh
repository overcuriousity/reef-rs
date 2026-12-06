#!/bin/sh
# Installs reef-rs on a Linux server, or updates it:
#
#   curl -fsSL https://raw.githubusercontent.com/overcuriousity/reef-rs/master/install.sh | sudo sh
#
# It downloads the latest release's binary and checks its SHA-256, installs it as
# /usr/local/bin/reef, makes the account `reef`, the data directory /var/lib/reef and an
# access key in /etc/reef/key (shown once), and writes and starts the systemd service
# `reef`, which listens on 127.0.0.1:8080. A web server in front (nginx, with TLS) is the
# operator's: see docs/deploy.md, "TLS in front: nginx".
#
# Run again, it replaces the binary and restarts the service. It never touches the key or
# the data. Before it replaces a binary it asks the new one whether it can read the data
# directory; if not, it changes nothing and names the steps.
#
# For tests: REEF_PREFIX (a root to install into instead of /), REEF_NO_SYSTEMD=1 (make no
# account and start no service), REEF_BINARY (a binary to install instead of downloading),
# REEF_UNAME_S and REEF_UNAME_M (what `uname` is taken to say).
set -eu

REPO="https://github.com/overcuriousity/reef-rs"
ASSET="reef-x86_64-linux"
PREFIX="${REEF_PREFIX:-}"
BIN="$PREFIX/usr/local/bin/reef"
DATA="$PREFIX/var/lib/reef"
KEY="$PREFIX/etc/reef/key"
UNIT="$PREFIX/etc/systemd/system/reef.service"

fail() {
    echo "install.sh: $1" >&2
    exit 1
}

os="${REEF_UNAME_S:-$(uname -s)}"
arch="${REEF_UNAME_M:-$(uname -m)}"
[ "$os" = "Linux" ] || fail "this installs on Linux only (this is $os)"
[ "$arch" = "x86_64" ] || fail "releases are built for x86_64 only (this is $arch); build from source: docs/deploy.md"
if [ -z "${REEF_NO_SYSTEMD:-}" ]; then
    [ "$(id -u)" = "0" ] || fail "run it as root (pipe it into 'sudo sh')"
    command -v systemctl >/dev/null 2>&1 || fail "systemd is needed (no systemctl found)"
fi

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
if [ -n "${REEF_BINARY:-}" ]; then
    cp "$REEF_BINARY" "$tmp/reef"
else
    command -v curl >/dev/null 2>&1 || fail "curl is needed"
    command -v sha256sum >/dev/null 2>&1 || fail "sha256sum is needed"
    echo "downloading the latest release..."
    curl -fsSL -o "$tmp/$ASSET" "$REPO/releases/latest/download/$ASSET" || fail "the release could not be downloaded from $REPO/releases"
    curl -fsSL -o "$tmp/$ASSET.sha256" "$REPO/releases/latest/download/$ASSET.sha256" || fail "the release's checksum could not be downloaded"
    (cd "$tmp" && sha256sum -c "$ASSET.sha256" >/dev/null) || fail "the download does not match its checksum; nothing was installed"
    mv "$tmp/$ASSET" "$tmp/reef"
fi
chmod 755 "$tmp/reef"

# A new version must be able to read the tank that is there.
if [ -d "$DATA" ] && ! "$tmp/reef" check-data "$DATA" >"$tmp/check.out" 2>&1; then
    cat "$tmp/check.out" >&2
    fail "the new version cannot read the data in $DATA; nothing was changed. See docs/deploy.md, \"Moving to a new build\"."
fi

if [ -z "${REEF_NO_SYSTEMD:-}" ]; then
    id reef >/dev/null 2>&1 || useradd --system --home-dir /var/lib/reef --shell /usr/sbin/nologin reef
    install -d -m 750 -o reef -g reef "$DATA"
    install -d -m 755 -o root -g root "$PREFIX/etc/reef"
else
    mkdir -p "$DATA" "$PREFIX/etc/reef" "$PREFIX/usr/local/bin" "$PREFIX/etc/systemd/system"
fi

if [ ! -s "$KEY" ]; then
    (umask 077 && LC_ALL=C tr -dc 'A-Za-z0-9' </dev/urandom | head -c 32 >"$KEY")
    if [ -z "${REEF_NO_SYSTEMD:-}" ]; then
        chown root:reef "$KEY"
        chmod 640 "$KEY"
    fi
    echo "the access key for the controls (it is in $KEY, and is shown this once):"
    echo "    $(cat "$KEY")"
fi

mkdir -p "$(dirname "$BIN")"
# beside the old one first, then in its place in one move
cp "$tmp/reef" "$BIN.new"
chmod 755 "$BIN.new"
mv "$BIN.new" "$BIN"

cat >"$UNIT" <<'UNIT'
[Unit]
Description=Reef tank simulation
After=network.target

[Service]
User=reef
Group=reef
ExecStart=/usr/local/bin/reef serve --data /var/lib/reef --key-file /etc/reef/key --listen 127.0.0.1:8080 --behind-proxy
Restart=on-failure
RestartSec=5
KillSignal=SIGTERM
TimeoutStopSec=120
LimitNOFILE=4096
NoNewPrivileges=yes
ProtectSystem=strict
ReadWritePaths=/var/lib/reef
ProtectHome=yes
PrivateTmp=yes
ProtectKernelTunables=yes
RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX
UMask=0077
CapabilityBoundingSet=

[Install]
WantedBy=multi-user.target
UNIT

if [ -z "${REEF_NO_SYSTEMD:-}" ]; then
    systemctl daemon-reload
    systemctl enable -q reef
    systemctl restart reef
    echo "reef is running on http://127.0.0.1:8080 (service: reef)."
    echo "Put a web server with TLS in front of it: docs/deploy.md, \"TLS in front: nginx\"."
else
    echo "installed into $PREFIX (no account made, no service started)"
fi

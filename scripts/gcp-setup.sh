#!/usr/bin/env bash
# One-command Google Cloud Always Free (e2-micro) setup for Soulshale Inclusive.
# Run in Google Cloud Shell (https://shell.cloud.google.com/) or any machine with gcloud signed in.
#
# Optional overrides:
#   NAME=soulshale-mc ZONE=us-west1-b MOTD="Minecraft Server" REPO=xrettle/soulshale ./scripts/gcp-setup.sh

set -euo pipefail

NAME="${NAME:-soulshale-mc}"
ZONE="${ZONE:-us-west1-b}"
MOTD="${MOTD:-Minecraft Server}"
REPO="${REPO:-xrettle/soulshale}"
MAX_PLAYERS="${MAX_PLAYERS:-20}"

case "$ZONE" in
  us-west1-*|us-central1-*|us-east1-*) ;;
  *)
    echo "Warning: $ZONE is NOT in Google Cloud's Always Free regions (us-west1, us-central1, us-east1)." >&2
    ;;
esac

echo "==> Enabling Compute Engine API..."
gcloud services enable compute.googleapis.com

echo "==> Creating firewall rule 'soulshale-minecraft' (TCP 25565, UDP 19132)..."
if ! gcloud compute firewall-rules describe soulshale-minecraft >/dev/null 2>&1; then
  gcloud compute firewall-rules create soulshale-minecraft \
    --allow=tcp:25565,udp:19132 \
    --target-tags=soulshale-server \
    --description="Allow Minecraft Java (TCP 25565) and Bedrock (UDP 19132) traffic to Soulshale Inclusive"
else
  echo "    Firewall rule 'soulshale-minecraft' already exists."
fi

STARTUP_SCRIPT="$(mktemp)"
trap 'rm -f "$STARTUP_SCRIPT"' EXIT

cat > "$STARTUP_SCRIPT" <<EOF
#!/usr/bin/env bash
set -euo pipefail

if [ -f /opt/soulshale/soulshale ]; then
  systemctl start soulshale || true
  exit 0
fi

export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
apt-get install -y -qq curl python3 ca-certificates

mkdir -p /opt/soulshale
cd /opt/soulshale

echo "Downloading latest Soulshale Inclusive linux-x86_64 binary from ${REPO}..."
URL="\$(curl -fsSL -H 'Accept: application/vnd.github+json' \
  'https://api.github.com/repos/${REPO}/releases?per_page=10' \
  | python3 -c '
import json, sys
for r in json.load(sys.stdin):
    if r.get("draft"):
        continue
    for a in r.get("assets", []):
        name = a.get("name", "")
        if name.endswith("-linux-x86_64"):
            print(a["browser_download_url"])
            raise SystemExit(0)
')"

if [ -z "\$URL" ]; then
  echo "Failed to find linux-x86_64 release binary in ${REPO}" >&2
  exit 1
fi

curl -fsSL --retry 5 -o /opt/soulshale/soulshale "\$URL"
chmod +x /opt/soulshale/soulshale

cat > /opt/soulshale/eula.txt <<EULA
#Accepted for Soulshale Inclusive setup
eula=true
EULA

if [ ! -f /opt/soulshale/server.properties ]; then
  cat > /opt/soulshale/server.properties <<PROPS
motd=${MOTD}
online-mode=false
enforce-secure-profile=false
max-players=${MAX_PLAYERS}
server-port=25565
PROPS
fi

if [ ! -f /opt/soulshale/soulshale.toml ]; then
  cat > /opt/soulshale/soulshale.toml <<TOML
profile = "balanced"

[updates]
check = true
auto-update = true
TOML
fi

cat > /etc/systemd/system/soulshale.service <<SERVICE
[Unit]
Description=Soulshale Inclusive Minecraft Server
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
WorkingDirectory=/opt/soulshale
ExecStart=/opt/soulshale/soulshale
Restart=on-failure
RestartSec=5

[Install]
WantedBy=multi-user.target
SERVICE

systemctl daemon-reload
systemctl enable --now soulshale
EOF

echo "==> Creating Always Free e2-micro VM '$NAME' in '$ZONE' (pd-standard 30GB, STANDARD network tier)..."
if ! gcloud compute instances describe "$NAME" --zone="$ZONE" >/dev/null 2>&1; then
  gcloud compute instances create "$NAME" \
    --zone="$ZONE" \
    --machine-type=e2-micro \
    --boot-disk-size=30GB \
    --boot-disk-type=pd-standard \
    --image-family=debian-12 \
    --image-project=debian-cloud \
    --network-tier=STANDARD \
    --tags=soulshale-server \
    --metadata-from-file="startup-script=$STARTUP_SCRIPT"
else
  echo "    Instance '$NAME' already exists in $ZONE."
fi

IP="$(gcloud compute instances describe "$NAME" --zone="$ZONE" --format='get(networkInterfaces[0].accessConfigs[0].natIP)')"
echo ""
echo "================================================================"
echo " Soulshale Inclusive is installing on Google Cloud!"
echo " Server Address : ${IP}:25565"
echo " MOTD           : ${MOTD}"
echo " Mode           : Inclusive (online-mode=false)"
echo " Auto-Update    : Enabled (tracks ${REPO})"
echo ""
echo " First boot takes ~1-2 minutes to download Vanilla data."
echo " View live logs with:"
echo "   gcloud compute ssh ${NAME} --zone=${ZONE} --command='sudo journalctl -u soulshale -f'"
echo "================================================================"

// Client-side Google Cloud Compute Engine integration for Soulshale Inclusive 95.
// Uses Google Identity Services (OAuth 2.0 implicit token flow in browser memory only).
// No client secrets or service-account private keys are ever stored or requested.

const GIS_SRC = 'https://accounts.google.com/gsi/client';
const COMPUTE_SCOPE = 'https://www.googleapis.com/auth/compute';
const COMPUTE_BASE = 'https://compute.googleapis.com/compute/v1';

export const FREE_ZONES = [
  { id: 'us-west1-b', label: 'us-west1-b (Oregon — Always Free)' },
  { id: 'us-central1-a', label: 'us-central1-a (Iowa — Always Free)' },
  { id: 'us-east1-b', label: 'us-east1-b (South Carolina — Always Free)' },
];

export const DEFAULT_REPO = 'xrettle/soulshale';

let accessToken = null;
let tokenExpiresAt = 0;
let gisPromise = null;

function loadGis() {
  if (globalThis.google?.accounts?.oauth2) return Promise.resolve();
  if (gisPromise) return gisPromise;
  gisPromise = new Promise((resolve, reject) => {
    const script = document.createElement('script');
    script.src = GIS_SRC;
    script.async = true;
    script.defer = true;
    script.onload = () => resolve();
    script.onerror = () => {
      gisPromise = null;
      reject(new Error('Failed to load Google Identity Services (accounts.google.com/gsi/client).'));
    };
    document.head.append(script);
  });
  return gisPromise;
}

export function isSignedIn() {
  return Boolean(accessToken && Date.now() < tokenExpiresAt - 10_000);
}

export function signOut() {
  if (accessToken && globalThis.google?.accounts?.oauth2?.revoke) {
    try {
      globalThis.google.accounts.oauth2.revoke(accessToken, () => {});
    } catch {}
  }
  accessToken = null;
  tokenExpiresAt = 0;
}

export async function signIn(clientId) {
  const trimmed = String(clientId || '').trim();
  if (!trimmed || !trimmed.includes('.apps.googleusercontent.com')) {
    throw new Error('Enter a valid Web OAuth Client ID (ending in .apps.googleusercontent.com).');
  }
  await loadGis();
  return new Promise((resolve, reject) => {
    const tokenClient = globalThis.google.accounts.oauth2.initTokenClient({
      client_id: trimmed,
      scope: COMPUTE_SCOPE,
      callback: (resp) => {
        if (resp.error) {
          reject(new Error(resp.error_description || resp.error));
          return;
        }
        accessToken = resp.access_token;
        tokenExpiresAt = Date.now() + Number(resp.expires_in || 3600) * 1000;
        resolve(resp);
      },
      error_callback: (err) => {
        reject(new Error(err?.message || 'Google sign-in popup was closed or blocked.'));
      },
    });
    tokenClient.requestAccessToken({ prompt: isSignedIn() ? '' : 'consent' });
  });
}

async function api(path, options = {}) {
  if (!isSignedIn()) {
    throw new Error('Sign in with Google first.');
  }
  const resp = await fetch(`${COMPUTE_BASE}${path}`, {
    ...options,
    headers: {
      Authorization: `Bearer ${accessToken}`,
      'Content-Type': 'application/json',
      ...(options.headers || {}),
    },
  });
  if (resp.status === 204) return null;
  const text = await resp.text();
  let json = null;
  try {
    json = text ? JSON.parse(text) : null;
  } catch {}
  if (!resp.ok) {
    const msg = json?.error?.message || text || `HTTP ${resp.status}`;
    throw new Error(msg);
  }
  return json;
}

function assertProjectId(projectId) {
  const p = String(projectId || '').trim();
  if (!/^[a-z][a-z0-9-]{4,29}$/.test(p)) {
    throw new Error('Enter a valid Google Cloud Project ID (lowercase letters, digits, hyphens).');
  }
  return p;
}

function sanitizeVmName(name) {
  const cleaned = String(name || 'soulshale-mc')
    .toLowerCase()
    .replace(/[^a-z0-9-]/g, '-')
    .replace(/^-+|-+$/g, '')
    .slice(0, 48);
  if (!cleaned || !/^[a-z]/.test(cleaned)) {
    throw new Error('Server VM name must start with a letter and use lowercase letters, numbers, or hyphens.');
  }
  return cleaned;
}

function escapeSingleQuotes(str) {
  return String(str || '').replace(/\r?\n/g, ' ').slice(0, 160);
}

export function buildStartupScript({ motd = 'Minecraft Server', maxPlayers = 20, onlineMode = false, repo = DEFAULT_REPO } = {}) {
  const safeMotd = escapeSingleQuotes(motd);
  const safeMax = Math.max(1, Math.min(500, Number(maxPlayers) || 20));
  const safeOnline = onlineMode ? 'true' : 'false';
  const safeRepo = /^[a-zA-Z0-9_.-]+\/[a-zA-Z0-9_.-]+$/.test(repo) ? repo : DEFAULT_REPO;
  return `#!/usr/bin/env bash
set -euo pipefail
if [ -f /opt/soulshale/soulshale ]; then
  systemctl start soulshale || true
  exit 0
fi
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
apt-get install -y -qq curl python3 ca-certificates
mkdir -p /opt/soulshale
URL="$(curl -fsSL -H 'Accept: application/vnd.github+json' \
  'https://api.github.com/repos/${safeRepo}/releases?per_page=10' \
  | python3 -c '
import json, sys
for r in json.load(sys.stdin):
    if r.get("draft"):
        continue
    for a in r.get("assets", []):
        if a.get("name", "").endswith("-linux-x86_64"):
            print(a["browser_download_url"])
            raise SystemExit(0)
')"
curl -fsSL --retry 5 -o /opt/soulshale/soulshale "$URL"
chmod +x /opt/soulshale/soulshale
printf 'eula=true\\n' > /opt/soulshale/eula.txt
if [ ! -f /opt/soulshale/server.properties ]; then
  cat > /opt/soulshale/server.properties <<'PROPS'
motd=${safeMotd}
online-mode=${safeOnline}
enforce-secure-profile=false
max-players=${safeMax}
server-port=25565
PROPS
fi
if [ ! -f /opt/soulshale/soulshale.toml ]; then
  cat > /opt/soulshale/soulshale.toml <<'TOML'
profile = "balanced"

[updates]
check = true
auto-update = true
TOML
fi
cat > /etc/systemd/system/soulshale.service <<'SERVICE'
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
`;
}

export async function listInstances(projectId, zone) {
  const project = assertProjectId(projectId);
  const res = await api(`/projects/${encodeURIComponent(project)}/zones/${encodeURIComponent(zone)}/instances`);
  return (res?.items || []).map((vm) => {
    const natIP = vm.networkInterfaces?.[0]?.accessConfigs?.[0]?.natIP || '';
    const machine = (vm.machineType || '').split('/').pop() || '';
    return {
      name: vm.name,
      status: vm.status || 'UNKNOWN',
      machine,
      zone,
      ip: natIP,
      address: natIP ? `${natIP}:25565` : '',
    };
  });
}

export async function ensureFirewallRule(projectId) {
  const project = assertProjectId(projectId);
  try {
    await api(`/projects/${encodeURIComponent(project)}/global/firewalls/soulshale-minecraft`);
    return { created: false };
  } catch (err) {
    if (!/not found/i.test(err.message) && !/404/.test(err.message)) {
      throw err;
    }
  }
  await api(`/projects/${encodeURIComponent(project)}/global/firewalls`, {
    method: 'POST',
    body: JSON.stringify({
      name: 'soulshale-minecraft',
      description: 'Allow Minecraft Java (TCP 25565) and Bedrock (UDP 19132) traffic to Soulshale Inclusive',
      direction: 'INGRESS',
      sourceRanges: ['0.0.0.0/0'],
      targetTags: ['soulshale-server'],
      allowed: [
        { IPProtocol: 'tcp', ports: ['25565'] },
        { IPProtocol: 'udp', ports: ['19132'] },
      ],
    }),
  });
  return { created: true };
}

export async function createFreeServer({ projectId, zone, name, motd, maxPlayers, onlineMode, repo = DEFAULT_REPO }) {
  const project = assertProjectId(projectId);
  const vmName = sanitizeVmName(name);
  await ensureFirewallRule(project);
  const startupScript = buildStartupScript({ motd, maxPlayers, onlineMode, repo });
  return api(`/projects/${encodeURIComponent(project)}/zones/${encodeURIComponent(zone)}/instances`, {
    method: 'POST',
    body: JSON.stringify({
      name: vmName,
      machineType: `zones/${zone}/machineTypes/e2-micro`,
      tags: { items: ['soulshale-server'] },
      disks: [
        {
          boot: true,
          autoDelete: true,
          initializeParams: {
            sourceImage: 'projects/debian-cloud/global/images/family/debian-12',
            diskSizeGb: '30',
            diskType: `zones/${zone}/diskTypes/pd-standard`,
          },
        },
      ],
      networkInterfaces: [
        {
          network: 'global/networks/default',
          accessConfigs: [
            {
              name: 'External NAT',
              type: 'ONE_TO_ONE_NAT',
              networkTier: 'STANDARD',
            },
          ],
        },
      ],
      metadata: {
        items: [{ key: 'startup-script', value: startupScript }],
      },
    }),
  });
}

export async function startInstance(projectId, zone, name) {
  const project = assertProjectId(projectId);
  return api(`/projects/${encodeURIComponent(project)}/zones/${encodeURIComponent(zone)}/instances/${encodeURIComponent(name)}/start`, {
    method: 'POST',
  });
}

export async function stopInstance(projectId, zone, name) {
  const project = assertProjectId(projectId);
  return api(`/projects/${encodeURIComponent(project)}/zones/${encodeURIComponent(zone)}/instances/${encodeURIComponent(name)}/stop`, {
    method: 'POST',
  });
}

export async function deleteInstance(projectId, zone, name) {
  const project = assertProjectId(projectId);
  return api(`/projects/${encodeURIComponent(project)}/zones/${encodeURIComponent(zone)}/instances/${encodeURIComponent(name)}`, {
    method: 'DELETE',
  });
}

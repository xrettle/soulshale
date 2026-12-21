// Soulshale Inclusive 95 — Browser Server Host UI
// Authentic Windows 95 / React95 shell driving Soulshale's runtime.js API directly.

import * as rt from './runtime.js';
import * as gcp from './gcp.js';

const $ = (id) => document.getElementById(id);
const PREFS_KEY = 'soulshale_inclusive_prefs_v1';
const META_CACHE_KEY = 'soulshale_inclusive_meta_v1';
const GCP_PREFS_KEY = 'soulshale_inclusive_gcp_v1';
const SPLASH_LINES = [
  'Offline & online together!',
  'No account required!',
  'Always in sync!',
  'Minecraft Server!',
  'Runs right in your tab!',
  'Java, Horizon & Bedrock!',
];

const VIEW_TITLES = {
  title: 'Soulshale Inclusive 95 - Welcome',
  servers: 'Soulshale Inclusive 95 - Select Server',
  console: 'Soulshale Inclusive 95 - MS-DOS Console',
  options: 'Soulshale Inclusive 95 - Options',
  free: 'Soulshale Inclusive 95 - Free Hosts (No Card)',
  cloud: 'Soulshale Inclusive 95 - Google Cloud',
};

const FREE_HOSTS = [
  {
    id: 'tickhosting',
    name: 'TickHosting',
    tier: '4-8 GB RAM',
    upload: 'Custom .jar + SFTP',
    rule: 'Manual timer renewal',
    card: 'None',
    url: 'https://tickhosting.com/',
    note: 'Email signup only. Upload server.jar + server.properties via SFTP/File Manager, then set the startup jar in Startup settings.',
  },
  {
    id: 'falixnodes',
    name: 'FalixNodes',
    tier: '~3 GB RAM',
    upload: 'Panel / SFTP',
    rule: 'Auto-sleep & wake-on-join',
    card: 'None',
    url: 'https://falixnodes.net/',
    note: 'Sleeps ~10 min after last player leaves; wakes on join. Keep local world backups if inactive over 30 days.',
  },
  {
    id: 'minefort',
    name: 'Minefort',
    tier: '1 GB RAM',
    upload: 'SFTP',
    rule: 'Auto-sleep & wake-on-join',
    card: 'None',
    url: 'https://minefort.com/',
    note: '1 GB is tight for Java Minecraft, but comfortable for Soulshale. Supports SFTP upload and wake-on-join.',
  },
  {
    id: 'playit',
    name: 'Local PC + playit.gg',
    tier: 'Your CPU/RAM',
    upload: 'Native binary (no jar)',
    rule: 'Zero renewal (PC on)',
    card: 'None',
    url: 'https://playit.gg/',
    note: 'Download the native binary from Releases and pair with free playit.gg for a persistent *.joinmc.link address (zero noexec risk).',
  },
];

const state = {
  view: 'title',
  returnView: 'servers',
  servers: [],
  selectedId: null,
  session: null,
  support: null,
  onlineMode: false,
  allowCheats: true,
  whitelist: false,
  worldExists: false,
  prefs: loadJson(PREFS_KEY, { memoryMiB: 1024, relayGateway: '' }),
  metaCache: loadJson(META_CACHE_KEY, {}),
  gcpPrefs: loadJson(GCP_PREFS_KEY, { projectId: '', clientId: '', zone: 'us-west1-b' }),
  gcpVms: [],
  gcpSelectedVm: null,
  freeSelectedId: 'tickhosting',
  fallbackList: [],
};

function loadJson(key, fallback) {
  try {
    const raw = localStorage.getItem(key);
    return raw ? { ...fallback, ...JSON.parse(raw) } : { ...fallback };
  } catch {
    return { ...fallback };
  }
}

function saveJson(key, value) {
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {}
}

function setStatusbar(text) {
  const el = $('statusbar-left');
  if (el) el.textContent = text;
}

function closeStartMenu() {
  const menu = $('start-menu');
  const btn = $('btn-start');
  if (menu) menu.hidden = true;
  if (btn) {
    btn.classList.remove('active');
    btn.setAttribute('aria-expanded', 'false');
  }
}

function showView(name) {
  if (name === 'options') {
    state.returnView = state.view === 'options' ? 'servers' : state.view;
  }
  state.view = name;
  document.body.dataset.view = name;
  const win = document.querySelector('.app-window');
  if (win) win.classList.remove('minimized');
  closeStartMenu();

  for (const id of ['title', 'servers', 'console', 'options', 'free', 'cloud']) {
    const el = $(`view-${id}`);
    if (el) el.hidden = id !== name;
  }
  for (const tab of document.querySelectorAll('.r95-tab')) {
    const active = tab.dataset.tab === name;
    tab.classList.toggle('active', active);
    tab.setAttribute('aria-selected', String(active));
    tab.tabIndex = active ? 0 : -1;
  }
  const titleText = VIEW_TITLES[name] || 'Soulshale Inclusive 95';
  $('app-window-title').textContent = titleText;
  $('task-window-label').textContent = titleText.replace('Soulshale Inclusive 95 - ', 'Soulshale: ');
  setStatusbar(`${titleText} · Ready`);

  if (name === 'servers') renderServerList();
  if (name === 'console') renderConsoleHeader();
  if (name === 'options') loadOptionsForm();
  if (name === 'free') renderFreeHosts();
  if (name === 'cloud') renderCloudView();
}

function setBanner(message) {
  const banner = $('browser-notice');
  if (!banner) return;
  if (!message) {
    banner.hidden = true;
    banner.textContent = '';
    return;
  }
  banner.hidden = false;
  banner.textContent = message;
}

function appendConsole(text) {
  const out = $('console-output');
  const nearBottom = out.scrollTop + out.clientHeight >= out.scrollHeight - 12;
  const frag = document.createDocumentFragment();
  const parts = String(text).split(/(§[0-9a-fklmnor])/gi);
  let colorClass = '';
  let bold = false;
  let underline = false;
  let italic = false;
  for (const part of parts) {
    if (!part) continue;
    if (part.length === 2 && part[0] === '§') {
      const code = part[1].toLowerCase();
      if (code === 'r') {
        colorClass = '';
        bold = underline = italic = false;
      } else if (code === 'l') {
        bold = true;
      } else if (code === 'n') {
        underline = true;
      } else if (code === 'o') {
        italic = true;
      } else if (/^[0-9a-f]$/.test(code)) {
        colorClass = `mc-c-${code}`;
      }
      continue;
    }
    const classes = [colorClass, bold ? 'mc-c-l' : '', underline ? 'mc-c-n' : '', italic ? 'mc-c-o' : '']
      .filter(Boolean)
      .join(' ');
    if (classes) {
      const span = document.createElement('span');
      span.className = classes;
      span.textContent = part;
      frag.append(span);
    } else {
      frag.append(part);
    }
  }
  out.append(frag);
  if (out.textContent.length > 400000) {
    out.textContent = out.textContent.slice(-300000);
  }
  if (nearBottom) out.scrollTop = out.scrollHeight;
}

function cachedMeta(id) {
  return state.metaCache[id] || { motd: 'Minecraft Server', onlineMode: false, allowCheats: true };
}

function updateCachedMeta(id, patch) {
  state.metaCache[id] = { ...cachedMeta(id), ...patch };
  saveJson(META_CACHE_KEY, state.metaCache);
}

function selectedServer() {
  return state.servers.find((s) => s.id === state.selectedId) || null;
}

function applyRelayPref() {
  const raw = (state.prefs.relayGateway || '').trim();
  if (!raw) return;
  try {
    rt.configureRelay({ gateway: raw });
  } catch (err) {
    appendConsole(`[relay] ${err.message}\n`);
  }
}

function setMemoryBar(usedMiB, limitMiB) {
  const pct = limitMiB > 0 ? Math.max(0, Math.min(100, Math.round((usedMiB / limitMiB) * 100))) : 0;
  const bar = $('memory-progress');
  const base = $('memory-progress-base');
  const clip = $('memory-progress-clip');
  const fill = $('memory-progress-fill');
  if (!bar || !base || !clip || !fill) return;
  bar.setAttribute('aria-valuenow', String(pct));
  const label = `${pct}%`;
  base.textContent = label;
  fill.textContent = label;
  clip.style.width = `${pct}%`;
  fill.style.width = `${bar.clientWidth || 160}px`;
}

async function refreshServers() {
  if (state.support?.ok) {
    try {
      state.servers = await rt.servers.list();
    } catch (err) {
      setBanner(`Storage error: ${err.message}`);
      state.servers = [];
    }
  } else {
    state.servers = state.fallbackList;
  }
  if (!state.selectedId || !state.servers.some((s) => s.id === state.selectedId)) {
    state.selectedId = state.servers[0]?.id || null;
  }
  renderServerList();
  renderConsoleHeader();
  updateControls();
}

function renderServerList() {
  const listEl = $('server-list');
  listEl.replaceChildren();
  $('servers-summary').textContent = `${state.servers.length} server${state.servers.length === 1 ? '' : 's'}`;

  if (state.servers.length === 0) {
    const tr = document.createElement('tr');
    const td = document.createElement('td');
    td.colSpan = 4;
    td.className = 'picker-empty-cell';
    td.textContent = 'No servers yet. Click "New Server..." to create one.';
    tr.append(td);
    listEl.append(tr);
    updateControls();
    return;
  }

  for (const srv of state.servers) {
    const meta = cachedMeta(srv.id);
    const tr = document.createElement('tr');
    tr.tabIndex = 0;
    tr.setAttribute('role', 'option');
    tr.setAttribute('aria-selected', String(srv.id === state.selectedId));
    if (srv.id === state.selectedId) tr.classList.add('selected');

    const nameTd = document.createElement('td');
    nameTd.textContent = srv.name || 'My Server';

    const motdTd = document.createElement('td');
    motdTd.textContent = meta.motd || 'Minecraft Server';

    const modeTd = document.createElement('td');
    modeTd.textContent = meta.onlineMode ? 'Online Auth' : 'Inclusive';

    const statusTd = document.createElement('td');
    statusTd.textContent = srv.running || (state.session && state.selectedId === srv.id) ? 'Running' : 'Stopped';

    tr.append(nameTd, motdTd, modeTd, statusTd);
    const selectRow = () => {
      state.selectedId = srv.id;
      renderServerList();
      renderConsoleHeader();
      updateControls();
    };
    tr.addEventListener('click', selectRow);
    tr.addEventListener('keydown', (event) => {
      if (event.key === 'Enter' || event.key === ' ') {
        event.preventDefault();
        selectRow();
      }
    });
    tr.addEventListener('dblclick', () => {
      selectRow();
      showView('console');
    });
    listEl.append(tr);
  }
  updateControls();
}

function renderConsoleHeader() {
  const srv = selectedServer();
  if (!srv) {
    $('console-server-name').textContent = 'No server selected';
    $('console-server-motd').textContent = 'Create or select a server first.';
    $('console-status').textContent = 'IDLE';
    $('console-status').dataset.state = '';
    $('metric-mode').textContent = 'OFFLINE';
    return;
  }
  const meta = cachedMeta(srv.id);
  $('console-server-name').textContent = srv.name || 'My Server';
  $('console-server-motd').textContent = meta.motd || 'Minecraft Server';
  $('metric-mode').textContent = meta.onlineMode ? 'ONLINE' : 'INCLUSIVE';
  const statusEl = $('console-status');
  if (state.session) {
    statusEl.textContent = 'RUNNING';
    statusEl.dataset.state = 'running';
  } else {
    statusEl.textContent = 'STOPPED';
    statusEl.dataset.state = meta.onlineMode ? 'online' : 'offline';
  }
}

function updateControls() {
  const has = Boolean(selectedServer());
  const running = state.session !== null;
  const eulaOk = $('eula').checked;
  const canRun = Boolean(state.support?.ok);

  $('btn-srv-start').disabled = !has || running;
  $('btn-srv-settings').disabled = !has || running;
  $('btn-srv-rename').disabled = !has || running;
  $('btn-srv-console').disabled = !has;
  $('btn-srv-delete').disabled = !has || running;

  $('btn-console-start').disabled = !has || running || !eulaOk || !canRun;
  $('btn-console-stop').disabled = !running;
  $('command-input').disabled = !running;
  $('btn-command-send').disabled = !running;
  $('btn-console-options').disabled = running;
  $('btn-export-world').disabled = !has || !canRun;
  $('btn-export-server').disabled = !has || !canRun;
  $('btn-sync-folder').disabled = !has || !canRun;
  $('btn-detach-folder').disabled = !has || running || !canRun;
  $('btn-attach-folder').disabled = !has || running || !canRun;
}

async function createServer() {
  const name = prompt('Server name:', 'My Server')?.trim();
  if (!name) return;
  if (state.support?.ok) {
    await rt.storage.persist().catch(() => {});
    const created = await rt.servers.create({ name });
    updateCachedMeta(created.id, { motd: 'Minecraft Server', onlineMode: false });
    state.selectedId = created.id;
  } else {
    const id = `local-${Date.now().toString(36)}`;
    state.fallbackList.push({ id, name, running: false });
    updateCachedMeta(id, { motd: 'Minecraft Server', onlineMode: false });
    state.selectedId = id;
  }
  await refreshServers();
}

async function renameServer() {
  const srv = selectedServer();
  if (!srv) return;
  const name = prompt('New server name:', srv.name)?.trim();
  if (!name) return;
  if (state.support?.ok) {
    await rt.servers.rename(srv.id, name);
  } else {
    srv.name = name;
  }
  await refreshServers();
}

async function deleteServer() {
  const srv = selectedServer();
  if (!srv) return;
  if (!confirm(`Delete "${srv.name}" and all of its files from this browser?`)) return;
  if (state.support?.ok) {
    await rt.servers.remove(srv.id);
  } else {
    state.fallbackList = state.fallbackList.filter((s) => s.id !== srv.id);
  }
  delete state.metaCache[srv.id];
  saveJson(META_CACHE_KEY, state.metaCache);
  state.selectedId = null;
  await refreshServers();
}

function updateToggleButton(id, active, onLabel, offLabel, inclusiveOff = false) {
  const btn = $(id);
  btn.setAttribute('aria-pressed', String(active));
  btn.dataset.inclusive = String(inclusiveOff && !active);
  btn.dataset.active = String(!inclusiveOff && active);
  btn.textContent = active ? onLabel : offLabel;
}

async function loadOptionsForm() {
  const srv = selectedServer();
  const meta = srv ? cachedMeta(srv.id) : { motd: 'Minecraft Server', onlineMode: false, allowCheats: true };
  $('options-status').textContent = '';
  $('opt-name').value = srv?.name || 'My Server';
  $('opt-motd').value = meta.motd || 'Minecraft Server';
  $('opt-gamemode').value = 'survival';
  $('opt-difficulty').value = 'easy';
  $('opt-memory').value = String(state.prefs.memoryMiB || 1024);
  $('opt-relay').value = state.prefs.relayGateway || '';
  state.onlineMode = Boolean(meta.onlineMode);
  state.allowCheats = meta.allowCheats !== false;
  state.whitelist = false;
  state.worldExists = false;

  updateToggleButton(
    'opt-online-mode',
    state.onlineMode,
    'Online Mode: ON (Microsoft Auth Only)',
    'Online Mode: OFF (Inclusive)',
    true,
  );
  updateToggleButton(
    'opt-allow-cheats',
    state.allowCheats,
    'Allow Cheats: ON (Level 2)',
    'Allow Cheats: OFF',
  );
  updateToggleButton('opt-whitelist', state.whitelist, 'Whitelist: ON', 'Whitelist: OFF');
  $('opt-seed').disabled = false;

  if (!srv || !state.support?.ok) return;
  try {
    $('options-status').textContent = 'Loading server settings...';
    const current = await rt.settings.get(srv.id);
    $('opt-motd').value = current.motd ?? 'Minecraft Server';
    $('opt-gamemode').value = current.gamemode ?? 'survival';
    $('opt-difficulty').value = current.difficulty ?? 'normal';
    $('opt-max-players').value = String(current['max-players'] ?? 20);
    $('opt-view-distance').value = String(current['view-distance'] ?? 10);
    $('opt-sim-distance').value = String(current['simulation-distance'] ?? 10);
    $('opt-seed').value = current['level-seed'] ?? '';
    $('opt-profile').value = current.profile ?? 'balanced';
    state.onlineMode = Boolean(current['online-mode'] ?? false);
    state.allowCheats = Boolean(current['allow-cheats'] ?? true);
    state.whitelist = Boolean(current['white-list'] ?? false);
    state.worldExists = Boolean(current['world-exists']);
    $('opt-seed').disabled = state.worldExists;

    updateToggleButton(
      'opt-online-mode',
      state.onlineMode,
      'Online Mode: ON (Microsoft Auth Only)',
      'Online Mode: OFF (Inclusive)',
      true,
    );
    updateToggleButton(
      'opt-allow-cheats',
      state.allowCheats,
      'Allow Cheats: ON (Level 2)',
      'Allow Cheats: OFF',
    );
    updateToggleButton('opt-whitelist', state.whitelist, 'Whitelist: ON', 'Whitelist: OFF');
    updateCachedMeta(srv.id, {
      motd: $('opt-motd').value,
      onlineMode: state.onlineMode,
      allowCheats: state.allowCheats,
    });
    $('options-status').textContent = '';
  } catch (err) {
    $('options-status').textContent = `Could not read server settings yet: ${err.message}`;
  }
}

async function saveOptions(event) {
  event.preventDefault();
  const name = $('opt-name').value.trim() || 'My Server';
  const motd = $('opt-motd').value.trim() || 'Minecraft Server';
  const memoryMiB = Number($('opt-memory').value) || 1024;
  const relayGateway = $('opt-relay').value.trim();

  try {
    rt.configureRelay({ gateway: relayGateway || '' });
  } catch (err) {
    $('options-status').textContent = err.message;
    return;
  }

  state.prefs = { memoryMiB, relayGateway };
  saveJson(PREFS_KEY, state.prefs);

  const srv = selectedServer();
  if (srv) {
    updateCachedMeta(srv.id, { motd, onlineMode: state.onlineMode, allowCheats: state.allowCheats });
    if (state.support?.ok) {
      try {
        $('options-status').textContent = 'Saving...';
        if (name !== srv.name) await rt.servers.rename(srv.id, name);
        const payload = {
          motd,
          'online-mode': state.onlineMode,
          'allow-cheats': state.allowCheats,
          gamemode: $('opt-gamemode').value,
          difficulty: $('opt-difficulty').value,
          'max-players': Number($('opt-max-players').value) || 20,
          'view-distance': Number($('opt-view-distance').value) || 10,
          'simulation-distance': Number($('opt-sim-distance').value) || 10,
          'white-list': state.whitelist,
          profile: $('opt-profile').value,
        };
        if (!state.worldExists) {
          payload['level-seed'] = $('opt-seed').value.trim();
        }
        await rt.settings.set(srv.id, payload);
      } catch (err) {
        $('options-status').textContent = `Failed to save: ${err.message}`;
        return;
      }
    } else {
      srv.name = name;
    }
  }

  await refreshServers();
  showView(state.returnView || 'servers');
}

function handleEvent(ev) {
  if (!ev || typeof ev !== 'object') return;
  if (ev.event === 'ready') {
    $('console-status').textContent = 'READY';
    $('console-status').dataset.state = 'running';
    setStatusbar('Server running');
  } else if (ev.event === 'stopping') {
    $('console-status').textContent = 'STOPPING';
    $('console-status').dataset.state = '';
    setStatusbar('Stopping server...');
  } else if (ev.event === 'stats') {
    if (typeof ev.tps === 'number') $('metric-tps').textContent = ev.tps.toFixed(1);
    if (typeof ev.mspt === 'number') $('metric-mspt').textContent = `${ev.mspt.toFixed(1)}`;
    if (typeof ev.players === 'number' && typeof ev.maxPlayers === 'number') {
      $('metric-players').textContent = `${ev.players} / ${ev.maxPlayers}`;
    }
    if (typeof ev.memoryUsed === 'number') {
      const used = Math.round(ev.memoryUsed / (1024 * 1024));
      const limit = ev.memoryLimit ? Math.round(ev.memoryLimit / (1024 * 1024)) : state.prefs.memoryMiB || 1024;
      $('metric-memory').textContent = `${used}/${limit} MiB`;
      setMemoryBar(used, limit);
    }
  } else if (ev.event === 'players') {
    $('metric-players').textContent = `${ev.online ?? 0} / ${ev.max ?? 20}`;
  } else if (ev.event === 'tunnel') {
    if (ev.address) {
      $('metric-address').textContent = ev.address;
      $('relay-hint-box').hidden = true;
    } else if ((ev.state === 'reconnecting' || ev.state === 'offline') && rt.isProductionRelay()) {
      $('metric-address').textContent = 'No relay (local only)';
      $('relay-hint-box').hidden = false;
    } else {
      $('metric-address').textContent = ev.state || 'Connecting...';
    }
  } else if (ev.event === 'captcha' && ev.url) {
    $('captcha-link').href = ev.url;
    $('captcha-box').hidden = false;
  }
}

async function startServer() {
  const srv = selectedServer();
  if (!srv || !state.support?.ok) return;
  showView('console');
  $('console-output').textContent = '';
  $('captcha-box').hidden = true;
  $('relay-hint-box').hidden = true;
  applyRelayPref();

  try {
    if ((await rt.folder.status(srv.id)).permission === 'prompt') {
      await rt.folder.permit(srv.id);
    }
    let check = null;
    if (rt.isProductionRelay()) {
      check = await rt.tunnel.captcha(srv.id);
      if (check) {
        $('captcha-link').href = check.url;
        $('captcha-box').hidden = false;
        window.open(check.url, '_blank', 'noopener,width=480,height=640');
        const solved = await check.solved().finally(() => {
          $('captcha-box').hidden = true;
        });
        if (!solved) {
          appendConsole('Human verification was not completed. Click Start to try again.\n');
          return;
        }
      }
    }

    const memoryMiB = Number(state.prefs.memoryMiB) || 1024;
    const defaults = rt.defaults({ memoryMiB });
    appendConsole(`Starting "${srv.name}" (${defaults.memoryMiB} MiB, ${defaults.cores} cores)...\n`);
    $('console-status').textContent = 'STARTING';
    $('console-status').dataset.state = '';
    setStatusbar(`Starting ${srv.name}...`);

    state.session = await rt.start(srv.id, {
      eulaAccepted: $('eula').checked,
      memoryMiB,
      tunnelTicket: check?.ticket,
      onOutput: appendConsole,
      onEvent: handleEvent,
      onExit: (code, error) => {
        appendConsole(`\nServer stopped (exit code ${code})${error ? `: ${error}` : ''}.\n`);
        state.session = null;
        $('metric-tps').textContent = '--';
        $('metric-mspt').textContent = '--';
        $('metric-address').textContent = 'Stopped';
        $('captcha-box').hidden = true;
        $('relay-hint-box').hidden = true;
        setMemoryBar(0, state.prefs.memoryMiB || 1024);
        renderConsoleHeader();
        updateControls();
        refreshServers();
      },
    });
    updateControls();
    renderConsoleHeader();
  } catch (err) {
    appendConsole(`[error] ${err.message}\n`);
    state.session = null;
    updateControls();
    renderConsoleHeader();
  }
}

async function exportZip(what) {
  const srv = selectedServer();
  if (!srv) return;
  try {
    if (globalThis.showSaveFilePicker) {
      const handle = await showSaveFilePicker({ suggestedName: `soulshale-${what}.zip` });
      const bytes = await rt.zip.exportTo(srv.id, await handle.createWritable(), { what });
      appendConsole(`Exported ${bytes} bytes (${what}).\n`);
      return;
    }
    const file = await rt.zip.exportFile(srv.id, { what });
    const link = document.createElement('a');
    link.href = URL.createObjectURL(file);
    link.download = file.name;
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 60000);
  } catch (err) {
    appendConsole(`[export] ${err.message}\n`);
  }
}

function updateClock() {
  const now = new Date();
  const hh = String(now.getHours()).padStart(2, '0');
  const mm = String(now.getMinutes()).padStart(2, '0');
  $('taskbar-clock').textContent = `${hh}:${mm}`;
  $('clock-tooltip').textContent = now.toLocaleDateString(undefined, {
    day: '2-digit',
    month: 'long',
    year: 'numeric',
  });
}

function saveGcpPrefs() {
  state.gcpPrefs = {
    projectId: $('gcp-project').value.trim(),
    clientId: $('gcp-client-id').value.trim(),
    zone: $('gcp-zone').value || 'us-west1-b',
  };
  saveJson(GCP_PREFS_KEY, state.gcpPrefs);
}

function setGcpStatus(text) {
  const el = $('gcp-status');
  if (el) el.textContent = text;
}

function updateGcpControls() {
  const authed = gcp.isSignedIn();
  const vm = state.gcpVms.find((v) => v.name === state.gcpSelectedVm) || null;
  const badge = $('gcp-auth-status');
  badge.textContent = authed ? 'Signed in' : 'Signed out';
  badge.dataset.state = authed ? 'running' : 'offline';

  $('btn-gcp-signout').disabled = !authed;
  $('btn-gcp-create').disabled = !authed;
  $('btn-gcp-refresh').disabled = !authed;
  $('btn-gcp-start').disabled = !authed || !vm || vm.status === 'RUNNING';
  $('btn-gcp-stop').disabled = !authed || !vm || vm.status !== 'RUNNING';
  $('btn-gcp-copy-ip').disabled = !vm || !vm.address;
  $('btn-gcp-delete').disabled = !authed || !vm;
}

function renderGcpVms() {
  const tbody = $('gcp-vm-list');
  tbody.replaceChildren();
  if (!gcp.isSignedIn()) {
    const tr = document.createElement('tr');
    const td = document.createElement('td');
    td.colSpan = 5;
    td.className = 'picker-empty-cell';
    td.textContent = 'Sign in with Google above and click Refresh to view your VMs.';
    tr.append(td);
    tbody.append(tr);
    updateGcpControls();
    return;
  }
  if (state.gcpVms.length === 0) {
    const tr = document.createElement('tr');
    const td = document.createElement('td');
    td.colSpan = 5;
    td.className = 'picker-empty-cell';
    td.textContent = 'No VMs in this zone yet. Click "Create Free Server" to launch an e2-micro.';
    tr.append(td);
    tbody.append(tr);
    updateGcpControls();
    return;
  }
  for (const vm of state.gcpVms) {
    const tr = document.createElement('tr');
    tr.tabIndex = 0;
    tr.setAttribute('role', 'option');
    tr.setAttribute('aria-selected', String(vm.name === state.gcpSelectedVm));
    if (vm.name === state.gcpSelectedVm) tr.classList.add('selected');

    for (const val of [vm.name, vm.machine, vm.zone, vm.address || '-', vm.status]) {
      const td = document.createElement('td');
      td.textContent = val;
      tr.append(td);
    }
    const selectVm = () => {
      state.gcpSelectedVm = vm.name;
      renderGcpVms();
    };
    tr.addEventListener('click', selectVm);
    tr.addEventListener('keydown', (event) => {
      if (event.key === 'Enter' || event.key === ' ') {
        event.preventDefault();
        selectVm();
      }
    });
    tbody.append(tr);
  }
  updateGcpControls();
}

function downloadTextFile(filename, contents) {
  const blob = new Blob([contents], { type: 'text/plain;charset=utf-8' });
  const url = URL.createObjectURL(blob);
  const link = document.createElement('a');
  link.href = url;
  link.download = filename;
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 60000);
}

function buildServerPropertiesText() {
  const srv = selectedServer();
  const meta = srv ? cachedMeta(srv.id) : { motd: 'Minecraft Server', onlineMode: false, allowCheats: true };
  const motd = ($('opt-motd')?.value || meta.motd || 'Minecraft Server').replace(/[\r\n]+/g, ' ').trim();
  const onlineMode = Boolean(meta.onlineMode);
  const allowCheats = meta.allowCheats !== false;
  const gamemode = $('opt-gamemode')?.value || 'survival';
  const difficulty = $('opt-difficulty')?.value || 'easy';
  const maxPlayers = Number($('opt-max-players')?.value) || 20;
  const viewDist = Number($('opt-view-distance')?.value) || 10;
  const simDist = Number($('opt-sim-distance')?.value) || 10;
  const seed = ($('opt-seed')?.value || '').trim();
  const whitelist = Boolean(state.whitelist);

  return [
    '# Soulshale Inclusive server.properties',
    `motd=${motd}`,
    `online-mode=${onlineMode}`,
    `allow-cheats=${allowCheats}`,
    'enforce-secure-profile=false',
    `gamemode=${gamemode}`,
    `difficulty=${difficulty}`,
    `max-players=${maxPlayers}`,
    `view-distance=${viewDist}`,
    `simulation-distance=${simDist}`,
    `white-list=${whitelist}`,
    `level-seed=${seed}`,
    'server-ip=',
    'server-port=25565',
    '',
  ].join('\n');
}

function renderFreeHosts() {
  const tbody = $('free-host-list');
  if (!tbody) return;
  tbody.replaceChildren();
  const srv = selectedServer();
  const meta = srv ? cachedMeta(srv.id) : { motd: 'Minecraft Server', onlineMode: false, allowCheats: true };
  const preview = $('free-props-preview');
  if (preview) {
    preview.textContent = `Current export: online-mode=${Boolean(meta.onlineMode)}, allow-cheats=${meta.allowCheats !== false}, motd=${meta.motd || 'Minecraft Server'}.`;
  }

  for (const host of FREE_HOSTS) {
    const tr = document.createElement('tr');
    tr.tabIndex = 0;
    tr.setAttribute('role', 'option');
    tr.setAttribute('aria-selected', String(host.id === state.freeSelectedId));
    if (host.id === state.freeSelectedId) tr.classList.add('selected');

    for (const val of [host.name, host.tier, host.upload, host.rule, host.card]) {
      const td = document.createElement('td');
      td.textContent = val;
      tr.append(td);
    }

    const selectHost = () => {
      state.freeSelectedId = host.id;
      renderFreeHosts();
    };
    tr.addEventListener('click', selectHost);
    tr.addEventListener('keydown', (event) => {
      if (event.key === 'Enter' || event.key === ' ') {
        event.preventDefault();
        selectHost();
      }
    });
    tbody.append(tr);
  }

  const active = FREE_HOSTS.find((h) => h.id === state.freeSelectedId) || FREE_HOSTS[0];
  if (active) {
    $('free-summary').textContent = `${active.name}: ${active.card} card`;
    $('free-status').textContent = active.note;
    $('btn-free-open').href = active.url;
    $('btn-free-open').textContent = `Open ${active.name}`;
  }
}

function renderCloudView() {
  $('gcp-project').value = state.gcpPrefs.projectId || '';
  $('gcp-client-id').value = state.gcpPrefs.clientId || '';
  $('gcp-zone').value = state.gcpPrefs.zone || 'us-west1-b';
  renderGcpVms();
}

async function refreshGcpVms() {
  saveGcpPrefs();
  setGcpStatus('Loading VMs from Google Cloud...');
  try {
    state.gcpVms = await gcp.listInstances(state.gcpPrefs.projectId, state.gcpPrefs.zone);
    if (!state.gcpVms.some((v) => v.name === state.gcpSelectedVm)) {
      state.gcpSelectedVm = state.gcpVms[0]?.name || null;
    }
    setGcpStatus(`Loaded ${state.gcpVms.length} VM${state.gcpVms.length === 1 ? '' : 's'} in ${state.gcpPrefs.zone}.`);
  } catch (err) {
    setGcpStatus(`Error: ${err.message}`);
  }
  renderGcpVms();
}

function wireEvents() {
  for (const el of document.querySelectorAll('[data-nav]')) {
    el.addEventListener('click', () => showView(el.dataset.nav));
    if (el.getAttribute('role') === 'tab') {
      el.addEventListener('keydown', (event) => {
        if (event.key === 'Enter' || event.key === ' ') {
          event.preventDefault();
          showView(el.dataset.nav);
        }
      });
    }
  }

  const win = document.querySelector('.app-window');
  $('btn-win-min').addEventListener('click', () => win?.classList.toggle('minimized'));
  $('btn-win-max').addEventListener('click', () => {
    win?.classList.remove('minimized');
    win?.classList.toggle('maximized');
  });
  $('btn-win-close').addEventListener('click', () => showView('title'));
  $('btn-task-window').addEventListener('click', () => win?.classList.remove('minimized'));

  $('btn-start').addEventListener('click', (event) => {
    event.stopPropagation();
    const menu = $('start-menu');
    const open = menu.hidden;
    menu.hidden = !open;
    $('btn-start').classList.toggle('active', open);
    $('btn-start').setAttribute('aria-expanded', String(open));
  });
  document.addEventListener('click', (event) => {
    if (!$('start-menu').hidden && !event.target.closest('#start-menu, #btn-start')) {
      closeStartMenu();
    }
  });

  $('btn-title-play').addEventListener('click', async () => {
    await refreshServers();
    showView(state.selectedId ? 'console' : 'servers');
  });
  $('btn-title-servers').addEventListener('click', () => showView('servers'));
  $('btn-title-free').addEventListener('click', () => showView('free'));
  $('btn-title-cloud').addEventListener('click', () => showView('cloud'));
  $('btn-title-options').addEventListener('click', () => showView('options'));
  $('btn-title-console').addEventListener('click', () => showView('console'));

  $('btn-free-props').addEventListener('click', () => {
    downloadTextFile('server.properties', buildServerPropertiesText());
    $('free-status').textContent = 'Saved server.properties — upload it alongside server.jar and eula.txt.';
  });
  $('btn-free-eula').addEventListener('click', () => {
    downloadTextFile('eula.txt', '# Accepted via Soulshale Inclusive\neula=true\n');
    $('free-status').textContent = 'Saved eula.txt (eula=true).';
  });

  $('gcp-project').addEventListener('change', saveGcpPrefs);
  $('gcp-client-id').addEventListener('change', saveGcpPrefs);
  $('gcp-zone').addEventListener('change', () => {
    saveGcpPrefs();
    if (gcp.isSignedIn()) refreshGcpVms();
  });

  $('btn-gcp-signin').addEventListener('click', async () => {
    saveGcpPrefs();
    setGcpStatus('Opening Google sign-in...');
    try {
      await gcp.signIn(state.gcpPrefs.clientId);
      setGcpStatus('Signed in! Loading your VMs...');
      if (state.gcpPrefs.projectId) {
        await refreshGcpVms();
      } else {
        setGcpStatus('Signed in! Enter your Project ID and click Refresh.');
        updateGcpControls();
      }
    } catch (err) {
      setGcpStatus(`Sign-in failed: ${err.message}`);
      updateGcpControls();
    }
  });

  $('btn-gcp-signout').addEventListener('click', () => {
    gcp.signOut();
    state.gcpVms = [];
    state.gcpSelectedVm = null;
    setGcpStatus('Signed out.');
    renderGcpVms();
  });

  $('btn-gcp-refresh').addEventListener('click', refreshGcpVms);

  $('btn-gcp-create').addEventListener('click', async () => {
    saveGcpPrefs();
    const name = prompt('Google Cloud VM name (lowercase, letters/digits/hyphens):', 'soulshale-mc')?.trim();
    if (!name) return;
    const srv = selectedServer();
    const meta = srv ? cachedMeta(srv.id) : { motd: 'Minecraft Server', onlineMode: false };
    setGcpStatus(`Creating Always Free e2-micro "${name}" in ${state.gcpPrefs.zone}...`);
    try {
      await gcp.createFreeServer({
        projectId: state.gcpPrefs.projectId,
        zone: state.gcpPrefs.zone,
        name,
        motd: meta.motd || 'Minecraft Server',
        maxPlayers: 20,
        onlineMode: Boolean(meta.onlineMode),
      });
      setGcpStatus(`Created "${name}"! Click Refresh in ~15s for its external IP (first boot installs Soulshale in ~1-2 min).`);
      setTimeout(() => {
        if (gcp.isSignedIn()) refreshGcpVms();
      }, 6000);
    } catch (err) {
      setGcpStatus(`Create failed: ${err.message}`);
    }
  });

  $('btn-gcp-start').addEventListener('click', async () => {
    if (!state.gcpSelectedVm) return;
    setGcpStatus(`Starting ${state.gcpSelectedVm}...`);
    try {
      await gcp.startInstance(state.gcpPrefs.projectId, state.gcpPrefs.zone, state.gcpSelectedVm);
      setTimeout(refreshGcpVms, 3000);
    } catch (err) {
      setGcpStatus(`Start failed: ${err.message}`);
    }
  });

  $('btn-gcp-stop').addEventListener('click', async () => {
    if (!state.gcpSelectedVm) return;
    setGcpStatus(`Stopping ${state.gcpSelectedVm}...`);
    try {
      await gcp.stopInstance(state.gcpPrefs.projectId, state.gcpPrefs.zone, state.gcpSelectedVm);
      setTimeout(refreshGcpVms, 3000);
    } catch (err) {
      setGcpStatus(`Stop failed: ${err.message}`);
    }
  });

  $('btn-gcp-copy-ip').addEventListener('click', async () => {
    const vm = state.gcpVms.find((v) => v.name === state.gcpSelectedVm);
    if (!vm?.address) return;
    try {
      await navigator.clipboard.writeText(vm.address);
      setGcpStatus(`Copied ${vm.address} to clipboard!`);
    } catch {
      prompt('Copy server address:', vm.address);
    }
  });

  $('btn-gcp-copy-cmd').addEventListener('click', async () => {
    const cmd = $('gcp-shell-cmd').value;
    try {
      await navigator.clipboard.writeText(cmd);
      setGcpStatus('Copied Cloud Shell command to clipboard!');
    } catch {
      $('gcp-shell-cmd').select();
    }
  });

  $('btn-gcp-delete').addEventListener('click', async () => {
    if (!state.gcpSelectedVm) return;
    if (!confirm(`Delete Google Cloud VM "${state.gcpSelectedVm}" and its disk permanently?`)) return;
    setGcpStatus(`Deleting ${state.gcpSelectedVm}...`);
    try {
      await gcp.deleteInstance(state.gcpPrefs.projectId, state.gcpPrefs.zone, state.gcpSelectedVm);
      state.gcpSelectedVm = null;
      setTimeout(refreshGcpVms, 3000);
    } catch (err) {
      setGcpStatus(`Delete failed: ${err.message}`);
    }
  });

  $('btn-srv-create').addEventListener('click', () => createServer().catch((e) => setBanner(e.message)));
  $('btn-srv-rename').addEventListener('click', () => renameServer().catch((e) => setBanner(e.message)));
  $('btn-srv-delete').addEventListener('click', () => deleteServer().catch((e) => setBanner(e.message)));
  $('btn-srv-settings').addEventListener('click', () => showView('options'));
  $('btn-srv-console').addEventListener('click', () => showView('console'));
  $('btn-srv-start').addEventListener('click', () => showView('console'));

  $('eula').addEventListener('change', updateControls);
  $('btn-console-start').addEventListener('click', startServer);
  $('btn-console-stop').addEventListener('click', () => state.session?.stop());
  $('btn-console-options').addEventListener('click', () => showView('options'));
  $('btn-export-world').addEventListener('click', () => exportZip('world'));
  $('btn-export-server').addEventListener('click', () => exportZip('server'));

  $('import-zip').addEventListener('change', async (event) => {
    const file = event.target.files?.[0];
    event.target.value = '';
    const srv = selectedServer();
    if (!file || !srv) return;
    if (!confirm(`Replace "${srv.name}" files with ${file.name}?`)) return;
    try {
      const result = await rt.zip.importFrom(srv.id, file);
      appendConsole(`Imported ${JSON.stringify(result)}\n`);
    } catch (err) {
      appendConsole(`[import] ${err.message}\n`);
    }
  });

  $('btn-attach-folder').addEventListener('click', async () => {
    const srv = selectedServer();
    if (!srv) return;
    try {
      const dir = await showDirectoryPicker({ mode: 'readwrite' });
      const res = await rt.folder.attach(srv.id, dir);
      appendConsole(`Attached folder: ${JSON.stringify(res)}\n`);
      await refreshServers();
    } catch (err) {
      appendConsole(`[folder] ${err.message}\n`);
    }
  });
  $('btn-sync-folder').addEventListener('click', async () => {
    const srv = selectedServer();
    if (!srv) return;
    try {
      const res = await rt.folder.sync(srv.id);
      appendConsole(`Synced folder: ${JSON.stringify(res)}\n`);
    } catch (err) {
      appendConsole(`[folder] ${err.message}\n`);
    }
  });
  $('btn-detach-folder').addEventListener('click', async () => {
    const srv = selectedServer();
    if (!srv) return;
    try {
      await rt.folder.detach(srv.id);
      appendConsole('Detached folder.\n');
      await refreshServers();
    } catch (err) {
      appendConsole(`[folder] ${err.message}\n`);
    }
  });

  $('command-form').addEventListener('submit', (event) => {
    event.preventDefault();
    const line = $('command-input').value.trim();
    if (line && state.session) {
      appendConsole(`> ${line}\n`);
      state.session.send(line);
    }
    $('command-input').value = '';
  });

  $('command-input').addEventListener('keydown', async (event) => {
    if (event.key !== 'Tab' || !state.session?.complete) return;
    event.preventDefault();
    const input = $('command-input');
    const result = await state.session.complete(input.value).catch(() => null);
    if (!result?.matches?.length) return;
    const prefix = input.value.slice(0, result.start);
    input.value = prefix + result.matches[0];
  });

  $('opt-online-mode').addEventListener('click', () => {
    state.onlineMode = !state.onlineMode;
    updateToggleButton(
      'opt-online-mode',
      state.onlineMode,
      'Online Mode: ON (Microsoft Auth Only)',
      'Online Mode: OFF (Inclusive)',
      true,
    );
  });

  $('opt-allow-cheats').addEventListener('click', () => {
    state.allowCheats = !state.allowCheats;
    updateToggleButton(
      'opt-allow-cheats',
      state.allowCheats,
      'Allow Cheats: ON (Level 2)',
      'Allow Cheats: OFF',
    );
  });

  $('opt-whitelist').addEventListener('click', () => {
    state.whitelist = !state.whitelist;
    updateToggleButton('opt-whitelist', state.whitelist, 'Whitelist: ON', 'Whitelist: OFF');
  });

  $('options-form').addEventListener('submit', saveOptions);
  $('btn-opt-cancel').addEventListener('click', () => showView(state.returnView || 'servers'));

  window.addEventListener('resize', () => {
    const fill = $('memory-progress-fill');
    const bar = $('memory-progress');
    if (fill && bar) fill.style.width = `${bar.clientWidth || 160}px`;
  });

  window.addEventListener('beforeunload', (event) => {
    if (state.session) event.preventDefault();
  });
}

async function init() {
  $('splash-text').textContent = SPLASH_LINES[Math.floor(Math.random() * SPLASH_LINES.length)];
  updateClock();
  setInterval(updateClock, 15000);
  wireEvents();

  const params = new URLSearchParams(location.search);
  const requestedView = params.get('view');
  if (requestedView && ['title', 'servers', 'console', 'options', 'free', 'cloud'].includes(requestedView)) {
    showView(requestedView);
  }

  try {
    state.support = await rt.support();
  } catch {
    state.support = { ok: false, missing: ['runtime'], folder: false };
  }

  if (state.support?.folder) {
    $('btn-attach-folder').hidden = false;
    $('btn-sync-folder').hidden = false;
    $('btn-detach-folder').hidden = false;
  }

  if (state.support?.ok) {
    if (rt.developer) {
      rt.configure({
        gateway: params.get('gateway') ?? undefined,
        apiRelay: params.get('api-relay') ?? undefined,
        captcha: params.get('captcha') ?? undefined,
      });
    }
    applyRelayPref();
    setBanner('');
  } else {
    const missing = (state.support?.missing || ['cross-origin isolation']).join(', ');
    setBanner(
      `Browser server runtime needs: ${missing}. On GitHub Pages, refresh once after the first visit so the isolation worker activates.`,
    );
  }

  setMemoryBar(0, state.prefs.memoryMiB || 1024);
  await refreshServers();
}

init().catch((err) => setBanner(`Failed to initialize: ${err.message}`));

/// Embedded single-page dashboard for unstar.
/// Finance/quanty styling: dark terminal, monospace, green/red status,
/// glowing borders, auto-refresh, search + filters, dark/light toggle.
pub const DASHBOARD_HTML: &str = r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>unstar — AI Control Plane</title>
<style>
* { box-sizing: border-box; }
:root {
  --bg: #0a0a0f;
  --surface: #111118;
  --surface-alt: #161624;
  --border: #2a2a3a;
  --border-hover: #3a3a4a;
  --text: #e0e0e0;
  --muted: #8888aa;
  --accent: #00ff88;
  --accent-dim: rgba(0,255,136,0.15);
  --danger: #ff4444;
  --danger-dim: rgba(255,68,68,0.15);
  --warn: #ffaa00;
  --warn-dim: rgba(255,170,0,0.15);
  --input: #1a1a2e;
}
:root.light {
  --bg: #f5f5f7;
  --surface: #ffffff;
  --surface-alt: #f0f0f5;
  --border: #d0d0d8;
  --border-hover: #b8b8c0;
  --text: #1a1a2e;
  --muted: #666677;
  --accent: #00cc6a;
  --accent-dim: rgba(0,204,106,0.15);
  --danger: #e74c3c;
  --danger-dim: rgba(231,76,60,0.15);
  --warn: #e67e22;
  --warn-dim: rgba(230,126,34,0.15);
  --input: #f0f0f5;
}
html, body { margin: 0; padding: 0; height: 100%; }
body {
  font-family: 'SF Mono', 'Monaco', 'Cascadia Code', 'Fira Code', 'Consolas', monospace;
  background: var(--bg);
  color: var(--text);
  font-size: 0.875rem;
}
a { color: var(--accent); text-decoration: none; }
.header {
  background: var(--surface);
  border-bottom: 1px solid var(--border);
  padding: 0.875rem 2rem;
  display: flex;
  justify-content: space-between;
  align-items: center;
  flex-wrap: wrap;
  gap: 0.75rem;
}
.brand { display: flex; align-items: center; gap: 0.5rem; font-weight: bold; font-size: 1.25rem; letter-spacing: -0.02em; }
.brand .dot { width: 8px; height: 8px; background: var(--accent); border-radius: 50%; box-shadow: 0 0 8px var(--accent); animation: pulse 2s infinite; }
.brand span { color: var(--text); }
.brand .dim { color: var(--muted); font-weight: normal; font-size: 0.75rem; margin-left: 0.25rem; }
.controls { display: flex; gap: 0.5rem; align-items: center; flex-wrap: wrap; }
.btn {
  background: var(--surface-alt);
  border: 1px solid var(--border);
  color: var(--text);
  padding: 0.5rem 1rem;
  border-radius: 4px;
  cursor: pointer;
  font-family: inherit;
  font-size: 0.8rem;
  transition: all 0.15s;
  white-space: nowrap;
}
.btn:hover { border-color: var(--border-hover); background: var(--border-hover); }
.btn-primary { background: var(--accent); color: #000000; border-color: var(--accent); }
.btn-primary:hover { background: #00cc6a; border-color: #00cc6a; }
.btn-ghost { background: transparent; }
.btn-ghost:hover { background: var(--surface-alt); }
.theme-toggle {
  width: 34px; height: 34px; border-radius: 4px;
  background: var(--input); border: 1px solid var(--border);
  color: var(--text); cursor: pointer; display: flex; align-items: center; justify-content: center;
  font-size: 1rem;
}
.filters {
  background: var(--surface);
  border-bottom: 1px solid var(--border);
  padding: 0.75rem 2rem;
  display: flex; gap: 0.5rem; align-items: center; flex-wrap: wrap;
}
.search {
  flex: 1; min-width: 220px;
  background: var(--input); border: 1px solid var(--border); color: var(--text);
  padding: 0.5rem 0.875rem; border-radius: 4px; font-family: inherit; font-size: 0.8rem;
}
.search:focus { outline: none; border-color: var(--accent); }
.chip {
  background: var(--surface-alt); border: 1px solid var(--border);
  color: var(--text); padding: 0.25rem 0.75rem; border-radius: 20px;
  cursor: pointer; font-size: 0.725rem; white-space: nowrap;
}
.chip.active { background: var(--accent); color: #000000; border-color: var(--accent); }
.chip.remove { color: var(--danger); border-color: var(--danger); }

/* Manual on/off toggle */
.toggle-switch {
  position: relative;
  display: inline-block;
  width: 44px;
  height: 24px;
  margin-left: 0.5rem;
}
.toggle-switch input { opacity: 0; width: 0; height: 0; }
.toggle-slider {
  position: absolute; cursor: pointer; top: 0; left: 0; right: 0; bottom: 0;
  background: var(--border); transition: 0.2s; border-radius: 24px;
}
.toggle-slider:before {
  position: absolute; content: ""; height: 18px; width: 18px;
  left: 3px; bottom: 3px; background: var(--text); transition: 0.2s;
  border-radius: 50%;
}
input:checked + .toggle-slider { background: var(--accent); }
input:checked + .toggle-slider:before { transform: translateX(20px); }

.warning-banner {
  background: var(--danger-dim);
  border: 1px solid rgba(255,68,68,0.3);
  border-left: 4px solid var(--danger);
  padding: 0.875rem 2rem;
  margin: 0.875rem 2rem 0 2rem;
  border-radius: 6px;
  color: var(--danger);
  font-size: 0.85rem;
  line-height: 1.5;
  display: flex; align-items: center; gap: 0.5rem;
}
.warning-banner code {
  background: rgba(0,0,0,0.2);
  padding: 0 0.25rem;
  border-radius: 3px;
  font-size: 0.8rem;
}
.instructions {
  background: var(--surface-alt);
  border: 1px solid var(--border);
  border-left: 4px solid var(--accent);
  padding: 1rem 2rem;
  margin: 0.875rem 2rem 0 2rem;
  border-radius: 6px;
  color: var(--text);
  font-size: 0.85rem;
  line-height: 1.6;
}
.instructions strong { color: var(--text); }
.instructions ul { margin: 0.5rem 0 0 0; padding-left: 1.2rem; }
.instructions li { margin-bottom: 0.5rem; }
.instructions code {
  background: var(--input);
  padding: 0 0.25rem;
  border-radius: 3px;
  font-size: 0.8rem;
  color: var(--accent);
}
.stats-grid {
  display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr));
  gap: 0.875rem; padding: 0.875rem 2rem;
}
.stat-card {
  background: var(--surface); border: 1px solid var(--border);
  padding: 1.25rem; border-radius: 6px;
}
.stat-value { font-size: 1.75rem; font-weight: bold; color: var(--accent); margin-bottom: 0.25rem; }
.stat-label { font-size: 0.65rem; color: var(--muted); text-transform: uppercase; letter-spacing: 0.05em; }
.table-wrap { overflow-x: auto; padding: 0.875rem 2rem; }
table { width: 100%; border-collapse: collapse; background: var(--surface); }
th {
  background: var(--surface-alt); color: var(--muted); text-align: left;
  padding: 0.625rem 1rem; font-size: 0.65rem; text-transform: uppercase; letter-spacing: 0.08em;
  border-bottom: 2px solid var(--border); white-space: nowrap;
}
td { padding: 0.625rem 1rem; border-bottom: 1px solid var(--border); font-size: 0.8rem; }
tr:hover { background: var(--surface-alt); }
.provider-name { font-weight: bold; color: var(--text); }
.provider-url { font-size: 0.7rem; color: var(--muted); word-break: break-all; }
.model-id { font-family: inherit; color: var(--text); }
.model-upstream { font-size: 0.7rem; color: var(--muted); }
.status-badge {
  display: inline-flex; align-items: center; gap: 0.375rem;
  padding: 0.125rem 0.5rem; border-radius: 3px; font-size: 0.675rem; font-weight: bold;
  text-transform: uppercase; letter-spacing: 0.03em;
}
.status-live { color: var(--accent); background: var(--accent-dim); border: 1px solid rgba(0,255,136,0.3); }
.status-down { color: var(--danger); background: var(--danger-dim); border: 1px solid rgba(255,68,68,0.3); }
.status-cooldown { color: var(--warn); background: var(--warn-dim); border: 1px solid rgba(255,170,0,0.3); }
.status-dot { width: 6px; height: 6px; border-radius: 50%; }
.status-dot.live { background: var(--accent); box-shadow: 0 0 6px var(--accent); }
.status-dot.down { background: var(--danger); box-shadow: 0 0 6px var(--danger); }
.status-dot.cooldown { background: var(--warn); box-shadow: 0 0 6px var(--warn); }
.empty-state {
  text-align: center; padding: 4rem 2rem; color: var(--muted);
}
.empty-state h3 { margin: 0 0 0.5rem 0; color: var(--text); font-size: 1rem; }
.modal {
  display: none; position: fixed; top: 0; left: 0; width: 100%; height: 100%;
  background: rgba(10,10,15,0.85); z-index: 1000; align-items: center; justify-content: center;
}
.modal.active { display: flex; }
.modal-content {
  background: var(--surface); border: 1px solid var(--border);
  padding: 2rem; border-radius: 8px; width: 90%; max-width: 520px;
  box-shadow: 0 20px 60px rgba(0,0,0,0.5);
}
.modal-header { display: flex; justify-content: space-between; align-items: center; margin-bottom: 1.5rem; }
.modal-title { font-size: 1rem; font-weight: bold; color: var(--text); letter-spacing: -0.01em; }
.close-btn {
  background: transparent; border: none; color: var(--muted); cursor: pointer;
  font-size: 1.25rem; line-height: 1; padding: 0; width: 24px; height: 24px;
}
.close-btn:hover { color: var(--text); }
.form-group { margin-bottom: 1rem; }
.form-group label {
  display: block; font-size: 0.65rem; color: var(--muted);
  margin-bottom: 0.375rem; text-transform: uppercase; letter-spacing: 0.06em;
}
.form-group input, .form-group select {
  width: 100%; background: var(--input); border: 1px solid var(--border);
  color: var(--text); padding: 0.5rem 0.75rem; border-radius: 4px;
  font-family: inherit; font-size: 0.8rem;
}
.form-group input:focus, .form-group select:focus { outline: none; border-color: var(--accent); }
.checkbox-group { display: flex; align-items: center; gap: 0.5rem; margin-bottom: 1rem; }
.checkbox-group input { width: auto; }
.modal-actions { display: flex; gap: 0.5rem; justify-content: flex-end; margin-top: 1.5rem; }
.alert {
  padding: 0.625rem 1rem; border-radius: 4px; font-size: 0.8rem;
  margin-bottom: 1rem; display: none;
}
.alert-error { background: var(--danger-dim); color: var(--danger); border: 1px solid rgba(255,68,68,0.3); }
.alert-success { background: var(--accent-dim); color: #000000; border: 1px solid rgba(0,255,136,0.3); }
.toast {
  position: fixed; bottom: 1.5rem; left: 50%; transform: translateX(-50%);
  background: var(--surface); border: 1px solid var(--border); color: var(--text);
  padding: 0.75rem 1.5rem; border-radius: 6px; z-index: 2000;
  box-shadow: 0 10px 40px rgba(0,0,0,0.4); display: none;
}
@keyframes pulse {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.4; }
}
@media (max-width: 640px) {
  .header { padding: 0.75rem 1rem; flex-direction: column; align-items: stretch; }
  .filters { padding: 0.75rem 1rem; }
  .stats-grid { padding: 0.75rem 1rem; }
  .table-wrap { padding: 0.75rem 1rem; }
  .controls { justify-content: center; width: 100%; }
}
</style>
</head>
<body>
<div class="header">
  <div class="brand">
    <div class="dot" id="statusDot"></div>
    <span>unstar</span><span class="dim">· AI Control Plane</span>
  </div>
  <div class="controls">
    <button class="btn btn-primary" onclick="openAddModal()">+ Add API</button>
    <button class="btn btn-ghost" onclick="refresh()">↻ Refresh</button>
    <div class="toggle-switch" style="margin-left:0.5rem;">
      <input type="checkbox" id="probeToggle" checked onchange="toggleProbing()">
      <div class="toggle-slider"></div>
    </div>
    <span id="probeToggleLabel" style="font-size:0.7rem;color:var(--muted);margin-left:0.375rem;">Probing: ON</span>
    <button class="theme-toggle" id="themeToggle" title="Toggle dark/light">🌙</button>
  </div>
</div>

<div class="warning-banner">
  ⚠️ <strong>Keep this terminal window open!</strong> If you close it, <code>unstar</code> stops testing models.
  <strong>Minimize instead of closing.</strong> If you close it by accident, just run <code>.\target\release\unstar.exe</code> again.
</div>

<div class="filters">
  <input type="text" class="search" id="search" placeholder="Search models or providers…" oninput="renderTable()">
  <span class="chip" onclick="filterStatus('all')" id="chip-all">All</span>
  <span class="chip" onclick="filterStatus('live')" id="chip-live">Live</span>
  <span class="chip" onclick="filterStatus('down')" id="chip-down">Down</span>
  <span class="chip" onclick="filterStatus('cooldown')" id="chip-cooldown">Cooldown</span>
</div>

<div class="instructions">
  <strong>👋 Welcome to unstar</strong>
  <ul>
    <li><strong>Bookmark this page</strong> — press <code>Ctrl+D</code> now so you can open your AI control panel anytime.</li>
    <li><strong>Keep this terminal window open</strong> (minimize it if you like) — <code>unstar</code> runs in the background testing your models.</li>
    <li><strong>Click "+ Add API"</strong> to add Ollama, OpenRouter, NVIDIA NIM, or any free provider.</li>
    <li>Models turn <span style="color:#00ff88">🟢 live</span> when they pass a test probe, <span style="color:#ff4444">🔴 down</span> if they fail, or <span style="color:#ffaa00">🟡 cooldown</span> if rate-limited.</li>
  </ul>
</div>

<div class="stats-grid">
  <div class="stat-card"><div class="stat-value" id="statProviders">0</div><div class="stat-label">Providers</div></div>
  <div class="stat-card"><div class="stat-value" id="statModels">0</div><div class="stat-label">Models Verified</div></div>
  <div class="stat-card"><div class="stat-value" id="statLive">0</div><div class="stat-label">Live Models</div></div>
  <div class="stat-card"><div class="stat-value" id="statDown">0</div><div class="stat-label">Down / Cooldown</div></div>
</div>

<div class="table-wrap">
  <table id="modelsTable">
    <thead>
      <tr>
        <th>Provider</th>
        <th>Model</th>
        <th>Status</th>
        <th>Context</th>
        <th>TTFT</th>
        <th>Tools</th>
        <th>Actions</th>
      </tr>
    </thead>
    <tbody id="tableBody"></tbody>
  </table>
</div>

<div class="modal" id="addModal">
  <div class="modal-content">
    <div class="modal-header">
      <div class="modal-title">Add API Provider</div>
      <button class="close-btn" onclick="closeAddModal()">×</button>
    </div>
    <div id="addAlert" class="alert alert-error"></div>
    <div class="form-group">
      <label>Provider name</label>
      <input type="text" id="inpName" placeholder="e.g. ollama, openrouter, nvidia_nim">
    </div>
    <div class="form-group">
      <label>Base URL</label>
      <input type="text" id="inpBaseUrl" placeholder="http://localhost:11434/v1">
    </div>
    <div class="form-group">
      <label>API key (leave blank for Ollama)</label>
      <input type="text" id="inpKey" placeholder="sk-or-… or nvapi-…">
    </div>
    <div class="form-group">
      <label>Free suffix (e.g. <code>:free</code> or <code>-free</code>)</label>
      <input type="text" id="inpSuffix" placeholder=":free">
    </div>
    <div class="checkbox-group">
      <input type="checkbox" id="inpOllama" checked>
      <label style="margin:0; font-size:0.8rem;">This is a local Ollama instance (no key needed)</label>
    </div>
    <div class="modal-actions">
      <button class="btn btn-ghost" onclick="closeAddModal()">Cancel</button>
      <button class="btn btn-primary" onclick="submitAddProvider()">Add Provider</button>
    </div>
  </div>
</div>

<div class="toast" id="toast"></div>

<script>
let providers = [];
let models = [];
let statusFilter = 'all';
let searchQuery = '';
let autoRefreshTimer;

function toast(msg, type='info') {
  const t = document.getElementById('toast');
  t.textContent = msg;
  t.style.background = type === 'success' ? 'var(--accent-dim)' : 'var(--surface)';
  t.style.color = type === 'success' ? '#000000' : 'var(--text)';
  t.style.borderColor = type === 'success' ? 'rgba(0,255,136,0.3)' : 'var(--border)';
  t.style.display = 'block';
  setTimeout(() => { t.style.display = 'none'; }, 3000);
}

async function load() {
  try {
    const [pRes, mRes] = await Promise.all([
      fetch('/api/providers'),
      fetch('/api/models')
    ]);
    providers = await pRes.json();
    models = await mRes.json();
    updateStats();
    renderTable();
    updateStatusDot();
  } catch (e) {
    console.error('load failed', e);
  }
}

function updateStats() {
  document.getElementById('statProviders').textContent = providers.length;
  document.getElementById('statModels').textContent = models.length;
  const live = models.filter(m => m.status === 'live').length;
  const down = models.filter(m => m.status !== 'live').length;
  document.getElementById('statLive').textContent = live;
  document.getElementById('statDown').textContent = down;
}

function updateStatusDot() {
  const dot = document.getElementById('statusDot');
  const anyLive = models.some(m => m.status === 'live');
  dot.className = 'status-dot ' + (anyLive ? 'live' : 'down');
}

function renderTable() {
  const tbody = document.getElementById('tableBody');
  tbody.innerHTML = '';
  const q = searchQuery.toLowerCase();
  const filtered = models.filter(m => {
    const match = !q || m.id.toLowerCase().includes(q) || (m.provider||'').toLowerCase().includes(q);
    const statusMatch = statusFilter === 'all' || m.status === statusFilter;
    return match && statusMatch;
  });
  if (filtered.length === 0) {
    tbody.innerHTML = `<tr><td colspan="7" class="empty-state">No models match your filters. Add a provider or check back after the next sync.</td></tr>`;
    return;
  }
  for (const m of filtered) {
    const tr = document.createElement('tr');
    const statusClass = m.status === 'live' ? 'status-live' : (m.status === 'cooldown' ? 'status-cooldown' : 'status-down');
    const dotClass = m.status === 'live' ? 'live' : (m.status === 'cooldown' ? 'cooldown' : 'down');
    const ttft = m.avg_ttft_ms != null ? m.avg_ttft_ms.toFixed(0) + 'ms' : '—';
    const ctx = m.context_length != null ? m.context_length.toLocaleString() : '—';
    const tools = m.supports_tools ? '✓' : '✗';
    tr.innerHTML = `
      <td><div class="provider-name">${escapeHtml(m.provider)}</div><div class="provider-url">${escapeHtml(m.base_url||'')}</div></td>
      <td><div class="model-id">${escapeHtml(m.id)}</div><div class="model-upstream">${escapeHtml(m.upstream_id||'')}</div></td>
      <td><span class="status-badge ${statusClass}"><span class="status-dot ${dotClass}"></span>${escapeHtml(m.status)}</span></td>
      <td>${ctx}</td>
      <td>${ttft}</td>
      <td style="text-align:center">${tools}</td>
      <td>
        <button class="btn btn-ghost" style="padding:0.25rem 0.5rem;font-size:0.7rem;" onclick="removeProvider('${escapeHtml(m.provider)}')">Remove</button>
      </td>
    `;
    tbody.appendChild(tr);
  }
  updateChipHighlights();
}

function updateChipHighlights() {
  ['all','live','down','cooldown'].forEach(s => {
    const el = document.getElementById('chip-' + s);
    if (el) el.classList.toggle('active', s === statusFilter);
  });
}

function filterStatus(s) { statusFilter = s; renderTable(); }
document.getElementById('search').addEventListener('input', (e) => { searchQuery = e.target.value; renderTable(); });

function escapeHtml(s) { return (s ?? '').replace(/[&<>"']/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":"&#39;"}[c])); }

function openAddModal() {
  document.getElementById('addModal').classList.add('active');
  document.getElementById('addAlert').style.display = 'none';
  document.getElementById('inpName').value = '';
  document.getElementById('inpBaseUrl').value = '';
  document.getElementById('inpKey').value = '';
  document.getElementById('inpSuffix').value = '';
  document.getElementById('inpOllama').checked = false;
}
function closeAddModal() { document.getElementById('addModal').classList.remove('active'); }

async function submitAddProvider() {
  const name = document.getElementById('inpName').value.trim();
  const baseUrl = document.getElementById('inpBaseUrl').value.trim();
  const key = document.getElementById('inpKey').value.trim();
  const suffix = document.getElementById('inpSuffix').value.trim();
  const isOllama = document.getElementById('inpOllama').checked;
  const alert = document.getElementById('addAlert');
  if (!name || !baseUrl) {
    alert.textContent = 'Name and base URL are required.';
    alert.style.display = 'block';
    return;
  }
  try {
    const res = await fetch('/api/providers', {
      method: 'POST',
      headers: {'Content-Type': 'application/json'},
      body: JSON.stringify({
        name, base_url: baseUrl, keys: key ? [key] : [],
        free_suffix: suffix || '',
        enabled: true,
        is_ollama: isOllama
      })
    });
    if (!res.ok) {
      const err = await res.json().catch(() => ({}));
      alert.textContent = err.error || 'Failed to add provider.';
      alert.style.display = 'block';
      return;
    }
    closeAddModal();
    toast('Provider added — verifying models…');
    load();
  } catch (e) {
    alert.textContent = 'Network error adding provider.';
    alert.style.display = 'block';
  }
}

async function removeProvider(name) {
  if (!confirm(`Remove provider "${name}"?`)) return;
  try {
    const res = await fetch('/api/providers/' + encodeURIComponent(name), { method: 'DELETE' });
    if (!res.ok) {
      toast('Failed to remove provider.', 'error');
      return;
    }
    toast('Provider removed.');
    load();
  } catch (e) {
    toast('Network error removing provider.', 'error');
  }
}

async function refresh() { toast('Refreshing…'); load(); }

function initTheme() {
  const saved = localStorage.getItem('unstar-theme');
  const isDark = saved === null ? true : saved === 'dark';
  document.documentElement.classList.toggle('light', !isDark);
  document.getElementById('themeToggle').textContent = isDark ? '☀️' : '🌙';
}
document.getElementById('themeToggle').addEventListener('click', () => {
  const isLight = document.documentElement.classList.toggle('light');
  localStorage.setItem('unstar-theme', isLight ? 'light' : 'dark');
  document.getElementById('themeToggle').textContent = isLight ? '☀️' : '🌙';
});

// Manual probing on/off switch
let probingEnabled = localStorage.getItem('unstar_probing') !== 'false';
const toggleEl = document.getElementById('probeToggle');
const toggleLabel = document.getElementById('probeToggleLabel');
toggleEl.checked = probingEnabled;
toggleLabel.textContent = 'Probing: ' + (probingEnabled ? 'ON' : 'OFF');
toggleLabel.style.color = probingEnabled ? varCss('--accent') : varCss('--muted');

function toggleProbing() {
  probingEnabled = toggleEl.checked;
  localStorage.setItem('unstar_probing', probingEnabled);
  toggleLabel.textContent = 'Probing: ' + (probingEnabled ? 'ON' : 'OFF');
  toggleLabel.style.color = probingEnabled ? varCss('--accent') : varCss('--muted');
  toast(probingEnabled ? 'Probing enabled' : 'Probing paused', probingEnabled ? 'success' : 'info');
  if (probingEnabled) load();
}

function varCss(name) {
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim() || '#00ff88';
}

// Auto-refresh every 15 seconds (only when probing is on)
setInterval(() => {
  if (probingEnabled) load();
}, 15000);

document.addEventListener('DOMContentLoaded', () => {
  initTheme();
  load();
  // First-visit bookmark reminder
  if (!localStorage.getItem('unstar_bookmarked')) {
    setTimeout(() => {
      toast('🔖 Bookmark this page (Ctrl+D) so you can open your AI control panel anytime.', 'info');
    }, 2000);
  }
});
</script>
</body>
</html>"#;

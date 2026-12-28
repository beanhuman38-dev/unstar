/// Embedded single-page Control Tower dashboard for unstar.
/// Dark-mode, finance/quanty styling with auto-refresh, SSE pulse visualizer,
/// area charts, fuel gauges, quick-add bar, and error inspector.
pub const DASHBOARD_HTML: &str = r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>unstar — Control Tower</title>
<style>
* { box-sizing: border-box; }
:root {
  --bg: #050508;
  --surface: #0c0c14;
  --surface-alt: #131320;
  --border: #242436;
  --text: #e8e8f0;
  --muted: #7a7a90;
  --accent: #00ff88;
  --accent-dim: rgba(0,255,136,0.1);
  --danger: #ff4444;
  --danger-dim: rgba(255,68,68,0.1);
  --warn: #ffaa00;
  --warn-dim: rgba(255,170,0,0.1);
  --info: #0099ff;
  --input: #0f0f1a;
}
:root.light {
  --bg: #f0f0f5;
  --surface: #ffffff;
  --surface-alt: #e5e5ea;
  --border: #c8c8d4;
  --text: #1a1a2e;
  --muted: #555566;
  --accent: #00cc6a;
  --accent-dim: rgba(0,204,106,0.1);
  --danger: #e74c3c;
  --danger-dim: rgba(231,76,60,0.1);
  --warn: #e67e22;
  --warn-dim: rgba(230,126,34,0.1);
  --info: #007acc;
  --input: #f0f0f5;
}
html, body { margin: 0; padding: 0; height: 100%; overflow-x: hidden; }
body {
  font-family: 'SF Mono', 'Monaco', 'Cascadia Code', 'Fira Code', 'Consolas', monospace;
  background: var(--bg);
  color: var(--text);
  font-size: 0.8125rem;
}
a { color: var(--accent); text-decoration: none; }

/* ===== Header ===== */
.header {
  background: var(--surface);
  border-bottom: 1px solid var(--border);
  padding: 0.875rem 2rem;
  display: flex;
  justify-content: space-between;
  align-items: center;
  flex-wrap: wrap;
  gap: 0.75rem;
  position: sticky;
  top: 0;
  z-index: 100;
}
.brand { display: flex; align-items: center; gap: 0.5rem; font-weight: bold; font-size: 1.25rem; letter-spacing: -0.02em; }
.brand .dot { width: 8px; height: 8px; background: var(--accent); border-radius: 50%; box-shadow: 0 0 10px var(--accent); animation: pulse 2s infinite; }
.brand span { color: var(--text); }
.brand .dim { color: var(--muted); font-weight: normal; font-size: 0.75rem; margin-left: 0.25rem; }

.controls { display: flex; gap: 0.5rem; align-items: center; flex-wrap: wrap; }
.btn {
  background: var(--surface-alt);
  border: 1px solid var(--border);
  color: var(--text);
  padding: 0.5rem 0.875rem;
  border-radius: 4px;
  cursor: pointer;
  font-family: inherit;
  font-size: 0.8rem;
  transition: all 0.15s;
  white-space: nowrap;
}
.btn:hover { border-color: var(--border-hover, #3a3a4a); background: var(--border-hover, #3a3a4a); }
.btn-primary { background: var(--accent); color: #000000; border-color: var(--accent); }
.btn-primary:hover { background: #00cc6a; border-color: #00cc6a; }
.btn-ghost { background: transparent; }
.btn-ghost:hover { background: var(--surface-alt); }
.btn-danger { background: var(--danger-dim); color: var(--danger); border-color: var(--danger); }
.btn-danger:hover { background: var(--danger); color: #ffffff; }

.theme-toggle {
  width: 34px; height: 34px; border-radius: 4px;
  background: var(--input); border: 1px solid var(--border);
  color: var(--text); cursor: pointer; display: flex; align-items: center; justify-content: center;
  font-size: 1rem;
}

/* ===== Quick Add Bar ===== */
.quick-add {
  background: var(--surface);
  border-bottom: 1px solid var(--border);
  padding: 0.875rem 2rem;
  display: flex; gap: 0.5rem; align-items: center; flex-wrap: wrap;
  position: sticky; top: 3.5rem; z-index: 90;
  box-shadow: 0 2px 4px rgba(0,0,0,0.3);
}
.quick-add input {
  flex: 1; min-width: 240px;
  background: var(--input); border: 1px solid var(--border); color: var(--text);
  padding: 0.5rem 0.875rem; border-radius: 4px; font-family: inherit; font-size: 0.8rem;
}
.quick-add input:focus { outline: none; border-color: var(--accent); }

/* ===== Pulse Visualizer ===== */
.pulse-row {
  background: var(--surface);
  border-bottom: 1px solid var(--border);
  padding: 0.875rem 2rem;
  display: flex; align-items: center; gap: 1rem; flex-wrap: wrap;
}
.pulse-title { font-size: 0.7rem; text-transform: uppercase; letter-spacing: 0.1em; color: var(--muted); font-weight: bold; }
.pulse-canvas {
  flex: 1; min-width: 200px;
  background: var(--surface-alt); border: 1px solid var(--border); border-radius: 6px;
  height: 60px; display: block;
}
.pulse-dot { width: 10px; height: 10px; border-radius: 50%; }
.pulse-dot.live { background: var(--accent); box-shadow: 0 0 10px var(--accent); }
.pulse-dot.down { background: var(--danger); box-shadow: 0 0 10px var(--danger); }
.pulse-dot.cooldown { background: var(--warn); box-shadow: 0 0 10px var(--warn); }

/* ===== Charts Row ===== */
.charts-row {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 0.875rem;
  padding: 0.875rem 2rem;
}
.chart-card {
  background: var(--surface); border: 1px solid var(--border);
  border-radius: 6px; padding: 0.875rem;
}
.chart-title { font-size: 0.7rem; text-transform: uppercase; letter-spacing: 0.1em; color: var(--muted); margin-bottom: 0.5rem; font-weight: bold; }
.chart-canvas { width: 100%; height: 160px; background: var(--surface-alt); border-radius: 4px; display: block; }

/* ===== Fleet Table ===== */
.fleet-section { padding: 0.875rem 2rem; }
.section-title {
  display: flex; justify-content: space-between; align-items: center;
  font-size: 0.7rem; text-transform: uppercase; letter-spacing: 0.1em;
  color: var(--muted); font-weight: bold; margin-bottom: 0.5rem;
}
.table-wrap { overflow-x: auto; }
table { width: 100%; border-collapse: collapse; background: var(--surface); }
th {
  background: var(--surface-alt); color: var(--muted); text-align: left;
  padding: 0.5rem 0.75rem; font-size: 0.65rem; text-transform: uppercase; letter-spacing: 0.08em;
  border-bottom: 2px solid var(--border); white-space: nowrap;
}
td { padding: 0.5rem 0.75rem; border-bottom: 1px solid var(--border); font-size: 0.78rem; }
tr:hover { background: var(--surface-alt); }

.provider-cell { font-weight: bold; color: var(--text); }
.model-cell { font-family: inherit; color: var(--text); }
.model-upstream { font-size: 0.68rem; color: var(--muted); }
.status-badge {
  display: inline-flex; align-items: center; gap: 0.375rem;
  padding: 0.125rem 0.5rem; border-radius: 3px; font-size: 0.65rem; font-weight: bold;
  text-transform: uppercase; letter-spacing: 0.03em;
}
.status-live { color: var(--accent); background: var(--accent-dim); border: 1px solid rgba(0,255,136,0.3); }
.status-down { color: var(--danger); background: var(--danger-dim); border: 1px solid rgba(255,68,68,0.3); }
.status-cooldown { color: var(--warn); background: var(--warn-dim); border: 1px solid rgba(255,170,0,0.3); }
.status-outage { color: var(--danger); background: var(--danger-dim); border: 1px solid var(--danger); }
.status-dot { width: 6px; height: 6px; border-radius: 50%; }
.status-dot.live { background: var(--accent); box-shadow: 0 0 6px var(--accent); }
.status-dot.down { background: var(--danger); box-shadow: 0 0 6px var(--danger); }
.status-dot.cooldown { background: var(--warn); box-shadow: 0 0 6px var(--warn); }
.status-dot.outage { background: #888888; box-shadow: 0 0 6px #888888; }

.speed-pill {
  display: inline-flex; align-items: center; gap: 0.25rem;
  padding: 0.125rem 0.5rem; border-radius: 3px; font-size: 0.65rem; font-weight: bold;
}
.speed-fast { color: var(--accent); background: var(--accent-dim); }
.speed-slow { color: var(--warn); background: var(--warn-dim); }
.speed-dead { color: var(--danger); background: var(--danger-dim); }

.error-badge {
  display: inline-flex; align-items: center; gap: 0.375rem;
  padding: 0.125rem 0.5rem; border-radius: 3px; font-size: 0.65rem;
  color: var(--danger); background: var(--danger-dim); border: 1px solid var(--danger);
}
.explain-btn {
  background: transparent; border: 1px solid var(--info); color: var(--info);
  padding: 0.125rem 0.5rem; border-radius: 3px; font-size: 0.65rem;
  cursor: pointer; font-family: inherit;
}
.explain-btn:hover { background: var(--info); color: #ffffff; }

/* ===== Fuel Gauges ===== */
.gauges-row {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
  gap: 0.875rem;
  padding: 0.875rem 2rem;
}
.gauge-card {
  background: var(--surface); border: 1px solid var(--border);
  border-radius: 6px; padding: 0.875rem;
}
.gauge-title { font-size: 0.7rem; text-transform: uppercase; letter-spacing: 0.1em; color: var(--muted); margin-bottom: 0.5rem; font-weight: bold; }
.gauge-bar {
  height: 8px; background: var(--surface-alt); border-radius: 4px; overflow: hidden; margin-bottom: 0.25rem;
}
.gauge-fill { height: 100%; border-radius: 4px; transition: width 0.3s, background-color 0.3s; }
.gauge-fill.good { background: var(--accent); }
.gauge-fill.warn { background: var(--warn); }
.gauge-fill.bad { background: var(--danger); }
.gauge-value { font-size: 0.7rem; color: var(--muted); }

/* ===== Ticker ===== */
.ticker-section { padding: 0 2rem 1rem 2rem; }
.ticker-title { font-size: 0.7rem; text-transform: uppercase; letter-spacing: 0.1em; color: var(--muted); margin-bottom: 0.5rem; font-weight: bold; }
.ticker-list {
  max-height: 120px; overflow-y: auto;
  background: var(--surface-alt); border: 1px solid var(--border);
  border-radius: 4px; padding: 0.5rem;
}
.ticker-item {
  display: flex; justify-content: space-between; padding: 0.25rem 0;
  border-bottom: 1px solid var(--border); font-size: 0.7rem;
}
.ticker-item:last-child { border-bottom: none; }
.ticker-ok { color: var(--accent); }
.ticker-bad { color: var(--danger); }

/* ===== Modal ===== */
.modal {
  display: none; position: fixed; top: 0; left: 0; width: 100%; height: 100%;
  background: rgba(5,5,8,0.9); z-index: 1000; align-items: center; justify-content: center;
}
.modal.active { display: flex; }
.modal-content {
  background: var(--surface); border: 1px solid var(--border);
  padding: 2rem; border-radius: 8px; width: 90%; max-width: 560px;
  box-shadow: 0 20px 60px rgba(0,0,0,0.6);
}
.modal-header { display: flex; justify-content: space-between; align-items: center; margin-bottom: 1.5rem; }
.modal-title { font-size: 1rem; font-weight: bold; color: var(--text); }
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
.alert-error { background: var(--danger-dim); color: var(--danger); border: 1px solid var(--danger); }
.alert-success { background: var(--accent-dim); color: #000000; border: 1px solid var(--accent); }

/* ===== Toast ===== */
.toast {
  position: fixed; bottom: 1.5rem; left: 50%; transform: translateX(-50%);
  background: var(--surface); border: 1px solid var(--border); color: var(--text);
  padding: 0.75rem 1.5rem; border-radius: 6px; z-index: 2000;
  box-shadow: 0 10px 40px rgba(0,0,0,0.5); display: none;
}

/* ===== Instructions Banner ===== */
.instructions {
  background: var(--surface-alt);
  border: 1px solid var(--border);
  border-left: 4px solid var(--accent);
  padding: 1rem 2rem; margin: 0.875rem 2rem 0 2rem;
  border-radius: 6px; color: var(--text); font-size: 0.85rem; line-height: 1.6;
}
.instructions strong { color: var(--text); }
.instructions ul { margin: 0.5rem 0 0 0; padding-left: 1.2rem; }
.instructions li { margin-bottom: 0.5rem; }
.instructions code {
  background: var(--input); padding: 0 0.25rem; border-radius: 3px;
  font-size: 0.8rem; color: var(--accent);
}

/* ===== Bulk Import Modal ===== */
.bulk-results {
  max-height: 200px;
  overflow-y: auto;
  background: var(--surface-alt);
  border: 1px solid var(--border);
  border-radius: 4px;
  margin-top: 1rem;
}
.bulk-result-row {
  display: flex;
  justify-content: space-between;
  padding: 0.375rem 0.5rem;
  border-bottom: 1px solid var(--border);
  font-size: 0.725rem;
}
.bulk-result-row:last-child { border-bottom: none; }
.bulk-result-line { color: var(--muted); font-family: inherit; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.bulk-result-status { font-weight: bold; font-size: 0.65rem; text-transform: uppercase; }
.status-added { color: var(--accent); }
.status-skipped { color: var(--warn); }
.status-error { color: var(--danger); }
.bulk-summary {
  display: flex; gap: 1rem; margin-bottom: 1rem; font-size: 0.75rem;
}
.bulk-stat { color: var(--muted); }
.bulk-stat b { color: var(--text); }

/* ===== Warning Banner ===== */
.warning-banner {
  background: var(--danger-dim);
  border: 1px solid var(--danger);
  border-left: 4px solid var(--danger);
  padding: 0.875rem 2rem; margin: 0.875rem 2rem 0 2rem;
  border-radius: 6px; color: var(--danger); font-size: 0.85rem; line-height: 1.5;
  display: flex; align-items: center; gap: 0.5rem;
}
.warning-banner code {
  background: rgba(0,0,0,0.2); padding: 0 0.25rem; border-radius: 3px; font-size: 0.8rem;
}

/* ===== Toggle Switch ===== */
.toggle-switch {
  position: relative; display: inline-block; width: 44px; height: 24px;
  margin-left: 0.5rem;
}
.toggle-switch input { opacity: 0; width: 0; height: 0; }
.toggle-slider {
  position: absolute; cursor: pointer; top: 0; left: 0; right: 0; bottom: 0;
  background: var(--border); transition: 0.2s; border-radius: 24px;
}
.toggle-slider:before {
  position: absolute; content: ""; height: 18px; width: 18px;
  left: 3px; bottom: 3px; background: var(--text); transition: 0.2s; border-radius: 50%;
}
input:checked + .toggle-slider { background: var(--accent); }
input:checked + .toggle-slider:before { transform: translateX(20px); }

@keyframes pulse {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.4; }
}
@media (max-width: 768px) {
  .charts-row { grid-template-columns: 1fr; }
  .header { flex-direction: column; align-items: stretch; }
  .controls { justify-content: center; width: 100%; }
}
</style>
</head>
<body>
<div class="header">
  <div class="brand">
    <div class="dot" id="statusDot"></div>
    <span>unstar</span><span class="dim">· Control Tower</span>
  </div>
  <div class="controls">
    <button class="btn btn-ghost" onclick="refresh()">↻ Refresh</button>
    <div class="toggle-switch">
      <input type="checkbox" id="probeToggle" checked onchange="toggleProbing()">
      <div class="toggle-slider"></div>
    </div>
    <span id="probeLabel" style="font-size:0.7rem;color:var(--muted);margin-left:0.375rem;">Probing: ON</span>
    <button class="theme-toggle" id="themeToggle" title="Toggle dark/light">🌙</button>
  </div>
</div>

<div class="quick-add">
  <span style="font-size:0.7rem;color:var(--muted);text-transform:uppercase;letter-spacing:0.1em;">Quick Add</span>
  <input type="text" id="quickAddInput" placeholder="Paste any API key or local/sandbox URL… (sk-or-v1-…, gsk_…, nvapi-…, http://…)">
  <button class="btn btn-primary" onclick="quickAdd()">Detect & Add</button>
  <button class="btn btn-ghost" onclick="openBulkModal()">Bulk Paste</button>
  <button class="btn btn-ghost" onclick="wireOpenCode()">Wire OpenCode</button>
</div>

<div class="pulse-row">
  <div class="pulse-title">Live Routing Pulse</div>
  <canvas id="pulseCanvas" class="pulse-canvas"></canvas>
  <div style="flex:1;display:flex;flex-direction:column;justify-content:center;gap:0.25rem;">
    <div><span class="pulse-dot live"></span> <span>Live</span></div>
    <div><span class="pulse-dot down"></span> <span>Down</span></div>
    <div><span class="pulse-dot cooldown"></span> <span>Cooldown</span></div>
  </div>
</div>

<div class="gauges-row">
  <div class="gauge-card">
    <div class="gauge-title">Providers</div>
    <div class="gauge-bar"><div class="gauge-fill good" id="gaugeProviders" style="width:0%"></div></div>
    <div class="gauge-value" id="gaugeProvidersText">0</div>
  </div>
  <div class="gauge-card">
    <div class="gauge-title">Live Models</div>
    <div class="gauge-bar"><div class="gauge-fill good" id="gaugeLive" style="width:0%"></div></div>
    <div class="gauge-value" id="gaugeLiveText">0</div>
  </div>
  <div class="gauge-card">
    <div class="gauge-title">Down / Outage</div>
    <div class="gauge-bar"><div class="gauge-fill bad" id="gaugeDown" style="width:0%"></div></div>
    <div class="gauge-value" id="gaugeDownText">0</div>
  </div>
</div>

<div class="charts-row">
  <div class="chart-card">
    <div class="chart-title">TTFT Latency (ms)</div>
    <canvas id="ttftChart" class="chart-canvas"></canvas>
  </div>
  <div class="chart-card">
    <div class="chart-title">Tokens / Sec</div>
    <canvas id="tpsChart" class="chart-canvas"></canvas>
  </div>
</div>

<div class="fleet-section">
  <div class="section-title">
    <span>Live Fleet</span>
    <span id="fleetCount">0 models</span>
  </div>
  <div class="table-wrap">
    <table id="fleetTable">
      <thead>
        <tr>
          <th>Provider</th>
          <th>Model</th>
          <th>Status</th>
          <th>Speed</th>
          <th>TTFT</th>
          <th>Context</th>
          <th>Tools</th>
          <th>Quota</th>
          <th>Error</th>
          <th>Action</th>
        </tr>
      </thead>
      <tbody id="fleetBody"></tbody>
    </table>
  </div>
</div>

<div class="ticker-section">
  <div class="ticker-title">Live Request Ticker</div>
  <div class="ticker-list" id="tickerList"></div>
</div>

<div class="instructions">
  <strong>👋 Welcome to unstar Control Tower</strong>
  <ul>
    <li><strong>Bookmark this page</strong> — press <code>Ctrl+D</code> now so you can open your AI control panel anytime.</li>
    <li><strong>Keep the terminal window open</strong> (minimize it) — <code>unstar</code> runs in the background 24/7 testing models.</li>
    <li><strong>Quick Add:</strong> Paste an API key (<code>sk-or-v1-…</code>, <code>gsk_…</code>, <code>nvapi-…</code>) or a local/sandbox URL (<code>http://localhost:11434/v1</code>) and click Detect &amp; Add.</li>
    <li>Models turn <span style="color:var(--accent)">🟢 live</span> after a 1-token micro-probe, <span style="color:var(--danger)">🔴 down</span> on failure, or <span style="color:var(--warn)">🟡 cooldown</span> on rate limit.</li>
    <li><strong>Wire OpenCode:</strong> Adds unstar as a provider in OpenCode so subagents use <code>role/auto</code>, <code>role/boss</code>, etc.</li>
  </ul>
</div>

<div class="warning-banner">
  ⚠️ <strong>Keep this terminal window open!</strong> If you close it, <code>unstar</code> stops testing models.
  <strong>Minimize instead of closing.</strong> If you close it by accident, just run <code>.\target\release\unstar.exe</code> again.
</div>

<div class="modal" id="explainModal">
  <div class="modal-content">
    <div class="modal-header">
      <div class="modal-title">Why is this failing?</div>
      <button class="close-btn" onclick="closeExplainModal()">×</button>
    </div>
    <div id="explainError" class="alert alert-error" style="display:none;"></div>
    <div id="explainContent" style="font-size:0.85rem;line-height:1.6;"></div>
    <div class="modal-actions">
      <button class="btn btn-ghost" onclick="closeExplainModal()">Close</button>
    </div>
  </div>
</div>

<div class="modal" id="bulkModal">
  <div class="modal-content">
    <div class="modal-header">
      <div class="modal-title">Bulk Import APIs</div>
      <button class="close-btn" onclick="closeBulkModal()">×</button>
    </div>
    <div id="bulkAlert" class="alert alert-error"></div>
    <div class="form-group">
      <label>Paste one API key or URL per line</label>
      <textarea id="bulkInput" rows="10" placeholder="sk-or-v1-abc123...
gsk_def456...
nvapi-ghi789...
http://localhost:11434/v1
OpenRouter: sk-or-v1-xyz...
Ollama: http://127.0.0.1:11434/v1"></textarea>
      <div style="font-size:0.675rem;color:var(--muted);margin-top:0.25rem;">
        Supports: sk-or-v1-… (OpenRouter), gsk_… (Groq), nvapi-… (NVIDIA NIM), http://… URLs, or "Name: value" format. Lines starting with # are ignored.
      </div>
    </div>
    <div id="bulkResults" class="bulk-results" style="display:none;"></div>
    <div class="modal-actions">
      <button class="btn btn-ghost" onclick="closeBulkModal()">Cancel</button>
      <button class="btn btn-primary" onclick="submitBulkImport()">Import All</button>
    </div>
  </div>
</div>

<div class="toast" id="toast"></div>

<script>
// ===== State =====
let providers = [];
let models = [];
let statusFilter = 'all';
let searchQuery = '';
let probingEnabled = true;
let pulseCtx, pulseAnimId;
let ttftChart, tpsChart;
let ttftHistory = [], tpsHistory = [];
let MAX_HISTORY = 60;
let eventSource = null;

// ===== Toast =====
function toast(msg, type='info') {
  const t = document.getElementById('toast');
  t.textContent = msg;
  t.style.background = type === 'success' ? 'var(--accent-dim)' : 'var(--surface)';
  t.style.color = type === 'success' ? '#000000' : 'var(--text)';
  t.style.borderColor = type === 'success' ? 'rgba(0,255,136,0.3)' : 'var(--border)';
  t.style.display = 'block';
  setTimeout(() => { t.style.display = 'none'; }, 3000);
}

// ===== Theme =====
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

// ===== Probing Toggle =====
function toggleProbing() {
  probingEnabled = document.getElementById('probeToggle').checked;
  document.getElementById('probeLabel').textContent = 'Probing: ' + (probingEnabled ? 'ON' : 'OFF');
  toast(probingEnabled ? 'Probing enabled' : 'Probing paused');
}

// ===== Load Data =====
async function load() {
  if (!probingEnabled) return;
  try {
    const [pRes, mRes] = await Promise.all([
      fetch('/api/providers'),
      fetch('/api/models')
    ]);
    providers = await pRes.json();
    models = await mRes.json();
    updateStats();
    renderFleet();
    renderTicker();
    updatePulse();
    updateCharts();
  } catch (e) {
    console.error('load failed', e);
    toast('Failed to load dashboard data. Is unstar running?', 'error');
  }
}

async function refresh() {
  toast('Refreshing…');
  load();
}

function updateStats() {
  const live = models.filter(m => m.status === 'live').length;
  const down = models.filter(m => m.status !== 'live').length;
  document.getElementById('gaugeProvidersText').textContent = providers.length;
  document.getElementById('gaugeLiveText').textContent = live;
  document.getElementById('gaugeDownText').textContent = down;
  document.getElementById('fleetCount').textContent = models.length + ' models';

  // Gauge bars
  const total = providers.length || 1;
  document.getElementById('gaugeProviders').style.width = '100%';
  document.getElementById('gaugeLive').style.width = ((live / models.length) * 100) + '%';
  document.getElementById('gaugeDown').style.width = ((down / models.length) * 100) + '%';

  const dot = document.getElementById('statusDot');
  const anyLive = models.some(m => m.status === 'live');
  dot.className = 'dot ' + (anyLive ? 'live' : 'down');
}

function renderFleet() {
  const tbody = document.getElementById('fleetBody');
  tbody.innerHTML = '';
  const q = searchQuery.toLowerCase();
  const filtered = models.filter(m => {
    const match = !q || m.id.toLowerCase().includes(q) || (m.provider||'').toLowerCase().includes(q);
    return match;
  });
  if (filtered.length === 0) {
    tbody.innerHTML = `<tr><td colspan="10" style="text-align:center;color:var(--muted);padding:2rem;">No models. Add a provider via Quick Add above.</td></tr>`;
    return;
  }
  for (const m of filtered) {
    const tr = document.createElement('tr');
    const statusClass = m.status === 'live' ? 'status-live' : (m.status === 'cooldown' ? 'status-cooldown' : (m.status === 'outage' ? 'status-outage' : 'status-down'));
    const dotClass = m.status === 'live' ? 'live' : (m.status === 'cooldown' ? 'cooldown' : (m.status === 'outage' ? 'outage' : 'down'));
    const ttft = m.avg_ttft_ms != null ? m.avg_ttft_ms.toFixed(0) + 'ms' : '—';
    const ctx = m.context_length != null ? m.context_length.toLocaleString() : '—';
    const tools = m.supports_tools ? '✓' : '✗';
    const tps = m.avg_tps != null ? m.avg_tps.toFixed(1) : 0;
    const speedClass = tps > 20 ? 'speed-fast' : (tps > 5 ? 'speed-slow' : 'speed-dead');
    const speedText = tps > 20 ? '⚡ ' + tps + ' t/s' : (tps > 5 ? '🐌 ' + tps + ' t/s' : '💀 dead');
    const quota = m.remaining_requests != null ? m.remaining_requests.toLocaleString() : '—';
    const errorHtml = m.reason || m.outage_reported
      ? `<span class="error-badge">${escapeHtml(m.reason || m.outage_reported)}</span> <button class="explain-btn" onclick="explainError('${escapeHtml(m.reason || m.outage_reported)}')">Why?</button>`
      : '—';
    tr.innerHTML = `
      <td><div class="provider-cell">${escapeHtml(m.provider)}</div></td>
      <td><div class="model-cell">${escapeHtml(m.id)}</div><div class="model-upstream">${escapeHtml(m.upstream_id||'')}</div></td>
      <td><span class="status-badge ${statusClass}"><span class="status-dot ${dotClass}"></span>${escapeHtml(m.status)}</span></td>
      <td><span class="speed-pill ${speedClass}">${speedText}</span></td>
      <td>${ttft}</td>
      <td>${ctx}</td>
      <td style="text-align:center">${tools}</td>
      <td>${quota}</td>
      <td>${errorHtml}</td>
      <td>
        <button class="btn btn-danger" style="padding:0.25rem 0.5rem;font-size:0.7rem;" onclick="removeProvider('${escapeHtml(m.provider)}')">Remove</button>
      </td>
    `;
    tbody.appendChild(tr);
  }
}

function renderTicker() {
  const list = document.getElementById('tickerList');
  list.innerHTML = '';
  // Fetch recent ticker from server
  fetch('/api/models').then(r => r.json()).then(ms => {
    // Show last 8 models as pseudo-ticker
    const recent = ms.slice(0, 8);
    for (const m of recent) {
      const div = document.createElement('div');
      div.className = 'ticker-item';
      div.innerHTML = `
        <span>${escapeHtml(m.id)}</span>
        <span class="${m.status === 'live' ? 'ticker-ok' : 'ticker-bad'}">${m.status}</span>
      `;
      list.appendChild(div);
    }
  });
}

function escapeHtml(s) { return (s ?? '').replace(/[&<>"']/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":"&#39;"}[c])); }

// ===== Bulk Import =====
function openBulkModal() {
  document.getElementById('bulkModal').classList.add('active');
  document.getElementById('bulkAlert').style.display = 'none';
  document.getElementById('bulkInput').value = '';
  document.getElementById('bulkResults').style.display = 'none';
  document.getElementById('bulkResults').innerHTML = '';
}
function closeBulkModal() { document.getElementById('bulkModal').classList.remove('active'); }

async function submitBulkImport() {
  const input = document.getElementById('bulkInput').value;
  if (!input.trim()) { toast('Paste some keys or URLs first'); return; }
  const lines = input.split('\n');
  
  try {
    const res = await fetch('/api/providers/bulk', {
      method: 'POST',
      headers: {'Content-Type': 'application/json'},
      body: JSON.stringify({ lines })
    });
    if (!res.ok) { toast('Bulk import failed.', 'error'); return; }
    const data = await res.json();
    
    // Show results
    const resultsEl = document.getElementById('bulkResults');
    const s = data.summary;
    let html = `<div class="bulk-summary">`;
    html += `<div class="bulk-stat">Total: <b>${s.total}</b></div>`;
    html += `<div class="bulk-stat">Added: <b style="color:var(--accent)">${s.added}</b></div>`;
    html += `<div class="bulk-stat">Skipped: <b style="color:var(--warn)">${s.skipped}</b></div>`;
    html += `<div class="bulk-stat">Errors: <b style="color:var(--danger)">${s.errors}</b></div>`;
    html += `</div>`;
    
    for (const r of data.results) {
      const statusClass = r.status === 'added' ? 'status-added' : (r.status === 'skipped' ? 'status-skipped' : 'status-error');
      const lineText = r.line.length > 60 ? r.line.substring(0, 57) + '...' : r.line;
      html += `<div class="bulk-result-row">`;
      html += `<span class="bulk-result-line" title="${escapeHtml(r.line)}">${escapeHtml(lineText)}</span>`;
      html += `<span class="bulk-result-status ${statusClass}">${r.status}</span>`;
      if (r.reason) html += `<span style="color:var(--muted);font-size:0.65rem;">${escapeHtml(r.reason)}</span>`;
      html += `</div>`;
    }
    
    resultsEl.innerHTML = html;
    resultsEl.style.display = 'block';
    
    toast(`Bulk import: ${s.added} added, ${s.skipped} skipped, ${s.errors} errors`, s.errors === 0 ? 'success' : 'info');
    
    // Refresh data after a moment
    setTimeout(() => load(), 1000);
    
  } catch (e) {
    toast('Network error during bulk import.', 'error');
  }
}

// ===== Quick Add =====
async function quickAdd() {
  const input = document.getElementById('quickAddInput').value.trim();
  if (!input) { toast('Enter a key or URL'); return; }
  try {
    const res = await fetch('/api/providers/detect', {
      method: 'POST',
      headers: {'Content-Type': 'application/json'},
      body: JSON.stringify({ input })
    });
    if (!res.ok) { toast('Could not detect provider from that input.', 'error'); return; }
    const det = await res.json();
    // Fill a modal or auto-add
    const addRes = await fetch('/api/providers', {
      method: 'POST',
      headers: {'Content-Type': 'application/json'},
      body: JSON.stringify({
        name: det.name,
        base_url: det.base_url,
        keys: det.keys,
        free_suffix: det.free_suffix,
        ephemeral: det.ephemeral,
        enabled: true
      })
    });
    if (!addRes.ok) { toast('Provider already exists or failed to add.', 'error'); return; }
    document.getElementById('quickAddInput').value = '';
    toast('Added ' + det.name + ' — verifying models…');
    load();
  } catch (e) {
    toast('Error adding provider.', 'error');
  }
}

async function wireOpenCode() {
  try {
    const res = await fetch('/api/wire-opencode', {
      method: 'POST',
      headers: {'Content-Type': 'application/json'}
    });
    if (res.ok) {
      const data = await res.json().catch(() => ({}));
      toast(data.message || 'OpenCode wired successfully! Check ~/.config/opencode/opencode.json', 'success');
    } else {
      const text = await res.text().catch(() => 'Unknown error');
      toast('Failed to wire OpenCode: ' + text, 'error');
    }
  } catch (e) {
    toast('Network error wiring OpenCode: ' + e.message, 'error');
  }
}

// ===== Remove Provider =====
async function removeProvider(name) {
  if (!confirm('Remove provider "' + name + '"?')) return;
  try {
    const res = await fetch('/api/providers/' + encodeURIComponent(name), { method: 'DELETE' });
    if (!res.ok) { toast('Failed to remove.', 'error'); return; }
    toast('Provider removed.');
    load();
  } catch (e) {
    toast('Network error.', 'error');
  }
}

// ===== Explain Error =====
async function explainError(errorMsg) {
  const content = document.getElementById('explainContent');
  const alert = document.getElementById('explainError');
  alert.style.display = 'none';
  content.textContent = 'Asking fastest model to explain…';
  document.getElementById('explainModal').classList.add('active');
  try {
    const res = await fetch('/api/diagnose-error', {
      method: 'POST',
      headers: {'Content-Type': 'application/json'},
      body: JSON.stringify({ error: errorMsg })
    });
    if (res.ok) {
      const data = await res.json();
      content.textContent = data.diagnosis + '\n\n' + data.suggested_action;
    } else {
      content.textContent = 'Could not get diagnosis.';
    }
  } catch (e) {
    content.textContent = 'Diagnosis unavailable.';
  }
}
function closeExplainModal() { document.getElementById('explainModal').classList.remove('active'); }

// ===== Pulse Visualizer (Canvas) =====
function updatePulse() {
  const canvas = document.getElementById('pulseCanvas');
  if (!canvas) return;
  const ctx = canvas.getContext('2d');
  const dpr = window.devicePixelRatio || 1;
  const rect = canvas.getBoundingClientRect();
  canvas.width = rect.width * dpr;
  canvas.height = rect.height * dpr;
  ctx.scale(dpr, dpr);
  const w = rect.width;
  const h = rect.height;
  ctx.clearRect(0, 0, w, h);

  const liveCount = models.filter(m => m.status === 'live').length;
  const downCount = models.filter(m => m.status === 'down').length;
  const total = models.length || 1;

  // Draw pulsing nodes
  const nodeCount = Math.min(total, 8);
  for (let i = 0; i < nodeCount; i++) {
    const x = (i / Math.max(nodeCount - 1, 1)) * (w - 40) + 20;
    const y = h / 2 + (Math.sin(Date.now() / 500 + i) * 8);
    const isLive = i < liveCount;
    ctx.fillStyle = isLive ? 'var(--accent)' : 'var(--danger)';
    ctx.beginPath();
    ctx.arc(x, y, 4, 0, Math.PI * 2);
    ctx.fill();
    // Pulse ring
    const pulse = (Math.sin(Date.now() / 300 + i * 2) + 1) / 2;
    ctx.strokeStyle = isLive ? 'rgba(0,255,136,0.4)' : 'rgba(255,68,68,0.4)';
    ctx.lineWidth = 2;
    ctx.beginPath();
    ctx.arc(x, y, 6 + pulse * 4, 0, Math.PI * 2);
    ctx.stroke();
  }
  // Connection line
  ctx.strokeStyle = 'rgba(255,255,255,0.1)';
  ctx.lineWidth = 1;
  ctx.beginPath();
  ctx.moveTo(20, h/2);
  for (let i = 0; i < nodeCount; i++) {
    const x = (i / Math.max(nodeCount - 1, 1)) * (w - 40) + 20;
    const y = h / 2 + (Math.sin(Date.now() / 500 + i) * 8);
    ctx.lineTo(x, y);
  }
  ctx.stroke();
  requestAnimationFrame(updatePulse);
}

// ===== Charts (Canvas) =====
function updateCharts() {
  drawChart('ttftChart', ttftHistory, 'var(--info)', 'TTFT (ms)');
  drawChart('tpsChart', tpsHistory, 'var(--accent)', 'TPS');
  // Append current values
  const liveModels = models.filter(m => m.status === 'live');
  const avgTTFT = liveModels.length ? liveModels.reduce((a,m) => a + (m.avg_ttft_ms || 0), 0) / liveModels.length : 0;
  const avgTPS = liveModels.length ? liveModels.reduce((a,m) => a + (m.avg_tps || 0), 0) / liveModels.length : 0;
  ttftHistory.push(avgTTFT);
  tpsHistory.push(avgTPS);
  if (ttftHistory.length > MAX_HISTORY) ttftHistory.shift();
  if (tpsHistory.length > MAX_HISTORY) tpsHistory.shift();
}

function drawChart(id, history, color, label) {
  const canvas = document.getElementById(id);
  if (!canvas) return;
  const ctx = canvas.getContext('2d');
  const dpr = window.devicePixelRatio || 1;
  const rect = canvas.getBoundingClientRect();
  canvas.width = rect.width * dpr;
  canvas.height = rect.height * dpr;
  ctx.scale(dpr, dpr);
  const w = rect.width;
  const h = rect.height;
  ctx.clearRect(0, 0, w, h);

  if (history.length < 2) return;
  const max = Math.max(...history, 1);
  ctx.strokeStyle = color;
  ctx.lineWidth = 2;
  ctx.beginPath();
  for (let i = 0; i < history.length; i++) {
    const x = (i / (history.length - 1)) * w;
    const y = h - (history[i] / max) * (h - 10);
    if (i === 0) ctx.moveTo(x, y);
    else ctx.lineTo(x, y);
  }
  ctx.stroke();

  // Fill gradient
  const gradient = ctx.createLinearGradient(0, 0, 0, h);
  gradient.addColorStop(0, color + '40');
  gradient.addColorStop(1, 'transparent');
  ctx.fillStyle = gradient;
  ctx.lineTo(w, h);
  ctx.lineTo(0, h);
  ctx.fill();
}

// ===== SSE Events =====
function initSSE() {
  if (!!window.EventSource) {
    eventSource = new EventSource('/api/events');
    eventSource.onmessage = (e) => {
      // Heartbeat - refresh data periodically
      if (Math.random() < 0.3) load();
    };
    eventSource.onerror = () => {
      eventSource.close();
      eventSource = null;
      setTimeout(initSSE, 5000);
    };
  }
}

// ===== Search =====
document.getElementById('quickAddInput').addEventListener('keypress', (e) => {
  if (e.key === 'Enter') quickAdd();
});

// ===== Init =====
document.addEventListener('DOMContentLoaded', () => {
  initTheme();
  load();
  setInterval(load, 10000);
  updatePulse();
  setInterval(updateCharts, 2000);
  initSSE();

  // Bookmark reminder
  if (!localStorage.getItem('unstar_bookmarked')) {
    setTimeout(() => {
      toast('🔖 Bookmark this page (Ctrl+D) for instant access to your AI control panel.', 'info');
    }, 2000);
  }
});
</script>
</body>
</html>"#;

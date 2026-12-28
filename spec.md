# unstar Specification v2.2 — Information Provider & Keeper of Secrets

## Overview & Dual Identity

`unstar` is a **local API information provider and secret keeper** — a single-binary Rust daemon that sits on your laptop and holds two jobs:

### Job 1: Information Provider (The "MCP-like" Role)

Your AI applications (OpenCode, custom scripts, subagents) already know what model they want for each task. `unstar` does NOT pick models. `unstar` does NOT route requests. `unstar` tells them **which models actually work right now, which are free, their availability, speed, quota remaining, capabilities, and estimated costs** — so your system can make the best decision without checking all this itself.

Think of `unstar` like a weather app for AI models: you don't ask it to pick your clothes, you ask it "is it raining? how cold? how windy?" `unstar` checks each model, sees if it's up or down, how fast it answers, if it's free or rate-limited, what it costs, and gives you a dashboard + API with all that info.

### Job 2: Keeper of Secrets (The "Copy-Paste" Role)

`unstar` is also a **local secret store** for your API keys and URLs. It's better than a Google Doc for this purpose — purpose-built for API keys, local-only, always accessible, with copy-to-clipboard and masking. You paste your keys once, `unstar` keeps them safe, and you can copy-paste them whenever you need them elsewhere.

**Everything stays on your laptop.** Nothing goes to the cloud except the AI providers you choose to call.

---

## What unstar IS and IS NOT

| unstar IS | unstar IS NOT |
|---|---|
| An information provider about API health, cost, availability | A request router or proxy |
| A local secret store for API keys/URLs | A cloud password manager |
| A model catalog with live status, quota, TTFT, TPS | A model selector (your apps pick) |
| A copy-paste-ready key vault | A billing or payment system |
| A self-healing, always-on local daemon | A service that needs daily babysitting |
| An exportable/importable config store for multi-device setup | A key manager you manually curate daily |

---

## Where Info Is Stored & How Testing Works

### Testing Cadence (Three Tiers)

| Tier | Frequency | Depth | Purpose |
|---|---|---|---|
| **Light Check** | Every 60 seconds | 1-token micro-probe + metadata check | Confirm models are alive, update TTFT/TPS |
| **Deep Check** | Every 15 minutes | Full provider `/v1/models` ingest + pruning | Discover new models, prune dead ones |
| **Deepest Check** | Every 24 hours | Deep check + external web status check | Detect provider-wide outages |

### Where It Tests

`unstar` tests models against **their actual provider endpoints**:

1. `GET {base_url}/models` — metadata check (0 tokens used)
2. `POST {base_url}/chat/completions` with `max_tokens: 1` — 1-token micro-probe

### What the Sync Cycle Does

```
Step 1 — Ingest metadata
  └─ Fetch models.dev registry for cost/context/tools info (public only, no keys sent)
  └─ Fetch each provider's /v1/models endpoint
  └─ Prune models that don't meet constraints

Step 2 — Micro-probe new/recovering models
  └─ 1-token probe to confirm live
  └─ Record TTFT and TPS
  └─ Parse x-ratelimit-remaining-* headers for quota

Step 3 — Automatic key removal
  └─ Remove keys/providers that repeatedly fail (auto-cleanup)

Step 4 — Daily quota reset at UTC midnight

Step 5 — Self-healing check
  └─ Detect broken config, warn user with simple fix instructions
```

### Automatic Removal of Dead Keys

When a provider or key repeatedly fails, `unstar` automatically removes it from the usable list. You don't clean up — `unstar` does it.

---

## Storage Architecture (Secret Keeper + Info Provider)

### In-Memory (RAM, While Running)

| Store | Contents |
|---|---|
| `providers` | Provider name → config (URL, keys, nickname, tags, quota, enabled) |
| `models` | Model ID → status, TTFT, TPS, quota, capabilities, cost estimate |
| `usable_models` | Models currently confirmed live and usable |
| `removed_keys` | Auto-removed keys with reason (audit history) |

### On Disk (Persistent Across Restarts)

| File | Location | Contents |
|---|---|---|
| `config.toml` | `~/.config/unstar/config.toml` | Provider configs, nicknames, tags, settings — **your secret store** |
| `opencode.json.bak` | `~/.config/unstar/opencode.json.bak` | Backup before wiring OpenCode |

### Export / Import (Multi-Device Secret Keeper)

Move your entire setup to another laptop:

- **Export:** `unstar export --file backup.toml` — all provider configs, nicknames, tags, settings to TOML
- **Import:** `unstar import --file backup.toml` — restore on new device
- **Format:** Human-readable TOML, your local backup of secrets

**Nothing is sent externally except to the AI providers you configure.** Models.dev is contacted for public metadata — no API keys are sent there.

---

## Information Provided (The MCP-like Value)

`unstar` exposes this via dashboard + API so your systems don't check it themselves:

### Per-Model Info
| Field | Description |
|---|---|
| `id` | Model identifier (provider/upstream) |
| `provider` | Hosting provider |
| `status` | live / down / cooldown / outage / removed |
| `avg_ttft_ms` | Average time-to-first-token |
| `ttft_p50/p95/p99` | Latency percentiles |
| `avg_tps` | Average tokens per second |
| `context_length` | Context window |
| `supports_tools` | Tool calling support |
| `remaining_requests` | Free quota requests left |
| `remaining_tokens` | Free quota tokens left |
| `cost_estimate_usd` | Estimated cost per 1k tokens if paid |
| `failure_reason` | Last error if down |
| `cooldown_until` | When eligible again |
| `last_success` | Last time it worked |
| `removed_at` | If auto-removed, when and why |

### Per-Provider Info (Secret Keeper Data)
| Field | Description |
|---|---|
| `name` | Provider identifier |
| `nickname` | User-friendly label |
| `tags` | User categories (personal, work, experimental) |
| `base_url` | API endpoint |
| `keys` | **The actual API keys (your secrets)** |
| `keys_count` | How many keys |
| `daily_usage` | Requests today |
| `remaining_requests` | Quota remaining |
| `enabled` | Active or not |
| `last_verified` | Last successful probe |

### Comparison Data
`unstar` compares models side by side so your system can choose:
- "Model A is faster but Model B has more context"
- "Model C is free but cooldown until 3pm"
- "Model D costs $0.00/1k tokens (free tier)"

---

## Dashboard Design (Quant/Trading Terminal Style)

### Design Philosophy

Dashboard at `http://127.0.0.1:8080/dashboard` — quant/finance terminal look: OpenRouter model info page, Bloomberg Terminal, crypto trading dashboard. Dark theme with neon accents, dense data, real-time.

### Color Theory

#### Dark Theme ("Neon Terminal")

| Element | Color | Hex | Psychology |
|---|---|---|---|
| Background | Deep space | `#0a0a0f` | Night/coding feel |
| Surface | Charcoal slate | `#161625` | Subtle separation |
| Border | Muted slate | `#2a2a3e` | Structure |
| Primary Text | Off-white | `#e8e8f0` | Readable |
| Muted Text | Slate gray | `#8a8a9e` | Secondary info |
| **Neon Green** | Live / Usable | `#00ff88` | Positive, healthy |
| **Neon Cyan** | Info / Active | `#00d4ff` | Neutral active |
| **Neon Magenta** | Special / Premium | `#ff00ff` | Role aliases |
| **Neon Yellow** | Warning / Cooldown | `#ffd700` | Caution, temporary |
| **Neon Red** | Down / Error | `#ff3333` | Danger, failure |
| **Neon Orange** | Outage / Removed | `#ff8c00` | Provider problem |

#### Light Theme ("Clean Office")

| Element | Color | Hex |
|---|---|---|
| Background | Paper white | `#fafafa` |
| Surface | Light gray | `#f0f0f5` |
| Border | Soft gray | `#d0d0d8` |
| Primary Text | Slate | `#2a2a3e` |
| Accent Blue | Primary | `#2563eb` |
| Accent Green | Live | `#10b981` |
| Accent Red | Down / Error | `#ef4444` |
| Accent Amber | Warning | `#f59e0b` |

### Required Visual Elements

#### 1. Animated Pulse Visualizer (Canvas)
- Animated dots per model: 🟢 Live, 🔴 Down, 🟡 Cooldown, 🔶 Removed
- Pulsing ring around live dots
- Hover tooltip with model info

#### 2. Fuel Gauges (Per Provider)
- Progress bars for remaining free quota %
- Zones: 🟢 >50%, 🟡 10-50%, 🔴 <10%

#### 3. Area Charts (Historical)
- TTFT latency, TPS, quota burn over last hour / 24h / 7d
- Per-minute for 24h, per-hour for 7d

#### 4. Fleet Table (Dense Grid)
- Provider, Model, Status badge, Speed pill, TTFT, Context, Tools, Quota, Cost, Error, Last Verified
- Sortable, searchable, filterable
- Removed models shown separately (grayed, with reason)

#### 5. Quick Add Bar
- Text input for key or URL
- "Detect & Add" — auto-detects provider
- "Bulk Paste" — import many keys at once
- "Wire OpenCode" — one-time setup

#### 6. Secret Reveal & Copy
- Keys shown as `****` by default
- Reveal toggle (eye icon) per provider
- Copy-to-clipboard button (clears after 5 seconds)

#### 7. Dark/Light Mode Toggle
- Persisted to localStorage

---

## Bulk Import UX (Enhanced)

- Large textarea (15 rows), monospace font
- Example text pre-filled with supported formats
- Real-time preview: "X lines detected, Y look valid"
- Paste from Google Docs, Excel, Notion
- Per-line validation: inline green/red indicators
- "Import All" → results table: ✅ Added / ⚠️ Skipped / ❌ Error
- Color-coded summary banner
- Auto-refresh after import

---

## Key Management (Secret Keeper Features)

### Key Masking
- Keys shown as `****` by default
- Reveal toggle per provider
- Copy to clipboard (auto-clear after 5s)

### Key Organization (Editable in Dashboard)
- **Nickname:** "My OpenRouter", "Work NVIDIA", "Ollama Local"
- **Tags:** "personal", "work", "experimental", "free-tier"
- **Inline edit** — no config file editing

### Automatic Removal
- Repeatedly failing keys auto-removed from usable list
- Removed keys kept in history with reason
- Re-add manually anytime

---

## Self-Healing & Error Communication

- Auto-disables broken providers gracefully
- Toast: "Something stopped working. Click here to fix."
- **5-year-old-level instructions:**
  1. "Your key might be old. Get a new one and paste it in the dashboard."
  2. "OpenCode lost connection. Click 'Wire OpenCode' again."
  3. "The provider is down. Try a different one."
- Dashboard warning banner with "Fix It" button

---

## OpenCode Integration

### One-Time Setup

- `unstar wire opencode` (CLI) or dashboard button → patches `~/.config/opencode/opencode.json`
- Adds `provider.unstar` at `http://127.0.0.1:8080/v1`
- Backs up original as `.bak`
- **Done once** — OpenCode queries `http://127.0.0.1:8080/v1/models` for live model info

### Ongoing Behavior

- `unstar` does not continuously rewrite `opencode.json` (role mapping is in OpenCode/apps)
- `unstar` reports sync breaks via dashboard warning banner

---

## API Endpoints

| Method | Path | Description |
|---|---|---|
| GET | `/` / `/dashboard` | Dashboard HTML |
| GET | `/v1/models` | List active, usable models (OpenAI-compatible info) |
| GET | `/v1/fleet/status` | Snapshot: live count, total, usable models |
| GET | `/health` | Health check |
| GET | `/status` | Daemon status dashboard |
| GET | `/api/providers` | All providers with secrets (masked in UI) |
| GET | `/api/providers/usable` | Only currently usable providers/models |
| POST | `/api/providers` | Add single provider |
| POST | `/api/providers/detect` | Smart key/URL auto-detect |
| POST | `/api/providers/bulk` | Bulk import |
| DELETE | `/api/providers/:name` | Remove provider |
| GET | `/api/models` | All models with status and metrics |
| GET | `/api/models/removed` | Auto-removed models with reasons |
| GET | `/api/models/historical` | Historical TTFT/TPS/quota |
| GET | `/api/cost-comparison` | Compare estimated costs across models |
| GET | `/api/events` | SSE heartbeat every 5s |
| POST | `/api/diagnose-error` | Plain-English error diagnosis |
| POST | `/api/wire-opencode` | Wire OpenCode config (one-time) |
| POST | `/api/export` | Export config to TOML |
| POST | `/api/import` | Import config from TOML |

---

## CLI Commands

| Command | Description |
|---|---|
| `unstar` | Start daemon + open dashboard |
| `unstar wire opencode` | Wire OpenCode (one-time setup) |
| `unstar import --file <path>` | Bulk import from file |
| `unstar export --file <path>` | Export config backup |
| `unstar --tray` | System tray mode (Windows) |

---

## Desktop App Behavior

### Always-Running (User Session)

- Runs in user session, starts on login (not a Windows service)
- System tray icon, hidden console
- **Window close:** Hides to tray, keeps running
- **Set once, forget it:** Open laptop, `unstar` already running with APIs ready

### First-Time Setup

1. Run `unstar` → opens dashboard
2. Paste API keys via Quick Add or Bulk Paste
3. Click "Wire OpenCode" → one-time patch
4. Done. Close browser. `unstar` runs in tray forever.

---

## Supported Providers & Formats

| Format | Example | Detected As |
|---|---|---|
| OpenRouter key | `sk-or-v1-…` | OpenRouter |
| Groq key | `gsk_…` | Groq |
| NVIDIA NIM key | `nvapi-…` | NVIDIA NIM |
| Ollama URL | `http://localhost:11434/v1` | Ollama (no key) |
| LM Studio URL | `http://localhost:1234/v1` | LM Studio (no key) |
| Custom | `Name: key` or `Name: URL` | Custom provider |
| Any API URL | `https://api.example.com/v1` | Generic OpenAI-compatible |

Works for AI APIs, Ollama, and other OpenAI-compatible APIs.

---

## Performance Targets

| Metric | Target |
|---|---|
| Binary size | ~4 MB release |
| Idle RAM | <35 MB |
| Idle CPU | ~0% |
| Max providers | 30-50 (prepared for more) |
| Sync cycle | 60s light / 15min deep / 24h deepest |
| Dashboard auto-refresh | Every 10 seconds |
| Chart history | 24h per-minute, 7d per-hour |

---

## Testing Requirements

### Playwright Tests (Headless Chromium)

**Test file:** `tests/tests/dashboard.spec.ts`

| Test | Description |
|---|---|
| Dashboard loads | Page loads at `/dashboard` |
| Bulk Paste modal opens | Click → modal appears |
| Bulk import valid keys | Paste test keys → see "Added" |
| Bulk import invalid key | Paste garbage → see "Error" |
| Wire OpenCode button | Click → toast success/error |
| Refresh button | Click → data reloads |
| Theme toggle | Click → dark/light switches |
| Fleet table renders | Table with provider/model columns |
| Status badges | Live/Down/Cooldown/Removed display |
| No silent clicks | Every button produces feedback |
| Export/Import | Export → import → providers restored |

### Unit Tests (Cargo)
- All existing unit tests pass
- New tests for sync cadence, auto-removal, bulk parsing, error categorization

---

## Success Criteria

1. All dashboard buttons produce visible feedback (no silent clicks)
2. Bulk import works from dashboard and CLI
3. Wire OpenCode is one-time setup that modifies `opencode.json`
4. App runs in system tray, survives window close, starts on boot
5. Keys persist in `config.toml`, exportable to other devices
6. Model availability tracked (~60s sync cycle)
7. Dead keys auto-removed without user action
8. Quant-style visualizations: pulse, fuel gauges, area charts, fleet table
9. Dark theme neon + light theme
10. Historical data: 24h per-minute, 7d per-hour
11. Cost estimation per model (info only, no routing)
12. All unit tests pass
13. Playwright tests pass (headless Chromium, zero real tokens)
14. Release binary builds cleanly (~4 MB)
15. <35 MB RAM, ~0% idle CPU
16. Works for AI APIs, Ollama, OpenAI-compatible APIs
17. Error messages at 5-year-old level with fix instructions
18. Self-healing: detects and reports broken config automatically
19. Keys copy-paste ready from dashboard (secret keeper role)
20. Information provider API for your apps to query model status

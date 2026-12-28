# MEGAPROMPT: Fix unstar Dashboard Buttons + Build Desktop App

## Context

You are implementing features for `unstar`, a lightweight Rust AI control plane daemon. The project is located at:

```
C:\Users\Siddhant Satish\Desktop\unstar
```

Current state:
- `cargo check` passes clean (zero warnings, zero errors)
- `cargo test` passes (10 unit tests pass)
- `cargo build --release` produces `target/release/unstar.exe` (~4 MB)
- The dashboard opens at `http://127.0.0.1:8080/dashboard`
- BUT the "Bulk Paste" and "Wire OpenCode" buttons click into nothing — no visible feedback, no modal, no action

## Your Mission

Fix the broken buttons, make unstar a proper always-running desktop app, add key storage/organization, add usage tracking, and write Playwright tests. Do not break existing functionality.

## Reference Files

Read these files first to understand the current codebase:

- `spec.md` — Full specification of what to build
- `plan.md` — Checklist of all tasks
- `README.md` — User-facing documentation
- `src/main.rs` — Entry point, CLI, HTTP server
- `src/api.rs` — API endpoints (providers, detect, bulk, diagnose, fleet status, SSE)
- `src/ui.rs` — Embedded HTML dashboard (the buttons live here)
- `src/state.rs` — Shared state (providers, models, roles)
- `src/sync.rs` — Truth engine (probing, cooldowns, failover)
- `src/proxy.rs` — OpenAI-compatible proxy (`/v1/models`, `/v1/chat/completions`)
- `src/opencode.rs` — OpenCode config sync (`wire_opencode()` already exists)
- `src/router.rs` — Routing modes (direct/role/auto)
- `src/config.rs` — TOML config loading
- `Cargo.toml` — Dependencies

## Phase 1: Fix Broken Buttons (DO THIS FIRST)

### Problem
Users click "Bulk Paste" and "Wire OpenCode" on the dashboard. Nothing happens. No modal opens. No toast. No error. Just silence.

### Root Causes to Investigate

1. **`wireOpenCode()` JavaScript** — Currently fetches `/api/providers` and shows a toast saying "Run: unstar wire opencode (in terminal)". It never actually calls the CLI or any server endpoint. It's a fake button.

2. **`openBulkModal()` / `submitBulkImport()`** — The modal may not open due to CSS issues (`.modal` is `display: none`, `.modal.active` should be `display: flex`), or JS errors prevent execution, or element IDs don't match between HTML and JS.

3. **No error visibility** — All failures are silent. Users have no idea why nothing happens.

### Tasks

#### 1.1 Add `POST /api/wire-opencode` Endpoint

File: `src/api.rs`

Add a new route:
```rust
.route("/api/wire-opencode", post(move || {
    async move { wire_opencode().await }
}))
```

Handler function:
```rust
async fn wire_opencode() -> Result<Json<Value>, StatusCode> {
    // This runs server-side, so it can execute the local CLI command
    // Use opencode::wire_opencode() which already exists in src/opencode.rs
    match opencode::wire_opencode() {
        Ok(()) => Ok(Json(json!({ "ok": true, "message": "OpenCode wired successfully" }))),
        Err(e) => {
            error!("wire opencode failed: {e}");
            Err(StatusCode::INTERNAL_SERVER_ERROR)
        }
    }
}
```

Note: You'll need to add `use crate::opencode::wire_opencode;` or call `crate::opencode::wire_opencode()`.

#### 1.2 Fix `wireOpenCode()` JavaScript

File: `src/ui.rs`

Replace the current `wireOpenCode()` function (around line 670-680):

```javascript
async function wireOpenCode() {
  try {
    const res = await fetch('/api/wire-opencode', {
      method: 'POST',
      headers: {'Content-Type': 'application/json'}
    });
    if (res.ok) {
      toast('OpenCode wired successfully! Check ~/.config/opencode/opencode.json', 'success');
    } else {
      toast('Failed to wire OpenCode. Check server logs.', 'error');
    }
  } catch (e) {
    toast('Network error wiring OpenCode.', 'error');
  }
}
```

#### 1.3 Fix Bulk Paste Modal

File: `src/ui.rs`

The modal HTML already exists (added in previous work). Verify:
- Modal HTML has `id="bulkModal"` 
- CSS `.modal.active { display: flex; }` exists
- JavaScript `openBulkModal()` sets `classList.add('active')`
- JavaScript `closeBulkModal()` sets `classList.remove('active')`

If the modal doesn't open, add `console.log('bulk modal opened')` to debug.

#### 1.4 Fix `submitBulkImport()` JavaScript

File: `src/ui.rs`

Ensure it:
1. Gets text from `#bulkInput`
2. Splits by newlines into array
3. POSTs to `/api/providers/bulk` with `{ lines: [...] }`
4. Shows per-line results table
5. Shows summary counts
6. Calls `load()` after 1 second to refresh dashboard
7. Wraps in try/catch with error toast

#### 1.5 Add Error Visibility

Wrap ALL button handlers in try/catch:
```javascript
try {
  // ... button logic
} catch (e) {
  console.error(e);
  toast('Error: ' + e.message, 'error');
}
```

Every fetch should have:
```javascript
if (!res.ok) {
  const text = await res.text().catch(() => 'Unknown error');
  toast('Error: ' + text, 'error');
  return;
}
```

### Verification

After Phase 1:
- Open `http://127.0.0.1:8080/dashboard`
- Press F12 → Console tab
- Click "Bulk Paste" → modal should open
- Paste a fake key like `sk-or-v1-test123` → click "Import All" → should show "Added" or error
- Click "Wire OpenCode" → should show success or error toast
- NO silent clicks

## Phase 2: Always-Running Desktop App

### Requirements

The app should run in the Windows system tray, survive window close, and start on boot.

### Files

- `src/tray.rs` — Already exists with `run_tray()` function using `tray-icon` + `wry`
- `src/main.rs` — Already has `--tray` CLI flag and `windows_subsystem = "windows"`
- `Cargo.toml` — Already has optional `tray` feature with `tray-icon` and `wry`

### Tasks

#### 2.1 Enable Tray Feature Build

Build with:
```powershell
cargo build --release --features tray
```

#### 2.2 Test Tray Mode

Run:
```powershell
.\target\release\unstar.exe --tray
```

Should:
- Not show a console window
- Show a green tray icon in system tray
- Right-click tray → "Open Control Tower" opens WebView2 window
- Right-click tray → "Quit" stops the app

#### 2.3 Window Hide-on-Close

In `tray.rs` or `main.rs`, ensure the WebView2 window hides instead of quitting when X is clicked.

### Note

The `tray` feature requires Windows and may need additional system dependencies (WebView2 runtime). If it fails to compile, document the requirement but don't block other phases.

## Phase 3: Key Storage & Organization

### Current State

Keys are stored in `~/.config/unstar/config.toml` via `src/config.rs` and `src/state.rs`.

### Tasks

#### 3.1 Add Nickname/Label to ProviderConfig

File: `src/config.rs`

Add to `ProviderConfig`:
```rust
pub nickname: Option<String>,
pub tags: Vec<String>,
pub last_verified: Option<i64>, // unix timestamp
```

#### 3.2 Add Nickname to ProviderState

File: `src/state.rs`

Add to `ProviderState`:
```rust
pub nickname: Option<String>,
pub tags: Vec<String>,
pub last_verified: Mutex<Option<Instant>>,
```

#### 3.3 Update Bulk Import to Accept Nicknames

File: `src/api.rs`

The bulk import should support `Name: key` format (already partially implemented in `detect_line()`).

#### 3.4 Key Masking in UI

File: `src/ui.rs`

In the fleet table and provider list, show keys as `****` with a reveal toggle button.

## Phase 4: Usage Tracking

### Current State

`src/state.rs` `ModelInfo` already has:
- `avg_ttft_ms`, `avg_tps`
- `remaining_requests`, `remaining_tokens`
- `success_count`, `failure_count`
- `in_flight`

### Tasks

#### 4.1 Add Daily Usage Reset

Already partially implemented in `sync.rs` `maybe_reset_daily()`. Ensure it works correctly.

#### 4.2 Fuel Gauge in Dashboard

File: `src/ui.rs`

Already partially implemented in gauges row. Ensure it shows remaining quota percentage.

#### 4.3 Passive Piggybacking

File: `src/proxy.rs`

Already implemented via `record_live_success()`. Verify it updates `last_success` and quota headers.

#### 4.4 "Why?" Error Diagnosis

File: `src/api.rs`

Already implemented via `POST /api/diagnose-error`. Verify it's wired in the UI explain button.

## Phase 5: Playwright Tests

### Setup

Create a `tests/` directory with Playwright test files.

You'll need to add Playwright to the project. Since this is a Rust project, you can either:
1. Use a separate Node.js Playwright project in `tests/`
2. Or write integration tests using `axum` test server + `reqwest`

### Recommended Approach: Separate Node.js Playwright Project

Create `tests/package.json`:
```json
{
  "name": "unstar-tests",
  "version": "1.0.0",
  "devDependencies": {
    "@playwright/test": "^1.40.0"
  }
}
```

Create `tests/playwright.config.ts`:
```typescript
import { defineConfig } from '@playwright/test';

export default defineConfig({
  testDir: './tests',
  use: {
    baseURL: 'http://127.0.0.1:8080',
  },
});
```

### Test Files

Create `tests/tests/dashboard.spec.ts`:

```typescript
import { test, expect } from '@playwright/test';

test('dashboard loads', async ({ page }) => {
  await page.goto('/dashboard');
  await expect(page).toHaveTitle(/unstar/);
});

test('bulk paste modal opens', async ({ page }) => {
  await page.goto('/dashboard');
  await page.click('button:has-text("Bulk Paste")');
  await expect(page.locator('#bulkModal')).toHaveClass(/active/);
});

test('wire opencode button works', async ({ page }) => {
  await page.goto('/dashboard');
  await page.click('button:has-text("Wire OpenCode")');
  await expect(page.locator('.toast')).toBeVisible();
});
```

### Mock Server

For API tests without real tokens, start a mock axum server on a test port and point Playwright at it.

## Verification Checklist

Before you consider this complete:

- [ ] `cargo check` passes with zero warnings
- [ ] `cargo test` passes all tests
- [ ] `cargo build --release` produces working binary
- [ ] Dashboard buttons all produce visible feedback
- [ ] Bulk import works from dashboard
- [ ] Wire OpenCode modifies `opencode.json`
- [ ] No silent errors (all failures show toasts)
- [ ] README.md updated with new features

## Important Constraints

1. **Do not break existing functionality** — The 10 unit tests must still pass
2. **Do not require real API keys** — All tests must use mock data
3. **Single binary** — Don't add external dependencies that require installation
4. **Windows compatible** — All code must compile and run on Windows
5. **Local-only** — No data leaves the user's machine

## Getting Help

If you're stuck:
- Check `cargo check` output for compilation errors
- Open browser F12 Console for JavaScript errors
- Read `spec.md` for detailed requirements
- Read `plan.md` for checklist order

Start with Phase 1 — fix the buttons. That's the highest priority.
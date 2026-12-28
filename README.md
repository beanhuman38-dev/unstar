# unstar

A dead-simple, free AI control panel for your laptop. Open it once, add your
free API keys (or local Ollama) with a button, and it runs in the background
continuously verifying which models actually work — no config files, no credit
card required, <35 MB RAM, ~0% idle CPU.

## First time? Do this once

1. **Open PowerShell** in this folder:
   ```powershell
   cd C:\Users\Siddhant Satish\Desktop\unstar
   ```

2. **Run unstar:**
   ```powershell
   .\target\release\unstar.exe
   ```

3. **It opens your browser** to `http://127.0.0.1:8080/dashboard`
   *(if it doesn't open, go there yourself)*

4. **Bookmark that page** — `Ctrl+D` — so you can open it anytime.

5. **Click "+ Add API"** or use the **Quick Add** bar and paste:
   - An API key (`sk-or-v1-…` for OpenRouter, `gsk_…` for Groq, `nvapi-…` for NVIDIA NIM)
   - A local/sandbox URL (`http://localhost:11434/v1` for Ollama)

   unstar auto-detects the provider and adds it in one click.

6. **Keep the terminal window open** (minimize it if you want). `unstar` runs in
   the background testing your models. Close the terminal to stop it.

That's it. The Control Tower shows which models are live in real time. You can
point OpenCode at `role/boss`, `role/specialist`, `role/worker`, or `role/auto`
and it will only use verified, healthy models.

## Control Tower Dashboard

Open `http://127.0.0.1:8080/dashboard` for the full control panel:

| Feature | What it does |
|---|---|
| **Quick Add Bar** | Paste any API key or URL — auto-detects provider |
| **Bulk Import** | Click "Bulk Paste" to import many keys/URLs at once from a Google Doc or file |
| **Live Routing Pulse** | Animated canvas showing live/down/cooldown models |
| **Fuel Gauges** | Provider count, live models, down/outage at a glance |
| **Area Charts** | TTFT latency and Tokens/Sec over time |
| **Live Fleet Table** | Every model with status, speed pill, TTFT, quota, errors |
| **Error Inspector** | "Why?" button translates errors to plain English |
| **Request Ticker** | Recent routed calls, live updating |
| **Dark/Light Mode** | Toggle in top-right |
| **Auto-refresh** | Data refreshes every 10 seconds |

## Make unstar start automatically on boot

**Startup folder (easiest):**
1. Press `Win + R`, type `shell:startup`, press Enter
2. Right-click → **New → Shortcut**
3. Location: `C:\Users\Siddhant Satish\Desktop\unstar\target\release\unstar.exe`
4. Name it `unstar`, click **Finish**

**Start minimized (no terminal flash):**
Create `unstar-start.bat` in the Startup folder:
```bat
@echo off
cd /d "C:\Users\Siddhant Satish\Desktop\unstar"
start "" /min target\release\unstar.exe
```

## Wire OpenCode

Run in the terminal:
```powershell
.\target\release\unstar.exe wire opencode
```

This backs up and patches `~/.config/opencode/opencode.json` to add unstar
(`http://127.0.0.1:8080/v1`) with `role/auto`, `role/boss`,
`role/specialist`, and `role/worker`. In OpenCode, use those model names.

## Bulk Import (many APIs at once)

Got a Google Doc or text file full of API keys? unstar can import them all at
once:

### From the dashboard
1. Open `http://127.0.0.1:8080/dashboard`
2. Click **Bulk Paste** (next to "Detect & Add")
3. Paste your list — one key or URL per line:
   ```
   sk-or-v1-abc123...
   gsk_def456...
   nvapi-ghi789...
   http://localhost:11434/v1
   OpenRouter: sk-or-v1-xyz...
   Ollama: http://127.0.0.1:11434/v1
   ```
4. Click **Import All**

You'll see per-line results: ✅ Added, ⚠️ Skipped (already exists), ❌ Error
(unrecognized format). unstar then starts verifying all new models in the
background.

### From the command line
Save your keys to a file (one per line), then run:
```powershell
.\target\release\unstar.exe import --file C:\path\to\apis.txt
```

### Supported formats per line
- `sk-or-v1-…` → OpenRouter (`https://openrouter.ai/api/v1`, suffix `:free`)
- `gsk_…` → Groq (`https://api.groq.com/openai/v1`)
- `nvapi-…` → NVIDIA NIM (`https://integrate.api.nvidia.com/v1`)
- `http://…` or `https://…` → Local/sandbox URL (no key needed)
- `Name: key` or `Name: URL` → Custom provider name

Blank lines and lines starting with `#` are ignored.

## Stopping unstar

Press `Ctrl+C` in the terminal where it's running, or close that terminal
window. If auto-start is on, remove the shortcut from the Startup folder.

## Privacy

Everything runs on your computer. Your API keys stay in
`~/.config/unstar/config.toml` on your disk. The only internet traffic is to
the providers **you** choose to add.

## Binary

Single static executable: `target/release/unstar.exe` (~4 MB).
No Node, Python, Docker, or external runtime required.

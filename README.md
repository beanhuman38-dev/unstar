# unstar

A dead-simple, free AI control panel for your laptop. Open it once, add your
free API keys (or local Ollama) with a button, and it runs in the background
continuously verifying which models actually work — no config files, no credit
card required, <25 MB RAM, ~0% idle CPU.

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

5. **Click "+ Add API"** and add a provider:
   - **Ollama (local, free, no key):** name `ollama`, base URL
     `http://localhost:11434/v1`, check "This is a local Ollama instance"
   - **OpenRouter (free tier):** name `openrouter`, base URL
     `https://openrouter.ai/api/v1`, paste your key, free suffix `:free`
   - **NVIDIA NIM, Cohere Trial, Z.ai, Fireworks, Cloudflare, OpenCode Console:**
     same pattern — name, base URL, key

6. **Keep the terminal window open** (minimize it if you want). `unstar` runs in
   the background testing your models. Close the terminal to stop it.

That's it. The dashboard shows which models are live in real time. You can point
OpenCode at `role/boss`, `role/specialist`, `role/worker`, or `role/auto` and it
will only use verified, healthy models.

## Manual on/off switch

The dashboard has a **Probing: ON/OFF** toggle at the top right. Turn it OFF to
pause model testing (useful if you're on a slow connection or want to stop API
calls temporarily). Turn it back ON to resume. Your choice is saved, so it stays
where you left it even if you refresh the page.

## ⚠️ Important: Don't close the terminal window

`unstar` runs inside that terminal window. If you close it by accident, unstar
stops and the dashboard will stop updating.

**To keep it running:** Minimize the terminal window instead of closing it.

**If you close it by accident:** Just run `.\target\release\unstar.exe` again —
it will pick up right where it left off, using your saved config.

## Make unstar start automatically when you turn on your computer

You don't need to open PowerShell every time. Here's the easiest way on Windows:

### Option A: Startup folder (easiest)

1. Press `Win + R`, type `shell:startup`, press Enter
   *(this opens Windows' Startup folder)*
2. Right-click inside that folder → **New → Shortcut**
3. For "location", type the full path to unstar:
   ```
   C:\Users\Siddhant Satish\Desktop\unstar\target\release\unstar.exe
   ```
4. Click **Next**, name it `unstar`, click **Finish**

Now every time you start your computer, unstar launches automatically and your
dashboard is ready at `http://127.0.0.1:8080/dashboard`.

### Option B: Start minimized (no terminal window popping up)

If you don't want the black terminal window to flash on startup:

1. Press `Win + R`, type `shell:startup`, press Enter
2. Right-click → **New → Text Document**, name it `unstar-start.bat`
3. Right-click `unstar-start.bat` → **Edit** and paste:

   ```bat
   @echo off
   cd /d "C:\Users\Siddhant Satish\Desktop\unstar"
   start "" /min target\release\unstar.exe
   ```

4. Save and close. Now unstar starts minimized every time you boot.

## What you see

The dashboard is a live table:
- 🟢 **Live** — model answered a test probe
- 🔴 **Down** — model failed or returned an error
- 🟡 **Cooldown** — model is temporarily slowed (rate limit)

It refreshes every 15 seconds automatically.

## No command line needed after setup

Everything after step 1 happens in your browser:
- Add / remove providers
- Search and filter models
- Dark / light mode
- Watch status change in real time

## Stopping unstar

Press `Ctrl+C` in the terminal where it's running, or close that terminal
window. If you set it to start automatically, remove the shortcut from the
Startup folder to stop it from launching on boot.

## Privacy

Everything runs on your computer. Your API keys stay in
`~/.config/unstar/config.toml` on your disk. The only internet traffic is to
the providers **you** choose to add.

> **Standalone AI Floating Bar for SQL & Everyday Workflows — No DBeaver Required!** Works out of the box with **MySQL Workbench, DataGrip, pgAdmin, HeidiSQL, SSMS, MySQL CLI, VS Code, or any app** on **Windows 11 / 10** & **Linux (Hyprland / Wayland)**, plus an **optional DBeaver Bridge plugin** for live schema auto-sync and in-editor typing. Drop a ⭐ Star if it speeds up your workflow!

<div align="center">

# DBeaver AI Float (`Antigravity Float`)

**Always-on-top, zero-button AI floating bar — runs 100% standalone over MySQL Workbench, DataGrip, pgAdmin, Browser, or Terminal, and unlocks live schema auto-sync & direct SQL typing when paired with the optional DBeaver Bridge plugin.**

*Local-First for **Windows 11 / 10** and **Linux (Hyprland / Wayland)** — powered by **8 AI providers** (Gemini API, OpenAI/OpenRouter/DeepSeek, Claude API, Ollama, `agy`, `claude`, `gemini`, `codex`), zero telemetry, 100% screen-share protection, 3-layer DB theme sync, and bottom-right slide-up frameless visual analysis.*

[![GitHub Stars](https://img.shields.io/github/stars/KBug1202/dbeaver-ai-float?style=for-the-badge&logo=github&color=E5B33A)](https://github.com/KBug1202/dbeaver-ai-float)
[![Download Windows (.exe)](https://img.shields.io/badge/Download-Windows%20(.exe)-1F8260?style=for-the-badge&logo=windows)](https://github.com/KBug1202/dbeaver-ai-float/releases/tag/v1.2.0-windows)
[![Download Linux](https://img.shields.io/badge/Download-Linux%20(x86__64)-256FA8?style=for-the-badge&logo=linux)](https://github.com/KBug1202/dbeaver-ai-float/releases/tag/v1.2.0-linux)
[![Optional DBeaver Bridge](https://img.shields.io/badge/Optional-DBeaver%20Bridge%20Plugin-4A4A4A?style=for-the-badge)](https://github.com/KBug1202/dbeaver-ai-float/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-241C14?style=for-the-badge)](./LICENSE)

</div>

---

## Do I Need DBeaver? (Standalone vs. Optional DBeaver Bridge)

**No — DBeaver is 100% optional.** You can run `Antigravity Float` completely standalone with **zero Java/JDK and zero plugins** alongside **MySQL Workbench, DataGrip, pgAdmin, HeidiSQL, SSMS, MySQL CLI, VS Code, or any browser/app**.

| Feature | Standalone Mode *(MySQL Workbench, DataGrip, pgAdmin, HeidiSQL, SSMS, Any App)* | With Optional DBeaver Bridge Plugin *(MySQL, PostgreSQL, SQL Server, Oracle, SQLite inside DBeaver)* |
| :--- | :---: | :---: |
| **Zero-Button Floating Bar** (Popup / Ghost / Translucent) | ✅ | ✅ |
| **8 AI Providers** (Gemini, OpenAI, Claude, Ollama, Local CLIs) | ✅ | ✅ |
| **Continuous Multi-Turn SQL & Q&A** *(inline answer + 1-click Copy)* | ✅ | ✅ |
| **Bottom-Right Slide-Up Frameless Screenshot Analysis** *(capture ERD / tables / errors)* | ✅ | ✅ |
| **100% Screen-Share & Capture Stealth** (`/stealth on\|off`) | ✅ | ✅ |
| **3-Layer Database Theme Sync** *(auto-detects MySQL Workbench, DataGrip, pgAdmin, VS Code, etc.)* | ✅ | ✅ |
| **Live Automatic Schema Sync** *(reads tables/columns/FKs without pasting)* | ➖ *(paste schema once or screenshot ERD)* | ✅ |
| **Direct In-Editor Guided Typing & Slow Auto-Type** | ➖ *(copy via `Ctrl+Shift+C`)* | ✅ |
| **Built-in MCP Server** (`dbeaver_get_schema`, `dbeaver_write_sql`) | ➖ | ✅ |

> **Using MySQL Workbench or `mysql` CLI?** You do **not** need to install DBeaver or JDK 21. Just run `Antigravity Float` directly — paste your `SHOW CREATE TABLE` once (the session remembers it across turns) or press **`Super+Shift+X` / `Ctrl+Alt+4`** to screenshot your MySQL Workbench schema/query error and get instant answers!

---

## Key Highlights
- **Universal AI Providers (Smart Auto-Detect — No `agy` Required)**: Works out of the box with **8 AI backends** via Smart Auto-Detect (`/provider auto`, default):
  - **API Keys**: **Google Gemini API** (`gemini-2.5-flash` / `gemini-2.5-pro`), **OpenAI / OpenRouter / DeepSeek / Groq** (custom `/baseurl`), **Anthropic Claude API**, and **Ollama** (free offline local models at `127.0.0.1:11434`).
  - **Local Subscription CLIs**: **Antigravity CLI (`agy`)**, **Claude Code CLI (`claude`)**, **Google Gemini CLI (`gemini`)**, and **OpenAI Codex CLI (`codex`)**.
- **Smart Output Routing (`/output auto | dbeaver | inline`)**:
  - **`auto` (default)**: Automatically answers **inline right inside the floating bar** when DBeaver is not running (or when working in MySQL Workbench, Browser, Terminal, etc.), and writes directly into DBeaver when DBeaver is active.
  - Force either target anytime with **`/inline`** or **`/dbeaver`**.
- **Bottom-Right Slide-Up Frameless Visual Analysis (`Super+Shift+X/Z`, `Ctrl+Alt+4/5`)**:
  - Capture a screen region (`--shot`) or full screen (`--shot-full`) using `grim` + `slurp` on Linux Wayland (or native capture on Windows).
  - Answers slide smoothly up from the **bottom-right edge** with **zero background box** and **60%-dimmed contrast-adaptive text** (dark text over light screens, light text over dark screens), staying visible while you click other windows and hiding **instantly on `Esc`**.
  - Inside the main bar, `/ss [prompt]` and `/full [prompt]` also support custom prompts with screenshots (auto-pruned to latest 5).
- **Zero-Button 3-Mode Floating Bar**:
  - **Compact Popup** (`Super+Shift+A` on Linux / `Ctrl+Alt+1` on Windows) — draggable, auto-synced to your DB app's theme.
  - **Transparent Ghost Line** (`Super+Shift+S` / `Ctrl+Alt+2`) — frameless, background-free, full Vietnamese Telex/VNI IME support.
  - **100% Translucent Mode** (`Super+Shift+D` / `Ctrl+Alt+3`) — completely transparent input (`opacity: 0`) with full slash-command support.
  - Press **`Esc`** anywhere to hide instantly; **100% hidden from screen share & recording** across all windows, corner dots, answer overlays, and region-capture selectors via `no_screen_share = true` (Hyprland `window_rule` + `layer_rule`) and `WDA_EXCLUDEFROMCAPTURE` (Windows). Toggle anytime with `/stealth on|off`.
- **Ultra-Dim Top-Right Corner Indicator Dot**: A tiny `5px` faint monochrome dot strictly at the top-right screen corner (hidden when idle, hidden from screen capture) shows when AI is generating.
- **3-Layer Database Theme Sync (`/theme`)**: Auto-detects `MySQL Workbench`, `DataGrip`, `VS Code / Cursor`, `pgAdmin`, `Beekeeper Studio`, `TablePlus`, `HeidiSQL`, `SSMS`, `Terminal`, and live DBeaver SWT colors, plus manual `/theme` presets & hex overrides.
- **Optional DBeaver Deep Integration**:
  - **Zero-Re-Prompting Live Schema**: Reads active DB dialect (`MySQL`, `PostgreSQL`, `SQL Server`, `Oracle`, `SQLite`, etc.), live tables/columns/PKs/FKs, and highlighted SQL in DBeaver.
  - **Guided Typing (`/guided`) & Slow Auto-Type (`/auto`)**: Arms SQL silently in DBeaver without pasting, with single-step `Ctrl+Z` undo.
  - **Built-in MCP Server (`--mcp` & `--install-mcp`)**: Registers `dbeaver-ai-float` in Claude Desktop, Antigravity Desktop, Cursor, or Windsurf.

---

## Quick Start

### Windows 11 / 10 (Standalone — No DBeaver or Java Required)

1. Download from [**GitHub Releases (Windows)**](https://github.com/KBug1202/dbeaver-ai-float/releases/tag/v1.2.0-windows):
   - [**`Antigravity Float_1.2.0_x64-setup.exe`**](https://github.com/KBug1202/dbeaver-ai-float/releases/tag/v1.2.0-windows) (NSIS Installer) or [**`antigravity-float-windows-x64.exe`**](https://github.com/KBug1202/dbeaver-ai-float/releases/download/v1.2.0-windows/antigravity-float-windows-x64.exe) (Portable `.exe` — double-click and run).
2. **Run `Antigravity Float`** and press:
   - **`Ctrl + Alt + 1`** — Compact Popup
   - **`Ctrl + Alt + 2`** — Transparent Ghost Line
   - **`Ctrl + Alt + 3`** — 100% Translucent Mode
   - **`Ctrl + Alt + 4`** — Region Screenshot → Bottom-Right Slide-Up Answer
   - **`Ctrl + Alt + 5`** — Full-Screen Screenshot → Bottom-Right Slide-Up Answer
   - **`Esc`** — Hide immediately
3. **Configure your AI backend**: Open the bar (`Ctrl + Alt + 1`) and type `/apikey` to paste your free Google AI Studio Gemini API Key (or OpenAI / Claude / Ollama / `agy` via `/provider`).
4. *(Optional — DBeaver users only)* Download [**`dbeaver-bridge-plugin.zip`**](https://github.com/KBug1202/dbeaver-ai-float/releases/download/v1.2.0-windows/dbeaver-bridge-plugin.zip), extract it, run `.\scripts\install.ps1` in PowerShell, and restart DBeaver once to unlock live schema auto-sync & Guided Typing.

*(Or build from source on Windows with [Rust](https://rustup.rs/) — JDK 21 only needed if building the optional DBeaver plugin):*

```powershell
git clone https://github.com/KBug1202/dbeaver-ai-float.git
cd dbeaver-ai-float
.\scripts\build-windows.ps1
```

---

### Linux (Hyprland / Wayland — Standalone)

1. **Install native GTK3 / WebKit2GTK 4.1 / Rust / Wayland screenshot dependencies** *(JDK 21 is only needed if you also install the optional DBeaver plugin)*:
   - **Arch Linux:** `sudo pacman -S rust gtk3 webkit2gtk-4.1 libsoup3 grim slurp`
   - **Ubuntu / Debian:** `sudo apt install cargo libgtk-3-dev libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev grim slurp`
   - **Fedora:** `sudo dnf install cargo gtk3-devel webkit2gtk4.1-devel libsoup3-devel grim slurp`

2. **Download or build `agy-float`:**
   - Download the prebuilt `antigravity-float-linux-x86_64` binary or `.deb` package from [**GitHub Releases (Linux)**](https://github.com/KBug1202/dbeaver-ai-float/releases/tag/v1.2.0-linux), **or** build from source:

```bash
git clone https://github.com/KBug1202/dbeaver-ai-float.git
cd dbeaver-ai-float/antigravity-float/src-tauri
cargo test
cargo build --release

mkdir -p ~/.local/bin
cat <<'EOF' > ~/.local/bin/agy-float
#!/usr/bin/env bash
set -euo pipefail
exec "$HOME/app/antigravity-float/src-tauri/target/release/antigravity-float" "$@"
EOF
chmod +x ~/.local/bin/agy-float
```

3. *(Optional — DBeaver users only)* Install the DBeaver Headless Bridge plugin (requires JDK 21, no `sudo`):

```bash
cd dbeaver-ai-float/dbeaver-gemini-chat
./scripts/install.sh
```

4. **Hyprland window rules & keybinds** (`~/.config/hypr/config/settings.lua` & `keybinds.lua`, supports Hyprland 0.57+ Lua API):

```lua
-- settings.lua: Always-on-top draggable bar + subtle corner dot + frameless bottom-right slide-up answer
hl.window_rule({
  name = "antigravity-float",
  match = { class = "^(antigravity-float|com\\.local\\.antigravity\\.float)$" },
  float = true,
  pin = true,
  rounding = 6,
  no_screen_share = true,
  no_blur = true,
  no_shadow = true,
})

hl.window_rule({
  name = "agy-indicator",
  match = { title = "^(agy-indicator)$" },
  float = true,
  pin = true,
  no_screen_share = true,
  no_blur = true,
  no_shadow = true,
  no_focus = true,
  move = "monitor_w-20 10",
})

hl.window_rule({
  name = "agy-shot-dot",
  match = { title = "^(agy-shot-dot)$" },
  float = true,
  pin = true,
  no_screen_share = true,
  no_blur = true,
  no_shadow = true,
  no_focus = true,
  move = "monitor_w-20 10",
})

hl.window_rule({
  name = "agy-shot-answer",
  match = { title = "^(agy-shot-answer)$" },
  float = true,
  pin = true,
  no_screen_share = true,
  no_blur = true,
  no_shadow = true,
  no_anim = true,
  move = "monitor_w-window_w-14 monitor_h-window_h-10",
})

hl.layer_rule({
  name = "slurp-no-share",
  match = { namespace = "^(selection)$" },
  no_screen_share = true,
})
```

```lua
-- keybinds.lua
hl.bind(mainMod .. " + SHIFT + A", hl.dsp.exec_cmd("$HOME/.local/bin/agy-float --toggle"))
hl.bind(mainMod .. " + SHIFT + S", hl.dsp.exec_cmd("$HOME/.local/bin/agy-float --ghost"))
hl.bind(mainMod .. " + SHIFT + D", hl.dsp.exec_cmd("$HOME/.local/bin/agy-float --invisible"))
hl.bind(mainMod .. " + SHIFT + X", hl.dsp.exec_cmd("$HOME/.local/bin/agy-float --shot"))
hl.bind(mainMod .. " + SHIFT + Z", hl.dsp.exec_cmd("$HOME/.local/bin/agy-float --shot-full"))
```

Reload Hyprland (`hyprctl reload`) and launch `agy-float`!

---

### Quick Controls & Slash Commands

Type any command directly inside the floating prompt box (no buttons needed):

| Command | Action |
| :--- | :--- |
| `<your SQL / question>` + `Enter` | Generate inline answer/SQL (or pure SQL directly into DBeaver when DBeaver is active) |
| `/question <question>` | Concise direct answer (auto-typed as `-- ...` comments in DBeaver, or inline in standalone mode) |
| `/ss [prompt]` \| `/shot [prompt]` | Capture a screen region and analyze it with AI |
| `/full [prompt]` | Capture the full screen and analyze it with AI |
| `/output auto\|dbeaver\|inline` | Set output routing (`auto` detects DBeaver vs other apps; shortcuts: `/inline`, `/dbeaver`) |
| `/apikey` or `/apikey <key>` | Open unified **AI Provider & Key** dialog (or save key directly; `/apikey clear` to remove) |
| `/provider [name]` | Show detected providers or switch (`auto`, `gemini`, `openai`, `claude`, `ollama`, `agy`, `claude-cli`, `gemini-cli`, `codex`) |
| `/baseurl <url\|default>` | Set custom Base URL for OpenAI-compatible APIs (OpenRouter, DeepSeek, Groq) or Ollama |
| `/mcp` | Auto-install `dbeaver-ai-float` MCP server into **Claude Desktop** & **Antigravity Desktop** (safe merge + `.bak.json` backup) |
| `/theme auto` \| `<preset>` | Sync theme (`dbeaver-dark`, `dbeaver-light`, `datagrip`, `vscode`, `pgadmin`, `neutral-dark`, `neutral-light`) |
| `/theme bg <#hex>` \| `border <#hex>` \| `radius <px>` | Fine-tune background, border color, or corner radius (`/theme reset` to restore `auto`) |
| `/guided` \| `/auto` | Switch DBeaver SQL delivery between Guided Typing (default) and Slow Auto-Type |
| `/append` \| `/replace` | Append below existing SQL (1 blank line) or replace the active DBeaver SQL Editor tab |
| `/tables` | Open keyboard-friendly Schema Table Selector for large DBeaver databases |
| `/model <name\|default>` | View or change active AI model (e.g. `gemini-2.5-flash`, `gemini-2.5-pro`, `gemini-4-neon-low`) |
| `/speed <fast\|normal\|slow\|ms>` | Adjust Slow Auto-Type cadence (`40ms`, `68ms`, `110ms`, or `25..250ms`) |
| `/new` | Start a fresh conversation session |
| `/cli` | Check local Antigravity CLI (`agy`) path & version |
| `/cancel` | Cancel in-flight AI request and disarm active Guided Typing / Auto-Type |
| `/stealth [on\|off]` | Toggle screen-share / capture exclusion across all windows & region selectors (default: `on`) |
| `/help` | Show compact command cheatsheet in the status line |

---

## Desktop AI Apps (Claude Desktop / Antigravity Desktop / Cursor via MCP)

If you use the optional DBeaver Bridge plugin and prefer chatting inside **Claude Desktop** (Windows/macOS/Linux), **Antigravity Desktop**, **Cursor**, or **Windsurf**, the same `antigravity-float` binary includes a built-in headless **MCP Server (`--mcp`)**:

1. **One-command auto-setup** (safely backs up existing config and preserves all other MCP servers):
   ```bash
   # Linux
   agy-float --install-mcp
   ```
   ```powershell
   # Windows
   .\antigravity-float-windows-x64.exe --install-mcp
   ```
   *(Or simply type `/mcp` inside the floating bar.)*

2. **Manual JSON snippet** (for Cursor / Windsurf / VS Code):
   ```json
   {
     "mcpServers": {
       "dbeaver-ai-float": {
         "command": "antigravity-float",
         "args": ["--mcp"]
       }
     }
   }
   ```
3. Restart your Desktop AI app — it now has 4 live DBeaver tools: `dbeaver_get_context`, `dbeaver_get_schema`, `dbeaver_write_sql`, and `dbeaver_cancel_typing`.

---

## Outbound Network Requests & Privacy

DBeaver AI Float is **local-first** (**zero telemetry, zero analytics, zero third-party proxy**). Your API key, session files, and temporary screenshots (auto-pruned to latest 5) live strictly in your local OS config directory (`~/.config/dbeaver-gemini-chat/` on Linux, `%LOCALAPPDATA%\dbeaver-gemini-chat\` on Windows) and are excluded by `.gitignore`:

| Endpoint / Channel | Purpose | When It Runs | Security / Control |
| :--- | :--- | :--- | :--- |
| `generativelanguage.googleapis.com` *(Gemini API mode)* | Send prompt + context to Google Gemini API | Only when you press `Enter` with `/provider gemini` | Sent via `x-goog-api-key` header (never in URL); switch provider or `/apikey clear` anytime |
| Local `agy` CLI *(Antigravity mode)* | Run your existing local Antigravity CLI session | Only when you press `Enter` or capture screenshot | Isolated per-connection working directory; `--disable-slash-commands` |
| `127.0.0.1:<port>` *(Optional DBeaver Bridge)* | `/health`, `/context`, `/schema`, `/write`, `/cancel` | Loopback-only while DBeaver is running | Bound strictly to `127.0.0.1` with random per-launch `X-Bridge-Token` |

---

## ⭐ Support This Project

If **DBeaver AI Float** saves you time writing SQL every day, consider giving this repository a **⭐ Star** on GitHub!

<p align="center">
  <a href="https://github.com/KBug1202/dbeaver-ai-float">
    <img src="https://img.shields.io/badge/%E2%AD%90%20Star%20DBeaver%20AI%20Float%20on%20GitHub-E5B33A?style=for-the-badge&logo=github&logoColor=241C14" alt="Star DBeaver AI Float on GitHub" />
  </a>
</p>

- **Architecture:** [`antigravity-float/`](./antigravity-float) (Tauri v2 + Rust — Standalone) · [`dbeaver-gemini-chat/`](./dbeaver-gemini-chat) (Optional Java 21 OSGi Headless Bridge)
- **License:** [`LICENSE`](./LICENSE)

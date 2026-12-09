> **Built to write SQL without ever re-prompting your database schema** — tested on real **Arch Linux (Hyprland / Wayland)** & **Windows 11 / 10** setups, with zero UI clutter inside DBeaver. Drop a ⭐ Star if it makes writing queries faster and cleaner!

<div align="center">

# DBeaver AI Float

**Always-on-top, zero-button AI floating bar for DBeaver & database tools — auto-syncs live schema, keeps continuous per-connection sessions, routes output smartly between DBeaver and inline answers, and writes clean SQL directly into your editor.**

*Local-First for **Windows 11 / 10** and **Linux (Hyprland / Wayland)** — powered by **Google Gemini API Key** or your local **Antigravity CLI (`agy`)**, with zero telemetry, screen-capture protection, 3-layer DB theme sync, region/full-screen visual analysis, and an extensible `TargetAdapter` architecture.*

[![GitHub Stars](https://img.shields.io/github/stars/KBug16507/dbeaver-ai-float?style=for-the-badge&logo=github&color=E5B33A)](https://github.com/KBug16507/dbeaver-ai-float)
[![Download Windows (.exe)](https://img.shields.io/badge/Download-Windows%20(.exe)-1F8260?style=for-the-badge&logo=windows)](https://github.com/KBug16507/dbeaver-ai-float/releases/tag/v1.1.0-windows)
[![Download Linux](https://img.shields.io/badge/Download-Linux%20(x86__64)-256FA8?style=for-the-badge&logo=linux)](https://github.com/KBug16507/dbeaver-ai-float/releases/tag/v1.1.0-linux)
[![DBeaver Bridge](https://img.shields.io/badge/DBeaver-Bridge%20Plugin-4A4A4A?style=for-the-badge)](https://github.com/KBug16507/dbeaver-ai-float/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-241C14?style=for-the-badge)](./LICENSE)

</div>

---

## Quick Start

> **Pure-Rust Tauri v2 Floating App + Java 21 Zero-UI Headless DBeaver Bridge** — lightweight RAM (~30 MB), zero embedded tabs inside DBeaver, never lost when switching tabs or windows, and full single-step `Ctrl+Z` undo!

### Key Highlights
- **Zero-Re-Prompting Database Context**: Automatically reads your active DB dialect (`MySQL`, `PostgreSQL`, `SQL Server`, `Oracle`, `SQLite`, etc.), live tables/views/columns/PKs/FKs (including multi-database MySQL auto-discovery), and any highlighted SQL in DBeaver's active SQL Editor — keeping a persistent multi-turn conversation per Connection across restarts.
- **Universal AI Providers (Smart Auto-Detect — No `agy` Required)**: Works out of the box with **8 AI backends** via Smart Auto-Detect (`/provider auto`, default):
  - **API Keys**: **Google Gemini API** (`gemini-2.5-flash` / `gemini-2.5-pro`), **OpenAI / OpenRouter / DeepSeek / Groq** (custom `/baseurl`), **Anthropic Claude API**, and **Ollama** (free offline local models at `127.0.0.1:11434`).
  - **Local Subscription CLIs**: **Antigravity CLI (`agy`)**, **Claude Code CLI (`claude`)**, **Google Gemini CLI (`gemini`)**, and **OpenAI Codex CLI (`codex`)**.
- **Built-in MCP Server for Desktop AI Apps (`--mcp` & `--install-mcp`)**: Using **Claude Desktop**, **Antigravity Desktop (Windows / Linux)**, **Cursor**, or **Windsurf**? Run `antigravity-float --install-mcp` (or type `/mcp` inside the bar) to safely register `dbeaver-ai-float` as an MCP server (`dbeaver_get_context`, `dbeaver_get_schema`, `dbeaver_write_sql`, `dbeaver_cancel_typing`) with zero extra binaries!
- **Smart Output Routing (`/output auto | dbeaver | inline`)**:
  - **`auto` (default)**: Automatically writes SQL directly into DBeaver when DBeaver is active, or displays a concise **Inline Answer** right inside the floating bar when working in other apps.
  - Force either target anytime with **`/dbeaver`** or **`/inline`**.
- **Zero-Button 3-Mode Floating Bar**:
  - **Compact Popup** (`Super+Shift+A` on Linux / `Ctrl+Alt+1` on Windows) — draggable, non-resizable, auto-synced to your DB app's theme.
  - **Transparent Ghost Line** (`Super+Shift+S` / `Ctrl+Alt+2`) — frameless, background-free, displays only the current word being typed (full Vietnamese Telex/VNI IME support) and auto-fits its width to the word.
  - **100% Translucent Mode** (`Super+Shift+D` / `Ctrl+Alt+3`) — completely transparent input (`opacity: 0`) with full slash-command support.
  - Press **`Esc`** anywhere to hide instantly; **100% hidden from screen share & recording** across all windows, corner dots, answer cards, and region-capture overlays via `no_screen_share = true` (Hyprland `window_rule` + `layer_rule`) and `WDA_EXCLUDEFROMCAPTURE` (Windows). Toggle anytime with `/stealth on|off`.
- **Ultra-Dim Top-Right Corner Indicator Dot**: A tiny `5px` faint monochrome dot strictly at the top-right screen corner (hidden when idle, never beside the prompt, hidden from screen capture) shows when AI is generating and when it's ready.
- **Guided Typing & Human-Like Slow Auto-Type**:
  - **Guided Typing (`/guided`, default)**: Arms the SQL silently in DBeaver without pasting; type any keys in the SQL Editor and each keystroke emits the exact next character (auto-handling newlines + indentation, Backspace, UTF-8/Vietnamese, and suppressing DBeaver auto-indent/auto-bracket conflicts).
  - **Slow Auto-Type (`/auto` & default for `/question ...`)**: Types character-by-character with natural rhythm (`45–95ms`, slight pauses on newlines/semicolons, tunable via `/speed`). Never auto-executes queries — you always review and press `Ctrl+Enter`.
- **Region & Full-Screen Visual Analysis (`/ss`, `/shot`, `/full`)**: Capture a screen region (`Super+Shift+X` / `--shot` / `/ss [prompt]`) or full screen (`Super+Shift+Z` / `--shot-full` / `/full [prompt]`) using `grim` + `slurp` on Linux Wayland (or native capture on Windows), send to AI with optional custom prompt, and auto-prune old screenshots (keeping latest 5).
- **3-Layer Database Theme Sync (`/theme`)**: Reads live SWT colors directly from DBeaver (`#2f2f2f` / `#242424` / `#4a4a4a` / `#739eca`, `6px` corners), auto-detects other DB apps (`DataGrip`, `VS Code / Cursor`, `pgAdmin`, `Beekeeper Studio`, `TablePlus`, `MySQL Workbench`, `HeidiSQL`, `SSMS`, `Terminal`), and supports manual `/theme` presets & hex overrides.

---

### Windows 11 / 10 (Recommended for Windows Users)

1. Download from [**GitHub Releases (Windows)**](https://github.com/KBug16507/dbeaver-ai-float/releases/tag/v1.1.0-windows):
   - [**`Antigravity Float_1.1.0_x64-setup.exe`**](https://github.com/KBug16507/dbeaver-ai-float/releases/tag/v1.1.0-windows) (NSIS Installer) or [**`antigravity-float-windows-x64.exe`**](https://github.com/KBug16507/dbeaver-ai-float/releases/download/v1.1.0-windows/antigravity-float-windows-x64.exe) (Portable `.exe` — double-click and run).
   - [**`dbeaver-bridge-plugin.zip`**](https://github.com/KBug16507/dbeaver-ai-float/releases/download/v1.1.0-windows/dbeaver-bridge-plugin.zip) (Headless DBeaver Bridge plugin).
2. **Install the DBeaver Bridge plugin** (extract `dbeaver-bridge-plugin.zip` and run in PowerShell):
   ```powershell
   cd dbeaver-gemini-chat
   .\scripts\install.ps1
   ```
   *(Restart DBeaver once after installing.)*
3. **Run `Antigravity Float`** and press:
   - **`Ctrl + Alt + 1`** — Compact Popup
   - **`Ctrl + Alt + 2`** — Transparent Ghost Line (current word only)
   - **`Ctrl + Alt + 3`** — 100% Translucent Mode
   - **`Ctrl + Alt + 4`** — Region Screenshot → High-Contrast Answer Card
   - **`Ctrl + Alt + 5`** — Full-Screen Screenshot → High-Contrast Answer Card
   - **`Esc`** — Hide immediately
4. **Configure your AI backend**: Open the bar (`Ctrl + Alt + 1`) and type `/apikey` to paste your free Google AI Studio Gemini API Key (or `/provider agy` if you use Antigravity CLI).

*(Or build from source on Windows with [Rust](https://rustup.rs/) + JDK 21):*

```powershell
git clone https://github.com/KBug16507/dbeaver-ai-float.git
cd dbeaver-ai-float
.\scripts\build-windows.ps1
```

---

### Linux (Hyprland / Wayland)

1. **Install native GTK3 / WebKit2GTK 4.1 / Rust / JDK 21 / Wayland screenshot dependencies:**
   - **Arch Linux:** `sudo pacman -S rust gtk3 webkit2gtk-4.1 libsoup3 jdk21-openjdk grim slurp`
   - **Ubuntu / Debian:** `sudo apt install cargo libgtk-3-dev libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev openjdk-21-jdk grim slurp`
   - **Fedora:** `sudo dnf install cargo gtk3-devel webkit2gtk4.1-devel libsoup3-devel java-21-openjdk-devel grim slurp`

2. **Install the DBeaver Headless Bridge plugin (no `sudo` required):**

```bash
git clone https://github.com/KBug16507/dbeaver-ai-float.git
cd dbeaver-ai-float/dbeaver-gemini-chat
./scripts/install.sh
```

3. **Build and install `agy-float`:**

```bash
cd ../antigravity-float/src-tauri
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

*(You can also download the prebuilt `antigravity-float-linux-x86_64` binary or `.deb` package from [**GitHub Releases (Linux)**](https://github.com/KBug16507/dbeaver-ai-float/releases/tag/v1.1.0-linux).)*

4. **Hyprland window rules & keybinds** (`~/.config/hypr/config/settings.lua` & `keybinds.lua`):

```lua
-- settings.lua: Always-on-top draggable bar + subtle top-right indicator dot (hidden from screen capture)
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
  rounding = 8,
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

Reload Hyprland (`hyprctl reload`), restart DBeaver, and launch `agy-float`!

---

### Quick Controls & Slash Commands

Type any command directly inside the floating prompt box (no buttons needed):

| Command | Action |
| :--- | :--- |
| `<your SQL request>` + `Enter` | Generate pure executable SQL for the active DB dialect (or inline answer if routed outside DBeaver) |
| `/question <question>` | Concise direct answer auto-typed into the SQL Editor as safe `-- ...` comments |
| `/ss [prompt]` \| `/shot [prompt]` | Capture a screen region and analyze it with AI |
| `/full [prompt]` | Capture the full screen and analyze it with AI |
| `/output auto\|dbeaver\|inline` | Set output routing (`auto` detects DBeaver vs other apps; shortcuts: `/dbeaver`, `/inline`) |
| `/apikey` or `/apikey <key>` | Open unified **AI Provider & Key** dialog (or save key directly; `/apikey clear` to remove) |
| `/provider [name]` | Show detected providers or switch (`auto`, `gemini`, `openai`, `claude`, `ollama`, `agy`, `claude-cli`, `gemini-cli`, `codex`) |
| `/baseurl <url\|default>` | Set custom Base URL for OpenAI-compatible APIs (OpenRouter, DeepSeek, Groq) or Ollama |
| `/mcp` | Auto-install `dbeaver-ai-float` MCP server into **Claude Desktop** & **Antigravity Desktop** (safe merge + `.bak.json` backup) |
| `/theme auto` \| `<preset>` | Sync theme (`dbeaver-dark`, `dbeaver-light`, `datagrip`, `vscode`, `pgadmin`, `neutral-dark`, `neutral-light`) |
| `/theme bg <#hex>` \| `border <#hex>` \| `radius <px>` | Fine-tune background, border color, or corner radius (`/theme reset` to restore `auto`) |
| `/guided` \| `/auto` | Switch SQL delivery between Guided Typing (default) and Slow Auto-Type |
| `/append` \| `/replace` | Append below existing SQL (1 blank line) or replace the active SQL Editor tab |
| `/tables` | Open keyboard-friendly Schema Table Selector for large databases |
| `/model <name\|default>` | View or change active AI model (e.g. `gemini-2.5-flash`, `gemini-2.5-pro`, `gemini-4-neon-low`) |
| `/speed <fast\|normal\|slow\|ms>` | Adjust Slow Auto-Type cadence (`40ms`, `68ms`, `110ms`, or `25..250ms`) |
| `/new` | Start a fresh conversation session for the current DB connection |
| `/cli` | Check local Antigravity CLI (`agy`) path & version |
| `/cancel` | Cancel in-flight AI request and disarm active Guided Typing / Auto-Type |
| `/stealth [on\|off]` | Toggle screen-share / capture exclusion across all windows & region selectors (default: `on`) |
| `/help` | Show compact command cheatsheet in the status line |

---

## Desktop AI Apps (Claude Desktop / Antigravity Desktop / Cursor via MCP)

If you prefer chatting inside **Claude Desktop** (Windows/macOS/Linux), **Antigravity Desktop**, **Cursor**, or **Windsurf**, the same `antigravity-float` binary includes a built-in headless **MCP Server (`--mcp`)**:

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
| `generativelanguage.googleapis.com` *(Gemini API mode)* | Send prompt + selected schema to Google Gemini API | Only when you press `Enter` with `/provider gemini` | Sent via `x-goog-api-key` header (never in URL); switch to `/provider agy` or `/apikey clear` anytime |
| Local `agy` CLI *(Antigravity mode)* | Run your existing local Antigravity CLI session | Only when you press `Enter` with `/provider agy` | Isolated per-connection working directory; `--disable-slash-commands` |
| `127.0.0.1:<port>` *(DBeaver Bridge)* | `/health`, `/context`, `/schema`, `/write`, `/cancel` | Loopback-only while DBeaver is running | Bound strictly to `127.0.0.1` with random per-launch `X-Bridge-Token` |

---

## ⭐ Support This Project

If **DBeaver AI Float** saves you time writing SQL every day, consider giving this repository a **⭐ Star** on GitHub!

<p align="center">
  <a href="https://github.com/KBug16507/dbeaver-ai-float">
    <img src="https://img.shields.io/badge/%E2%AD%90%20Star%20DBeaver%20AI%20Float%20on%20GitHub-E5B33A?style=for-the-badge&logo=github&logoColor=241C14" alt="Star DBeaver AI Float on GitHub" />
  </a>
</p>

- **Architecture:** [`antigravity-float/`](./antigravity-float) (Tauri v2 + Rust) · [`dbeaver-gemini-chat/`](./dbeaver-gemini-chat) (Java 21 OSGi Headless Bridge)
- **License:** [`LICENSE`](./LICENSE)

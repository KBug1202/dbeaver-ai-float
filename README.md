<div align="center">

# DBeaver AI Float

**Standalone always-on-top AI floating bar for SQL & everyday workflows — works with MySQL Workbench, DataGrip, pgAdmin, VS Code, Browser, or any app (no DBeaver or Java required).**
*Optional DBeaver Bridge plugin adds live schema auto-sync & direct in-editor typing.*

[![GitHub Stars](https://img.shields.io/github/stars/KBug1202/dbeaver-ai-float?style=for-the-badge&logo=github&color=E5B33A)](https://github.com/KBug1202/dbeaver-ai-float)
[![Download Windows (.exe)](https://img.shields.io/badge/Download-Windows%20(.exe)-1F8260?style=for-the-badge&logo=windows)](https://github.com/KBug1202/dbeaver-ai-float/releases/tag/v1.2.0-windows)
[![Download Linux](https://img.shields.io/badge/Download-Linux%20(x86__64)-256FA8?style=for-the-badge&logo=linux)](https://github.com/KBug1202/dbeaver-ai-float/releases/tag/v1.2.0-linux)
[![License: MIT](https://img.shields.io/badge/License-MIT-241C14?style=for-the-badge)](./LICENSE)

</div>

---

## Run on Windows

1. Download **`Antigravity Float_1.2.0_x64-setup.exe`** (installer) or **`antigravity-float-windows-x64.exe`** (portable) from [**Windows Releases**](https://github.com/KBug1202/dbeaver-ai-float/releases/tag/v1.2.0-windows).
2. Launch the app, press **`Ctrl + Alt + 1`**, and type `/apikey` to set your AI key (Gemini, OpenAI/OpenRouter/DeepSeek, Claude, Ollama, or local CLIs via `/provider`).
3. *(Optional — DBeaver only)* Extract `dbeaver-bridge-plugin.zip`, run `.\scripts\install.ps1`, and restart DBeaver.

## Run on Linux (Hyprland / Wayland)

1. Install screenshot tools: `sudo pacman -S grim slurp` *(Arch)* / `sudo apt install grim slurp` *(Ubuntu/Debian)*.
2. Download `antigravity-float-linux-x86_64` or `.deb` from [**Linux Releases**](https://github.com/KBug1202/dbeaver-ai-float/releases/tag/v1.2.0-linux), **or** build from source:
   ```bash
   git clone https://github.com/KBug1202/dbeaver-ai-float.git
   cd dbeaver-ai-float/antigravity-float/src-tauri && cargo build --release
   ```
3. **Set up Linux global hotkeys**: Linux does not auto-register global hotkeys — bind your preferred shortcuts in your WM/DE (**Hyprland** `keybinds.lua` below, **GNOME** *Settings → Keyboard → Custom Shortcuts*, **KDE** *System Settings → Shortcuts*, or **Sway/i3**) to the CLI flags:
   - `antigravity-float --toggle` (Popup) · `--ghost` (Ghost) · `--invisible` (Translucent) · `--shot` (Region screenshot) · `--shot-full` (Full screenshot)
4. *(Optional — DBeaver only, requires JDK 21)* `cd dbeaver-gemini-chat && ./scripts/install.sh`.

<details>
<summary><strong>Hyprland window rules &amp; keybinds (settings.lua / keybinds.lua)</strong></summary>

```lua
-- ~/.config/hypr/config/settings.lua
hl.window_rule({
  name = "antigravity-float",
  match = { class = "^(antigravity-float|com\\.local\\.antigravity\\.float)$" },
  float = true, pin = true, rounding = 6,
  no_screen_share = true, no_blur = true, no_shadow = true,
})

hl.window_rule({
  name = "agy-indicator",
  match = { title = "^(agy-indicator)$" },
  float = true, pin = true, no_focus = true,
  no_screen_share = true, no_blur = true, no_shadow = true,
  move = "monitor_w-20 10",
})

hl.window_rule({
  name = "agy-shot-dot",
  match = { title = "^(agy-shot-dot)$" },
  float = true, pin = true, no_focus = true,
  no_screen_share = true, no_blur = true, no_shadow = true,
  move = "monitor_w-20 10",
})

hl.window_rule({
  name = "agy-shot-answer",
  match = { title = "^(agy-shot-answer)$" },
  float = true, pin = true, no_anim = true,
  no_screen_share = true, no_blur = true, no_shadow = true,
  move = "monitor_w-window_w-14 monitor_h-window_h-10",
})

hl.layer_rule({
  name = "slurp-no-share",
  match = { namespace = "^(selection)$" },
  no_screen_share = true,
})
```

```lua
-- ~/.config/hypr/config/keybinds.lua (point to your binary or ~/.local/bin/agy-float)
hl.bind(mainMod .. " + SHIFT + A", hl.dsp.exec_cmd("$HOME/.local/bin/agy-float --toggle"))
hl.bind(mainMod .. " + SHIFT + S", hl.dsp.exec_cmd("$HOME/.local/bin/agy-float --ghost"))
hl.bind(mainMod .. " + SHIFT + D", hl.dsp.exec_cmd("$HOME/.local/bin/agy-float --invisible"))
hl.bind(mainMod .. " + SHIFT + X", hl.dsp.exec_cmd("$HOME/.local/bin/agy-float --shot"))
hl.bind(mainMod .. " + SHIFT + Z", hl.dsp.exec_cmd("$HOME/.local/bin/agy-float --shot-full"))
```

</details>

---

## Hotkeys & Core Commands

> [!TIP]
> **Turn on Do Not Disturb / disable OS notifications** (Windows *Do Not Disturb*, GNOME/KDE *DND*, or pause `swaync`/`mako`/`dunst`) so desktop notification popups never overlap the bottom-right slide-up answer overlay.

| Action | Linux CLI Flag *(bind in WM/DE)* | Hyprland Example | Windows *(built-in)* |
| :--- | :--- | :--- | :--- |
| Compact Popup | `--toggle` | `Super + Shift + A` | `Ctrl + Alt + 1` |
| Ghost Line (frameless) | `--ghost` | `Super + Shift + S` | `Ctrl + Alt + 2` |
| Translucent Mode | `--invisible` | `Super + Shift + D` | `Ctrl + Alt + 3` |
| Region Screenshot → Bottom-Right Answer | `--shot` | `Super + Shift + X` | `Ctrl + Alt + 4` |
| Full-Screen Screenshot → Bottom-Right Answer | `--shot-full` | `Super + Shift + Z` | `Ctrl + Alt + 5` |
| Hide immediately | `Esc` | `Esc` | `Esc` |

| Command | Action |
| :--- | :--- |
| `/apikey` | Open API Key & Provider setup (Gemini, OpenAI, Claude, Ollama) |
| `/provider [name]` | Switch backend (`auto`, `gemini`, `openai`, `claude`, `ollama`, `agy`, `claude-cli`, `gemini-cli`, `codex`) |
| `/ss [prompt]` | Capture screen region with optional custom prompt |
| `/full [prompt]` | Capture full screen with optional custom prompt |
| `/stealth [on\|off]` | Toggle screen-share / capture exclusion (default: `on`) |
| `/help` | Show all slash commands (including `/output`, `/guided`, `/theme`, `/mcp`) |

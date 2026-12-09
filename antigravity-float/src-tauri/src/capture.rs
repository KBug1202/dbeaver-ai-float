use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureMode {
    Region,
    Full,
}

#[derive(Debug)]
pub enum CaptureError {
    Cancelled,
    Failed(String),
}

pub fn make_screenshot_path(cli_cwd: &Path) -> Result<PathBuf, String> {
    let dir = cli_cwd.join("screenshots");
    fs::create_dir_all(&dir).map_err(|e| format!("Không thể tạo thư mục screenshots: {e}"))?;
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    Ok(dir.join(format!("shot-{millis}.png")))
}

pub fn prune_old_screenshots(dir: &Path, keep: usize) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<(SystemTime, PathBuf)> = entries
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            let is_png = path
                .extension()
                .and_then(|s| s.to_str())
                .map(|s| s.eq_ignore_ascii_case("png"))
                .unwrap_or(false);
            if !is_png || !path.is_file() {
                return None;
            }
            let modified = e.metadata().ok()?.modified().unwrap_or(UNIX_EPOCH);
            Some((modified, path))
        })
        .collect();

    if files.len() <= keep {
        return;
    }
    files.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, path) in files.into_iter().skip(keep) {
        let _ = fs::remove_file(path);
    }
}

pub fn clear_screenshots_dir(cli_cwd: &Path) {
    let dir = cli_cwd.join("screenshots");
    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() {
                let _ = fs::remove_file(path);
            }
        }
    }
}

pub fn is_dbeaver_active_or_previous() -> Option<bool> {
    #[cfg(target_os = "linux")]
    {
        is_dbeaver_focused_linux()
    }
    #[cfg(windows)]
    {
        is_dbeaver_focused_windows()
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        None
    }
}

pub fn capture_screenshot(
    mode: CaptureMode,
    out_path: &Path,
    exclude_from_capture: bool,
) -> Result<(), CaptureError> {
    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| CaptureError::Failed(format!("Không thể tạo thư mục lưu ảnh: {e}")))?;
    }

    #[cfg(target_os = "linux")]
    {
        let _ = exclude_from_capture;
        capture_linux(mode, out_path)?;
    }
    #[cfg(windows)]
    {
        capture_windows(mode, out_path, exclude_from_capture)?;
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        let _ = (mode, out_path, exclude_from_capture);
        return Err(CaptureError::Failed(
            "Chưa hỗ trợ chụp màn hình trên hệ điều hành này.".to_string(),
        ));
    }

    match fs::metadata(out_path) {
        Ok(meta) if meta.len() > 0 => Ok(()),
        _ => Err(CaptureError::Failed(
            "Không tạo được file ảnh chụp màn hình.".to_string(),
        )),
    }
}

#[cfg(target_os = "linux")]
fn is_float_window(class: &str, initial_class: &str) -> bool {
    let c = class.to_lowercase();
    let ic = initial_class.to_lowercase();
    c.contains("antigravity-float")
        || c.contains("com.local.antigravity.float")
        || ic.contains("antigravity-float")
        || ic.contains("com.local.antigravity.float")
}

#[cfg(target_os = "linux")]
fn is_dbeaver_window(class: &str, initial_class: &str, title: &str) -> bool {
    class.to_lowercase().contains("dbeaver")
        || initial_class.to_lowercase().contains("dbeaver")
        || title.to_lowercase().contains("dbeaver")
}

#[cfg(target_os = "linux")]
fn is_dbeaver_focused_linux() -> Option<bool> {
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_none() {
        return None;
    }

    if let Ok(out) = Command::new("hyprctl")
        .args(["clients", "-j"])
        .stdin(Stdio::null())
        .output()
    {
        if out.status.success() {
            if let Ok(Value::Array(clients)) = serde_json::from_slice::<Value>(&out.stdout) {
                let mut ranked: Vec<(i64, String, String, String)> = clients
                    .into_iter()
                    .filter_map(|c| {
                        let mapped = c.get("mapped").and_then(|v| v.as_bool()).unwrap_or(true);
                        let hidden = c.get("hidden").and_then(|v| v.as_bool()).unwrap_or(false);
                        if !mapped || hidden {
                            return None;
                        }
                        let focus_id = c
                            .get("focusHistoryID")
                            .and_then(|v| v.as_i64())
                            .unwrap_or(i64::MAX);
                        let class = c
                            .get("class")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        let initial_class = c
                            .get("initialClass")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        let title = c
                            .get("title")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        if is_float_window(&class, &initial_class) {
                            return None;
                        }
                        Some((focus_id, class, initial_class, title))
                    })
                    .collect();

                ranked.sort_by_key(|item| item.0);
                if let Some((_, class, initial_class, title)) = ranked.first() {
                    return Some(is_dbeaver_window(class, initial_class, title));
                }
            }
        }
    }

    if let Ok(out) = Command::new("hyprctl")
        .args(["activewindow", "-j"])
        .stdin(Stdio::null())
        .output()
    {
        if out.status.success() {
            if let Ok(val) = serde_json::from_slice::<Value>(&out.stdout) {
                let class = val.get("class").and_then(|v| v.as_str()).unwrap_or("");
                let initial_class = val
                    .get("initialClass")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let title = val.get("title").and_then(|v| v.as_str()).unwrap_or("");
                if !is_float_window(class, initial_class) {
                    return Some(is_dbeaver_window(class, initial_class, title));
                }
            }
        }
    }

    None
}

#[cfg(target_os = "linux")]
fn focused_hyprland_monitor() -> Option<String> {
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_none() {
        return None;
    }
    let out = Command::new("hyprctl")
        .args(["monitors", "-j"])
        .stdin(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let Value::Array(monitors) = serde_json::from_slice::<Value>(&out.stdout).ok()? else {
        return None;
    };
    for m in monitors {
        if m.get("focused").and_then(|v| v.as_bool()) == Some(true) {
            if let Some(name) = m.get("name").and_then(|v| v.as_str()) {
                if !name.trim().is_empty() {
                    return Some(name.trim().to_string());
                }
            }
        }
    }
    None
}

#[cfg(target_os = "linux")]
fn capture_linux(mode: CaptureMode, out_path: &Path) -> Result<(), CaptureError> {
    let is_wayland = std::env::var_os("WAYLAND_DISPLAY")
        .map(|v| !v.is_empty())
        .unwrap_or(false);

    if is_wayland {
        match mode {
            CaptureMode::Region => {
                // -b 00000000 keeps the surrounding screen 100% transparent (zero dimming).
                let slurp_out = Command::new("slurp")
                    .args(["-b", "00000000", "-c", "7aa2f7ee", "-s", "7aa2f714", "-w", "2"])
                    .stdin(Stdio::null())
                    .output()
                    .map_err(|e| {
                        CaptureError::Failed(format!(
                            "Không chạy được `slurp` (cài đặt gói `slurp` + `grim`): {e}"
                        ))
                    })?;

                if !slurp_out.status.success() {
                    return Err(CaptureError::Cancelled);
                }
                let geom = String::from_utf8_lossy(&slurp_out.stdout).trim().to_string();
                if geom.is_empty() {
                    return Err(CaptureError::Cancelled);
                }

                let grim_out = Command::new("grim")
                    .arg("-g")
                    .arg(&geom)
                    .arg(out_path)
                    .stdin(Stdio::null())
                    .output()
                    .map_err(|e| {
                        CaptureError::Failed(format!(
                            "Không chạy được `grim` (cài đặt gói `grim`): {e}"
                        ))
                    })?;

                if !grim_out.status.success() {
                    let err = String::from_utf8_lossy(&grim_out.stderr).trim().to_string();
                    return Err(CaptureError::Failed(format!(
                        "`grim` thất bại: {}",
                        if err.is_empty() { "unknown error" } else { &err }
                    )));
                }
                Ok(())
            }
            CaptureMode::Full => {
                let mut cmd = Command::new("grim");
                if let Some(monitor) = focused_hyprland_monitor() {
                    cmd.arg("-o").arg(monitor);
                }
                cmd.arg(out_path).stdin(Stdio::null());
                let grim_out = cmd.output().map_err(|e| {
                    CaptureError::Failed(format!(
                        "Không chạy được `grim` (cài đặt gói `grim`): {e}"
                    ))
                })?;
                if !grim_out.status.success() {
                    let err = String::from_utf8_lossy(&grim_out.stderr).trim().to_string();
                    return Err(CaptureError::Failed(format!(
                        "`grim` thất bại: {}",
                        if err.is_empty() { "unknown error" } else { &err }
                    )));
                }
                Ok(())
            }
        }
    } else {
        // X11 fallback via ImageMagick `import` (no dark overlay)
        let mut cmd = Command::new("import");
        if mode == CaptureMode::Full {
            cmd.args(["-window", "root"]);
        }
        cmd.arg(out_path).stdin(Stdio::null());
        let out = cmd.output().map_err(|e| {
            CaptureError::Failed(format!(
                "Không chạy được `import` (ImageMagick) trên X11: {e}"
            ))
        })?;
        if !out.status.success() {
            if mode == CaptureMode::Region {
                return Err(CaptureError::Cancelled);
            }
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(CaptureError::Failed(format!("`import` thất bại: {err}")));
        }
        Ok(())
    }
}

#[cfg(windows)]
fn is_dbeaver_focused_windows() -> Option<bool> {
    let script = r#"
Add-Type @"
using System;
using System.Runtime.InteropServices;
using System.Text;
public class WinFg {
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint pid);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr hWnd, StringBuilder text, int count);
}
"@
$h = [WinFg]::GetForegroundWindow()
if ($h -eq [IntPtr]::Zero) { exit 1 }
$pidOut = 0
[void][WinFg]::GetWindowThreadProcessId($h, [ref]$pidOut)
$sb = New-Object System.Text.StringBuilder 256
[void][WinFg]::GetWindowText($h, $sb, 256)
$title = $sb.ToString()
$proc = (Get-Process -Id $pidOut -ErrorAction SilentlyContinue).ProcessName
if ($proc -match 'antigravity-float') { exit 2 }
if (($proc -match 'dbeaver') -or ($title -match 'dbeaver')) { Write-Output 'TRUE' } else { Write-Output 'FALSE' }
"#;
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .stdin(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    match text.as_str() {
        "TRUE" => Some(true),
        "FALSE" => Some(false),
        _ => None,
    }
}

#[cfg(windows)]
fn capture_windows(
    mode: CaptureMode,
    out_path: &Path,
    exclude_from_capture: bool,
) -> Result<(), CaptureError> {
    let script = match mode {
        CaptureMode::Full => {
            r#"
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
$pos = [System.Windows.Forms.Cursor]::Position
$scr = [System.Windows.Forms.Screen]::FromPoint($pos)
$bounds = $scr.Bounds
$bmp = New-Object System.Drawing.Bitmap($bounds.Width, $bounds.Height)
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
$g.Dispose()
$bmp.Save($env:AGY_SHOT_OUT, [System.Drawing.Imaging.ImageFormat]::Png)
$bmp.Dispose()
"#
        }
        CaptureMode::Region => {
            // Transparent borderless fullscreen WinForms selector (TransparencyKey = Magenta => 0% screen dimming)
            r#"
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class WinStealth {
  [DllImport("user32.dll")] public static extern bool SetWindowDisplayAffinity(IntPtr hWnd, uint dwAffinity);
}
"@
$vs = [System.Windows.Forms.SystemInformation]::VirtualScreen
$form = New-Object System.Windows.Forms.Form
$form.FormBorderStyle = 'None'
$form.StartPosition = 'Manual'
$form.Bounds = $vs
$form.TopMost = $true
$form.ShowInTaskbar = $false
$form.BackColor = [System.Drawing.Color]::Magenta
$form.TransparencyKey = [System.Drawing.Color]::Magenta
$form.Cursor = [System.Windows.Forms.Cursors]::Cross
$form.Add_Shown({
  if ($env:AGY_EXCLUDE_CAPTURE -ne '0') {
    [void][WinStealth]::SetWindowDisplayAffinity($form.Handle, 0x11)
  }
})

$script:dragging = $false
$script:cancelled = $true
$script:startPt = [System.Drawing.Point]::Empty
$script:endPt = [System.Drawing.Point]::Empty

$form.Add_KeyDown({
  param($s, $e)
  if ($e.KeyCode -eq 'Escape') { $script:cancelled = $true; $form.Close() }
})
$form.Add_MouseDown({
  param($s, $e)
  if ($e.Button -eq 'Right') { $script:cancelled = $true; $form.Close(); return }
  if ($e.Button -eq 'Left') {
    $script:dragging = $true
    $script:startPt = $e.Location
    $script:endPt = $e.Location
  }
})
$form.Add_MouseMove({
  param($s, $e)
  if ($script:dragging) {
    $script:endPt = $e.Location
    $form.Invalidate()
  }
})
$form.Add_MouseUp({
  param($s, $e)
  if ($script:dragging) {
    $script:dragging = $false
    $script:endPt = $e.Location
    $script:cancelled = $false
    $form.Close()
  }
})
$form.Add_Paint({
  param($s, $e)
  if ($script:dragging) {
    $x = [Math]::Min($script:startPt.X, $script:endPt.X)
    $y = [Math]::Min($script:startPt.Y, $script:endPt.Y)
    $w = [Math]::Abs($script:endPt.X - $script:startPt.X)
    $h = [Math]::Abs($script:endPt.Y - $script:startPt.Y)
    if ($w -gt 2 -and $h -gt 2) {
      $pen = New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb(255, 122, 162, 247), 2)
      $e.Graphics.DrawRectangle($pen, $x, $y, $w, $h)
      $pen.Dispose()
    }
  }
})

[void]$form.ShowDialog()
if ($script:cancelled) { exit 2 }
Start-Sleep -Milliseconds 35
$rx = $vs.X + [Math]::Min($script:startPt.X, $script:endPt.X)
$ry = $vs.Y + [Math]::Min($script:startPt.Y, $script:endPt.Y)
$rw = [Math]::Abs($script:endPt.X - $script:startPt.X)
$rh = [Math]::Abs($script:endPt.Y - $script:startPt.Y)
if ($rw -lt 4 -or $rh -lt 4) { exit 2 }

$bmp = New-Object System.Drawing.Bitmap($rw, $rh)
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.CopyFromScreen($rx, $ry, 0, 0, (New-Object System.Drawing.Size($rw, $rh)))
$g.Dispose()
$bmp.Save($env:AGY_SHOT_OUT, [System.Drawing.Imaging.ImageFormat]::Png)
$bmp.Dispose()
"#
        }
    };

    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-STA", "-Command", script])
        .env("AGY_SHOT_OUT", out_path)
        .env("AGY_EXCLUDE_CAPTURE", if exclude_from_capture { "1" } else { "0" })
        .stdin(Stdio::null())
        .output()
        .map_err(|e| CaptureError::Failed(format!("Không chạy được PowerShell chụp ảnh: {e}")))?;

    if out.status.code() == Some(2) {
        return Err(CaptureError::Cancelled);
    }
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(CaptureError::Failed(format!("Chụp màn hình thất bại: {err}")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn make_screenshot_path_creates_png_in_screenshots_dir() {
        let tmp = std::env::temp_dir().join(format!(
            "agy_float_cap_test_{}",
            std::process::id()
        ));
        let path = make_screenshot_path(&tmp).expect("path");
        assert!(path.starts_with(tmp.join("screenshots")));
        assert_eq!(path.extension().and_then(|s| s.to_str()), Some("png"));
        let _ = fs::remove_dir_all(&tmp);
    }
}

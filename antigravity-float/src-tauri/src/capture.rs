use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptureRegion {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

pub fn parse_slurp_geometry(geom: &str) -> Option<CaptureRegion> {
    let mut parts = geom.trim().split_whitespace();
    let pos = parts.next()?;
    let size = parts.next()?;
    let (x_str, y_str) = pos.split_once(',')?;
    let (w_str, h_str) = size.split_once('x').or_else(|| size.split_once('X'))?;
    let x = x_str.parse::<i32>().ok()?;
    let y = y_str.parse::<i32>().ok()?;
    let width = w_str.parse::<u32>().ok()?;
    let height = h_str.parse::<u32>().ok()?;
    if width == 0 || height == 0 {
        return None;
    }
    Some(CaptureRegion { x, y, width, height })
}

#[cfg_attr(not(windows), allow(dead_code))]
pub fn parse_windows_region_output(stdout: &str) -> Option<CaptureRegion> {
    for line in stdout.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("REGION:") {
            let nums: Vec<&str> = rest.trim().split(',').collect();
            if nums.len() == 4 {
                let x = nums[0].trim().parse::<i32>().ok()?;
                let y = nums[1].trim().parse::<i32>().ok()?;
                let width = nums[2].trim().parse::<u32>().ok()?;
                let height = nums[3].trim().parse::<u32>().ok()?;
                if width > 0 && height > 0 {
                    return Some(CaptureRegion { x, y, width, height });
                }
            }
        }
    }
    None
}

/// Sample average perceived luminance of a PNG file. Returns `Some(true)` if light (>= 128),
/// `Some(false)` if dark (< 128), or `None` if decoding fails.
#[allow(dead_code)]
pub fn detect_image_is_light(path: &Path) -> Option<bool> {
    detect_image_is_light_region(path, false)
}

/// Sample average perceived luminance of a PNG file (full image or bottom-right quadrant).
pub fn detect_image_is_light_region(path: &Path, bottom_right_quadrant: bool) -> Option<bool> {
    let file = fs::File::open(path).ok()?;
    let mut decoder = png::Decoder::new(BufReader::new(file));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let buf_size = reader.output_buffer_size()?;
    let mut buf = vec![0u8; buf_size];
    let info = reader.next_frame(&mut buf).ok()?;
    let bytes = &buf[..info.buffer_size()];

    let bpp = match info.color_type {
        png::ColorType::Rgb => 3usize,
        png::ColorType::Rgba => 4usize,
        png::ColorType::Grayscale => 1usize,
        png::ColorType::GrayscaleAlpha => 2usize,
        _ => return None,
    };

    let width = info.width as usize;
    let height = info.height as usize;
    if width == 0 || height == 0 || bytes.len() < width * height * bpp {
        return None;
    }

    let start_x = if bottom_right_quadrant { width / 2 } else { 0 };
    let start_y = if bottom_right_quadrant { height / 2 } else { 0 };
    let reg_w = (width - start_x).max(1);
    let reg_h = (height - start_y).max(1);
    let total_pixels = reg_w * reg_h;
    let step = (total_pixels / 4096).max(1);

    let mut sum = 0.0_f64;
    let mut count = 0_u64;

    let mut idx = 0usize;
    while idx < total_pixels {
        let rx = idx % reg_w;
        let ry = idx / reg_w;
        let px = start_x + rx;
        let py = start_y + ry;
        let off = (py * width + px) * bpp;
        match info.color_type {
            png::ColorType::Rgb => {
                let r = bytes[off] as f64;
                let g = bytes[off + 1] as f64;
                let b = bytes[off + 2] as f64;
                sum += 0.299 * r + 0.587 * g + 0.114 * b;
                count += 1;
            }
            png::ColorType::Rgba => {
                if bytes[off + 3] > 0 {
                    let r = bytes[off] as f64;
                    let g = bytes[off + 1] as f64;
                    let b = bytes[off + 2] as f64;
                    sum += 0.299 * r + 0.587 * g + 0.114 * b;
                    count += 1;
                }
            }
            png::ColorType::Grayscale => {
                sum += bytes[off] as f64;
                count += 1;
            }
            png::ColorType::GrayscaleAlpha => {
                if bytes[off + 1] > 0 {
                    sum += bytes[off] as f64;
                    count += 1;
                }
            }
            _ => {}
        }
        idx += step;
    }

    if count == 0 {
        return None;
    }
    Some((sum / count as f64) >= 128.0)
}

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
) -> Result<Option<CaptureRegion>, CaptureError> {
    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| CaptureError::Failed(format!("Không thể tạo thư mục lưu ảnh: {e}")))?;
    }

    let region: Option<CaptureRegion>;
    #[cfg(target_os = "linux")]
    {
        let _ = exclude_from_capture;
        region = capture_linux(mode, out_path)?;
    }
    #[cfg(windows)]
    {
        region = capture_windows(mode, out_path, exclude_from_capture)?;
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        let _ = (mode, out_path, exclude_from_capture);
        return Err(CaptureError::Failed(
            "Chưa hỗ trợ chụp màn hình trên hệ điều hành này.".to_string(),
        ));
    }

    match fs::metadata(out_path) {
        Ok(meta) if meta.len() > 0 => Ok(region),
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
fn capture_linux(mode: CaptureMode, out_path: &Path) -> Result<Option<CaptureRegion>, CaptureError> {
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
                Ok(parse_slurp_geometry(&geom))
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
                Ok(None)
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
        Ok(None)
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
) -> Result<Option<CaptureRegion>, CaptureError> {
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
Write-Output "REGION:$rx,$ry,$rw,$rh"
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
    if mode == CaptureMode::Region {
        let stdout = String::from_utf8_lossy(&out.stdout);
        Ok(parse_windows_region_output(&stdout))
    } else {
        Ok(None)
    }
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

    #[test]
    fn parses_slurp_and_windows_regions() {
        assert_eq!(
            parse_slurp_geometry("120,340 480x260\n"),
            Some(CaptureRegion { x: 120, y: 340, width: 480, height: 260 })
        );
        assert_eq!(parse_slurp_geometry("0,0 0x100"), None);
        assert_eq!(
            parse_windows_region_output("some log\nREGION:-50,100,400,200\n"),
            Some(CaptureRegion { x: -50, y: 100, width: 400, height: 200 })
        );
        assert_eq!(parse_windows_region_output("no region"), None);
    }

    #[test]
    fn detects_light_and_dark_pngs() {
        let tmp = std::env::temp_dir().join(format!(
            "agy_float_luma_test_{}",
            std::process::id()
        ));
        fs::create_dir_all(&tmp).unwrap();

        let write_solid = |name: &str, rgb: [u8; 3]| {
            let p = tmp.join(name);
            let file = fs::File::create(&p).unwrap();
            let mut enc = png::Encoder::new(file, 4, 4);
            enc.set_color(png::ColorType::Rgb);
            enc.set_depth(png::BitDepth::Eight);
            let mut writer = enc.write_header().unwrap();
            let data: Vec<u8> = (0..16).flat_map(|_| rgb).collect();
            writer.write_image_data(&data).unwrap();
            p
        };

        let white = write_solid("white.png", [245, 245, 245]);
        let dark = write_solid("dark.png", [20, 22, 28]);
        assert_eq!(detect_image_is_light(&white), Some(true));
        assert_eq!(detect_image_is_light(&dark), Some(false));

        // Dark top/left, bright bottom-right quadrant
        let split_path = tmp.join("split.png");
        let file = fs::File::create(&split_path).unwrap();
        let mut enc = png::Encoder::new(file, 4, 4);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().unwrap();
        let mut data = Vec::with_capacity(4 * 4 * 3);
        for y in 0..4 {
            for x in 0..4 {
                if x >= 2 && y >= 2 {
                    data.extend_from_slice(&[240, 240, 240]);
                } else {
                    data.extend_from_slice(&[15, 15, 15]);
                }
            }
        }
        writer.write_image_data(&data).unwrap();
        drop(writer);
        assert_eq!(detect_image_is_light_region(&split_path, false), Some(false));
        assert_eq!(detect_image_is_light_region(&split_path, true), Some(true));

        let _ = fs::remove_dir_all(&tmp);
    }
}

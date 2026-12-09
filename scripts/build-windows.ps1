$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$out = Join-Path $root 'dist\windows'
New-Item -ItemType Directory -Force $out | Out-Null

# Optional DBeaver bridge plugin
$dbBuild = Join-Path $root 'dbeaver-gemini-chat\scripts\build.ps1'
if ((Test-Path $dbBuild) -and ($env:DBEAVER_HOME -or (Test-Path "$env:ProgramFiles\DBeaver"))) {
    try { & $dbBuild } catch { Write-Warning "DBeaver plugin build skipped: $_" }
} else { Write-Host 'DBeaver not found; skipping plugin build.' }

Push-Location (Join-Path $root 'antigravity-float\src-tauri')
try {
    cargo build --release
    if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }
    Copy-Item 'target\release\antigravity-float.exe' (Join-Path $out 'antigravity-float.exe') -Force
    if (Get-Command cargo-tauri -ErrorAction SilentlyContinue) {
        cargo tauri build --bundles nsis
        if ($LASTEXITCODE -eq 0) {
            Copy-Item 'target\release\bundle\nsis\*-setup.exe' $out -Force
        } else { Write-Warning 'NSIS bundle failed' }
    } else { Write-Host 'cargo-tauri not installed; skipping installer.' }
} finally { Pop-Location }
Write-Host "Done: $out"

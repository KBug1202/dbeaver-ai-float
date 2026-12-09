$ErrorActionPreference = "Stop"

$RootDir = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
$P2RepoDir = Join-Path $RootDir "build\p2-repo"
$FeatureIU = "com.dbeaver.gemini.chat.feature.feature.group"

if (-not (Test-Path (Join-Path $P2RepoDir "content.jar")) -and -not (Test-Path (Join-Path $P2RepoDir "content.xml"))) {
    & (Join-Path $RootDir "scripts\build.ps1")
}

function Find-DBeaverExe {
    if ($env:DBEAVER_HOME -and (Test-Path (Join-Path $env:DBEAVER_HOME "dbeaver-cli.exe"))) {
        return (Join-Path $env:DBEAVER_HOME "dbeaver-cli.exe")
    }
    $candidates = @(
        (Join-Path $env:LOCALAPPDATA "DBeaver\dbeaver-cli.exe"),
        "C:\Program Files\DBeaver\dbeaver-cli.exe",
        (Join-Path $env:LOCALAPPDATA "DBeaver\dbeaver.exe"),
        "C:\Program Files\DBeaver\dbeaver.exe"
    )
    foreach ($c in $candidates) {
        if ($c -and (Test-Path $c)) {
            return $c
        }
    }
    throw "Could not locate dbeaver.exe. Set DBEAVER_HOME."
}

$DBeaverExe = Find-DBeaverExe
$RepoUri = ([System.Uri]$P2RepoDir).AbsoluteUri

Write-Host "Installing $FeatureIU into DBeaver..."
try {
    & $DBeaverExe -nosplash -application org.eclipse.equinox.p2.director -uninstallIU $FeatureIU | Out-Null
} catch {
    # Ignore if not previously installed
}

& $DBeaverExe -nosplash -application org.eclipse.equinox.p2.director -repository $RepoUri -installIU $FeatureIU

Write-Host ""
Write-Host "Installed successfully!"
Write-Host "Next steps:"
Write-Host "  1. Uses your existing Antigravity CLI (agy) login directly (no extra login needed)."
Write-Host "  2. Restart DBeaver and press Ctrl+Alt+A (or click the Gemini SQL toolbar button)."

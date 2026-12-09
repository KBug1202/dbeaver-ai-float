$ErrorActionPreference = "Stop"

$RootDir = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
$BuildDir = Join-Path $RootDir "build"
$ClassesDir = Join-Path $BuildDir "classes"
$TestClassesDir = Join-Path $BuildDir "test-classes"
$StagingDir = Join-Path $BuildDir "staging"
$P2RepoDir = Join-Path $BuildDir "p2-repo"

$PluginId = "com.dbeaver.gemini.chat"
$FeatureId = "com.dbeaver.gemini.chat.feature"
$Version = "1.0.0"

function Find-DBeaverPlugins {
    if ($env:DBEAVER_HOME -and (Test-Path (Join-Path $env:DBEAVER_HOME "plugins"))) {
        return (Join-Path $env:DBEAVER_HOME "plugins")
    }
    $candidates = @(
        (Join-Path $env:LOCALAPPDATA "DBeaver\plugins"),
        "C:\Program Files\DBeaver\plugins",
        "C:\Program Files (x86)\DBeaver\plugins"
    )
    foreach ($c in $candidates) {
        if ($c -and (Test-Path $c)) {
            return $c
        }
    }
    throw "Could not locate DBeaver plugins directory. Set DBEAVER_HOME."
}

$DBeaverPlugins = Find-DBeaverPlugins
Write-Host "Using DBeaver plugins: $DBeaverPlugins"

if (Test-Path $BuildDir) {
    Remove-Item -Recurse -Force $BuildDir
}
New-Item -ItemType Directory -Force -Path $ClassesDir, $TestClassesDir, (Join-Path $StagingDir "plugins"), (Join-Path $StagingDir "features"), $P2RepoDir | Out-Null

$Jars = Get-ChildItem -Path $DBeaverPlugins -Filter "*.jar" | ForEach-Object { $_.FullName }
$Cp = ($Jars -join ";")

$JavaFiles = Get-ChildItem -Path (Join-Path $RootDir "plugin\src") -Recurse -Filter "*.java" | ForEach-Object { $_.FullName }
Write-Host "Compiling $($JavaFiles.Count) plugin Java files..."
& javac --release 21 -encoding UTF-8 -cp $Cp -d $ClassesDir @JavaFiles

Write-Host "Packaging plugin JAR..."
Copy-Item (Join-Path $RootDir "plugin\plugin.xml") $ClassesDir
Copy-Item -Recurse (Join-Path $RootDir "plugin\icons") (Join-Path $ClassesDir "icons")
& jar cfm (Join-Path $StagingDir "plugins\${PluginId}_${Version}.jar") (Join-Path $RootDir "plugin\META-INF\MANIFEST.MF") -C $ClassesDir .

Write-Host "Packaging feature JAR..."
& jar cf (Join-Path $StagingDir "features\${FeatureId}_${Version}.jar") -C (Join-Path $RootDir "feature") feature.xml

Write-Host "Running unit tests..."
$TestFile = Join-Path $RootDir "tests\com\dbeaver\gemini\chat\PluginUnitTests.java"
& javac --release 21 -encoding UTF-8 -cp "$ClassesDir;$Cp" -d $TestClassesDir $TestFile
& java -cp "$TestClassesDir;$ClassesDir;$Cp" com.dbeaver.gemini.chat.PluginUnitTests

Write-Host "Publishing local Eclipse p2 repository..."
$LauncherJar = (Get-ChildItem -Path $DBeaverPlugins -Filter "org.eclipse.equinox.launcher_*.jar" | Select-Object -First 1).FullName
$RepoUri = ([System.Uri]$P2RepoDir).AbsoluteUri
& java -jar $LauncherJar `
    -application org.eclipse.equinox.p2.publisher.FeaturesAndBundlesPublisher `
    -metadataRepository $RepoUri `
    -artifactRepository $RepoUri `
    -source $StagingDir `
    -compress `
    -publishArtifacts

Write-Host "Build complete: $P2RepoDir"

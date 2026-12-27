param(
    [Parameter(Mandatory)]
    [ValidateSet('x86_64-pc-windows-msvc', 'aarch64-pc-windows-msvc', 'x86_64-unknown-linux-gnu', 'aarch64-unknown-linux-gnu', 'x86_64-apple-darwin', 'aarch64-apple-darwin')]
    [string]$Target,
    [ValidatePattern('^[0-9]+\.[0-9]+\.[0-9]+$')]
    [string]$Version,
    [string]$BinaryPath,
    [switch]$DryRun
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
if (-not $Version) {
    $resolverArgs = @((Join-Path $root 'scripts/resolve-build-version.mjs'))
    if (-not $DryRun) { $resolverArgs += '--allocate' }
    $Version = & node @resolverArgs
    if ($LASTEXITCODE -ne 0) { throw 'Failed to resolve installer version' }
}
$targetDir = Join-Path $root 'target/slint-build'
$packageRoot = Join-Path $root "target/slint-packages/standalone/$Target/$Version"
$executableName = 'clipboard-net-slint'
$stage = Join-Path $packageRoot 'bin'
$icons = Join-Path $root 'crates/clipnet-slint/icons'
$formats = switch ($Target) {
    'x86_64-pc-windows-msvc' { 'wix', 'nsis' }
    'aarch64-pc-windows-msvc' { 'nsis' }
    { $_.EndsWith('-linux-gnu') } { 'deb', 'appimage' }
    { $_.EndsWith('-apple-darwin') } { 'dmg' }
}
$suffix = if ($Target.EndsWith('-windows-msvc')) { '.exe' } else { '' }
$config = [ordered]@{
    name = $executableName
    productName = 'ClipboardNet Slint'
    identifier = 'io.clipboardnet.slint'
    description = 'Cross-platform clipboard synchronization with Slint software rendering'
    version = $Version
    targetTriple = $Target
    formats = @($formats)
    binariesDir = $stage
    outDir = Join-Path $packageRoot 'installers'
    binaries = @(@{ path = $executableName; main = $true })
    icons = @('32x32.png', '128x128.png', 'icon.ico', 'icon.icns' | ForEach-Object { Join-Path $icons $_ })
}
if ($suffix) {
    $config.nsis = @{ installMode = 'currentUser'; installerIcon = Join-Path $icons 'icon.ico' }
}
if ($Target.EndsWith('-linux-gnu')) {
    $config.deb = @{ depends = @('libfontconfig1', 'libxkbcommon0', 'libwayland-client0', 'libx11-6', 'libxcb1', 'libxcb-xfixes0') }
}
if ($Target.EndsWith('-apple-darwin')) {
    $config.macos = @{ minimumSystemVersion = '11.0' }
}
$json = $config | ConvertTo-Json -Depth 8
if ($DryRun) {
    Write-Output $json
    return
}

$sourceBinary = if ($BinaryPath) { (Resolve-Path -LiteralPath $BinaryPath).Path }
Push-Location $root
try {
    if (-not $sourceBinary) {
        cargo build --release --locked -p clipnet-slint --target $Target --target-dir $targetDir
        if ($LASTEXITCODE -ne 0) { throw "Slint build failed with exit code $LASTEXITCODE" }
        $sourceBinary = Join-Path $targetDir "$Target/release/clipnet-slint$suffix"
    }
    if (-not (Test-Path -LiteralPath $sourceBinary -PathType Leaf)) {
        throw "Slint executable not found at $sourceBinary"
    }
    [void][System.IO.Directory]::CreateDirectory($stage)
    Copy-Item -LiteralPath $sourceBinary -Destination (Join-Path $stage "$executableName$suffix")
    $configPath = Join-Path $packageRoot 'packager.json'
    [System.IO.File]::WriteAllText($configPath, $json)
    cargo packager --config $configPath
    if ($LASTEXITCODE -ne 0) { throw "cargo-packager failed with exit code $LASTEXITCODE" }
} finally {
    Pop-Location
}

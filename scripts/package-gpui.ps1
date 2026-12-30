param(
    [Parameter(Mandatory)]
    [ValidateSet('x86_64-pc-windows-msvc', 'aarch64-pc-windows-msvc', 'x86_64-unknown-linux-gnu', 'aarch64-unknown-linux-gnu', 'x86_64-apple-darwin', 'aarch64-apple-darwin')]
    [string]$Target,
    [ValidatePattern('^[0-9]+\.[0-9]+\.[0-9]+$')]
    [string]$Version,
    [string]$BinaryPath,
    [string]$Toolchain,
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

function Resolve-CargoPackager {
    $cmd = Get-Command cargo-packager -ErrorAction SilentlyContinue
    if ($cmd) { return [string]$cmd.Source }
    $local = Join-Path $root 'target/slint-packager/bin/cargo-packager.exe'
    if (Test-Path -LiteralPath $local -PathType Leaf) { return [string]$local }
    throw 'cargo-packager not found. Install cargo-packager 0.11.8 (e.g. cargo install cargo-packager --version 0.11.8 --locked).'
}

function Resolve-CargoCommand([string]$PreferredToolchain) {
    if ($PreferredToolchain) {
        return ,@('cargo', "+$PreferredToolchain")
    }
    $rustcLine = & rustc --version
    if ($LASTEXITCODE -eq 0 -and $rustcLine -match 'rustc\s+(\d+)\.(\d+)') {
        $major = [int]$Matches[1]
        $minor = [int]$Matches[2]
        if ($major -gt 1 -or ($major -eq 1 -and $minor -ge 100)) {
            return ,@('cargo')
        }
    }
    $toolchains = & rustup toolchain list 2>$null
    $candidate = $toolchains | ForEach-Object {
        if ($_ -match '^(\d+\.\d+\.\d+)(?:-[^\s]+)?') {
            $ver = [version]$Matches[1]
            if ($ver -ge [version]'1.100.0') {
                [pscustomobject]@{ Name = ($_ -split '\s+')[0]; Version = $ver }
            }
        }
    } | Sort-Object Version -Descending | Select-Object -First 1
    if ($candidate) {
        return ,@('cargo', "+$($candidate.Name)")
    }
    throw 'clipnet-gpui requires Rust >= 1.100 (for gpui-macros 0.3.0). Update stable or pass -Toolchain <version>.'
}

$targetDir = Join-Path $root 'target/gpui-build'
$packageRoot = Join-Path $root "target/gpui-packages/standalone/$Target/$Version"
$executableName = 'clipboard-net-gpui'
$stage = Join-Path $packageRoot 'bin'
$icons = Join-Path $root 'crates/clipnet-gpui/icons'
$formats = switch ($Target) {
    'x86_64-pc-windows-msvc' { 'wix', 'nsis' }
    'aarch64-pc-windows-msvc' { 'nsis' }
    { $_.EndsWith('-linux-gnu') } { 'deb', 'appimage' }
    { $_.EndsWith('-apple-darwin') } { 'dmg' }
}
$suffix = if ($Target.EndsWith('-windows-msvc')) { '.exe' } else { '' }
$config = [ordered]@{
    name = $executableName
    productName = 'ClipboardNet GPUI'
    identifier = 'io.clipboardnet.gpui'
    description = 'Cross-platform clipboard synchronization with GPUI hardware-accelerated rendering'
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

$packager = Resolve-CargoPackager
$sourceBinary = if ($BinaryPath) { (Resolve-Path -LiteralPath $BinaryPath).Path }
$prevBuildVersion = $env:CLIPNET_BUILD_VERSION
Push-Location $root
try {
    $env:CLIPNET_BUILD_VERSION = $Version
    if (-not $sourceBinary) {
        $cargoCmd = Resolve-CargoCommand $Toolchain
        $cargoArgs = @()
        if ($cargoCmd.Count -gt 1) { $cargoArgs += $cargoCmd[1] }
        $cargoArgs += @('build', '--release', '--locked', '-p', 'clipnet-gpui', '--target', $Target, '--target-dir', $targetDir)
        & $cargoCmd[0] @cargoArgs
        if ($LASTEXITCODE -ne 0) { throw "GPUI build failed with exit code $LASTEXITCODE" }
        $sourceBinary = Join-Path $targetDir "$Target/release/clipnet-gpui$suffix"
    }
    if (-not (Test-Path -LiteralPath $sourceBinary -PathType Leaf)) {
        throw "GPUI executable not found at $sourceBinary"
    }
    [void][System.IO.Directory]::CreateDirectory($stage)
    Copy-Item -LiteralPath $sourceBinary -Destination (Join-Path $stage "$executableName$suffix") -Force
    $configPath = Join-Path $packageRoot 'packager.json'
    [System.IO.File]::WriteAllText($configPath, $json)
    & $packager --config $configPath
    if ($LASTEXITCODE -ne 0) { throw "cargo-packager failed with exit code $LASTEXITCODE" }
} finally {
    if ($null -eq $prevBuildVersion) {
        Remove-Item Env:CLIPNET_BUILD_VERSION -ErrorAction SilentlyContinue
    } else {
        $env:CLIPNET_BUILD_VERSION = $prevBuildVersion
    }
    Pop-Location
}

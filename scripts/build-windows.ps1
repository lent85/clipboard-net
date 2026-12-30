<#
.SYNOPSIS
    Build ClipboardNet Windows installation bundles (MSI / NSIS) and optionally clipnet-hub.

.DESCRIPTION
    Resolves the monotonic build version via scripts/resolve-build-version.mjs (via scripts/tauri-build.mjs),
    verifies required toolchains, runs Tauri and shared Rust tests (unless skipped or cross-compiling),
    builds the requested Tauri installer bundles, stages outputs into target/packages/windows-<arch>,
    and generates SHA256SUMS.txt.

.EXAMPLE
    .\scripts\build-windows.ps1
    Build default bundles for the host architecture (x64: msi,nsis; arm64: nsis).

.EXAMPLE
    .\scripts\build-windows.ps1 -Arch x64 -Bundles msi,nsis -IncludeHub
    Build x64 MSI + NSIS installers and standalone clipnet-hub-windows-x86_64.exe.

.EXAMPLE
    .\scripts\build-windows.ps1 -Arch arm64 -Bundles nsis -SkipTests
    Build ARM64 NSIS installer without running tests.

.EXAMPLE
    .\scripts\build-windows.ps1 -Version 0.2.0 -DryRun
    Preview the build plan with an explicit version override.
#>
[CmdletBinding()]
param(
    [ValidateSet("auto", "x64", "arm64")]
    [string]$Arch = "auto",

    [string]$Bundles = "",

    [switch]$IncludeHub,

    [switch]$InstallDeps,

    [switch]$SkipTests,

    [switch]$SkipChecksums,

    [string]$Version = "",

    [string]$OutputDir = "",

    [switch]$DryRun,

    [switch]$Help
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Show-Usage {
    Write-Host @"
Usage: .\scripts\build-windows.ps1 [options]

Options:
  -Arch <auto|x64|arm64>   Target architecture (default: auto)
  -Bundles <list>          Comma-separated bundles: msi, nsis
                           (defaults: msi,nsis for x64; nsis for arm64)
  -IncludeHub              Also build standalone clipnet-hub binary
  -InstallDeps             Force npm ci / npm install before building
  -SkipTests               Skip tests for the Tauri release and shared Rust crates
  -SkipChecksums           Skip generating SHA256SUMS.txt
  -Version <X.Y.Z>         Override version via CLIPNET_VERSION_OVERRIDE
  -OutputDir <path>        Directory to stage built installers
                           (default: target/packages/windows-<arch>)
  -DryRun                  Print resolved plan without running build commands
  -Help                    Show this help message
"@
}

if ($Help) {
    Show-Usage
    exit 0
}

function Assert-LastExitCode {
    param([Parameter(Mandatory = $true)][string]$Step)
    if ($LASTEXITCODE -ne 0) {
        throw "$Step failed with exit code $LASTEXITCODE."
    }
}

function Require-Command {
    param(
        [Parameter(Mandatory = $true)][string]$Name,
        [Parameter(Mandatory = $true)][string]$Hint
    )
    if (-not (Get-Command $Name -ErrorAction SilentlyContinue)) {
        throw "Missing required command '$Name'. $Hint"
    }
}

function Get-HostArch {
    try {
        $osArch = [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString()
        switch ($osArch) {
            "X64" { return "x64" }
            "Arm64" { return "arm64" }
        }
    } catch {
        # Fallback to environment variable on older hosts.
    }

    switch ($env:PROCESSOR_ARCHITECTURE) {
        "AMD64" { return "x64" }
        "ARM64" { return "arm64" }
        default {
            throw "Unsupported Windows architecture: '$($env:PROCESSOR_ARCHITECTURE)'. Pass -Arch x64 or -Arch arm64."
        }
    }
}

function Invoke-Step {
    param(
        [Parameter(Mandatory = $true)][string]$Label,
        [Parameter(Mandatory = $true)][scriptblock]$Command
    )
    Write-Host ""
    Write-Host "==> $Label" -ForegroundColor Cyan
    & $Command
}

$RepoRoot = Split-Path -Parent $PSScriptRoot
$HostArch = Get-HostArch
$ResolvedArch = if ($Arch -eq "auto") { $HostArch } else { $Arch }

switch ($ResolvedArch) {
    "x64" {
        $TargetTriple = "x86_64-pc-windows-msvc"
        $HubAsset = "clipnet-hub-windows-x86_64.exe"
        $DefaultBundles = "msi,nsis"
    }
    "arm64" {
        $TargetTriple = "aarch64-pc-windows-msvc"
        $HubAsset = "clipnet-hub-windows-arm64.exe"
        $DefaultBundles = "nsis"
    }
}

$RawBundles = if ([string]::IsNullOrWhiteSpace($Bundles)) { $DefaultBundles } else { $Bundles }
$BundleList = @(
    $RawBundles.Split(",") |
    ForEach-Object { $_.Trim().ToLowerInvariant() } |
    Where-Object { $_ -ne "" } |
    Select-Object -Unique
)

if ($BundleList.Count -eq 0) {
    throw "No bundle formats specified. Use -Bundles msi,nsis (x64) or -Bundles nsis (arm64)."
}

foreach ($b in $BundleList) {
    if ($b -notin @("msi", "nsis")) {
        throw "Unsupported Windows bundle '$b'. Allowed values: msi, nsis."
    }
}

if ($ResolvedArch -eq "arm64" -and ($BundleList -contains "msi")) {
    throw "MSI bundles are not supported for Windows ARM64 (WiX v3 limitation). Use -Bundles nsis."
}

$BundleCsv = $BundleList -join ","
$ResolvedOutputDir = if ([string]::IsNullOrWhiteSpace($OutputDir)) {
    Join-Path $RepoRoot "target\packages\windows-$ResolvedArch"
} elseif ([System.IO.Path]::IsPathRooted($OutputDir)) {
    $OutputDir
} else {
    Join-Path $RepoRoot $OutputDir
}

$PreviousVersionOverride = $env:CLIPNET_VERSION_OVERRIDE
$HadPreviousVersionOverride = Test-Path Env:CLIPNET_VERSION_OVERRIDE

Push-Location $RepoRoot
try {
    if (-not [string]::IsNullOrWhiteSpace($Version)) {
        $env:CLIPNET_VERSION_OVERRIDE = $Version.Trim()
    }

    Require-Command -Name "node" -Hint "Install Node.js >= 20 from https://nodejs.org/."
    Require-Command -Name "npm" -Hint "Install Node.js >= 20 (includes npm)."
    Require-Command -Name "rustc" -Hint "Install Rust via https://rustup.rs/."
    Require-Command -Name "cargo" -Hint "Install Rust via https://rustup.rs/."
    Require-Command -Name "rustup" -Hint "Install Rust via https://rustup.rs/."

    $VersionJson = (& node "scripts/resolve-build-version.mjs" --json)
    Assert-LastExitCode "Resolving build version"
    $VersionInfo = ($VersionJson -join "`n") | ConvertFrom-Json

    $ShouldInstallDeps = $InstallDeps -or (-not (Test-Path (Join-Path $RepoRoot "node_modules")))
    $InstalledTargets = @(& rustup target list --installed)
    Assert-LastExitCode "Checking installed Rust targets"
    $HasTarget = $InstalledTargets -contains $TargetTriple

    $CanRunTests = (-not $SkipTests) -and ($HostArch -eq $ResolvedArch)

    Write-Host "ClipboardNet Windows Build Plan" -ForegroundColor Green
    Write-Host "  Version      : $($VersionInfo.version) (source=$($VersionInfo.source), commit=$($VersionInfo.gitSha), dirty=$($VersionInfo.isDirty))"
    if ($VersionInfo.source -eq 'local-revision') {
        Write-Host "  Note         : Local revision is reserved when the Tauri build starts."
    }
    Write-Host "  Host Arch    : $HostArch"
    Write-Host "  Target Arch  : $ResolvedArch ($TargetTriple)"
    Write-Host "  Bundles      : $BundleCsv"
    Write-Host "  Include Hub  : $([bool]$IncludeHub)"
    Write-Host "  Install Deps : $ShouldInstallDeps"
    Write-Host "  Run Tests    : $CanRunTests"
    Write-Host "  Output Dir   : $ResolvedOutputDir"

    if ($DryRun) {
        Write-Host ""
        Write-Host "[dry-run] Planned commands:" -ForegroundColor Yellow
        if (-not $HasTarget) {
            Write-Host "  rustup target add $TargetTriple"
        }
        if ($ShouldInstallDeps) {
            $NpmCmd = if (Test-Path (Join-Path $RepoRoot "package-lock.json")) { "npm ci" } else { "npm install" }
            Write-Host "  $NpmCmd"
        }
        if ($CanRunTests) {
            Write-Host "  cargo test -p clipboard-net -p clipnet-core -p clipnet-hub --locked --target $TargetTriple"
        } elseif (-not $SkipTests) {
            Write-Host "  (skip tests: cross-compiling $ResolvedArch on $HostArch host)"
        }
        if ($IncludeHub) {
            Write-Host "  cargo build --release --locked --target $TargetTriple -p clipnet-hub"
        }
        Write-Host "  node scripts/tauri-build.mjs --target $TargetTriple --bundles $BundleCsv"
        exit 0
    }

    if (-not $HasTarget) {
        Invoke-Step "Installing Rust target $TargetTriple" {
            & rustup target add $TargetTriple
            Assert-LastExitCode "rustup target add $TargetTriple"
        }
    }

    if ($ShouldInstallDeps) {
        if (Test-Path (Join-Path $RepoRoot "package-lock.json")) {
            Invoke-Step "Installing frontend dependencies (npm ci)" {
                & npm ci
                Assert-LastExitCode "npm ci"
            }
        } else {
            Invoke-Step "Installing frontend dependencies (npm install)" {
                & npm install
                Assert-LastExitCode "npm install"
            }
        }
    }

    if ($CanRunTests) {
        Invoke-Step "Testing Tauri, core, and Hub ($TargetTriple)" {
            & cargo test -p clipboard-net -p clipnet-core -p clipnet-hub --locked --target $TargetTriple
            Assert-LastExitCode "cargo test"
        }
    } elseif (-not $SkipTests) {
        Write-Host ""
        Write-Host "[clipnet] Skipping tests: cannot execute $ResolvedArch test binaries on $HostArch host." -ForegroundColor Yellow
    }

    if ($IncludeHub) {
        Invoke-Step "Building standalone clipnet-hub ($TargetTriple)" {
            & cargo build --release --locked --target $TargetTriple -p clipnet-hub
            Assert-LastExitCode "cargo build clipnet-hub"
        }
    }

    Invoke-Step "Building Tauri bundles ($BundleCsv) for $TargetTriple" {
        & node "scripts/tauri-build.mjs" --target $TargetTriple --bundles $BundleCsv
        Assert-LastExitCode "Tauri bundle build"
    }

    Invoke-Step "Staging artifacts to $ResolvedOutputDir" {
        New-Item -ItemType Directory -Path $ResolvedOutputDir -Force | Out-Null
        $BundleRoot = Join-Path $RepoRoot "target\$TargetTriple\release\bundle"
        $StagedFiles = New-Object System.Collections.Generic.List[string]

        foreach ($b in $BundleList) {
            switch ($b) {
                "msi" {
                    $SearchDir = Join-Path $BundleRoot "msi"
                    $MatchedFiles = @(Get-ChildItem -Path $SearchDir -Filter "*.msi" -File -ErrorAction SilentlyContinue)
                }
                "nsis" {
                    $SearchDir = Join-Path $BundleRoot "nsis"
                    $MatchedFiles = @(Get-ChildItem -Path $SearchDir -Filter "*.exe" -File -ErrorAction SilentlyContinue)
                }
            }

            if ($MatchedFiles.Count -eq 0) {
                throw "No '$b' bundle files found in '$SearchDir'."
            }

            foreach ($file in $MatchedFiles) {
                $Dest = Join-Path $ResolvedOutputDir $file.Name
                Copy-Item -Path $file.FullName -Destination $Dest -Force
                $StagedFiles.Add($Dest)
            }
        }

        if ($IncludeHub) {
            $HubSrc = Join-Path $RepoRoot "target\$TargetTriple\release\clipnet-hub.exe"
            if (-not (Test-Path $HubSrc)) {
                throw "Missing hub binary at '$HubSrc'."
            }
            $HubDest = Join-Path $ResolvedOutputDir $HubAsset
            Copy-Item -Path $HubSrc -Destination $HubDest -Force
            $StagedFiles.Add($HubDest)
        }

        if (-not $SkipChecksums) {
            $SumLines = New-Object System.Collections.Generic.List[string]
            foreach ($filePath in $StagedFiles) {
                $Hash = (Get-FileHash -Path $filePath -Algorithm SHA256).Hash.ToLowerInvariant()
                $FileName = Split-Path -Leaf $filePath
                $SumLines.Add("$Hash  $FileName")
            }
            $SumPath = Join-Path $ResolvedOutputDir "SHA256SUMS.txt"
            $Utf8NoBom = New-Object System.Text.UTF8Encoding($false)
            [System.IO.File]::WriteAllText($SumPath, (($SumLines -join "`n") + "`n"), $Utf8NoBom)
        }

        Write-Host ""
        Write-Host "Build completed successfully!" -ForegroundColor Green
        foreach ($filePath in $StagedFiles) {
            $Item = Get-Item -Path $filePath
            $SizeMb = [Math]::Round($Item.Length / 1MB, 2)
            Write-Host ("  - {0} ({1} MB)" -f $Item.Name, $SizeMb)
        }
        if (-not $SkipChecksums) {
            Write-Host "  - SHA256SUMS.txt"
        }
        Write-Host "Location: $ResolvedOutputDir" -ForegroundColor Green
    }
} finally {
    if ($HadPreviousVersionOverride) {
        $env:CLIPNET_VERSION_OVERRIDE = $PreviousVersionOverride
    } else {
        Remove-Item Env:CLIPNET_VERSION_OVERRIDE -ErrorAction SilentlyContinue
    }
    Pop-Location
}

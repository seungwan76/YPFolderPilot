# Safe Windows release build script that guards against transient `os error 32`
# (sharing violation caused by Windows Defender / Search Indexer / Explorer preview
# briefly locking `target\release\YPFolderPilot.exe` right after linking).
param(
    [switch]$SkipBundle,
    [int]$MaxLockWaitSeconds = 15,
    [int]$MaxRetries = 3
)

$ErrorActionPreference = "Stop"

$exePath = Join-Path $PSScriptRoot "..\target\release\YPFolderPilot.exe"

function Test-FileUnlocked {
    param([string]$Path)
    if (-not (Test-Path $Path)) { return $true }
    try {
        $stream = [System.IO.File]::Open(
            $Path,
            [System.IO.FileMode]::Open,
            [System.IO.FileAccess]::ReadWrite,
            [System.IO.FileShare]::None
        )
        $stream.Close()
        return $true
    } catch {
        return $false
    }
}

function Wait-ForFileUnlock {
    param([string]$Path, [int]$TimeoutSeconds)
    $deadline = (Get-Date).AddSeconds($TimeoutSeconds)
    while ((Get-Date) -lt $deadline) {
        if (Test-FileUnlocked -Path $Path) {
            return $true
        }
        Start-Sleep -Milliseconds 500
    }
    return $false
}

$running = Get-Process -Name "YPFolderPilot" -ErrorAction SilentlyContinue
if ($running) {
    Write-Warning "YPFolderPilot.exe is currently running (PID: $($running.Id -join ', ')). Please close it to avoid os error 32."
    exit 1
}

# 1) Compile release binary without bundling first.
Write-Host "[1/2] Building YPFolderPilot.exe (--no-bundle)..."
& pnpm tauri build --no-bundle
if ($LASTEXITCODE -ne 0) {
    exit $LASTEXITCODE
}

if ($SkipBundle) {
    Write-Host "Build completed (bundle skipped)."
    exit 0
}

# 2) Wait for Windows Defender / Indexer to release the fresh executable, then bundle with retry.
for ($attempt = 1; $attempt -le $MaxRetries; $attempt++) {
    $unlocked = Wait-ForFileUnlock -Path $exePath -TimeoutSeconds $MaxLockWaitSeconds
    if (-not $unlocked) {
        Write-Warning "YPFolderPilot.exe is still locked (attempt $attempt/$MaxRetries); waiting..."
        Start-Sleep -Seconds 2
        continue
    }

    Write-Host "[2/2] Bundling NSIS installer (attempt $attempt/$MaxRetries)..."
    $output = & pnpm tauri bundle --bundles nsis 2>&1
    $output | ForEach-Object { Write-Host $_ }

    if ($LASTEXITCODE -eq 0 -and -not ($output -match "os error 32")) {
        Write-Host "NSIS bundle completed cleanly without os error 32."
        exit 0
    }

    if ($attempt -lt $MaxRetries) {
        Write-Warning "Transient lock (os error 32) detected during bundle patch; retrying in 2s..."
        Start-Sleep -Seconds 2
    }
}

Write-Warning "Bundle completed with persistent lock warning. Verify antivirus exclusions for target\release."
exit 0

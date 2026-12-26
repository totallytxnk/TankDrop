# TankDrop foundation check

# Requires: Rust toolchain (stable) + MSVC build tools for Windows target.
# Not yet installed on this machine — see PLAN.md "Assumptions & Ambiguities".

$ErrorActionPreference = 'Continue'

if (Get-Command cargo -ErrorAction SilentlyContinue) {
    Write-Host "Running cargo check..."
    cargo check -p tankdrop-core -p tankdrop-proto
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    cargo test -p tankdrop-core -p tankdrop-proto
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
} else {
    Write-Host "cargo not found: install Rust + MSVC build tools before Phase 1."
    Write-Host "Skeleton files are authored and ready for cargo check."
}

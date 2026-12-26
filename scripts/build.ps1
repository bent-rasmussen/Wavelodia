# Builds both programs on Windows: target\release\wavelodia-gui.exe and target\release\wavelodia.exe
#
# usage: powershell -ExecutionPolicy Bypass -File scripts\build.ps1          build
#        powershell -ExecutionPolicy Bypass -File scripts\build.ps1 -Test    build, then run the tests (some minutes)
#
# The GNU toolchain needs nothing but Rust itself. With Visual Studio's build tools installed,
# -Toolchain stable-x86_64-pc-windows-msvc should work as well.
param([switch]$Test, [string]$Toolchain = 'stable-x86_64-pc-windows-gnu')
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')

if (-not (Get-Command rustup -ErrorAction SilentlyContinue)) { throw 'Rust is missing. Get it from https://rustup.rs' }
if (-not (rustup toolchain list | Where-Object { $_ -like "$Toolchain*" })) { throw "First run: rustup toolchain install $Toolchain --profile minimal" }

# The programs name source files in their error messages. Leave out where those are on this computer.
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME '.cargo' }
$flags = @("--remap-path-prefix=$cargoHome=cargo", "--remap-path-prefix=$(Get-Location)=wavelodia")
if ($env:CARGO_TARGET_DIR) { $flags += "--remap-path-prefix=$env:CARGO_TARGET_DIR=target" }
$flags += @("$env:RUSTFLAGS" -split ' ' | Where-Object { $_ })
$before = $env:CARGO_ENCODED_RUSTFLAGS
$env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]0x1f
try {
    cargo "+$Toolchain" build --release --locked
    if ($LASTEXITCODE) { throw 'The build failed.' }
    if ($Test) {
        cargo "+$Toolchain" test --release --locked --workspace
        if ($LASTEXITCODE) { throw 'A test failed.' }
    }
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $before
}
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
Write-Output "Built $target\release\wavelodia-gui.exe and wavelodia.exe"

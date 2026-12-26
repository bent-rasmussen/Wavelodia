# Builds, and packs what a user needs into dist\wavelodia-VERSION-windows-x86_64.zip
#
# usage: powershell -ExecutionPolicy Bypass -File scripts\package.ps1
param([string]$Toolchain = 'stable-x86_64-pc-windows-gnu')
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
& "$PSScriptRoot\build.ps1" -Toolchain $Toolchain

$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
$built = "$target\release"
$version = [regex]::Match((Get-Content Cargo.toml -Raw), '(?m)^version = "(.*)"').Groups[1].Value
$name = "wavelodia-$version-windows-x86_64"

# Nobody needs to know whose computer it was built on.
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME '.cargo' }
foreach ($p in 'wavelodia', 'wavelodia-gui') {
    $text = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes((Join-Path (Resolve-Path $built) "$p.exe")))
    foreach ($folder in $cargoHome, "$(Get-Location)") {
        if ($text.Contains("$folder\")) { throw "$p.exe holds the names of folders on this computer" }
    }
}

$work = Join-Path ([IO.Path]::GetTempPath()) ([IO.Path]::GetRandomFileName())
New-Item -ItemType Directory "$work\$name\licenses" | Out-Null
New-Item -ItemType Directory dist -Force | Out-Null
try {
    Copy-Item "$built\wavelodia.exe", "$built\wavelodia-gui.exe", README.md, CONTRIBUTING.md, CHANGELOG.md, LICENSE "$work\$name"
    Copy-Item licenses\* "$work\$name\licenses"
    New-Item -ItemType Directory "$work\$name\docs" | Out-Null
    Copy-Item docs\* "$work\$name\docs"
    Compress-Archive "$work\$name" "dist\$name.zip" -Force
} finally {
    Remove-Item $work -Recurse -Force
}
$hash = (Get-FileHash "dist\$name.zip" -Algorithm SHA256).Hash.ToLower()
[IO.File]::WriteAllText((Join-Path (Get-Location) "dist\$name.zip.sha256"), "$hash  $name.zip`n")
Write-Output "Packed dist\$name.zip"

<#
.SYNOPSIS
  Builds the Cindrix Publisher portable test distribution for Windows x64 from this checkout.

.DESCRIPTION
  Release build of designcraft.exe (the application) and designcraft-cli.exe (headless and automation), then a folder
  and a zip holding both, a VERSION.txt that names the exact commit, and the author-testing notes. Nothing is signed
  or published: the zip is a test artifact. Run from the repository root in a Visual Studio developer shell with a Rust
  toolchain that has the x86_64-pc-windows-msvc target.

  .\packaging\windows\cindrix-portable.ps1 [-OutDir dist]
#>
param([string]$OutDir = "dist")
$ErrorActionPreference = "Stop"

cargo build --release --locked -p designcraft -p designcraft-cli
if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }

$version = (Select-String -Path Cargo.toml -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1).Matches.Groups[1].Value
$commit = (git rev-parse --short=12 HEAD).Trim()
$name = "CindrixPublisher-$version-$commit-win-x64"
$stage = Join-Path $OutDir $name
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force $stage | Out-Null

Copy-Item target\release\designcraft.exe (Join-Path $stage "CindrixPublisher.exe")
Copy-Item target\release\designcraft-cli.exe (Join-Path $stage "CindrixPublisher-cli.exe")
Copy-Item LICENSE-APACHE, LICENSE-MIT, NOTICE $stage
Copy-Item packaging\windows\cindrix-smoke.dcs $stage

@"
Cindrix Publisher (test build)
Version: $version
Commit:  $commit
Built:   $((Get-Date).ToUniversalTime().ToString("u"))
Target:  x86_64-pc-windows-msvc, release configuration
Signed:  no. Windows SmartScreen will warn; choose More info, then Run anyway.
"@ | Set-Content -Encoding UTF8 (Join-Path $stage "VERSION.txt")

@"
CINDRIX PUBLISHER, PORTABLE TEST BUILD

Run CindrixPublisher.exe. Nothing is installed; settings and recovery files live in your user profile. The program makes
no network connections of its own.

Author testing still to do on a real Windows display (this build has been exercised only by an automated smoke test):
  1. Start the program: the window opens in Standard Mode.
  2. New publication, place a manuscript, add pages, save, close and reopen.
  3. Place a picture; crop, Free Transform (Ctrl+T), adjust, replace; watch the text wrap follow.
  4. Switch to Expert Mode and back: the same document, the same undo history.
  5. Export a PDF and open it.
  6. Report anything that looks wrong, with the VERSION.txt commit.

Headless check: CindrixPublisher-cli.exe script cindrix-smoke.dcs (writes cindrix-smoke.designcraft and cindrix-smoke.pdf).
"@ | Set-Content -Encoding UTF8 (Join-Path $stage "README-TESTING.txt")

$zip = "$stage.zip"
if (Test-Path $zip) { Remove-Item -Force $zip }
Compress-Archive -Path $stage -DestinationPath $zip
Write-Host "Built $zip"

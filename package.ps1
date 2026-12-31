$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath $PSScriptRoot
$utf = [Text.UTF8Encoding]::new($false)
function Write-Checksum([string]$Path) {
    $digest = (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
    [IO.File]::WriteAllText("$Path.sha256", $digest, $utf)
}
# Keep the build machine's home directory out of panic locations and debug paths.
$env:CARGO_ENCODED_RUSTFLAGS = @("--remap-path-prefix=$env:USERPROFILE=/build", "--remap-path-prefix=$PSScriptRoot=.") -join [char]31
cargo test --locked --release
if ($LASTEXITCODE) { throw 'Tests failed' }
cargo build --locked --release
if ($LASTEXITCODE) { throw 'Build failed' }
$version = (Select-String '^version = "(.+)"' keyboard.toml).Matches.Groups[1].Value
if ($version -notmatch '^\d+\.\d+\.\d+$' -or !(Select-String -SimpleMatch "version = `"$version`"" Cargo.toml)) { throw 'Check version' }
$out = Join-Path $PSScriptRoot 'out'
$stage = Join-Path $out "stage-$([Guid]::NewGuid())\keyboard"
New-Item -ItemType Directory -Path "$stage\bin","$stage\data","$stage\locales" | Out-Null
if ((Get-FileHash keyboard.toml).Hash -ne (Get-Content keyboard.toml.sha256 -Raw).Trim()) { throw 'Manifest checksum mismatch' }
Copy-Item keyboard.toml "$stage\manifest.toml"
Copy-Item keyboard.toml.sha256 "$stage\manifest.toml.sha256"
Copy-Item target\release\SmoothKeyboard.exe "$stage\bin"
Write-Checksum "$stage\bin\SmoothKeyboard.exe"
Copy-Item LICENSE,README.md,NOTICE.md,ADAPTATION.md,keyboard.png,floating.png,compact.png,settings.png "$stage"
foreach ($file in 'keyboard.toml','keyboard.toml.sha256','keyboard.png','floating.png','compact.png','settings.png') { Copy-Item $file $out }
$zip = Join-Path $out "SmoothKeyboard-$version-windows-x64.zip"
Compress-Archive -Path $stage -DestinationPath $zip -Force
Write-Checksum $zip
Get-FileHash $zip

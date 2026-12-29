# Run with PowerShell 7 and the Rust MSVC toolchain.
param([switch]$Offline)
$ErrorActionPreference='Stop'
$target='x86_64-pc-windows-msvc'
Push-Location "$PSScriptRoot/.."
try {
    $flags=@('--locked','--release','--target',$target)
    if($Offline){$flags+='--offline'}
    cargo --config scripts/portable.toml build @flags
    if($LASTEXITCODE){throw 'Release build failed'}
    $meta=cargo metadata --locked --offline --no-deps --format-version 1 | ConvertFrom-Json
    if($LASTEXITCODE){throw 'Cannot locate target directory'}
    $version=($meta.packages|Where-Object name -eq 'depet').version
    $name="DePet-$version-windows-x64"
    $exe=Join-Path $meta.target_directory "$target/release/depet.exe"
    if ((Get-Item $exe).VersionInfo.ProductVersion -ne $version) {throw 'Bad executable version resource'}
    $dist=(New-Item -ItemType Directory -Path dist -Force).FullName
    $temp=(New-Item -ItemType Directory -Path (Join-Path $meta.target_directory ("pack-"+[Guid]::NewGuid().ToString("N")))).FullName
    $stage=(New-Item -ItemType Directory -Path "$temp/$name").FullName
    Copy-Item -LiteralPath $exe -Destination "$stage/DePet.exe"
    Copy-Item -LiteralPath packaging/README.zh-CN.txt -Destination "$stage/README.zh-CN.txt"
    $copyright=Join-Path (rustc --print sysroot) "share/doc/rust/COPYRIGHT-library.html"
    if (!(Test-Path -LiteralPath $copyright)) { throw 'Install rust-docs for this toolchain to include its notices' }
    Copy-Item -LiteralPath $copyright -Destination "$stage/RUST-NOTICES.html"
    & "$PSScriptRoot/notices.ps1" -Destination "$stage/THIRD_PARTY_NOTICES.txt"
    $sums=Get-ChildItem -LiteralPath $stage -File | Sort-Object Name | ForEach-Object {
        (Get-FileHash -LiteralPath $_.FullName).Hash.ToLowerInvariant()+'  '+$_.Name
    }
    $sums | Set-Content -LiteralPath "$stage/SHA256SUMS.txt" -Encoding ascii
    $zip="$temp/$name.zip"
    [IO.Compression.ZipFile]::CreateFromDirectory($stage,$zip,[IO.Compression.CompressionLevel]::Optimal,$true)
    $dest=(New-Item -ItemType Directory -Path "$dist/$name" -Force).FullName
    foreach ($f in Get-ChildItem -LiteralPath $stage -File){
        Copy-Item -LiteralPath $f.FullName -Destination (Join-Path $dest $f.Name) -Force
    }
    Copy-Item -LiteralPath $zip -Destination "$dist/$name.zip" -Force
    $digest=(Get-FileHash -LiteralPath "$dist/$name.zip").Hash.ToLowerInvariant()
    "$digest  $name.zip" | Set-Content -LiteralPath "$dist/$name.zip.sha256" -Encoding ascii
    "$dist/$name.zip"
    "SHA256 $digest"
} finally {Pop-Location}

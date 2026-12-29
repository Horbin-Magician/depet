# Verify every artifact and launch only a ZIP built locally by package.ps1.
param([switch]$AllowWindow)
$ErrorActionPreference='Stop'
Push-Location "$PSScriptRoot/.."
try{
    $meta=cargo metadata --no-deps --offline --locked --format-version 1|ConvertFrom-Json
    $version=($meta.packages|Where-Object name -eq 'depet').version
    $name="DePet-$version-windows-x64"
    $zip=(Resolve-Path -LiteralPath "dist/$name.zip").Path
    $sum=Get-Content -LiteralPath "$zip.sha256" -Raw
    if($sum.Trim() -ne ((Get-FileHash -LiteralPath $zip).Hash+"  $name.zip")) {throw 'Archive digest mismatch'}
    $dir=(New-Item -ItemType Directory -Path (Join-Path $meta.target_directory ("便携包 验证 "+[guid]::NewGuid().ToString('N')))).FullName
    [IO.Compression.ZipFile]::ExtractToDirectory($zip,$dir)
    $root=Join-Path $dir $name
    $expected=@('DePet.exe','README.zh-CN.txt','RUST-NOTICES.html','THIRD_PARTY_NOTICES.txt')
    function Test-Contents {
        $items=@(Get-ChildItem -LiteralPath $root -File -Recurse)
        if($items.Count -ne $expected.Count+1){throw 'Incorrect file count'}
        $hashes=Get-Content -LiteralPath "$root/SHA256SUMS.txt"
        if ($hashes.Count -ne $expected.Count){throw 'Incorrect checksum manifest'}
        foreach($f in $expected){
            $file=Get-Item -LiteralPath "$root/$f"
            if(!$file.Length -or ((Get-FileHash -LiteralPath $file.FullName).Hash+'  '+$f) -notin $hashes){throw "Invalid $f"}
        }
    }
    Test-Contents
    $exe=Join-Path $root 'DePet.exe'
    $built=Join-Path $meta.target_directory 'x86_64-pc-windows-msvc/release/depet.exe'
    if((Get-FileHash $exe).Hash -ne (Get-FileHash $built).Hash){throw 'Executable differs from local build'}
    if ((Get-Item $exe).VersionInfo.ProductVersion -ne $version){throw 'Version mismatch'}
    "PASS: ZIP, SHA256, contents, binary and version"
    if($AllowWindow) {
        & "$PSScriptRoot/preferences.ps1" -Executable $exe
        Test-Contents
        'PASS: clean launch and shutdown from an extracted path containing spaces and Unicode'
    }
} finally {Pop-Location}

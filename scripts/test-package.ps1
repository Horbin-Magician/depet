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
        # A minimal child PATH excludes Cargo and local development tools.
        # This tests the default data directory in a disposable child profile.
        if (!('PetInput' -as [type])){Add-Type -Path "$PSScriptRoot/PetInput.cs"}
        $options=[Diagnostics.ProcessStartInfo]::new($exe)
        $options.WindowStyle='Hidden'
        $options.UseShellExecute=$false
        $options.WorkingDirectory=$root
        $options.Environment['LOCALAPPDATA']=Join-Path $dir '新的用户目录'
        $options.Environment['PATH']="$env:SystemRoot\System32;$env:SystemRoot"
        $before=[PetInput]::GetForegroundWindow()
        $app=[Diagnostics.Process]::Start($options)
        $pet=[IntPtr]::Zero
        try{
            $settings=Join-Path $options.Environment['LOCALAPPDATA'] 'DePet/settings.json'
            for ($i=0; $i -lt 70; $i++){
                if($app.HasExited){throw "Default startup failed ($($app.ExitCode))"}
                $pet=[PetInput]::Find($app.Id)
                if($pet -ne 0 -and (Test-Path -LiteralPath $settings)){break}
                Start-Sleep -Milliseconds 75
            }
            if ($pet -eq 0 -or [PetInput]::GetForegroundWindow() -ne $before) {throw 'Missing pet or changed foreground'}
            $icon=[PetInput+Rect]::new()
            if([PetInput]::TrayStatus($pet,[ref]$icon) -ne 0){throw 'Missing notification icon'}
            $defaults=Get-Content -LiteralPath $settings -Raw | ConvertFrom-Json
            if ($defaults.mode -ne 'free' -or $defaults.audio -or $defaults.shortcut -or !$defaults.topmost) {
                throw 'Unexpected first-launch preferences'
            }
            if($app.Modules | Where-Object ModuleName -Match '^vcruntime\d+.*\.dll$'){
                Write-Warning 'A VC runtime is loaded transitively. Check the executable import table.'
            }
            [void][PetInput]::PostMessageW($pet,0x10,0,0)
            if (!$app.WaitForExit(3000) -or $app.ExitCode -ne 0) {throw 'Shutdown failed'}
            if([PetInput]::TrayStatus($pet,[ref]$icon) -eq 0){throw 'Notification icon left behind'}
        } finally {
            if(!$app.HasExited){
                if($pet -ne 0){[void][PetInput]::PostMessageW($pet,0x10,0,0)}
                if(!$app.WaitForExit(2200)){$app.Kill();$app.WaitForExit()}
            }
            $app.Dispose()
        }
        'PASS: first launch with minimal PATH, default settings, focus and notification icon'
        & "$PSScriptRoot/preferences.ps1" -Executable $exe
        Test-Contents
        'PASS: clean launch and shutdown from an extracted path containing spaces and Unicode'
    }
} finally {Pop-Location}

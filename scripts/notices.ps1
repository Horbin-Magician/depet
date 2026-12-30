# Build an index of the actual target graph. Material in packaging/licenses
# supplements .crate archives which did not bundle their upstream license.
param([Parameter(Mandatory)][string]$Destination)
$ErrorActionPreference='Stop'
$target='x86_64-pc-windows-msvc'
$raw=cargo metadata --locked --offline --filter-platform $target --format-version 1
if ($LASTEXITCODE) { throw 'Cannot read locked dependency metadata' }
$metadata=$raw | ConvertFrom-Json -Depth 80
$graph=cargo tree --locked --offline --target $target --prefix none --edges normal,build --format '{p}'
if ($LASTEXITCODE) { throw 'Cannot enumerate dependencies' }
$needed=@{}
foreach($row in $graph) {
    if($row -notmatch '^([A-Za-z0-9_-]+) v([^ ]+)'){ throw "Unexpected cargo tree line $row" }
    $needed["$($Matches[1])-$($Matches[2])"]=$true
}
$entries=@{
    'accesskit-0.24.1'='accesskit'
    'accesskit_consumer-0.38.0'='accesskit'
    'accesskit_windows-0.34.0'='accesskit'
    'lyon_geom-1.0.20'='lyon_path'
    'lyon_path-1.0.19'='lyon_path'
    'profiling-1.0.18'='profiling'
    'profiling-procmacros-1.0.18'='profiling'
    'svg_fmt-0.4.5'='svg_fmt'
    'taffy-0.16.1'='taffy'
    # This archive declares MIT and supplies the authors but no license file.
    # Use the standard MIT grant without adding an inferred copyright year.
    'seahash-4.1.0'='accesskit'
}
$index=[Text.StringBuilder]::new()
$body=[Text.StringBuilder]::new()
$ids=@{}
[void]$index.AppendLine('DePet | Third-party notices')
[void]$index.AppendLine('Target graph includes Rust build dependencies. Repeated texts are indexed once.')
[void]$index.AppendLine('For Rust library components see RUST-NOTICES.html.')
[void]$index.AppendLine('Cat Cursor by brocketdesign — Midnight character and Windows renderer')
[void]$index.AppendLine('https://github.com/brocketdesign/cat-cursor/tree/320436985a25f86e9e4518ab54f4dce4d7f83117/windows')
[void]$index.AppendLine('Built from the supplied local cat.hlsl. Style, projection, poses, animation, effects and icon framing adapted in Rust.')
[void]$index.AppendLine('No explicit license file accompanied the supplied copy. Local build only.')
[void]$index.AppendLine('The local cat and dog sounds were generated with OpenAI Sound.')
[void]$index.AppendLine('SeaHash is credited to the authors named in its Cargo manifest with the standard MIT grant.')
[void]$index.AppendLine()
$count=0
foreach($p in $metadata.packages | Sort-Object name,version) {
    $key="$($p.name)-$($p.version)"
    if(!$needed.ContainsKey($key)){ continue }
    $needed.Remove($key)
    if($p.name -eq 'depet'){continue}
    $count++
    $folder=Split-Path -Parent $p.manifest_path
    $sources=@(Get-ChildItem -LiteralPath $folder -File |
        Where-Object Name -Match '^(LICEN[CS]E|NOTICE|COPYING|COPYRIGHT|UNLICENSE|AUTHORS)' |
        Sort-Object Name | ForEach-Object FullName)
    if(!$sources.Count){
        if(!$entries.ContainsKey($key)){throw "Review license for $key"}
        $sources=@((Resolve-Path -LiteralPath "$PSScriptRoot/../packaging/licenses/$($entries[$key]).txt").Path)
    }
    [void]$index.AppendLine("$key    $($p.license)")
    if($p.repository){[void]$index.AppendLine($p.repository)}
    if($p.authors.Count){[void]$index.AppendLine('Authors — '+($p.authors -join ', '))}
    $refs=foreach($path in $sources) {
        $s=[IO.File]::ReadAllText($path).Trim().Replace("`r`n","`n")
        if(!$s){throw "Empty notice for $key"}
        $digest=[Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($s)))
        if(!$ids.ContainsKey($digest)){
            $id=1+$ids.Count
            $ids[$digest]=$id
            [void]$body.AppendLine("----- [$id] -----")
            [void]$body.AppendLine($s)
            [void]$body.AppendLine()
        }
        "[$($ids[$digest])]"
    }
    [void]$index.AppendLine(($refs -join ' '))
    [void]$index.AppendLine()
}
if($needed.Count -gt 0){throw "Missing target metadata for $($needed.Keys -join ', ')"}
[void]$index.AppendLine("End of index. $count packages, $($ids.Count) distinct texts.")
[IO.File]::WriteAllText($Destination,$index.ToString()+[Environment]::NewLine+$body.ToString())
"Notices verified for $count target packages and $($ids.Count) distinct texts."

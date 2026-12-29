# Recreate a time series plot from the resource log, without re-running DePet.
param([Parameter(Mandatory)][string]$Path,[string]$Svg)
$ErrorActionPreference='Stop'
$data=@(Import-Csv -LiteralPath $Path)
if ($data.Count -lt 3){throw 'At least three samples are required'}
$metrics='PrivateWS','PrivateBytes','GDI','USER','Handles'
$time=$null
$gap=0.0
foreach($row in $data){
    foreach($field in @('Elapsed')+$metrics){
        if($row.$field -notmatch '^\d+(\.\d+)?$'){throw "Invalid or missing $field"}
        $row.$field=[double]$row.$field
    }
    if($row.Visible -notin 'True','False'){throw 'Missing visibility flag'}
    if($null -ne $time){
        if($row.Elapsed -le $time){throw 'Duplicate or out of order samples'}
        $gap=[Math]::Max($gap,$row.Elapsed-$time)
    }
    $time=$row.Elapsed
}
$origin=$data[0].Elapsed
$duration=$data[-1].Elapsed-$origin
$window=[Math]::Min(3600.0,$duration/3)
# Ignore sub-second timer jitter at either window's inside boundary.
$tolerance=[Math]::Min(0.5,$window/10)
$start=@($data|Where-Object {($_.Elapsed-$origin) -lt ($window-$tolerance)})
$end=@($data|Where-Object {($_.Elapsed-$origin) -gt ($duration-$window+$tolerance)})
function Mean($samples,[string]$field){ [Math]::Round(($samples|Measure-Object -Property $field -Average).Average,3) }
"Samples=$($data.Count) elapsed=$([Math]::Round($duration,2))s longest gap=$([Math]::Round($gap,2))s hidden=$(@($data|Where-Object Visible -eq 'False').Count)"
"First/last window=$([Math]::Round($window)) seconds ($($start.Count)/$($end.Count) samples)"
foreach($field in $metrics){
    $stats=$data|Measure-Object -Property $field -Minimum -Maximum -Average
    [pscustomobject]@{ Metric=$field; Minimum=$stats.Minimum; Maximum=$stats.Maximum
        Average=[Math]::Round($stats.Average,3); FirstMean=Mean $start $field; LastMean=Mean $end $field }
}
if(!$Svg){return}
$svgText=[Text.StringBuilder]::new()
function Add-Svg([string]$line){[void]$svgText.AppendLine($line)}
function Number([double]$value){$value.ToString('0.##',[Globalization.CultureInfo]::InvariantCulture)}
$unit=if($duration -ge 3600){3600}else{60}
$timeLabel=if($unit -eq 3600){'小时'}else{'分钟'}
Add-Svg '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 860 424" width="860" height="424" role="img" aria-labelledby="title">'
Add-Svg '<title id="title">DePet 混合场景实测私有工作集与 GDI 对象数</title>'
Add-Svg '<rect width="860" height="424" rx="16" fill="#191920"/>'
Add-Svg '<g font-family="Segoe UI, Microsoft YaHei UI, sans-serif" fill="#f9f6ed">'
Add-Svg '<text x="30" y="36" font-size="20" font-weight="bold">DePet  ·  持续运行资源记录</text>'
Add-Svg ('<text x="828" y="35" font-size="14" text-anchor="end" fill="#b1b1c4">{0} 个样本  /  {1} {2}</text>' -f $data.Count,(Number ($duration/$unit)),$timeLabel)
function Add-Series([string]$field,[string]$label,[string]$color,[int]$top) {
    $stats=$data | Measure-Object -Property $field -Minimum -Maximum
    $max=[Math]::Max(10.0,[Math]::Ceiling($stats.Maximum*1.15/10)*10)
    Add-Svg ('<text x="30" y="{0}" font-size="15" fill="{1}">{2}</text>' -f ($top-15),$color,$label)
    Add-Svg ('<text x="828" y="{0}" font-size="14" text-anchor="end">范围  {1} – {2}</text>' -f ($top-15),(Number $stats.Minimum),(Number $stats.Maximum))
    foreach($step in 0,1,2) {
        $y=$top+104-52*$step
        Add-Svg ('<path d="M75 {0}h753" stroke="#434354"/>' -f $y)
        Add-Svg ('<text x="62" y="{0}" font-size="12" fill="#b1b1c4" text-anchor="end">{1}</text>' -f ($y+4),($step*$max/2))
    }
    $points=foreach($row in $data){
        $x=75+753*($row.Elapsed-$origin)/$duration
        $y=$top+104-104*$row.$field/$max
        "$(Number $x),$(Number $y)"
    }
    Add-Svg ('<polyline points="{0}" fill="none" stroke="{1}" stroke-width="1.9" stroke-linejoin="round"/>' -f ($points -join ' '),$color)
}
Add-Series 'PrivateWS' '私有工作集（MiB）' '#ffc458' 94
Add-Series 'GDI' 'GDI 对象（个）' '#8ddbc7' 262
for($i=0;$i -le 4;$i++){
    Add-Svg ('<text x="{0}" y="393" font-size="13" text-anchor="middle" fill="#b1b1c4">{1} {2}</text>' -f (Number (75+753*$i/4)),(Number ($i*$duration/(4*$unit))),$timeLabel)
}
Add-Svg '</g></svg>'
$svgText.ToString()|Set-Content -LiteralPath $Svg -Encoding utf8NoBOM

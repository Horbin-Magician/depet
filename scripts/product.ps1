# Dot-sourced by interaction.ps1 -Live with its own temporary settings and text editor.
if (!$Live -or !$AllowMouse -or !$pet) { throw 'Run interaction.ps1 -AllowMouse -Live instead' }
Wait-Desktop 850
$r=[PetInput]::Bounds($pet)
$side=$r.Right-$r.Left
$x=$r.Left+$side/2
$y=$r.Top+$side/2
Assert-Pet ([Math]::Abs(($area.Bottom-$r.Top)-154*$side/180) -le 1) 'feet touch work area floor'
$shadow=[PetInput]::Other($proc.Id,$pet,[int]($side*0.74),[int]($side*0.82))
Assert-Pet ($shadow -ne 0) 'ground shadow present'
Assert-Pet (([PetInput]::GetWindowLongW($shadow,-20) -band 0x8080020) -eq 0x8080020) 'shadow is passive and layered'
$edge=[PetInput+Point]::new(($x-0.28*$side),($area.Bottom-0.07*$side))
Assert-Pet ([PetInput]::WindowFromPoint($edge) -eq $editor.Handle) 'shadow passes through to editor'
Assert-Editor
Press-Pet $x $y
Move-Pointer ($x-90) ($y-175)
Wait-Desktop 180
Assert-Pet (![PetInput]::IsWindowVisible($shadow)) 'shadow hides while carried'
Release-Pointer
Wait-Desktop 1150
Assert-Pet ([PetInput]::IsWindowVisible($shadow)) 'shadow returns after landing'
Assert-Position ($r.Left-90) $r.Top
$x-=90
'PASS: real gravity, stable landing and focus'

# Signal MK_SHIFT only to the test pet. The physical cursor ends half a
# window away. Do not use global keyboard injection or change keyboard focus.
function Send-ViewPress {
    $center=[int]($side/2)*65536+[int]($side/2)
    Assert-Pet ([PetInput]::PostMessageW($pet,0x201,5,$center)) 'Shift press'
    Wait-Desktop 80
    [void][PetInput]::PostMessageW($pet,0x202,4,$center)
    Wait-Desktop 200
    Assert-Position ($r.Left-90) $r.Top
    Assert-Editor
}
Move-Pointer ($x+$side/2) $y
Send-ViewPress
Assert-Pet ([PetInput]::SilhouetteCenter($pet) -lt 0.48) 'drag turns pet towards the back'
Move-Pointer $x $y
Send-ViewPress
Assert-Pet ([PetInput]::SilhouetteCenter($pet) -gt 0.52) 'Shift click returns to default camera'
Invoke-Menu 4 -FromTray
Wait-Desktop 1270
Assert-Pet ([PetInput]::SilhouetteCenter($pet) -lt 0.48) 'tray rotates model'
Wait-Desktop 1930
Assert-Editor
Assert-Pet ([PetInput]::SilhouetteCenter($pet) -gt 0.52) 'full turn completes'
'PASS: manual 180 degree orbit, reset, tray turn, position and focus'

Invoke-Menu 0
Wait-Desktop 160
$effect=[PetInput]::Other($proc.Id,$pet,12,($side/2))
Assert-Pet ($effect -ne 0) 'heart appeared'
Assert-Pet (([PetInput]::GetWindowLongW($effect,-20) -band 32) -eq 32) 'heart passes through'
Invoke-Menu 1
Wait-Desktop 800
Assert-Editor
Assert-Pet ([PetInput]::IsWindowVisible($effect)) 'dream bubble'
Invoke-Menu 1 -FromTray
Wait-Desktop 550
Assert-Pet (![PetInput]::IsWindowVisible($effect)) 'woke up'
'PASS: petting, sleep, wake, nonblocking decorations'

Wait-Desktop 1300
foreach($at in 70,101,70,101,70,101) {
    Move-Pointer ($x+($at-90)*$side/180) ($y-12*$side/180)
    Wait-Desktop 55
    Assert-Editor
}
Wait-Desktop 130
Assert-Pet ([PetInput]::IsWindowVisible($effect)) 'real strokes cause purring'
Move-Pointer $x $y
foreach($tap in 1,2) {
    [PetInput]::Mouse(2,$pet)
    $script:pressed=$true
    Wait-Desktop 45
    [PetInput]::Mouse(4,0)
    $script:pressed=$false
    Wait-Desktop 85
}
Wait-Desktop 140
Assert-Editor
Assert-Pet ([PetInput]::Bounds($pet).Top -lt ($r.Top-$side/6)) 'double click jump'
Wait-Desktop 950
Assert-Position ($r.Left-90) $r.Top
'PASS: real back-and-forth strokes, double-click jump and landing'

Invoke-Menu 3 -FromTray
Wait-Desktop 1400
Assert-Editor
Assert-Pet ([PetInput]::IsWindowVisible($effect)) 'ball active'
Assert-Pet (([PetInput]::GetWindowLongW($effect,-20) -band 32) -eq 0) 'yarn interactive'
$gripped=$false
for($i=0; $i -lt 24; $i++) {
    $toy=[PetInput]::Bounds($effect)
    $tx=($toy.Left+$toy.Right)/2
    $ty=($toy.Top+$toy.Bottom)/2
    Move-Pointer $tx $ty
    if ([PetInput]::WindowFromPoint([PetInput+Point]::new($tx,$ty)) -eq $effect) {
        [PetInput]::Mouse(2,$effect)
        $script:pressed=$true
        Wait-Desktop 60
        if ([PetInput]::Info($effect).capture -eq $effect) { $gripped=$true; break }
        Release-Pointer
    }
    Wait-Desktop 60
}
Assert-Pet $gripped 'drag ball'
Move-Pointer ($area.Right/2) ($area.Bottom/2)
Wait-Desktop 130
Assert-Pet ([PetInput]::Info($effect).capture -eq $effect) 'ball drag capture'
Release-Pointer
Wait-Desktop 650
Assert-Pet ([PetInput]::Bounds($effect).Top -gt $area.Bottom/2) 'released ball falls'
Invoke-Menu 3 -FromTray
Wait-Desktop 200
Assert-Pet (![PetInput]::IsWindowVisible($effect)) 'stop playing'
Assert-Editor
'PASS: play, catch, throw and remove yarn'

for($i=0; $i -lt 70; $i++){
    Wait-Desktop 100
    if ([PetInput]::Bounds($pet).Left -eq $r.Left-90){break}
}
Assert-Position ($r.Left-90) $r.Top
'PASS: pet returned to the selected spot after play'
$trayRect=[PetInput+Rect]::new()
for($i=1;$i -le $Cycles;$i++){
    Invoke-Menu 10 -FromTray
    Assert-Pet (![PetInput]::IsWindowVisible($pet)) "hidden #$i"
    Assert-Pet (![PetInput]::IsWindowVisible($shadow)) "shadow hidden #$i"
    Assert-Pet ([PetInput]::TrayStatus($pet,[ref]$trayRect) -eq 0) "tray available #$i"
    if($i -eq 1) {
        $form.FormBorderStyle='None'
        $form.Bounds=[System.Windows.Forms.Screen]::PrimaryScreen.Bounds
        Wait-Desktop 1050
        $form.Bounds=$area
        Wait-Desktop 1050
        Assert-Pet (![PetInput]::IsWindowVisible($pet)) 'manual hide persists across fullscreen'
        [void]$editor.Focus()
        $editor.Select(3,0)
    }
    [void][PetInput]::PostMessageW($pet,0x8031,0,0x10400)
    Wait-Desktop 280
    Assert-Pet ([PetInput]::IsWindowVisible($pet)) "restored #$i"
    Assert-Pet ([PetInput]::IsWindowVisible($shadow)) "shadow restored #$i"
    Assert-Editor
}
"PASS: $Cycles hide and restore cycles, including a fullscreen transition"
Invoke-Menu 8 -FromTray
Wait-Desktop 250
$prefs=[PetInput]::Other($proc.Id,$pet,[int]($side*2.5),[int]($side*3.1))
Assert-Pet ($prefs -ne 0) 'open settings from tray'
[void][PetInput]::PostMessageW($prefs,0x10,0,0)
Wait-Desktop 230
Assert-Pet (!$proc.HasExited) 'settings close leaves pet running'
Invoke-Menu 14 -FromTray
Assert-Pet ($proc.WaitForExit(2500) -and $proc.ExitCode -eq 0) 'exit from full product tray menu'
Assert-Pet ([PetInput]::TrayStatus($pet,[ref]$trayRect) -ne 0) 'icon removed at exit'
'PASS: settings and quit from full tray menu'

# Dot-sourced by interaction.ps1 -Live with its own temporary settings and text editor.
if (!$Live -or !$AllowMouse -or !$pet) { throw 'Run interaction.ps1 -AllowMouse -Live instead' }
Wait-Desktop 850
$r=[PetInput]::Bounds($pet)
$side=$r.Right-$r.Left
$x=$r.Left+$side/2
$y=$r.Top+$side/2
Assert-Pet ([Math]::Abs(($area.Bottom-$r.Top)-154*$side/180) -le 1) 'feet touch work area floor'
Assert-Editor
Press-Pet $x $y
Move-Pointer ($x-90) ($y-175)
Wait-Desktop 180
Release-Pointer
Wait-Desktop 1150
Assert-Position ($r.Left-90) $r.Top
$x-=90
'PASS: real gravity, stable landing and focus'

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

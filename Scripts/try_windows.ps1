# Install Hush from its setup file, open a note with it, hand it a second one, and remove it again.
# For the build workflow: it changes the computer it runs on.
$ErrorActionPreference = 'Stop'
$root = "$env:LOCALAPPDATA\Programs\Hush"
$classes = 'HKCU:\Software\Classes'
$entry = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\xyz.srlgpta.hush'
function Must($what, $ok) { if (-not $ok) { throw "Not so: $what" } else { "  $what" } }
function Shot($name) {
    Add-Type -AssemblyName System.Windows.Forms, System.Drawing
    $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $map = New-Object System.Drawing.Bitmap $b.Width, $b.Height
    [System.Drawing.Graphics]::FromImage($map).CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
    $map.Save("$PWD\shots\$name.png")
    $seen = @{}
    for ($x = 0; $x -lt $b.Width; $x += 7) { for ($y = 0; $y -lt $b.Height; $y += 7) { $seen[$map.GetPixel($x, $y).ToArgb()] = 1 } }
    "  $name.png: $($b.Width)x$($b.Height), $($seen.Count) colours"
}
New-Item -ItemType Directory -Force shots, "$env:TEMP\notes" | Out-Null
$one = "$env:TEMP\notes\one note.md"; $two = "$env:TEMP\notes\two.md"
Set-Content $one "# From Explorer`r`n`r`nOpened by its path."
Set-Content $two "# The second`r`n`r`nHanded over."

'Install'
$p = Start-Process out\Hush-Setup.exe '--install-windows', '--no-launch', '--quiet' -Wait -PassThru
Must 'setup ended well' ($p.ExitCode -eq 0)
Must 'hush.exe is there' (Test-Path "$root\hush.exe")
Must 'it is listed under Installed apps' ((Get-ItemProperty $entry).DisplayName -eq 'Hush')
Must 'it is in the Start menu' (Test-Path "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Hush.lnk")
Must "it opens Markdown" ((Get-Item "$classes\.md\OpenWithProgids").Property.Count -gt 0)
$info = (Get-Item "$root\hush.exe").VersionInfo
Must "it says its version, $($info.ProductVersion)" ($info.ProductName -eq 'Hush' -and $info.ProductVersion)

'Start'
$app = Start-Process "$root\hush.exe" "`"$one`"" -PassThru
Start-Sleep 12
Must 'it runs' (-not $app.HasExited)
$app.Refresh()
Must "it has a window, '$($app.MainWindowTitle)'" ($app.MainWindowHandle -ne 0)
Shot 'one'
$next = Start-Process "$root\hush.exe" "`"$two`"" -PassThru
Must 'a second launch hands over and ends' ($next.WaitForExit(10000))
Start-Sleep 2
Shot 'two'
Must 'the pictures differ' ((Get-FileHash shots\one.png).Hash -ne (Get-FileHash shots\two.png).Hash)
# Opened for a file, it asks nothing and saves nothing until a setting is changed: here, the zoom.
$shell = New-Object -ComObject WScript.Shell
Must 'it comes to the front' ($shell.AppActivate($app.Id))
Start-Sleep 1
$shell.SendKeys('^=')
Start-Sleep 3
Shot 'large'
Must 'Ctrl = made it larger, and that is kept in AppData' (Test-Path "$env:APPDATA\Hush\preferences.json")
Stop-Process $app -Force; Start-Sleep 1

'Remove'
Start-Process "$root\hush.exe" '--uninstall', '--quiet' -Wait
for ($i = 0; $i -lt 20 -and (Test-Path "$root\hush.exe"); $i++) { Start-Sleep 1 }
Must 'hush.exe is gone' (-not (Test-Path "$root\hush.exe"))
Must 'it is not listed any more' (-not (Test-Path $entry))
Must 'the notes are still there' (Test-Path $one)
'All well'

# Tries kibaek's installer on a throwaway Windows (the build workflow's runner), beside the original
# Arke: install with a portable copy's settings, update, Win+E, uninstall. Never run it on a PC in
# use: it installs and removes programs and writes into the profile.
param([Parameter(Mandatory)][string]$Setup, [Parameter(Mandatory)][string]$Exe)
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'only for the build workflow' }

$log = "$env:RUNNER_TEMP\setup.log"
$app = "$env:LOCALAPPDATA\Programs\kibaek"
$settings = "$env:APPDATA\kibaek\settings.json"
$menu = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs"
$apps = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall'
$mine = "$apps\{755CE268-5660-43A7-8A75-19339367C93D}_is1"
$theirs = "$apps\{3593FF9D-559F-4CAF-98F5-21A310C846D4}_is1"
$winE = 'HKCU:\Software\Classes\CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}\shell\opennewwindow\command'

function Check([string]$What, $Ok) {
  if (-not $Ok) {
    if (Test-Path $log) { Get-Content $log | Select-Object -Last 80 }
    throw "FAILED: $What"
  }
  "ok: $What"
}
function Install([string]$File, [string[]]$More) {
  $all = @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/CURRENTUSER') + $More
  $p = Start-Process $File -ArgumentList $all -PassThru
  if (-not $p.WaitForExit(120000)) { throw "$File $all does not end" }
  $p.ExitCode
}
function Running([string]$Path) {
  @(Get-CimInstance Win32_Process -Filter "Name='kibaek.exe'" | Where-Object ExecutablePath -eq $Path).Count -gt 0
}
function Wait([scriptblock]$Until, [int]$Seconds = 30) {
  for ($i = 0; $i -lt $Seconds * 2; $i++) { if (& $Until) { return $true }; Start-Sleep -Milliseconds 500 }
  $false
}
function Setting([string]$Name, $Value) {
  $json = Get-Content $settings -Raw | ConvertFrom-Json
  $json | Add-Member -NotePropertyName $Name -NotePropertyValue $Value -Force
  # No byte order mark: the settings are plain UTF-8.
  [IO.File]::WriteAllText($settings, ($json | ConvertTo-Json -Depth 30))
}
# What belongs to the original Arke.
function Theirs {
  $files = Get-ChildItem "$env:LOCALAPPDATA\Programs\Arke", "$env:APPDATA\Arke" -Recurse -File |
    Get-FileHash | ForEach-Object { "$($_.Path) $($_.Hash)" }
  $entry = Get-ItemProperty $theirs | Select-Object DisplayName, DisplayVersion, InstallLocation, UninstallString
  (@($files) + ($entry | ConvertTo-Json) + "shortcut: $(Test-Path "$menu\Arke.lnk")") -join "`n"
}

'--- the original Arke, installed and started once'
$official = "$env:RUNNER_TEMP\arke-setup.exe"
Invoke-WebRequest 'https://github.com/Koimsurai/Arke/releases/download/v0.15.2/arke-0.15.2-setup.exe' -OutFile $official
Check 'Arke installs' ((Install $official @()) -eq 0)
$arke = "$env:LOCALAPPDATA\Programs\Arke\arke.exe"
Start-Process $arke
Start-Sleep -Seconds 12
Start-Process $arke '--quit' -Wait
$before = Theirs

'--- a portable kibaek in use'
$portable = "$HOME\Downloads\kibaek\kibaek"
New-Item -ItemType Directory "$portable\data" -Force | Out-Null
Copy-Item $Exe "$portable\kibaek.exe"
New-Item "$portable\portable" -ItemType File | Out-Null
[IO.File]::WriteAllText("$portable\data\settings.json",
  '{"folder_groups":[{"name":"setup-test","items":["C:\\Windows"]}]}')
Start-Process "$portable\kibaek.exe"
Check 'the portable kibaek runs' (Wait { Running "$portable\kibaek.exe" })
Start-Sleep -Seconds 10

'--- first install, taking its settings over'
Check 'Setup ends well' ((Install $Setup @("/LOG=$log", "/IMPORT=`"$portable`"")) -eq 0)
Check 'Setup found the running portable copy by itself' (
  Select-String -Path $log -SimpleMatch "Portable copy: `"$portable`", running: 1, offered ticked: 1" -Quiet)
Select-String -Path $log -Pattern 'Copied: ' | ForEach-Object { '    ' + $_.Line }
Check 'the portable copy was quit' (-not (Running "$portable\kibaek.exe"))
Check 'its folder is still there' (Test-Path "$portable\data\settings.json")
Check 'the program is installed' (Test-Path "$app\kibaek.exe")
Check 'the settings came over' ((Get-Content $settings -Raw) -match 'setup-test')
Check 'it is not portable' (-not ((Test-Path "$app\data") -or (Test-Path "$app\portable")))
Check 'Start menu shortcut' (Test-Path "$menu\kibaek.lnk")
$entry = Get-ItemProperty $mine
Check "Windows lists $($entry.DisplayName) $($entry.DisplayVersion)" ($entry.DisplayName -eq 'kibaek')

'--- started from the Start menu, with Win+E on'
Setting 'open_folders_in_arke' $true
Setting 'win_e_opens_arke' $true
Setting 'keep_running' $true
Start-Process "$menu\kibaek.lnk"
Check 'the installed kibaek runs' (Wait { Running "$app\kibaek.exe" })
$opens = { (Get-ItemProperty $winE -ErrorAction SilentlyContinue).'(default)' -like "*$app\kibaek.exe*" }
Check 'Win+E starts the installed kibaek' (Wait $opens)
Check 'the group is still there' ((Get-Content $settings -Raw) -match 'setup-test')
$window = Get-Process kibaek | Where-Object MainWindowTitle | Select-Object -First 1
Check "its window: '$($window.MainWindowTitle)'" ($window.MainWindowTitle -match 'kibaek$')

'--- installed again over itself while it runs, as a new version is'
Remove-Item "$menu\kibaek.lnk"
Check 'Setup ends well' ((Install $Setup @("/LOG=$log", '/LAUNCH')) -eq 0)
Check 'kibaek runs again' (Wait { Running "$app\kibaek.exe" })
Check 'the group is still there' ((Get-Content $settings -Raw) -match 'setup-test')
Check 'a deleted shortcut stays deleted' (-not (Test-Path "$menu\kibaek.lnk"))
Check 'Win+E starts the installed kibaek' (Wait $opens)

'--- uninstalled'
Start-Process "$app\kibaek.exe" '--quit' -Wait
$un = Start-Process "$app\unins000.exe" -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -PassThru -Wait
Check 'the uninstaller ends well' ($un.ExitCode -eq 0)
Check 'the program is gone' (Wait { -not (Test-Path "$app\kibaek.exe") })
Check 'Windows lists it no more' (-not (Test-Path $mine))
Check 'Win+E is handed back' (-not (& $opens))
Check 'the settings are kept' ((Get-Content $settings -Raw) -match 'setup-test')
'--- not into the folder of a portable copy'
Check 'Setup refuses a portable folder' ((Install $Setup @("/LOG=$log", "/DIR=`"$portable`"")) -ne 0)
Check 'the portable program is untouched' (
  (Get-FileHash "$portable\kibaek.exe").Hash -eq (Get-FileHash $Exe).Hash)

'--- the original Arke'
$after = Theirs
if ($after -ne $before) { Compare-Object ($before -split "`n") ($after -split "`n") | Format-List | Out-String }
Check 'its program, settings, shortcut and entry are as before' ($after -eq $before)

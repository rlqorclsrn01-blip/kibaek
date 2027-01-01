# The release before <Version>, installed on a throwaway Windows (the build workflow's runner), finds
# <Version> on GitHub and updates itself to it, as on the user's PC. Never run it on a PC in use.
param([Parameter(Mandatory)][string]$Repo, [Parameter(Mandatory)][string]$Version)
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'only for the build workflow' }

$releases = Invoke-RestMethod "https://api.github.com/repos/$Repo/releases?per_page=30"
$old = $releases | Where-Object { -not $_.draft -and [version]$_.tag_name.TrimStart('v') -lt [version]$Version } |
  Sort-Object { [version]$_.tag_name.TrimStart('v') } -Descending | Select-Object -First 1
if (-not $old) { 'No release before this one: nothing to update from.'; exit 0 }
$from = $old.tag_name.TrimStart('v')
$setup = "$env:RUNNER_TEMP\old-setup.exe"
Invoke-WebRequest "https://github.com/$Repo/releases/download/v$from/kibaek-$from-setup.exe" -OutFile $setup

$app = "$env:LOCALAPPDATA\Programs\kibaek\kibaek.exe"
$entry = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{755CE268-5660-43A7-8A75-19339367C93D}_is1'
$p = Start-Process $setup '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/CURRENTUSER' -PassThru -Wait
if ($p.ExitCode -ne 0) { throw "Setup of $from ended with $($p.ExitCode)" }
"Installed: $((Get-ItemProperty $entry).DisplayVersion)"

# A setting of the user's own, to see that it is kept.
New-Item -ItemType Directory "$env:APPDATA\kibaek" -Force | Out-Null
[IO.File]::WriteAllText("$env:APPDATA\kibaek\settings.json",
  '{"keep_running":true,"folder_groups":[{"name":"update-test","items":["C:\\Windows"]}]}')
# In the background, with no window open, a downloaded update goes in by itself.
Start-Process $app '--background'
$running = { @(Get-CimInstance Win32_Process -Filter "Name='kibaek.exe'" | Where-Object ExecutablePath -eq $app).Count -gt 0 }
$until = (Get-Date).AddMinutes(8)
do {
  Start-Sleep -Seconds 5
  $now = (Get-ItemProperty $entry).DisplayVersion
} until (($now -eq $Version -and (& $running)) -or (Get-Date) -gt $until)
if ($now -ne $Version -or -not (& $running)) {
  Get-ChildItem "$env:LOCALAPPDATA\kibaek" -Recurse -File | Format-Table FullName, Length
  Get-ChildItem "$env:LOCALAPPDATA\kibaek" -Recurse -Filter *.log | Get-Content -Tail 80
  throw "still $now, running: $(& $running)"
}
$file = (Get-Item $app).VersionInfo.FileVersion
if ($file -notlike "$Version*") { throw "the program file says $file" }
if ((Get-Content "$env:APPDATA\kibaek\settings.json" -Raw) -notmatch 'update-test') { throw 'the settings are gone' }
"ok: $from updated itself to $Version, runs, and kept its settings"

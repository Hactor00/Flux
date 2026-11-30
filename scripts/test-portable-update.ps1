$ErrorActionPreference = 'Stop'
$root = Join-Path ([IO.Path]::GetTempPath()) ('flux-portable-update-' + [guid]::NewGuid().ToString('N'))
$application = Join-Path $root 'Flux'
$stage = Join-Path $root 'update/app'
New-Item -ItemType Directory -Force $application,$stage,(Join-Path $application 'Data'),(Join-Path $application 'Downloads') | Out-Null
Set-Content -LiteralPath (Join-Path $application 'Data/settings.json') -Value 'keep settings'
Set-Content -LiteralPath (Join-Path $application 'Downloads/file.bin') -Value 'keep download'
Set-Content -LiteralPath (Join-Path $application 'a.exe') -Value 'old application'
Set-Content -LiteralPath (Join-Path $stage 'a.exe') -Value 'new application'
function Start-Process { param($FilePath,$ArgumentList,$WorkingDirectory) Set-Content -LiteralPath (Join-Path $WorkingDirectory 'restart-test.txt') -Value $FilePath; if ($ArgumentList -ne '--updated') { throw 'Missing visible update restart' } }
& "$PSScriptRoot/../src-tauri/portable-update.ps1" -FluxProcessId 2147483647 -Application $application -Stage $stage -Executable (Join-Path $application 'a.exe')
if ((Get-Content -LiteralPath (Join-Path $application 'a.exe') -Raw).Trim() -ne 'new application' -or (Get-Content -LiteralPath (Join-Path $application 'restart-test.txt') -Raw).Trim() -ne (Join-Path $application 'a.exe')) { throw 'Portable update was not applied and restarted.' }
if ((Get-Content -LiteralPath (Join-Path $application 'Data/settings.json') -Raw).Trim() -ne 'keep settings' -or (Get-Content -LiteralPath (Join-Path $application 'Downloads/file.bin') -Raw).Trim() -ne 'keep download') { throw 'Portable update changed user data.' }

# A locked target must restore application files already replaced earlier in the update.
$stage = Join-Path $root 'failed-update/app'
New-Item -ItemType Directory -Force $stage | Out-Null
Set-Content -LiteralPath (Join-Path $stage 'a.exe') -Value 'incomplete update'
Set-Content -LiteralPath (Join-Path $stage 'b.exe') -Value 'new second file'
Set-Content -LiteralPath (Join-Path $application 'b.exe') -Value 'locked second file'
$locked = [IO.File]::Open((Join-Path $application 'b.exe'),[IO.FileMode]::Open,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)
try { & "$PSScriptRoot/../src-tauri/portable-update.ps1" -FluxProcessId 2147483647 -Application $application -Stage $stage -Executable (Join-Path $application 'a.exe') } finally { $locked.Dispose() }
if ((Get-Content -LiteralPath (Join-Path $application 'a.exe') -Raw).Trim() -ne 'new application') { throw 'Portable update rollback did not restore the previous file.' }
Write-Output 'Portable update application, preserved data, foreground restart and locked-file rollback passed.'

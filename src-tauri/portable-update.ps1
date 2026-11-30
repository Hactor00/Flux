param([int]$FluxProcessId,[string]$Application,[string]$Stage,[string]$Executable)
$ErrorActionPreference = 'Stop'
$applicationRoot = [IO.Path]::GetFullPath($Application).TrimEnd('\')
$stageRoot = [IO.Path]::GetFullPath($Stage).TrimEnd('\')
$backupRoot = Join-Path (Split-Path -Parent $stageRoot) 'backup'
$log = Join-Path (Split-Path -Parent $stageRoot) 'result.txt'
$changed = @()
try {
    Wait-Process -Id $FluxProcessId -Timeout 45 -ErrorAction SilentlyContinue
    if (Get-Process -Id $FluxProcessId -ErrorAction SilentlyContinue) { throw 'Flux is still running' }
    Get-CimInstance Win32_Process -Filter "Name='flux-native-host.exe'" | Where-Object {
        $_.ExecutablePath -and [string]::Equals([IO.Path]::GetDirectoryName($_.ExecutablePath),$applicationRoot,[StringComparison]::OrdinalIgnoreCase)
    } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction Stop }
    foreach ($file in Get-ChildItem -LiteralPath $stageRoot -File -Recurse) {
        $relative = $file.FullName.Substring($stageRoot.Length+1)
        $target = [IO.Path]::GetFullPath((Join-Path $applicationRoot $relative))
        if (-not $target.StartsWith($applicationRoot+'\',[StringComparison]::OrdinalIgnoreCase)) { throw 'Update path escaped application folder' }
        $backup = Join-Path $backupRoot $relative
        if (Test-Path -LiteralPath $target) { New-Item -ItemType Directory -Force -Path (Split-Path -Parent $backup) | Out-Null; Copy-Item -LiteralPath $target -Destination $backup }
        New-Item -ItemType Directory -Force -Path (Split-Path -Parent $target) | Out-Null
        $changed += @{Target=$target;Backup=$backup}
        Copy-Item -LiteralPath $file.FullName -Destination $target -Force
    }
    'Update completed. Settings and downloads preserved.' | Set-Content -LiteralPath $log
} catch {
    foreach ($item in $changed) {
        if (Test-Path -LiteralPath $item.Backup) { Copy-Item -LiteralPath $item.Backup -Destination $item.Target -Force }
        elseif (Test-Path -LiteralPath $item.Target) { Remove-Item -LiteralPath $item.Target -Force }
    }
    $_ | Out-String | Set-Content -LiteralPath $log
}
Start-Process -FilePath $Executable -ArgumentList '--updated' -WorkingDirectory $applicationRoot

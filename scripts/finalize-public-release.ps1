param([switch]$Signed, [string]$OutputDirectory)
$ErrorActionPreference = 'Stop'
$workspace = Split-Path -Parent $PSScriptRoot
$version = (Get-Content (Join-Path $workspace 'package.json') -Raw | ConvertFrom-Json).version
$source = Join-Path $workspace $(if ($Signed) {'signed'} else {'release'})
$destination = if ($OutputDirectory) { [IO.Path]::GetFullPath((Join-Path $workspace $OutputDirectory)) } else { Join-Path $workspace 'public-release' }
if (-not $destination.StartsWith($workspace + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) { throw 'Release destination must stay inside the workspace.' }
New-Item -ItemType Directory -Force -Path $destination | Out-Null
$names = @("Flux_${version}_x64-setup.exe","Flux-$version-windows-x64.zip","Flux-$version-portableapps.zip","Flux-$version-media-windows-x64.zip","Flux-$version-extractor-windows-x64.zip","Flux-$version-torrent-windows-x64.zip","Flux-$version-media-source.zip","Flux-$version-chrome.zip","Flux-$version-firefox.zip","Flux-$version-firefox-120.zip","Flux-$version-source.zip")
foreach ($name in $names) {
    $files = @(Get-ChildItem -LiteralPath $source -File -Recurse | Where-Object Name -eq $name)
    if ($files.Count -ne 1) { throw "Expected exactly one release file: $name" }
    if ($Signed -and $name.EndsWith('.exe') -and (Get-AuthenticodeSignature -LiteralPath $files[0].FullName).Status -ne 'Valid') { throw "Installer has no valid Authenticode signature: $name" }
    Copy-Item -LiteralPath $files[0].FullName -Destination (Join-Path $destination $name) -Force
}
if ($Signed) {
    $temporary = Join-Path $workspace ('.tools/signed-check-' + [guid]::NewGuid().ToString('N'))
    Expand-Archive -LiteralPath (Join-Path $destination "Flux-$version-windows-x64.zip") -DestinationPath $temporary
    foreach ($name in 'flux-desktop.exe','flux-native-host.exe') {
        $files = @(Get-ChildItem -LiteralPath $temporary -Filter $name -File -Recurse)
        if ($files.Count -ne 1 -or (Get-AuthenticodeSignature -LiteralPath $files[0].FullName).Status -ne 'Valid') { throw "Portable executable has no valid Authenticode signature: $name" }
    }
}
$storeName = "Flux-$version-chrome-store.zip"
$storePackage = Join-Path $workspace ".tools/browser-stores/$storeName"
$storeReport = Get-Content -LiteralPath (Join-Path $workspace 'docs/validation/browser-stores.json') -Raw | ConvertFrom-Json
$chromeRecord = $storeReport.packages | Where-Object name -eq 'chrome'
if (-not $storeReport.passed -or $storeReport.version -ne $version -or (Get-FileHash -LiteralPath $storePackage).Hash.ToLowerInvariant() -ne $chromeRecord.sha256) { throw 'Chrome store package differs from the verified artifact.' }
# Store archives stay in publisher build artifacts; release assets contain user packages.
$releaseNotes = Join-Path $workspace "docs/releases/v$version.md"
if (-not (Test-Path -LiteralPath $releaseNotes)) { throw "Release notes are missing for version $version." }
& "$PSScriptRoot/sign-update.ps1" -Artifact (Join-Path $destination "Flux_${version}_x64-setup.exe") -OutputDirectory $destination -NotesFile $releaseNotes
& "$PSScriptRoot/sign-update.ps1" -Artifact (Join-Path $destination "Flux-$version-windows-x64.zip") -OutputDirectory $destination -NotesFile $releaseNotes -Platform 'windows-x86_64-portable'
$names += @('latest.json',"Flux_${version}_x64-setup.exe.sig","Flux-$version-windows-x64.zip.sig")
$checksums = foreach ($name in $names) { (Get-FileHash -LiteralPath (Join-Path $destination $name) -Algorithm SHA256).Hash.ToLowerInvariant() + '  ' + $name }
$checksums | Set-Content -LiteralPath (Join-Path $destination 'SHA256SUMS.txt') -Encoding ascii
@{version=$version;signed=[bool]$Signed;authenticode_signed=[bool]$Signed;update_signed=$true;platform='Windows x64';binary_build_run=$env:FLUX_BINARY_BUILD_RUN;binary_source_commit=$env:FLUX_BINARY_SOURCE_COMMIT} | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $destination 'release-info.json') -Encoding utf8

param([string]$Stage = '.tools/package')
$ErrorActionPreference = 'Stop'
$workspace = Split-Path -Parent $PSScriptRoot
$Stage = [IO.Path]::GetFullPath((Join-Path $workspace $Stage))
$version = (Get-Content -LiteralPath "$workspace/package.json" -Raw | ConvertFrom-Json).version
$groups = [ordered]@{
    media=@('ffmpeg.exe','ffprobe.exe')
    extractor=@('yt-dlp.exe','node.exe')
    torrent=@('FluxTorrentBridge.dll','libtorrent-rasterbar.dll','libssl-3-x64.dll','libcrypto-3-x64.dll','libstdc++-6.dll','libgcc_s_seh-1.dll','libwinpthread-1.dll')
}
$licenseSources = @{
    'FFmpeg-LICENSE.txt'='media-source/FFmpeg-LICENSE.txt'; 'libxml2-LICENSE.txt'='media-source/libxml2-LICENSE.txt'; 'LAME-LICENSE.txt'='media-source/LAME-LICENSE.txt'
    'Node-LICENSE.txt'='licenses/Media-Extractor/Node-LICENSE.txt'; 'yt-dlp-LICENSE.txt'='licenses/Media-Extractor/yt-dlp-LICENSE.txt'; 'yt-dlp-THIRD-PARTY-LICENSES.txt'='licenses/Media-Extractor/yt-dlp-THIRD-PARTY-LICENSES.txt'
}
$groups.media += @('FFmpeg-LICENSE.txt','libxml2-LICENSE.txt','LAME-LICENSE.txt')
$groups.extractor += @('Node-LICENSE.txt','yt-dlp-LICENSE.txt','yt-dlp-THIRD-PARTY-LICENSES.txt')
$nativeNotices = foreach ($file in Get-ChildItem -LiteralPath (Join-Path $Stage 'native-licenses') -File -Recurse | Sort-Object FullName) {
    '## ' + [IO.Path]::GetRelativePath((Join-Path $Stage 'native-licenses'),$file.FullName).Replace('\','/')
    [IO.File]::ReadAllText($file.FullName).Replace("`r`n","`n")
}
[IO.File]::WriteAllText((Join-Path $Stage 'TORRENT-LICENSES.txt'),($nativeNotices -join "`n"),[Text.UTF8Encoding]::new($false))
$groups.torrent += 'TORRENT-LICENSES.txt'
$releaseDirectory = Join-Path $workspace 'release'
New-Item -ItemType Directory -Force -Path $releaseDirectory | Out-Null
$manifest = [ordered]@{}
foreach ($group in $groups.Keys) {
$archive = Join-Path $releaseDirectory "Flux-$version-$group-windows-x64.zip"
$stream = [IO.File]::Create($archive)
$zip = [IO.Compression.ZipArchive]::new($stream,[IO.Compression.ZipArchiveMode]::Create)
$hashes = [ordered]@{}
try {
    foreach ($name in $groups[$group]) {
        $relative = if ($licenseSources.ContainsKey($name)) { $licenseSources[$name] } else { $name }
        $path = Join-Path $Stage $relative
        if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw "Missing runtime file: $name" }
        $hashes[$name] = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
        $entry = $zip.CreateEntry($name,[IO.Compression.CompressionLevel]::Optimal)
        $entry.LastWriteTime = [DateTimeOffset]::new(1980,1,1,0,0,0,[TimeSpan]::Zero)
        $input = [IO.File]::OpenRead($path); $output = $entry.Open()
        try { $input.CopyTo($output) } finally { $input.Dispose(); $output.Dispose() }
    }
} finally { $zip.Dispose(); $stream.Dispose() }
$manifest[$group] = @{ url="https://github.com/Hactor00/Flux/releases/download/v$version/Flux-$version-$group-windows-x64.zip"; files=$hashes }
Write-Output "Optional $group tools: $archive"
}
$resources = Join-Path $workspace 'crates/core/resources'
New-Item -ItemType Directory -Force -Path $resources | Out-Null
[IO.File]::WriteAllText((Join-Path $resources 'runtime-windows.json'),($manifest | ConvertTo-Json -Depth 4),[Text.UTF8Encoding]::new($false))

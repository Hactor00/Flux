$ErrorActionPreference = 'Stop'
$workspace = Split-Path -Parent $PSScriptRoot
$destination = Join-Path $workspace '.tools/extractor'
New-Item -ItemType Directory -Force -Path $destination | Out-Null
$sources = @(
    @{Name='yt-dlp.exe'; Url='https://github.com/yt-dlp/yt-dlp/releases/download/2026.11.23/yt-dlp.exe'; Hash='622ed48023cac1daa52a3bf3a6ac38f03514de214b5f0fa069389fd0f6d17e5c'},
    @{Name='node.exe'; Url='https://nodejs.org/dist/v24.18.0/win-x64/node.exe'; Hash='9a4eb5f1c29c6a2e93852ead46b999e284a6a5ca8bab4d4e241d587d025a52de'},
    @{Name='yt-dlp-2026.11.23.tar.gz'; Url='https://github.com/yt-dlp/yt-dlp/releases/download/2026.11.23/yt-dlp.tar.gz'; Hash='8f757547e94c723415fd82bb5da857d8e1b24be2e34218890dfaac134907723e'},
    @{Name='Node-LICENSE.txt'; Url='https://raw.githubusercontent.com/nodejs/node/v24.18.0/LICENSE'; Hash='148eacf7863ef4329224a29398623077200a27194aa075569faf4a0a85566ca5'},
    @{Name='yt-dlp-LICENSE.txt'; Url='https://raw.githubusercontent.com/yt-dlp/yt-dlp/2026.11.23/LICENSE'; Hash='7e12e5df4bae12cb21581ba157ced20e1986a0508dd10d0e8a4ab9a4cf94e85c'},
    @{Name='yt-dlp-THIRD-PARTY-LICENSES.txt'; Url='https://raw.githubusercontent.com/yt-dlp/yt-dlp/2026.11.23/THIRD_PARTY_LICENSES.txt'; Hash='510233b06ab5222b087d3384ac82ee3f369fde9991fb71e08175d88b72383584'}
)
foreach ($source in $sources) {
    $file = Join-Path $destination $source.Name
    if (-not (Test-Path -LiteralPath $file) -or (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant() -ne $source.Hash) {
        $temporary = $file + '.download'
        Invoke-WebRequest -Uri $source.Url -OutFile $temporary
        if ((Get-FileHash -LiteralPath $temporary -Algorithm SHA256).Hash.ToLowerInvariant() -ne $source.Hash) { throw "Extractor checksum mismatch: $($source.Name)" }
        Move-Item -LiteralPath $temporary -Destination $file -Force
    }
    if ((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant() -ne $source.Hash) { throw "Extractor checksum mismatch: $($source.Name)" }
}
$manifest = @{url=$sources[0].Url;version='2026.11.23';sha256=$sources[0].Hash}
[IO.File]::WriteAllText("$destination/manifest.json",($manifest | ConvertTo-Json),[Text.UTF8Encoding]::new($false))
Write-Output 'Pinned media extractor, JavaScript runtime, source and licenses verified.'

$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
Push-Location -LiteralPath $repo
try {
    $metadataJson = cargo metadata --locked --no-deps --format-version 1
    if ($LASTEXITCODE) { throw "Cargo metadata failed ($LASTEXITCODE)." }
    $metadata = $metadataJson | ConvertFrom-Json
    $package = $metadata.packages | Where-Object name -eq 'sighashlab' | Select-Object -First 1
    if (!$package) { throw 'Could not find the SighashLab package.' }

    npm.cmd --prefix web ci
    if ($LASTEXITCODE) { throw "Frontend dependency installation failed ($LASTEXITCODE)." }
    npm.cmd --prefix web run build
    if ($LASTEXITCODE) { throw "Frontend build failed ($LASTEXITCODE)." }
    cargo build --release --locked
    if ($LASTEXITCODE) { throw "Rust release build failed ($LASTEXITCODE)." }

    $output = Join-Path $repo 'target/packages'
    $name = "SighashLab-v$($package.version)-windows-x64"
    $staging = Join-Path $output "stage-$([Guid]::NewGuid().ToString('N'))"
    $bundle = Join-Path $staging $name
    $web = Join-Path $bundle 'web'
    New-Item -ItemType Directory -Force -Path $web | Out-Null
    Copy-Item -LiteralPath (Join-Path $metadata.target_directory 'release/sighashlab.exe') -Destination $bundle
    Copy-Item -LiteralPath (Join-Path $repo 'web/dist') -Destination $web -Recurse
    Copy-Item -LiteralPath (Join-Path $repo 'LICENSE.txt') -Destination $bundle
    @(
        "SighashLab $($package.version) for Windows x64"
        ''
        'Extract the complete ZIP archive, then run Start-SighashLab.cmd.'
        'Open http://127.0.0.1:4173 and leave the launcher window open.'
        'You can install the app in Edge or Chrome to open it in a standalone window.'
        'Press Ctrl+C in the launcher window to stop the local server.'
        'SighashLab is intended for Bitcoin regtest and signet experiments.'
    ) | Set-Content -Encoding ascii (Join-Path $bundle 'START-HERE.txt')
    @(
        '@echo off'
        'pushd "%~dp0"'
        'sighashlab.exe --serve'
        'set "app_exit=%errorlevel%"'
        'popd'
        'if not "%app_exit%"=="0" pause'
        'exit /b %app_exit%'
    ) | Set-Content -Encoding ascii (Join-Path $bundle 'Start-SighashLab.cmd')

    $zip = Join-Path $output "$name.zip"
    Compress-Archive -LiteralPath $bundle -DestinationPath $zip -Force
    $hash = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant()
    "$hash  $name.zip" | Set-Content -Encoding ascii (Join-Path $output 'SHA256SUMS.txt')
    Write-Output $zip
} finally {
    Pop-Location
}

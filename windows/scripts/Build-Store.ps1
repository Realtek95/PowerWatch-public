param(
    [string]$IdentityFile = '',
    [string]$OutputDirectory = '',
    [switch]$SkipBuild
)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/Enter-Environment.ps1"
$root = Split-Path -Parent $PSScriptRoot
$packaging = Join-Path $root 'packaging/microsoft-store'
if (-not $IdentityFile) { $IdentityFile = Join-Path $packaging 'StoreIdentity.psd1' }
$identity = Import-PowerShellDataFile -LiteralPath $IdentityFile
foreach ($field in @('IdentityName','Publisher','PublisherDisplayName','PackageFamilyName','DisplayName')) {
    if ([string]::IsNullOrWhiteSpace($identity[$field])) { throw "Не заповнено $field з Partner Center." }
}
if ($identity.IdentityName -notmatch '^[A-Za-z0-9.-]{3,50}$' -or -not $identity.Publisher.StartsWith('CN=')) { throw 'Некоректні дані Identity.' }
if (-not $identity.PackageFamilyName.StartsWith($identity.IdentityName + '_')) { throw 'PFN не відповідає назві пакета.' }
$configuration = Get-Content -LiteralPath (Join-Path $root 'apps/powerwatch/src-tauri/tauri.conf.json') -Raw | ConvertFrom-Json
$version = $configuration.version
if ($version -notmatch '^\d+\.\d+\.\d+$') { throw 'MSIX потребує стабільної версії major.minor.patch.' }
foreach ($part in $version.Split('.')) { if ([int]$part -gt 65535) { throw 'Число версії перевищує межу MSIX.' } }
$packageVersion = "$version.0"
if (-not $OutputDirectory) { $OutputDirectory = Join-Path $root ".cache/msix/$version" }
$OutputDirectory = [IO.Path]::GetFullPath($OutputDirectory)
$packageName = "PowerWatch-$version-x64.msix"
$packagePath = Join-Path $OutputDirectory $packageName
if (Test-Path -LiteralPath $packagePath) { throw 'Пакет уже існує; використайте новий каталог, щоб не змінити перевірений файл.' }
$tools = Get-ChildItem 'C:/Program Files (x86)/Windows Kits/10/bin',(Join-Path $env:USERPROFILE '.nuget/packages/microsoft.windows.sdk.buildtools') -Directory -ErrorAction SilentlyContinue
$makeAppx = $tools | ForEach-Object { Get-ChildItem -LiteralPath $_.FullName -Filter makeappx.exe -Recurse -ErrorAction SilentlyContinue } |
    Where-Object { $_.FullName -match '\\x64\\makeappx.exe$' } | Sort-Object FullName -Descending | Select-Object -First 1
if (-not $makeAppx) { throw 'Не знайдено Windows SDK MakeAppx.exe.' }
$makePri = Join-Path $makeAppx.DirectoryName 'makepri.exe'
if (-not (Test-Path -LiteralPath $makePri)) { throw 'Не знайдено Windows SDK MakePri.exe.' }
$cache = Join-Path $root ".cache/store/$version"
$cachedExe = Join-Path $cache 'powerwatch-app.exe'
$receiptPath = Join-Path $cache 'build.json'
Push-Location $root
try {
    if (-not $SkipBuild) {
        pnpm tauri build --no-bundle --features microsoft-store --config src-tauri/tauri.microsoftstore.conf.json
        if ($LASTEXITCODE -ne 0) { throw 'Store-збірка не завершилася.' }
        $targetRoot = if ($env:CARGO_TARGET_DIR) { [IO.Path]::GetFullPath($env:CARGO_TARGET_DIR) } else { Join-Path $root 'target' }
        $sourceExe = Join-Path $targetRoot 'release/powerwatch-app.exe'
        New-Item -ItemType Directory -Path $cache -Force | Out-Null
        Copy-Item -LiteralPath $sourceExe -Destination $cachedExe -Force
        @{ channel='microsoft-store'; version=$version; sha256=(Get-FileHash -LiteralPath $cachedExe).Hash.ToLowerInvariant() } |
            ConvertTo-Json | Set-Content -LiteralPath $receiptPath -Encoding utf8
    }
    $receipt = Get-Content -LiteralPath $receiptPath -Raw | ConvertFrom-Json
    if ($receipt.channel -ne 'microsoft-store' -or $receipt.version -ne $version -or $receipt.sha256 -ne (Get-FileHash -LiteralPath $cachedExe).Hash.ToLowerInvariant()) { throw 'Немає підтвердженої Store-збірки потрібної версії.' }
    $stage = Join-Path $cache ('staging-' + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $stage | Out-Null
    Copy-Item -LiteralPath $cachedExe -Destination $stage
    & (Join-Path $packaging 'New-StoreAssets.ps1') -OutputDirectory (Join-Path $stage 'StoreAssets')
    $manifest = Get-Content -LiteralPath (Join-Path $packaging 'AppxManifest.xml.template') -Raw
    foreach ($entry in @{ IDENTITY_NAME=$identity.IdentityName; PUBLISHER=$identity.Publisher; PUBLISHER_DISPLAY_NAME=$identity.PublisherDisplayName; DISPLAY_NAME=$identity.DisplayName; VERSION=$packageVersion }.GetEnumerator()) {
        $manifest = $manifest.Replace('{{' + $entry.Key + '}}',[Security.SecurityElement]::Escape($entry.Value))
    }
    $manifestPath = Join-Path $stage 'AppxManifest.xml'
    [IO.File]::WriteAllText($manifestPath,$manifest,[Text.UTF8Encoding]::new($false))
    $priConfig = Join-Path $cache 'priconfig.xml'
    & $makePri createconfig /cf $priConfig /dq lang-uk-UA /pv 10.0.0 /o
    if ($LASTEXITCODE -ne 0) { throw 'Не створено конфігурацію ресурсів значка.' }
    # One self-contained MSIX; keep all scales/themes in the same PRI.
    [xml]$priSettings = Get-Content -LiteralPath $priConfig -Raw
    [void]$priSettings.resources.RemoveChild($priSettings.resources.packaging)
    $priSettings.Save($priConfig)
    & $makePri new /pr $stage /cf $priConfig /mn $manifestPath /of (Join-Path $stage 'resources.pri') /o
    if ($LASTEXITCODE -ne 0) { throw 'Не створено індекс ресурсів значка.' }
    $resourceIndex = Join-Path $cache 'resource-index.xml'
    & $makePri dump /if (Join-Path $stage 'resources.pri') /of $resourceIndex /o
    if ($LASTEXITCODE -ne 0) { throw 'Не прочитано індекс ресурсів значка.' }
    New-Item -ItemType Directory -Path $OutputDirectory -Force | Out-Null
    & $makeAppx.FullName pack /d $stage /p $packagePath
    if ($LASTEXITCODE -ne 0) { throw 'MSIX не пройшов перевірку MakeAppx.' }
    $hash = (Get-FileHash -LiteralPath $packagePath).Hash.ToLowerInvariant()
    "$hash  $packageName" | Set-Content -LiteralPath (Join-Path $OutputDirectory 'SHA256SUMS') -Encoding ascii
    Copy-Item -LiteralPath $manifestPath -Destination (Join-Path $OutputDirectory 'AppxManifest.xml')
    Copy-Item -LiteralPath $resourceIndex -Destination (Join-Path $OutputDirectory 'resource-index.xml')
    @{ channel='microsoft-store'; version=$version; packageVersion=$packageVersion; identity=$identity.IdentityName; displayName=$identity.DisplayName; publisher=$identity.Publisher; family=$identity.PackageFamilyName; exeSha256=$receipt.sha256; sha256=$hash; bytes=(Get-Item -LiteralPath $packagePath).Length; signed=$false } |
        ConvertTo-Json | Set-Content -LiteralPath (Join-Path $OutputDirectory 'package.json') -Encoding utf8
    Write-Output "MSIX для Partner Center: $packagePath"
    Write-Output 'Підпис для розповсюдження через Store накладає Microsoft. Локальна установка потребує окремого довіреного підпису.'
} finally { Pop-Location }

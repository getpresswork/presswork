# Installs, starts, and removes Presswork with Scoop. If the manifest is a file, its ZIP file is in
# the same folder, and Scoop also updates Presswork from an older version.
param(
    [Parameter(Mandatory)] [string] $Scoop,
    [Parameter(Mandatory)] [string] $Manifest
)

$ErrorActionPreference = 'Stop'

$root = Join-Path $env:RUNNER_TEMP 'scoop'
$app = Join-Path $root 'apps\presswork'
$program = Join-Path $app 'current\presswork.exe'
$shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'Scoop Apps\Presswork.lnk'
$classes = 'HKCU:\Software\Classes'
$powershell = (Get-Process -Id $PID).Path
$failures = 0

function Fail([string] $Message) {
    Write-Output "Failed: $Message"
    $script:failures++
}

function Invoke-Scoop {
    & $powershell -NoProfile -ExecutionPolicy Bypass -File "$root\apps\scoop\current\bin\scoop.ps1" @args
    if ($LASTEXITCODE -ne 0) { throw "scoop $args stopped with the exit code $LASTEXITCODE." }
}

function Get-Value([string] $Key, [string] $Name = '(default)') {
    (Get-ItemProperty "$classes\$Key" -ErrorAction SilentlyContinue).$Name
}

function Test-Installed([string] $Version) {
    $installed = (Get-Content "$app\current\scoop-manifest.json" -Raw | ConvertFrom-Json).version
    if ($installed -ne $Version) { Fail "the installed version is '$installed', not '$Version'" }
    foreach ($file in $program, $shortcut, "$root\shims\presswork.exe") {
        if (-not (Test-Path $file)) { Fail "Scoop does not make $file" }
    }
    if ((Get-Value '.typ\OpenWithProgIds' 'Presswork.Typst') -ne 'Presswork') {
        Fail 'Scoop does not offer Presswork for Typst files'
    }
    if ($null -eq (Get-Value 'presswork' 'URL Protocol')) {
        Fail 'Scoop does not register presswork:// links'
    }
    foreach ($command in @(
            @('Presswork.Typst\shell\open\command', '%1'),
            @('presswork\shell\open\command', '%1'),
            @('Directory\shell\Presswork\command', '%V'))) {
        $value = Get-Value $command[0]
        if ($value -ne "`"$program`" `"$($command[1])`"") { Fail "$($command[0]) is '$value'" }
    }
}

function Test-Start {
    $process = Start-Process $program -PassThru
    if ($process.WaitForExit(10000)) {
        Fail "Presswork stopped after its start with the exit code $($process.ExitCode)"
    } else {
        $process.Kill()
        $process.WaitForExit()
    }
}

New-Item -ItemType Directory -Force "$root\apps\scoop" | Out-Null
New-Item -ItemType Junction "$root\apps\scoop\current" -Target (Resolve-Path $Scoop).Path | Out-Null
$env:SCOOP = $root
# Scoop does not look for a new version of itself in the first hours after this time.
Invoke-Scoop config last_update ([DateTime]::Now.ToString('o'))

if ($Manifest -notmatch '^https://') {
    $folder = (Resolve-Path (Split-Path $Manifest)).Path
    $text = Get-Content $Manifest -Raw
    $version = ($text | ConvertFrom-Json).version
    Set-Content $Manifest $text.Replace("`"$version`"", '"0.0.1"') -Encoding ascii
    $site = Start-Process python -PassThru -WindowStyle Hidden -ArgumentList @(
        '-m', 'http.server', '8765', '--bind', '127.0.0.1', '--directory', "`"$folder`""
    )
    try {
        $address = "http://127.0.0.1:8765/$(Split-Path $Manifest -Leaf)"
        for ($try = 1; $try -le 20; $try++) {
            try { Invoke-RestMethod $address | Out-Null; break } catch { Start-Sleep -Milliseconds 500 }
        }
        Invoke-Scoop install $address
        Test-Installed '0.0.1'
        Set-Content $Manifest $text -Encoding ascii
        Invoke-Scoop update presswork
        Test-Installed $version
    } finally {
        $site.Kill()
    }
} else {
    Invoke-Scoop install $Manifest
    Test-Installed (Invoke-RestMethod $Manifest).version
}
Test-Start

Invoke-Scoop uninstall presswork
foreach ($file in $app, $shortcut, "$root\shims\presswork.exe") {
    if (Test-Path $file) { Fail "Scoop does not remove $file" }
}
foreach ($key in 'Presswork.Typst', 'Applications\presswork.exe', 'presswork', 'Directory\shell\Presswork',
    'Directory\Background\shell\Presswork') {
    if (Test-Path "$classes\$key") { Fail "Scoop does not remove $key" }
}
if ($null -ne (Get-Value '.typ\OpenWithProgIds' 'Presswork.Typst')) {
    Fail 'Scoop does not remove Presswork from the Typst files'
}

if ($failures -ne 0) { throw "$failures Scoop checks failed." }
$did = if ($Manifest -match '^https://') { 'installs and removes' } else { 'installs, updates, and removes' }
Write-Output "Scoop $did Presswork correctly."

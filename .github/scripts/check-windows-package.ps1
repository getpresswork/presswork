param(
    [Parameter(Mandatory)] [string] $Target,
    [Parameter(Mandatory)] [string] $Label,
    [Parameter(Mandatory)] [string] $Version,
    [switch] $Signed
)

$ErrorActionPreference = 'Stop'

$number = $Version -replace '-.*$'
$msi = (Resolve-Path "dist\presswork-$($Label -replace '/', '-')-$Target.msi").Path
$log = Join-Path ([IO.Path]::GetTempPath()) 'presswork-msi.log'
$folder = Join-Path $env:ProgramFiles 'Presswork'
$program = Join-Path $folder 'presswork.exe'
$shortcut = Join-Path $env:ProgramData 'Microsoft\Windows\Start Menu\Programs\Presswork.lnk'
$failures = 0
$classes = 'HKLM:\Software\Classes'
$typst = "$classes\.typ\OpenWithProgIds"
$folder_command = "$classes\Directory\shell\Presswork\command"
$links = "$classes\presswork"

function Invoke-Installer([string] $Action) {
    $process = Start-Process msiexec.exe -Wait -PassThru -ArgumentList @(
        $Action, "`"$msi`"", '/qn', '/norestart', '/l*v', "`"$log`""
    )
    if ($process.ExitCode -ne 0) {
        Get-Content $log -Tail 40
        throw "msiexec $Action stopped with the exit code $($process.ExitCode)."
    }
}

function Fail([string] $Message) {
    Write-Output "Failed: $Message"
    $script:failures++
}

function Test-Signature([string] $File) {
    $signature = Get-AuthenticodeSignature $File
    if ($signature.Status -ne 'Valid') {
        Fail "the signature of $File is '$($signature.Status)', not 'Valid'"
    } elseif ($null -eq $signature.TimeStamperCertificate) {
        Fail "the signature of $File has no time stamp"
    }
}

if ($Signed) { Test-Signature $msi }
Invoke-Installer '/i'
foreach ($file in $program, (Join-Path $folder 'LICENSE.txt'), (Join-Path $folder 'NOTICE.txt'), $shortcut) {
    if (-not (Test-Path $file)) { Fail "the installer does not install $file" }
}
if ($Signed) { Test-Signature $program }
# A new Windows does not have the libraries of Visual C++, so the program must contain them.
$content = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($program))
foreach ($library in 'VCRUNTIME140', 'MSVCP140') {
    if ($content.IndexOf($library, [StringComparison]::OrdinalIgnoreCase) -ge 0) {
        Fail "the program needs $library.dll, which a new Windows does not have"
    }
}
$entry = Get-ItemProperty 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*' |
    Where-Object { $_.DisplayName -eq 'Presswork' }
if ($entry.DisplayVersion -ne $number) {
    Fail "the installed version is '$($entry.DisplayVersion)', not '$number'"
}
if ($null -eq (Get-ItemProperty $typst -Name 'Presswork.Typst' -ErrorAction SilentlyContinue)) {
    Fail 'the installer does not offer Presswork for Typst files'
}
$command = (Get-ItemProperty $folder_command -ErrorAction SilentlyContinue).'(default)'
if ($command -ne "`"$program`" `"%V`"") {
    Fail "the folder command is '$command', not the Presswork program"
}
if ($null -eq (Get-ItemProperty $links -Name 'URL Protocol' -ErrorAction SilentlyContinue)) {
    Fail 'the installer does not register presswork:// links'
}
$command = (Get-ItemProperty "$links\shell\open\command" -ErrorAction SilentlyContinue).'(default)'
if ($command -ne "`"$program`" `"%1`"") {
    Fail "the link command is '$command', not the Presswork program"
}

Invoke-Installer '/x'
foreach ($file in $program, $shortcut) {
    if (Test-Path $file) { Fail "the removal does not remove $file" }
}
if ($null -ne (Get-ItemProperty $typst -Name 'Presswork.Typst' -ErrorAction SilentlyContinue)) {
    Fail 'the removal does not remove Presswork from the Typst files'
}
if ((Get-ItemProperty $folder_command -ErrorAction SilentlyContinue).'(default)') {
    Fail 'the removal does not remove the folder command'
}
if (Test-Path $links) {
    Fail 'the removal does not remove the presswork:// links'
}

if ($failures -ne 0) { throw "$failures Windows package checks failed." }
Write-Output "The MSI file of Presswork $Version installs and uninstalls correctly."

param(
    [Parameter(Mandatory)] [string] $Target,
    [Parameter(Mandatory)] [string] $Label
)

$ErrorActionPreference = 'Stop'

$name = "presswork-$($Label -replace '/', '-')-$Target"
New-Item -ItemType Directory -Force "dist/$name" | Out-Null
Copy-Item "target/$Target/release/presswork.exe", LICENSE, NOTICE, README.md "dist/$name/"
Compress-Archive -Path "dist/$name" -DestinationPath "dist/$name.zip" -Force

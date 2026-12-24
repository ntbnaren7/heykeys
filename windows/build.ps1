param([string]$OutputDirectory = (Join-Path $PSScriptRoot '..\dist\windows'))

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$output = New-Item -ItemType Directory -Force -Path $OutputDirectory
$compiler = Join-Path $env:WINDIR 'Microsoft.NET\Framework\v4.0.30319\csc.exe'
if (-not (Test-Path $compiler)) { throw '.NET Framework 4.x C# compiler is required.' }
$python = Get-Command python.exe -ErrorAction Stop
$icon = Join-Path $output.FullName 'HeyClicks.ico'
& $python.Source (Join-Path $root 'tools\icon.py') $icon
if ($LASTEXITCODE -ne 0) { throw 'Icon generation failed.' }
$sources = @(Get-ChildItem -LiteralPath $PSScriptRoot -Filter '*.cs' | ForEach-Object FullName)
$libraries = @('library\modelled', 'library\recordings') | ForEach-Object { Join-Path $root $_ }
$recordingResources = @(Get-ChildItem -LiteralPath $libraries -Filter '*.heyclicks' -File |
    Sort-Object Name | ForEach-Object { "/resource:$($_.FullName),HeyClicks.Recordings.$($_.Name)" })
$exe = Join-Path $output.FullName 'HeyClicks.exe'
& $compiler /nologo /warnaserror /optimize+ /target:winexe "/out:$exe" "/resource:$icon,HeyClicks.Icon" "/win32icon:$icon" "/win32manifest:$PSScriptRoot\app.manifest" /reference:System.Windows.Forms.dll /reference:System.Drawing.dll /reference:System.Web.Extensions.dll @recordingResources @sources
if ($LASTEXITCODE -ne 0) { throw 'Windows build failed.' }
Remove-Item -LiteralPath $icon

Write-Output $exe

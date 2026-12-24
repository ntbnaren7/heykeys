# Builds dist/windows/HeyKeys.exe, one file that needs nothing beside it.
#   -Test runs the tests instead. -OutputDirectory builds elsewhere, for example while the usual exe is running.
param([string]$OutputDirectory = (Join-Path $PSScriptRoot '..\dist\windows'), [switch]$Test)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$env:PATH = "$HOME\.cargo\bin;$env:PATH"
$env:CARGO_TARGET_DIR = Join-Path $root 'dist\rust'
Push-Location $PSScriptRoot
try {
    $compiler = & rustc -vV
    if ($LASTEXITCODE -ne 0) { throw 'Rust is required. Get it from https://rustup.rs.' }
    if ($compiler -match '^host: .*-windows-gnu$') {
        # Without Visual Studio's linker, Rust's GNU toolchain does the job with the LLVM tools that rustup installs.
        $tools = Join-Path (& rustc --print sysroot) 'lib\rustlib\x86_64-pc-windows-gnu\bin'
        $archiver = Join-Path $tools 'llvm-ar.exe'
        if (-not (Test-Path $archiver)) { throw 'Run "rustup component add llvm-tools" once, then build again.' }
        $shims = New-Item -ItemType Directory -Force (Join-Path $env:CARGO_TARGET_DIR 'tools')
        Copy-Item $archiver (Join-Path $shims 'dlltool.exe') # llvm-ar works as whichever tool it is named after.
        $env:PATH = "$shims;$tools;$env:PATH"
        $env:RUSTFLAGS = '-Clinker=rust-lld -Clinker-flavor=ld.lld'
    }
    if ($Test) {
        & cargo test --locked
        if ($LASTEXITCODE -ne 0) { throw 'The tests failed.' }
        return
    }
    & cargo build --release --locked
    if ($LASTEXITCODE -ne 0) { throw 'The build failed.' }
} finally { Pop-Location }

$output = (New-Item -ItemType Directory -Force $OutputDirectory).FullName
$exe = Join-Path $output 'HeyKeys.exe'
Copy-Item (Join-Path $env:CARGO_TARGET_DIR 'release\HeyKeys.exe') $exe
& python (Join-Path $root 'tools\stamp.py') $exe
if ($LASTEXITCODE -ne 0) { throw 'The icon and version could not be added.' }
Write-Output $exe

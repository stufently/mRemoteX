# Fails if a program imports a DLL that is not a part of Windows 10: it would not
# start on a clean system. Runs on a machine with Visual Studio.
param([Parameter(Mandatory)][string]$Exe)

$ErrorActionPreference = "Stop"

# Look a new name up before adding it: it must be in Windows 10 itself. The runner
# has many more DLLs, so a look at its System32 proves nothing.
# api-ms-win-crt-* is a part of Windows too, but it would mean that some object was
# compiled for the C runtime in a DLL.
$allowed = @(
    "advapi32.dll"
    "api-ms-win-core-synch-l1-2-0.dll"
    "api-ms-win-core-winrt-error-l1-1-0.dll"
    "api-ms-win-core-winrt-l1-1-0.dll"
    "api-ms-win-shcore-scaling-l1-1-1.dll"
    "bcryptprimitives.dll"
    "combase.dll"
    "comctl32.dll"
    "crypt32.dll"
    "d3d11.dll"
    "dcomp.dll"
    "dwmapi.dll"
    "dwrite.dll"
    "dxgi.dll"
    "gdi32.dll"
    "gdiplus.dll"
    "icuuc.dll" # since version 1703
    "imm32.dll"
    "kernel32.dll"
    "ntdll.dll"
    "ole32.dll"
    "oleaut32.dll"
    "shell32.dll"
    "uiautomationcore.dll"
    "user32.dll"
    "userenv.dll"
    "winmm.dll"
    "ws2_32.dll"
)

$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$dumpbin = & $vswhere -latest -products * -find "VC\Tools\MSVC\**\bin\Hostx64\x64\dumpbin.exe" |
    Select-Object -Last 1
if (-not $dumpbin) { throw "dumpbin.exe not found" }

# Delay-loaded DLLs are in this list too.
$output = & $dumpbin /nologo /dependents $Exe
if ($LASTEXITCODE -ne 0) { throw "dumpbin failed: $output" }
$imports = @($output | Where-Object { $_ -match "^\s+(\S+\.(dll|drv|exe))\s*$" } |
    ForEach-Object { $Matches[1] } | Sort-Object -Unique)

Write-Host "Imports of ${Exe}:"
$imports | ForEach-Object { Write-Host "  $_" }
if ($imports -notcontains "kernel32.dll") { throw "The import list was not understood." }

$foreign = @($imports | Where-Object { $allowed -notcontains $_ })
if ($foreign) { throw "Not a part of Windows 10, or not allowed: $($foreign -join ', ')" }

# For check-dll-search.ps1.
$imports

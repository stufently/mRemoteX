# Fails if a program takes the DLLs that it imports from its own folder. Reads the flag of the
# linker (/DEPENDENTLOADFLAG) from the file, then starts the program with foreign DLLs next to
# it. A copy without the flag must fail the same test, or the test would prove nothing.
param([Parameter(Mandatory)][string]$Exe)

$ErrorActionPreference = "Stop"

# LOAD_LIBRARY_SEARCH_SYSTEM32
$system32Only = 0x800

# The place of DependentLoadFlags in a 64-bit program: the load configuration is the
# directory with number 10, and the flags are at 0x4e in it.
function Get-FlagOffset([byte[]]$Bytes) {
    $pe = [BitConverter]::ToInt32($Bytes, 0x3c)
    $sectionCount = [BitConverter]::ToUInt16($Bytes, $pe + 6)
    $optional = $pe + 24
    if ([BitConverter]::ToUInt16($Bytes, $optional) -ne 0x20b) { throw "Not a 64-bit program." }
    $rva = [BitConverter]::ToUInt32($Bytes, $optional + 112 + 10 * 8)
    if ($rva -eq 0) { throw "The program has no load configuration." }
    $sections = $optional + [BitConverter]::ToUInt16($Bytes, $pe + 20)
    for ($i = 0; $i -lt $sectionCount; $i++) {
        $section = $sections + 40 * $i
        $start = [BitConverter]::ToUInt32($Bytes, $section + 12)
        $size = [BitConverter]::ToUInt32($Bytes, $section + 16)
        if ($rva -ge $start -and $rva -lt $start + $size) {
            $config = [int]($rva - $start + [BitConverter]::ToUInt32($Bytes, $section + 20))
            if ([BitConverter]::ToUInt32($Bytes, $config) -lt 0x50) { throw "No place for the flag." }
            return $config + 0x4e
        }
    }
    throw "The load configuration is in no section."
}

$bytes = [IO.File]::ReadAllBytes((Resolve-Path $Exe))
$offset = Get-FlagOffset $bytes
$flag = [BitConverter]::ToUInt16($bytes, $offset)
Write-Host ("DependentLoadFlags: 0x{0:x}" -f $flag)
if ($flag -ne $system32Only) { throw "Expected 0x800: the exe also looks in its own folder." }
if (-not $IsWindows) { return }

# Windows never looks for the known ones in a folder.
$key = "HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\KnownDLLs"
$known = @((Get-ItemProperty $key).PSObject.Properties | ForEach-Object { "$($_.Value)" })
$foreign = @(& "$PSScriptRoot/check-imports.ps1" $Exe |
    Where-Object { $_ -notlike "api-ms-*" -and $_ -ne "ntdll.dll" -and $known -notcontains $_ })
if ($foreign -notcontains "dwmapi.dll") { throw "The list of DLLs to test is wrong: $foreign" }
Write-Host "Foreign DLLs next to the exe: $($foreign -join ', ')"

# A program that cannot start ends then, without a message that waits for a person.
Add-Type -Namespace Win32 -Name Native -MemberDefinition `
    '[DllImport("kernel32.dll")] public static extern uint SetErrorMode(uint mode);'
[void][Win32.Native]::SetErrorMode(1)

# Gives "" if the window opens and every DLL is from Windows, else what went wrong.
function Test-Start([byte[]]$Program) {
    $folder = Join-Path ([IO.Path]::GetTempPath()) "mrx-$([Guid]::NewGuid())"
    [void](New-Item -ItemType Directory $folder)
    $process = $null
    try {
        [IO.File]::WriteAllBytes("$folder/mRemoteX.exe", $Program)
        # A real DLL, but not the one that the name says.
        foreach ($name in $foreign) {
            Copy-Item "$env:SystemRoot/System32/version.dll" "$folder/$name"
        }
        $env:APPDATA = $folder
        # Unlike Start-Process, this passes the error mode on.
        $start = [Diagnostics.ProcessStartInfo]::new("$folder/mRemoteX.exe")
        $start.UseShellExecute = $false
        $process = [Diagnostics.Process]::Start($start)
        for ($i = 0; $i -lt 300; $i++) {
            Start-Sleep -Milliseconds 100
            $process.Refresh()
            if ($process.HasExited) { return "it ended with code 0x{0:x}" -f $process.ExitCode }
            # A message about an error has the name alone.
            if ($process.MainWindowTitle -notlike "mRemoteX * (*") { continue }
            $loaded = @($process.Modules | Where-Object { $foreign -contains $_.ModuleName })
            $bad = @($loaded | Where-Object { $_.FileName -notlike "$env:SystemRoot\*" })
            if ($bad) { return "it loaded $($bad.FileName -join ', ')" }
            if (-not $loaded) { return "its DLLs cannot be listed" }
            return ""
        }
        return "its window did not open"
    } finally {
        if ($process -and -not $process.HasExited) {
            $process.Kill()
            $process.WaitForExit()
        }
        Remove-Item -Recurse -Force $folder -ErrorAction Continue
    }
}

$appData = $env:APPDATA
try {
    $problem = Test-Start $bytes
    if ($problem) { throw "With foreign DLLs next to the exe: $problem" }
    Write-Host "The window opens, and every DLL is from Windows."

    $without = [byte[]]$bytes.Clone()
    $without[$offset] = 0
    $without[$offset + 1] = 0
    # Only these two bytes differ, so the foreign DLLs are the reason for any problem.
    $problem = Test-Start $without
    if (-not $problem) { throw "A copy without the flag starts too: the test proves nothing." }
    Write-Host "Without the flag: $problem"
} finally {
    $env:APPDATA = $appData
}

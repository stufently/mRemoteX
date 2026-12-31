# Fails if a program has not its icon, its version or its manifest. Reads them from the file, so it
# also works with PowerShell on Linux; on Windows it asks the system, too.
param([Parameter(Mandatory)][string]$Exe)

$ErrorActionPreference = "Stop"

$cargo = Get-Content "$PSScriptRoot/../Cargo.toml" | Select-String '^version = "(\d+\.\d+\.\d+)"$'
if (@($cargo).Count -ne 1) { throw "No version found in Cargo.toml." }
$version = $cargo.Matches[0].Groups[1].Value

$bytes = [IO.File]::ReadAllBytes((Resolve-Path $Exe))
function Get-U16([int]$At) { [BitConverter]::ToUInt16($bytes, $At) }
function Get-U32([int]$At) { [BitConverter]::ToUInt32($bytes, $At) }

# The resources are the directory with number 2 in a 64-bit program. Gives the place in the file.
function Get-ResourceOffset {
    $pe = [BitConverter]::ToInt32($bytes, 0x3c)
    $optional = $pe + 24
    if ((Get-U16 $optional) -ne 0x20b) { throw "Not a 64-bit program." }
    $script:rva = Get-U32 ($optional + 112 + 2 * 8)
    if ($rva -eq 0) { throw "The program has no resources." }
    $sections = $optional + (Get-U16 ($pe + 20))
    for ($i = 0; $i -lt (Get-U16 ($pe + 6)); $i++) {
        $section = $sections + 40 * $i
        $start = Get-U32 ($section + 12)
        if ($rva -ge $start -and $rva -lt $start + (Get-U32 ($section + 16))) {
            return [int]($rva - $start + (Get-U32 ($section + 20)))
        }
    }
    throw "The resources are in no section."
}

# Resources are a tree: the kind, then the number, then the language. An entry is a number and a
# place; the highest bit marks a place with more entries.
function Get-Entries([int]$At) {
    $count = (Get-U16 ($At + 12)) + (Get-U16 ($At + 14))
    for ($i = 0; $i -lt $count; $i++) {
        $entry = $At + 16 + 8 * $i
        [pscustomobject]@{
            Id = Get-U32 $entry
            At = $root + [int]((Get-U32 ($entry + 4)) -band 0x7fffffff)
        }
    }
}

# The places of all resources of a kind, with their numbers.
function Get-Resources([int]$Kind) {
    foreach ($type in Get-Entries $root | Where-Object Id -eq $Kind) {
        foreach ($name in Get-Entries $type.At) {
            foreach ($language in Get-Entries $name.At) {
                [pscustomobject]@{
                    Id = $name.Id
                    At = $root + [int]((Get-U32 $language.At) - $rva)
                }
            }
        }
    }
}

$root = Get-ResourceOffset

# RT_GROUP_ICON. GPUI asks for number 1. A width of 0 means 256.
$icons = @(Get-Resources 14)
if ($icons.Count -ne 1 -or $icons[0].Id -ne 1) { throw "Expected one icon with number 1." }
$sizes = for ($i = 0; $i -lt (Get-U16 ($icons[0].At + 4)); $i++) {
    $side = $bytes[$icons[0].At + 6 + 14 * $i]
    if ($side) { [int]$side } else { 256 }
}
Write-Host "Icon: $sizes"
if ("$sizes" -ne "16 20 24 32 40 48 64 256") { throw "The icon has other sizes." }

# RT_VERSION: after its header come fixed numbers, which begin with this mark.
$versions = @(Get-Resources 16)
if ($versions.Count -ne 1) { throw "Expected one version, found $($versions.Count)." }
$fixed = $versions[0].At + 40
if ((Get-U32 $fixed) -ne 0xfeef04bdL) { throw "The version was not understood." }
$found = foreach ($at in 10, 8, 14, 12) { Get-U16 ($fixed + $at) }
Write-Host "Version: $($found -join '.')"
if (($found -join '.') -ne "$version.0") { throw "Cargo.toml has version $version." }

# RT_MANIFEST: that of GPUI.
$manifests = @(Get-Resources 24).Count
if ($manifests -ne 1) { throw "Expected one manifest, found $manifests." }

if (-not $IsWindows) { return }
$info = (Get-Item $Exe).VersionInfo
Write-Host "Windows says: $($info.ProductName) $($info.ProductVersion), $($info.LegalCopyright)"
if ($info.ProductName -ne "mRemoteX" -or $info.FileDescription -ne "mRemoteX") { throw "Wrong name." }
if ($info.ProductVersion -ne $version -or $info.FileVersion -ne $version) { throw "Wrong version." }
if ($info.LegalCopyright -notlike "*MIT*") { throw "The license is not named." }

param(
    [Parameter(Mandatory = $true)]
    [string]$ProjectDirectory
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 2.0

Install-PythonStack -Series '3.13'
Install-DotNetStack
# The shared plan requires a literal. Match resolve-zig on the maintained source,
# not the older control tree or WinGet's incompatible 0.17 line.
Install-ZigStack -Version '0.16.0'
Install-HerdrStack -ProjectDirectory $ProjectDirectory
if (Test-ProvisioningPreparation) { return }

# Keep the SDK detected by Zig and the default MSVC used by other projects.
# Only libghostty needs the side-by-side v143 headers and matching x64 libraries.
$vc = Get-ProvisioningPath 'toolchains\visual-studio\VC'
$versionFile = Join-Path $vc 'Auxiliary\Build\Microsoft.VCToolsVersion.v143.default.txt'
Assert-ProvisioningPathAncestors $versionFile
$version = [IO.File]::ReadAllText($versionFile).Trim()
if ($version -notmatch '^\d+\.\d+\.\d+$') { throw "Invalid v143 toolset version: $version" }
$toolset = Join-Path $vc "Tools\MSVC\$version"
$include = Join-Path $toolset 'include'
$lib = Join-Path $toolset 'lib\x64'
foreach ($file in @("$include\vcruntime.h", "$lib\vcruntime.lib")) {
    Assert-ProvisioningPathAncestors $file
    if (-not (Test-Path -LiteralPath $file -PathType Leaf)) { throw "Missing v143 input: $file" }
}

$zig = (Get-Command zig.exe -CommandType Application -ErrorAction Stop)[0].Source
$lines = Invoke-ProvisioningNative -Role 'Detect Zig SDK' -FilePath $zig -ArgumentList @('libc') -TimeoutSeconds 30
foreach ($key in @('sys_include_dir', 'msvc_lib_dir')) {
    if (@($lines -cmatch "^$key=").Count -ne 1) { throw "Expected one $key entry from zig libc" }
}
$description = foreach ($line in $lines) {
    if ($line -cmatch '^sys_include_dir=') { "sys_include_dir=$include" }
    elseif ($line -cmatch '^msvc_lib_dir=') { "msvc_lib_dir=$lib" }
    else { $line }
}

$path = Get-ProvisioningUserPath 'build\zig\herdr-vt-msvc-libc.txt'
$temporary = "$path.$([Guid]::NewGuid().ToString('N')).tmp"
try {
    # Zig treats a trailing carriage return as part of the include path.
    [IO.File]::WriteAllText($temporary, ($description -join "`n") + "`n", [Text.UTF8Encoding]::new($false))
    $probe = Join-Path $ProjectDirectory 'scripts\windows_toolchain_probe.cpp'
    $arguments = @('build-obj', "-j$([Environment]::ProcessorCount)", '-target', 'x86_64-windows-msvc',
        '-lc', '-fno-emit-bin', '-cflags', '-std=c++17', '--', $probe, '--libc', $temporary)
    Invoke-ProvisioningNative -Role 'Check Herdr Zig/MSVC headers' -FilePath $zig -ArgumentList $arguments -TimeoutSeconds 30
    if ([IO.File]::Exists($path)) { [IO.File]::Replace($temporary, $path, [NullString]::Value) }
    else { [IO.File]::Move($temporary, $path) }
} finally {
    [IO.File]::Delete($temporary)
}
[Environment]::SetEnvironmentVariable('LIBGHOSTTY_VT_WINDOWS_LIBC', $path, (Get-ProvisioningEnvironmentTarget))
$env:LIBGHOSTTY_VT_WINDOWS_LIBC = $path

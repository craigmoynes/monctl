#requires -Version 5.1
[CmdletBinding()]
param(
    [string]$Zip = (Join-Path $PSScriptRoot 'monctl-windows-x64.zip'),
    [switch]$VerifyOnly
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$pin = '__CERT_SHA256__'
if ($pin -notmatch '^[a-f0-9]{64}$') { throw 'Use the generated target/update-monctl.ps1 from the signing Mac.' }
Add-Type -AssemblyName System.IO.Compression.FileSystem
if ($PSVersionTable.PSEdition -eq 'Desktop') {
    Add-Type -AssemblyName System.Security
} else {
    Add-Type -AssemblyName System.Security.Cryptography.Pkcs
}

function Get-Sha256Hex([byte[]]$Bytes) {
    $sha = [Security.Cryptography.SHA256]::Create()
    try { return [BitConverter]::ToString($sha.ComputeHash($Bytes)).Replace('-', '') }
    finally { $sha.Dispose() }
}

function Expand-VerifiedRelease([string]$Path, [string]$Stage) {
    $names = @('monctl.exe', 'monctl-gui.exe', 'WINDOWS.txt')
    $archive = [IO.Compression.ZipFile]::OpenRead($Path)
    try {
        if ($archive.Entries.Count -ne 4) { throw 'Unexpected ZIP contents.' }
        foreach ($name in ($names + 'release.p7m')) {
            $entry = $archive.GetEntry($name)
            if (!$entry -or $entry.Length -gt 32MB) { throw "Missing or oversized $name" }
            # Use only fixed destination names. Never execute a script from the ZIP.
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, (Join-Path $Stage $name))
        }
    } finally { $archive.Dispose() }

    $cms = New-Object Security.Cryptography.Pkcs.SignedCms
    $cms.Decode([IO.File]::ReadAllBytes((Join-Path $Stage 'release.p7m')))
    if ($cms.SignerInfos.Count -ne 1) { throw 'Expected exactly one release signer.' }
    $signer = $cms.SignerInfos[0]
    if (!$signer.Certificate -or (Get-Sha256Hex $signer.Certificate.RawData) -ne $pin) {
        throw 'Release signer does not match the pinned certificate.'
    }
    $now = Get-Date
    if ($now -lt $signer.Certificate.NotBefore -or $now -gt $signer.Certificate.NotAfter) {
        throw 'Signing certificate is outside its validity period.'
    }
    if ($signer.DigestAlgorithm.Value -ne '2.16.840.1.101.3.4.2.1') { throw 'Expected SHA-256.' }
    # Trust the pinned certificate, without adding a Windows root.
    $signer.CheckSignature($true)
    $lines = foreach ($name in $names) {
        $hash = (Get-FileHash -LiteralPath (Join-Path $Stage $name) -Algorithm SHA256).Hash
        "$($hash.ToLowerInvariant())  $name"
    }
    $expected = ($lines -join "`n") + "`n"
    if ([Text.Encoding]::ASCII.GetString($cms.ContentInfo.Content) -cne $expected) {
        throw 'Release files do not match the signed manifest.'
    }
}

function Install-Release([string]$Stage, [string]$Folder) {
    $gui = Join-Path $Folder 'monctl-gui.exe'
    $apps = @(Get-Process -Name monctl-gui -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $gui })
    $files = @('monctl.exe','monctl-gui.exe')
    foreach ($file in $files) {
        Unblock-File -LiteralPath (Join-Path $Stage $file)
    }
    foreach ($app in $apps) {
        $app.Kill()
        if (!$app.WaitForExit(5000)) { throw 'Quit monctl and retry.' }
    }
    $installed = @{}
    try {
        foreach ($file in $files) {
            $dest = Join-Path $Folder $file
            $source = Join-Path $Stage $file
            $backup = Join-Path $Stage "$file.previous"
            if ([IO.File]::Exists($dest)) {
                [IO.File]::Replace($source, $dest, $backup)
            } else {
                [IO.File]::Move($source, $dest)
            }
            $installed[$dest] = $backup
        }
        $process = Start-Process -FilePath $gui -WorkingDirectory $Folder -PassThru
        if ($process.WaitForExit(1500)) { throw 'The new tray app exited during startup.' }
    } catch {
        foreach ($dest in $installed.Keys) {
            $backup = $installed[$dest]
            if ([IO.File]::Exists($backup)) {
                [IO.File]::Replace($backup, $dest, "$backup.failed")
            } else { [IO.File]::Delete($dest) }
        }
        if ($apps.Count) { Start-Process -FilePath $gui -WorkingDirectory $Folder }
        throw
    }

}

$path = (Get-Item -LiteralPath $Zip).FullName
$base = [IO.Path]::GetTempPath()
if (!$VerifyOnly) {
    if ($env:OS -ne 'Windows_NT') { throw 'Installation requires Windows.' }
    $base = Join-Path $env:LOCALAPPDATA 'monctl'
    [void][IO.Directory]::CreateDirectory($base)
}
$stage = Join-Path $base ([guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($stage)
try {
    Expand-VerifiedRelease $path $stage
    Write-Host 'Verified monctl release and both executables.'
    if (!$VerifyOnly) {
        Install-Release $stage $base
        Write-Host "Started monctl in $base"
    }
} finally {
    Remove-Item -LiteralPath $stage -Recurse -Force
}

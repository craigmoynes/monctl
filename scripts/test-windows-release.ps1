# Run after package-windows.sh. No Windows installation or monitor access required.
param([string]$Target = (Join-Path $PSScriptRoot '../target'))
$ErrorActionPreference = 'Stop'
$updater = Join-Path $Target 'update-monctl.ps1'
$zip = Join-Path $Target 'monctl-windows-x64.zip'
& $updater -Zip $zip -VerifyOnly
$work = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
[void][IO.Directory]::CreateDirectory($work)
try {
    foreach ($name in 'monctl.exe', 'monctl-gui.exe', 'release.p7m') {
        $copy = Join-Path $work "$name.zip"
        Copy-Item -LiteralPath $zip -Destination $copy
        $archive = [IO.Compression.ZipFile]::Open($copy, [IO.Compression.ZipArchiveMode]::Update)
        try {
            $stream = $archive.GetEntry($name).Open()
            try {
                $stream.Position = $stream.Length - 1
                $byte = $stream.ReadByte()
                $stream.Position = $stream.Length - 1
                $stream.WriteByte($byte -bxor 1)
            } finally { $stream.Dispose() }
        } finally { $archive.Dispose() }
        try { & $updater -Zip $copy -VerifyOnly }
        catch { Write-Host "Rejected modified $name"; continue }
        throw "Accepted a modified $name"
    }
} finally { Remove-Item -LiteralPath $work -Recurse -Force }

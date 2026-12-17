# Read-only corroboration for an already identified, visibly empty disposable lab.
# Keep the returned record private and outside the rollback domain.
[CmdletBinding(DefaultParameterSetName='Observe')]
param(
    [Parameter(Mandatory, ParameterSetName='Observe')]
    [ValidateSet('steam-paid','standalone-paid','standalone-trial')]
    [string]$ProfileName,
    [Parameter(Mandatory, ParameterSetName='Observe')]
    [ValidatePattern('^4\.[0-9]+\.[0-9]+\z')]
    [string]$Build,
    [Parameter(Mandatory, ParameterSetName='Observe')]
    [switch]$EmptyDisposable,
    [Parameter(Mandatory, ParameterSetName='Saved')]
    [string]$SavedList,
    [Parameter(Mandatory, ParameterSetName='Test')]
    [switch]$SelfTest
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

function Get-InventoryDigest([string]$Edition, [string]$Version, [string]$Image, [string]$List) {
    $bytes = [Text.Encoding]::UTF8.GetBytes("m8-v1|$Edition|$Version|$Image|$List")
    [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($bytes))
}

function Assert-LocalPath([string]$FileName, [scriptblock]$Attributes) {
    if ($FileName -notmatch '^[A-Za-z]:\\[^/:*?"<>|\x00-\x1f]+\z' -or
        [IO.DriveInfo]::new($FileName.Substring(0,3)).DriveType -ne 'Fixed') {
        throw 'Local lab files required'
    }
    $path = $FileName.Substring(0,3)
    foreach ($part in $FileName.Substring(3).Split('\')) {
        if (-not $part -or $part -match '[. ]\z|^(CON|PRN|AUX|NUL|COM[0-9¹²³]|LPT[0-9¹²³]) *(\.|$)') {
            throw 'Ambiguous component'
        }
        $path = [IO.Path]::Combine($path, $part)
        if ((& $Attributes $path) -band [IO.FileAttributes]::ReparsePoint) { throw 'Linked path' }
    }
}

function Get-LocalEvidence([string]$FileName, [int]$Limit) {
    Assert-LocalPath $FileName { param($item) [IO.File]::GetAttributes($item) }
    $file = Get-Item -LiteralPath "FileSystem::$FileName" -Force
    if ($file.PSIsContainer -or ($file.Attributes -band [IO.FileAttributes]::ReparsePoint) -or $file.LinkType -or $file.Length -lt 1 -or $file.Length -gt $Limit) {
        throw 'Unexpected lab file'
    }
    # Allow autosave. Hash only the observed number of bytes, then reject drift.
    $stamp = $file.LastWriteTimeUtc.Ticks
    $length = $file.Length
    $hash = [Security.Cryptography.IncrementalHash]::CreateHash('SHA256')
    $stream = $null
    try {
        $stream = [IO.File]::Open($FileName, 'Open', 'Read', 'ReadWrite, Delete')
        $buffer = [byte[]]::new(65536)
        $left = $length
        while ($left -gt 0) {
            $read = $stream.Read($buffer, 0, [Math]::Min($left, [long]$buffer.Length))
            if ($read -eq 0) { throw 'Truncated' }
            $hash.AppendData($buffer, 0, $read)
            $left -= $read
        }
        $file.Refresh()
        if ($stream.Length -ne $length -or $file.Length -ne $length -or $file.LastWriteTimeUtc.Ticks -ne $stamp) {
            throw 'Inventory changed'
        }
        [pscustomobject]@{
            Bytes = $length
            Hash = [Convert]::ToHexString($hash.GetHashAndReset())
            Stamp = $stamp
        }
    }
    finally {
        if ($stream) { $stream.Dispose() }
        $hash.Dispose()
    }
}

function Get-LabSample {
    $apps = @(Get-Process -Name Soundpad)
    if ($apps.Count -ne 1) { throw 'Ambiguous session' }
    $app = $apps[0]
    $image = Get-LocalEvidence $app.MainModule.FileName 256MB
    if ($app.MainModule.FileVersionInfo.ProductVersion -cne $Build -or
        $app.MainModule.FileVersionInfo.FileVersion -cne $Build -or
        -not $app.MainWindowHandle -or -not $app.MainWindowTitle -or
        $app.MainWindowTitle.Contains('*')) { throw 'Check visible state' }
    $list = Get-LocalEvidence ([IO.Path]::Combine($env:APPDATA, 'Leppsoft\soundlist.spl')) 1MB
    [pscustomobject]@{
        ProcessId = $app.Id
        StartedUtc = $app.StartTime.ToUniversalTime().Ticks
        ListBytes = $list.Bytes
        ListHash = $list.Hash
        ListStamp = $list.Stamp
        ImageStamp = $image.Stamp
        Identity = Get-InventoryDigest $ProfileName $Build $image.Hash $list.Hash
    }
}

if ($PSCmdlet.ParameterSetName -eq 'Test') {
    if (-not $SelfTest) { throw 'Select the self-test' }
    $image = Get-LocalEvidence $PSCommandPath 1MB
    $list = Get-LocalEvidence (Join-Path $PSScriptRoot 'm8-fixtures.py') 1MB
    if ($image.Hash -cne (Get-FileHash -LiteralPath $PSCommandPath).Hash -or
        $list.Hash -cne (Get-FileHash -LiteralPath (Join-Path $PSScriptRoot 'm8-fixtures.py')).Hash) {
        throw 'Digest mismatch'
    }
    $original = Get-InventoryDigest steam-paid 4.0.35 $image.Hash $list.Hash
    if ($original -ceq (Get-InventoryDigest standalone-paid 4.0.35 $image.Hash $list.Hash) -or
        $original -ceq (Get-InventoryDigest steam-paid 4.0.36 $image.Hash $list.Hash) -or
        $original -ceq (Get-InventoryDigest steam-paid 4.0.35 $list.Hash $list.Hash) -or
        $original -ceq (Get-InventoryDigest steam-paid 4.0.35 $image.Hash $image.Hash)) {
        throw 'Inventory drift missed'
    }
    $rejected = $false
    try { Get-LocalEvidence $PSCommandPath 1 } catch { $rejected = $true }
    if (-not $rejected) { throw 'Size bound missing' }
    $calls = [Collections.Generic.List[string]]::new()
    $rejected = $false
    try {
        Assert-LocalPath ($PSCommandPath.Substring(0,3) + 'junction\never.spl') {
            param($item)
            $calls.Add($item)
            [IO.FileAttributes]::ReparsePoint
        }
    } catch { $rejected = $true }
    if (-not $rejected -or $calls.Count -ne 1 -or -not $calls[0].EndsWith('\junction')) {
        throw 'Followed a linked parent'
    }
    Write-Output 'M8 offline inventory checks passed'
    return
}

try {
    if ($PSCmdlet.ParameterSetName -eq 'Saved') {
        if (-not $IsWindows -or $SavedList -notmatch '\.spl\z') { throw 'Expected saved list' }
        $first = Get-LocalEvidence $SavedList 1MB
        $second = Get-LocalEvidence $SavedList 1MB
    } else {
        if (-not $IsWindows -or -not $EmptyDisposable) { throw 'Unconfirmed lab' }
        $first = Get-LabSample
        $second = Get-LabSample
    }
    foreach ($key in $first.PSObject.Properties.Name) {
        if ($first.$key -cne $second.$key) { throw 'Unstable sample' }
    }
    $first
}
catch { throw 'M8 inventory unavailable or unstable. Stop and verify the lab privately.' }

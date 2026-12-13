#requires -Version 7.4
# Read-only, scoped to a trusted private lab. No path from XML is followed.
[CmdletBinding(DefaultParameterSetName='Inspect')]
param(
    [Parameter(Mandatory,ParameterSetName='Test')][switch]$SelfTest,
    [Parameter(Mandatory,ParameterSetName='Inspect')][string]$Original,
    [Parameter(Mandatory,ParameterSetName='Inspect')][string]$OriginalHash,
    [Parameter(Mandatory,ParameterSetName='Inspect')][string]$Destination,
    [Parameter(Mandatory,ParameterSetName='Inspect')]
    [ValidateSet('Associated','Saved')][string]$Phase
)
Set-StrictMode -Version Latest
$ErrorActionPreference='Stop'

function Read-ListDocument([byte[]]$Bytes) {
    if (!$Bytes.Length -or $Bytes.Length -gt 1MB) { throw 'Size' }
    $settings=[Xml.XmlReaderSettings]::new()
    $settings.XmlResolver=$null
    $settings.DtdProcessing='Prohibit'
    $settings.MaxCharactersInDocument=1MB
    $stream=[IO.MemoryStream]::new($Bytes)
    try {
        $reader=[Xml.XmlReader]::Create($stream,$settings)
        try {
            # Avoid recursive DOM operations on deep or oversized input.
            $nodes=0
            while ($reader.Read()) {
                if ($reader.Depth -gt 16 -or ++$nodes -gt 20000 -or $reader.AttributeCount -gt 32 -or
                    $reader.NodeType -notin 'XmlDeclaration','Element','EndElement','Whitespace') {
                    throw 'Structure'
                }
            }
        } finally { $reader.Dispose() }
        $stream.Position=0
        $reader=[Xml.XmlReader]::Create($stream,$settings)
        try {
            $xml=[xml]::new()
            $xml.XmlResolver=$null
            $xml.Load($reader)
            $root=$xml.DocumentElement
            if (!$root.LocalName.Equals('Soundlist',[StringComparison]::Ordinal) -or $root.NamespaceURI.Length -or
                $root.SelectNodes('Categories').Count -ne 1) { throw 'Root' }
            return $root
        } finally { $reader.Dispose() }
    } finally { $stream.Dispose() }
}

function Assert-ListComparison($Before,$Current,$Working,[string]$Expected,[bool]$Saved) {
    $marker='M8-save-probe'
    if ($Before.Attributes.Count -or $Current.Attributes.Count -or
        $Before.SelectNodes(".//Category[@name='$marker']").Count) { throw 'Baseline' }
    if ($Saved) {
        $items=$Current.SelectNodes(".//Category[@name='$marker']")
        $last=$Current.SelectSingleNode('Categories').LastChild
        if ($items.Count -ne 1 -or ![object]::ReferenceEquals($items[0],$last) -or
            $last.HasChildNodes -or $last.Attributes.Count -ne 2 -or !$last.GetAttribute('icon')) {
            throw 'Marker'
        }
        # Compare a detached document. Never write a modified list.
        $null=$last.ParentNode.RemoveChild($last)
    } elseif ($Working.Attributes.Count -ne 2 -or !$Working.GetAttribute('saved').Equals('1',[StringComparison]::Ordinal) -or
              !$Working.GetAttribute('url').Equals($Expected,[StringComparison]::Ordinal) -or
              !$Working.InnerXml.Equals($Current.InnerXml,[StringComparison]::Ordinal)) {
        throw 'Association'
    }
    if (!$Before.InnerXml.Equals($Current.InnerXml,[StringComparison]::Ordinal)) { throw 'Content' }
}

function Read-VerifiedList([string]$FileName,[string]$ExpectedHash) {
    $helper=Join-Path $PSScriptRoot 'm8-baseline.ps1'
    $a=& $helper -SavedList $FileName
    if ($a.Hash -cne $ExpectedHash) { throw 'Initial digest' }
    $bytes=[byte[]]::new($a.Bytes)
    $inputFile=[IO.File]::Open($FileName,'Open','Read','ReadWrite, Delete')
    try {
        $inputFile.ReadExactly($bytes,0,$bytes.Length)
        if ($inputFile.Length -ne $bytes.Length -or
            [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($bytes)) -cne $a.Hash) {
            throw 'Digest'
        }
    } finally { $inputFile.Dispose() }
    $root=Read-ListDocument $bytes
    $b=& $helper -SavedList $FileName
    if ($a.Hash -cne $b.Hash -or $a.Stamp -ne $b.Stamp) { throw 'Changed' }
    return $root
}

if ($PSCmdlet.ParameterSetName -eq 'Test') {
    if (!$SelfTest) { throw 'Select self-test' }
    $expected='C:\lab\retained.spl'
    $old='<Soundlist><Sound url="A"/><Categories><Category name="B"/></Categories></Soundlist>'
    $ref=$old.Replace('<Soundlist>','<Soundlist saved="1" url="C:\lab\retained.spl">')
    $mark='<Category name="M8-save-probe" icon="a"/>'
    $new=$old.Replace('</Categories>',"$mark</Categories>")
    function Read-Sample([string]$Sample) { Read-ListDocument ([Text.Encoding]::UTF8.GetBytes($Sample)) }
    $baseline=Read-Sample $old
    Assert-ListComparison $baseline (Read-Sample $old) (Read-Sample $ref) $expected $false
    Assert-ListComparison $baseline (Read-Sample $new) $null $expected $true
    foreach ($bad in @(
        $ref.Replace('lab','Lab')
        $ref.Replace('retained.spl','retained.spl.bak')
        $ref.Replace('saved="1"','saved="0"')
        $ref.Replace('saved="1"',('saved="1'+[char]0xAD+'"'))
        $ref.Replace('url="A"','url="B"')
        $ref.Replace('saved=','other=')
    )) {
        $rejected=$false
        try { Assert-ListComparison $baseline (Read-Sample $old) (Read-Sample $bad) $expected $false }
        catch { if ($_.Exception.Message -ne 'Association') { throw }; $rejected=$true }
        if (!$rejected) { throw 'Accepted wrong association' }
    }
    foreach ($bad in @(
        $old
        $new.Replace($mark,"$mark$mark")
        $new.Replace('url="A"','url="C"')
        $new.Replace('icon="a"/>','icon="a"><Sound id="0"/></Category>')
        $new.Replace('<Categories>',"<Categories>$mark").Replace("$mark</Categories>",'</Categories>')
        $new.Replace('icon="a"','hidden="1"')
        $new.Replace('name="B"','name="Changed"')
    )) {
        $rejected=$false
        try { Assert-ListComparison $baseline (Read-Sample $bad) $null $expected $true }
        catch { if ($_.Exception.Message -notin 'Marker','Content') { throw }; $rejected=$true }
        if (!$rejected) { throw 'Accepted unexpected save result' }
    }
    foreach ($bad in @(
        "<!DOCTYPE Soundlist>$old"
        $old.Replace('<Soundlist>',('<Soundlist>'+('<x>'*16))).Replace('</Soundlist>',(('</x>'*16)+'</Soundlist>'))
        $old.Replace('url="A"','url="A" url="B"')
        $old.Replace('<Soundlist>','<Soundlist xmlns="foreign">')
        $old.Replace('Soundlist',('Soundlist'+[char]0x200C))
        (' '*1MB)+$old
    )) {
        $rejected=$false
        try { $null=Read-Sample $bad } catch { $rejected=$true }
        if (!$rejected) { throw 'Accepted unsafe document' }
    }
    'M8 saved-list comparison controls passed'
    return
}

try {
    if (!$IsWindows -or $OriginalHash -cnotmatch '^[0-9A-F]{64}\z') { throw 'Evidence' }
    $helper=Join-Path $PSScriptRoot 'm8-baseline.ps1'
    $before=Read-VerifiedList $Original $OriginalHash
    $currentStamp=& $helper -SavedList $Destination
    $saved=$Phase -eq 'Saved'
    if (($currentStamp.Hash -ceq $OriginalHash) -eq $saved) { throw 'Unexpected digest' }
    $current=Read-VerifiedList $Destination $currentStamp.Hash
    $working=$null
    if (!$saved) {
        $local=Join-Path $env:APPDATA 'Leppsoft\soundlist.spl'
        $workingStamp=& $helper -SavedList $local
        $working=Read-VerifiedList $local $workingStamp.Hash
    }
    Assert-ListComparison $before $current $working $Destination $saved
    $last=& $helper -SavedList $Destination
    if ($last.Hash -cne $currentStamp.Hash -or $last.Stamp -ne $currentStamp.Stamp) { throw 'Drift' }
    "Verified $Phase list comparison"
} catch { throw 'M8 list comparison failed. Retain evidence and stop.' }

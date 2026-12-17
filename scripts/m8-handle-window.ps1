#requires -Version 7.4
# Passive counts only. No endpoint access, process control, file dialogs or retries.
[CmdletBinding(DefaultParameterSetName='Test')]
param(
    [Parameter(Mandatory,ParameterSetName='Test')][switch]$SelfTest,
    [Parameter(Mandatory,ParameterSetName='Observe')][long]$StartTicks,
    [Parameter(Mandatory,ParameterSetName='Observe')][string]$ImageHash,
    [Parameter(Mandatory,ParameterSetName='Observe')][string]$PathHash
)
Set-StrictMode -Version Latest
$ErrorActionPreference='Stop'

function Test-HandleLimit([long]$Value) {
    if ($Value -le 0) { throw 'Missing handle count' }
    $Value -gt 845
}

function Confirm-Sample($Expected, $Actual) {
    if ($Actual.Start -ne $Expected.Start -or $Actual.Id -ne $Expected.Id -or
        $Actual.Start -le 0 -or $Actual.Id -le 0 -or
        !$Actual.Path.Equals($Expected.Path,[StringComparison]::Ordinal) -or
        !$Actual.Image.Equals($Expected.Image,[StringComparison]::Ordinal)) {
        throw 'Identity drift'
    }
}

if ($PSCmdlet.ParameterSetName -eq 'Test') {
    if (!$SelfTest -or (Test-HandleLimit 845) -or !(Test-HandleLimit 846)) { throw 'Threshold' }
    foreach ($n in -1,0) {
        try { $null=Test-HandleLimit $n } catch { if ($_.Exception.Message -ceq 'Missing handle count') { continue }; throw }
        throw 'Missing sample accepted'
    }
    $sample=@{Start=1L; Id=2; Path='A'; Image='B'}
    Confirm-Sample $sample $sample
    foreach ($key in $sample.Keys) {
        $bad=$sample.Clone()
        $bad[$key]=if ($key -in 'Id','Start') { 3 } else { 'C' }
        try { Confirm-Sample $sample $bad } catch { if ($_.Exception.Message -ceq 'Identity drift') { continue }; throw }
        throw 'Drift accepted'
    }
    'Passive sampler controls passed'
    return
}

if (!$IsWindows -or $StartTicks -le 0 -or $ImageHash -cnotmatch '^[A-F0-9]{64}\z' -or
    $PathHash -cnotmatch '^[A-F0-9]{64}\z') { throw 'Expected independent Steam identity' }

# The sampler owns a query-limited SafeHandle for the two GUI calls. The original
# process must still be alive afterwards. Never accept a null or global handle.
Add-Type -TypeDefinition @'
using Microsoft.Win32.SafeHandles;
using System.Runtime.InteropServices;
public static class M8GuiCounts {
    [DllImport("kernel32.dll", ExactSpelling=true, SetLastError=true)]
    private static extern SafeProcessHandle OpenProcess(uint access, bool inherit, uint id);
    public static SafeProcessHandle Query(uint id) { return OpenProcess(0x1000, false, id); }
    [DllImport("user32.dll", ExactSpelling=true, SetLastError=true)]
    public static extern uint GetGuiResources(SafeProcessHandle process, uint flags);
}
'@

try {
    $identity=@{Start=$StartTicks; Image=$ImageHash; Path=$PathHash; Id=0}
    $timer=[Diagnostics.Stopwatch]::StartNew()
    for ($i=0; $i -lt 7; $i++) {
        if ($i) { Start-Sleep -Seconds 5 }
        $apps=@(Get-Process -Name Soundpad)
        try {
            if ($apps.Count -ne 1) { throw 'Ambiguous session' }
            $app=$apps[0]
            $path=$app.Path
            $hash=[Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes($path)))
            if ($hash -cne $PathHash -or $app.StartTime.ToUniversalTime().Ticks -ne $StartTicks -or
                $app.MainModule.FileVersionInfo.ProductVersion -cne '4.0.35') { throw 'Unexpected process' }
            if (!$i) { $identity.Id=$app.Id }
            Confirm-Sample $identity @{Start=$app.StartTime.ToUniversalTime().Ticks; Id=$app.Id; Path=$hash; Image=(Get-FileHash -LiteralPath $path).Hash}
            $app.Refresh()
            $handles=$app.HandleCount
            $query=[M8GuiCounts]::Query($app.Id)
            try {
                if ($query.IsInvalid -or $app.HasExited) { throw 'Unavailable' }
                $gdi=[M8GuiCounts]::GetGuiResources($query,0)
                $user=[M8GuiCounts]::GetGuiResources($query,1)
            } finally { $query.Dispose() }
            $threads=$app.Threads.Count
            $private=$app.PrivateMemorySize64
            if ($app.HasExited -or !$gdi -or !$user -or !$threads -or $private -le 0 -or $timer.Elapsed.TotalSeconds -gt 40) {
                throw 'Invalid sample'
            }
            [pscustomobject]@{
                Utc=[DateTime]::UtcNow.ToString('o'); Handles=$handles
                AboveLimit=(Test-HandleLimit $handles); Gdi=$gdi; User=$user
                Threads=$threads; PrivateBytes=$private
            }
        } finally { foreach ($item in $apps) { $item.Dispose() } }
    }
} catch { throw 'Passive window incomplete. Preserve prior samples and stop.' }

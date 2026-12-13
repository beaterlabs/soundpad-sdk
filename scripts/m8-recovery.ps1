#Requires -Version 7.4
# Use a fresh process. The operator alone exits and starts the dedicated Steam client.
[CmdletBinding(DefaultParameterSetName='Offline')]
param(
    [Parameter(Mandatory, ParameterSetName='Offline')]
    [switch]$SelfTest,
    [Parameter(Mandatory, ParameterSetName='Live')]
    [switch]$ApproveOperatorInterruption,
    [Parameter(Mandatory, ParameterSetName='Live')]
    [ValidatePattern('^[0-9a-f]{40}\z')]
    [string]$Revision,
    [Parameter(Mandatory, ParameterSetName='Live')]
    [ValidatePattern('^m8-clips-[a-z0-9_]{8}\z')]
    [string]$Clips
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

function Test-M8Replacement($Original, $Candidate) {
    return $null -ne $Candidate -and $Candidate.Id -ne $Original.Id -and
        $Candidate.Ticks -gt $Original.Ticks -and $Candidate.Image -ceq $Original.Image -and
        $Candidate.Hash -ceq $Original.Hash
}

function Get-M8Transition([string]$Phase, [string]$Signal) {
    switch -CaseSensitive ("$Phase/$Signal") {
        'Reading/partial' { return 'Closing' }
        'Closing/absent' { return 'Closed' }
        'Closed/retired' { return 'Opening' }
        'Opening/verified' { return 'Ready' }
        'Ready/pass' { return 'Passed' }
        default { throw 'Unexpected P09 sequence' }
    }
}

function Test-M8Result([string]$Phase, [int]$ExitCode, [string]$Diagnostic) {
    return $Phase -ceq 'Passed' -and $ExitCode -eq 0 -and $Diagnostic.Length -eq 0
}

function Test-M8FreshCue([long]$Sent, [long]$Now, [bool]$Exited) {
    # Fail well before either 20 s or 30 s expires, including on clock drift.
    return -not $Exited -and $Sent -gt 0 -and $Now -ge $Sent -and $Now - $Sent -lt 1000
}

if ($PSCmdlet.ParameterSetName -eq 'Offline') {
    if (-not $SelfTest) { throw 'Choose -SelfTest for offline checks' }
    $old = @{ Id=1; Ticks=2; Image='fixture'; Hash='A' }
    $new = @{ Id=2; Ticks=3; Image='fixture'; Hash='A' }
    if (-not (Test-M8Replacement $old $new)) { throw 'Replacement rejected' }
    foreach ($key in 'Id','Ticks','Image','Hash') {
        $bad = $new.Clone()
        $bad[$key] = if ($key -in 'Id','Ticks') { $old[$key] } else { 'changed' }
        if (Test-M8Replacement $old $bad) { throw 'Invalid replacement accepted' }
    }
    $phase = 'Reading'
    $steps = 'partial','absent','retired','verified','pass'
    foreach ($expected in $steps) {
        foreach ($other in $steps + @('','unknown')) {
            if ($expected -ceq $other) { continue }
            $rejected = $false
            try { $null = Get-M8Transition $phase $other } catch { $rejected = $true }
            if (-not $rejected) { throw 'Out-of-order transition' }
        }
        $phase = Get-M8Transition $phase $expected
    }
    if ($phase -cne 'Passed') { throw 'Incomplete transition sequence' }
    if (-not (Test-M8Result $phase 0 '') -or (Test-M8Result $phase 101 '') -or
        (Test-M8Result $phase 0 'shutdown') -or (Test-M8Result 'Ready' 0 '')) {
        throw 'Invalid terminal classification'
    }
    if (-not (Test-M8FreshCue 100 1099 $false) -or (Test-M8FreshCue 100 1100 $false) -or
        (Test-M8FreshCue 100 20100 $false) -or (Test-M8FreshCue 100 30100 $false) -or
        (Test-M8FreshCue 100 99 $false) -or (Test-M8FreshCue 100 101 $true)) {
        throw 'Unsafe cue timing'
    }
    'P09 controller offline checks passed'
    return
}

function Get-M8Session {
    $instances = @(Get-Process -Name Soundpad -ErrorAction SilentlyContinue)
    if ($instances.Count -eq 0) { return $null }
    if ($instances.Count -ne 1) { throw 'Ambiguous session' }
    $app = $instances[0]
    if (-not $app.MainWindowHandle -or -not $app.Responding) { throw 'Window not ready' }
    if ($app.Path -notmatch '\\steamapps\\common\\Soundpad\\Soundpad\.exe\z' -or
        $app.MainModule.FileVersionInfo.ProductVersion -cne '4.0.35') { throw 'Unexpected build or image' }
    @{ Id=$app.Id; Ticks=$app.StartTime.ToUniversalTime().Ticks; Image=$app.Path
       Hash=(Get-FileHash -LiteralPath $app.Path).Hash; Handles=$app.HandleCount }
}

function Confirm-M8Session($Expected) {
    $current = Get-M8Session
    if (-not $current -or $current.Id -ne $Expected.Id -or $current.Ticks -ne $Expected.Ticks -or
        $current.Image -cne $Expected.Image -or $current.Hash -cne $Expected.Hash) { throw 'Session drift' }
}

function Write-M8Receipt([string]$Name) {
    $item = Get-Item -LiteralPath $directory
    if (-not $item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw 'Invalid receipt directory'
    }
    [IO.File]::Open((Join-Path $directory $Name), 'CreateNew', 'Write', 'None').Dispose()
}

function Write-M8Note([string]$Text) {
    $journal.WriteLine([DateTime]::UtcNow.ToString('o') + ' ' + $Text)
    Write-Host $Text
}

function Show-M8Cue([long]$Sent, [string]$Text) {
    if (-not (Test-M8FreshCue $Sent ([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()) $process.HasExited)) {
        throw 'Stale cue or test already exited'
    }
    Write-Host $Text -ForegroundColor Yellow
    $journal.WriteLine([DateTime]::UtcNow.ToString('o') + ' ' + $Text)
}

if (-not $ApproveOperatorInterruption -or -not $IsWindows -or $PSVersionTable.PSVersion.Major -lt 7) {
    throw 'Explicit operator approval on Windows PowerShell 7 required'
}
foreach ($item in Get-ChildItem Env:) {
    if ($item.Name -like 'SOUNDPAD_M8_*') { throw 'Use a clean shell' }
}
$root = Split-Path -Parent $PSScriptRoot
Push-Location -LiteralPath $root
try {
    if ((git rev-parse HEAD) -cne $Revision -or (git status --porcelain)) { throw 'Unverified checkout' }
    $env:RUSTFLAGS = '-D warnings'
    $env:RUSTDOCFLAGS = '-D warnings'
    $env:CARGO_TARGET_DIR = Join-Path $root 'target/m7-verified-1.100.1'
    python -I scripts/m8-fixtures.py --verify-controls $Clips
    $original = Get-M8Session
    if (-not $original) { throw 'Dedicated running session required' }
    $directory = Join-Path $root "target/m8-p09-$($original.Ticks)"
    $case = 'transport::windows::tests::m8::interrupted_list::operator_list_interruption'
    $artifacts = @(cargo +1.100.1 test --locked --lib --no-run --message-format=json |
        ConvertFrom-Json | Where-Object { $_.reason -eq 'compiler-artifact' -and
            $_.target.name -eq 'soundpad_sdk' -and $_.profile.test -and $_.executable })
    if ($artifacts.Count -ne 1) { throw 'Expected one test executable' }
    $exe = $artifacts[0].executable
    if ((Split-Path -Leaf $exe) -notmatch '^soundpad_sdk-[a-f0-9]+\.exe\z' -or
        (& $exe $case --exact --ignored --list) -cnotcontains "$($case): test") { throw 'Unknown test' }
    if (Test-Path -LiteralPath $directory) { throw 'Spent session' }
    Write-Host 'One operator-managed stop and restart. Keep this window visible.'
    Write-Host 'Wait for STOP NOW. Use normal Exit once. Do not force quit or dismiss any prompts.'
    Write-Host 'Wait for RESTART NOW before opening the same Steam installation once.'
    if ((Read-Host 'Type START after separate approval, or Enter to cancel') -cne 'START') { return }
    Confirm-M8Session $original
    $journal = [IO.StreamWriter]::new([IO.File]::Open("$directory.journal",'CreateNew','Write','Read'))
    $journal.AutoFlush = $true
    $process = $null
    try {
        Write-M8Note "Reserved $Revision P09 partial list, original handles=$($original.Handles)"
        $env:SOUNDPAD_M8_PROFILE = 'steam-paid'
        $env:SOUNDPAD_M8_BUILD = '4.0.35'
        $env:SOUNDPAD_M8_SCOPE = 'control-inventory'
        $env:SOUNDPAD_M8_LAYOUT = 'member'
        $env:SOUNDPAD_M8_CLIPS = $Clips
        $inventory = cargo +1.100.1 test --locked --test soundpad_live steam::control_inventory -- --exact --ignored --nocapture --test-threads=1
        if (@($inventory -match '^test result: ok\. 1 passed; 0 failed;').Count -ne 1 -or
            -not ($inventory -match 'verified 1201 entries')) { throw 'Inventory failed' }
        Write-M8Note 'Preflight matched 1201 synthetic entries'
        Confirm-M8Session $original
        $info = [Diagnostics.ProcessStartInfo]::new($exe)
        $info.UseShellExecute = $false
        $info.RedirectStandardOutput = $true
        $info.RedirectStandardError = $true
        $info.CreateNoWindow = $true
        $info.Environment['SOUNDPAD_M8_SESSION'] = [string]$original.Ticks
        $info.Environment['SOUNDPAD_M8_P09'] = 'operator-partial-list-once'
        foreach ($arg in $case,'--exact','--ignored','--nocapture','--test-threads=1') { $info.ArgumentList.Add($arg) }
        $phase = 'Reading'
        $process = [Diagnostics.Process]::Start($info)
        $errTask = $process.StandardError.ReadToEndAsync()
        $timer = [Diagnostics.Stopwatch]::StartNew()
        $lineTask = $process.StandardOutput.ReadLineAsync()
        while ($true) {
            if ($timer.Elapsed.TotalSeconds -ge 100) { throw 'P09 watchdog' }
            if ($lineTask.IsCompleted) {
                $line = $lineTask.GetAwaiter().GetResult()
                if ($null -eq $line) { break }
                Write-M8Note $line
                if ($line -cmatch '^P09 window partial ([0-9]{13})$') {
                    $sent = [long]$Matches[1]
                    $phase = Get-M8Transition $phase 'partial'
                    Confirm-M8Session $original
                    Show-M8Cue $sent 'STOP NOW  |  Exit Soundpad normally once. Wait here.'
                } elseif ($line -cmatch '^P09 window retired ([0-9]{13})$') {
                    $sent = [long]$Matches[1]
                    $phase = Get-M8Transition $phase 'retired'
                    if (Get-Process Soundpad -ErrorAction SilentlyContinue) { throw 'Unexpected process' }
                    Show-M8Cue $sent 'RESTART NOW  |  Open the same Steam installation once.'
                } elseif ($line -match '^test result: ok\. 1 passed; 0 failed;') {
                    $phase = Get-M8Transition $phase 'pass'
                }
                $lineTask = $process.StandardOutput.ReadLineAsync()
                continue
            }
            if ($phase -eq 'Closing' -and -not (Get-Process Soundpad -ErrorAction SilentlyContinue)) {
                $phase = Get-M8Transition $phase 'absent'
                Write-M8Receipt 'closed'
            }
            if ($phase -eq 'Opening') {
                $candidates = @(Get-Process Soundpad -ErrorAction SilentlyContinue)
                if ($candidates.Count -gt 1) { throw 'Multiple replacement processes' }
                if ($candidates.Count -eq 1 -and $candidates[0].MainWindowHandle) {
                    $replacement = Get-M8Session
                    if (-not (Test-M8Replacement $original $replacement)) { throw 'Wrong replacement' }
                    $phase = Get-M8Transition $phase 'verified'
                    Write-M8Note "Verified replacement image, handles=$($replacement.Handles)"
                    Write-M8Receipt 'ready'
                }
            }
            Start-Sleep -Milliseconds 50
        }
        if (-not $process.WaitForExit(3000)) { throw 'Test child cleanup deadline' }
        Write-M8Note "Harness exit=$($process.ExitCode)"
        $diagnostic = $errTask.GetAwaiter().GetResult()
        if (-not (Test-M8Result $phase $process.ExitCode $diagnostic)) {
            # Preserve only known diagnostic classes. The Rust loss line is
            # already redacted and recorded verbatim above.
            foreach ($reason in 'list completed without read loss','retirement failed',
                'owner still active','replacement unverified','replacement build',
                'reconnect or replay','replacement inventory or attribution',
                'P09 baseline changed','shutdown=','spent session') {
                if ($diagnostic.Contains($reason)) { Write-M8Note "P09 diagnostic $reason" }
            }
            throw 'Probe failed or incomplete'
        }
        Confirm-M8Session $replacement
        Write-M8Note 'P09 partial-list probe passed. Leave the application running.'
    } catch {
        Write-M8Note "Stopped at controller line $($_.InvocationInfo.ScriptLineNumber). No retry. Report any outstanding restoration."
        throw
    } finally {
        if ($process) {
            if (-not $process.HasExited) {
                # Only the owned libtest child, never the Soundpad process.
                $process.Kill()
                if (-not $process.WaitForExit(3000)) { Write-M8Note 'Test child exit unconfirmed' }
            }
            $process.Dispose()
        }
        $journal.Dispose()
    }
} finally {
    Pop-Location
}

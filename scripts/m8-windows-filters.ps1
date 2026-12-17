# Offline Windows library filters. Never opt into ignored tests or live endpoints.
#requires -Version 7.4
[CmdletBinding()]
param(
    [Parameter(Mandatory, ParameterSetName='Qualification')]
    [ValidateSet('1.100.1','1.88.0')]
    [string]$Toolchain,
    [Parameter(ParameterSetName='Qualification')]
    [switch]$RecoveryOnly,
    [Parameter(Mandatory, ParameterSetName='Check')]
    [switch]$SelfTest
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

function Invoke-CheckedFilter([string]$Exe, [string[]]$Arguments, [int]$Expected, [IO.TextWriter]$Log) {
    # Preserve both streams before interpreting the native exit status, even under Stop.
    $PSNativeCommandUseErrorActionPreference = $false
    $summaries = 0
    $matching = 0
    $Log.WriteLine("arguments=$($Arguments -join ' ')")
    & $Exe @Arguments 2>&1 | ForEach-Object {
        $line = $_.ToString()
        $Log.WriteLine($line)
        if ($line.StartsWith('test result:', [StringComparison]::Ordinal)) {
            $summaries++
            if ($line -cmatch "^test result: ok\. $Expected passed; 0 failed;") { $matching++ }
        }
    }
    $code = $LASTEXITCODE
    $Log.WriteLine("exit=$code summaries=$summaries matching=$matching")
    $Log.Flush()
    if ($code -ne 0 -or $summaries -ne 1 -or $matching -ne 1) {
        throw "Stopped at $($Arguments[0]), exit=$code summaries=$summaries matching=$matching"
    }
}

if ($PSCmdlet.ParameterSetName -eq 'Check') {
    if (!$SelfTest) { throw 'Select the self-test' }
    $shell = Join-Path $PSHOME $(if ($IsWindows) { 'pwsh.exe' } else { 'pwsh' })
    $success = "Write-Output 'test result: ok. 4 passed; 0 failed;'"
    $empty = "Write-Output 'test result: ok. 0 passed; 0 failed;'"
    foreach ($case in @(
        @{ Command = "$success; exit 101"; Exit = 101; Total = 1; Matching = 1 }
        @{ Command = 'exit 0'; Exit = 0; Total = 0; Matching = 0 }
        @{ Command = "$empty; exit 0"; Exit = 0; Total = 1; Matching = 0 }
        @{ Command = "$success; $empty; exit 0"; Exit = 0; Total = 2; Matching = 1 }
    )) {
        $log = [IO.StringWriter]::new()
        $sample = "Write-Output 'first-marker'; [Console]::Error.WriteLine('trace-marker'); " +
            $case.Command
        $stopped = $false
        try {
            Invoke-CheckedFilter $shell @('-NoProfile','-Command',$sample) 4 $log
        } catch {
            $reason = "exit=$($case.Exit) summaries=$($case.Total) matching=$($case.Matching)"
            if ($_.Exception.Message -cne "Stopped at -NoProfile, $reason") { throw }
            $stopped = $true
        }
        $lines = $log.ToString().Split([char]10).Trim()
        if (!$stopped -or $lines -cnotcontains 'first-marker' -or $lines -cnotcontains 'trace-marker') {
            throw 'Lost synthetic failure output or accepted an empty selection'
        }
    }
    'Stream preservation, exit code and missing, wrong or conflicting summary checks passed'
    return
}

if (!$IsWindows) { throw 'Windows counts only' }
if ($env:SOUNDPAD_M7_SUPERVISED) { throw 'Run outside a watchdog child' }
$counts = [ordered]@{
    protocol = 46; transport = 58; lifecycle = 59; m5_wrappers = 65; m5_native = 4
    'discovery::tests::' = 11; 'discovery::windows::ffi::tests::' = 3
    'client::tests::capabilities::' = 22; 'm6_capabilities::' = 3; 'transport::audit::' = 2
    m7_watchdog = 3; m7_limits = 5; m7_workload = 2; m7_recovery = 4; m7_prolonged = 3; m8 = 31
}
$previous = $env:SOUNDPAD_M7_TRACE
Push-Location (Join-Path $PSScriptRoot '..')
try {
    $json = cargo "+$Toolchain" test --locked --offline --lib --no-run --message-format=json
    $harness = @($json | ForEach-Object { $_ | ConvertFrom-Json } | Where-Object {
        $_.reason -eq 'compiler-artifact' -and $_.target.name -eq 'soundpad_sdk' -and
        $_.profile.test -and $_.executable
    })
    if ($harness.Count -ne 1) { throw 'Expected one library test harness' }
    $exe = $harness[0].executable
    $target = (Get-Item -LiteralPath 'target')
    if ($target.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Redirected target' }
    $name = "m8-filters-$Toolchain-$([guid]::NewGuid().ToString('N')).txt"
    $file = [IO.File]::Open((Join-Path $target.FullName $name),'CreateNew','Write','Read')
    $log = [IO.StreamWriter]::new($file)
    try {
        $log.AutoFlush = $true
        "Retaining local evidence in target/$name"
        $log.WriteLine("toolchain=$Toolchain hash=$((Get-FileHash -LiteralPath $exe).Hash)")
        $log.WriteLine("started=$([datetime]::UtcNow.ToString('o'))")
        $env:SOUNDPAD_M7_TRACE = '1'
        foreach ($filter in $counts.Keys) {
            if ($RecoveryOnly -and $filter -ne 'm7_recovery') { continue }
            $log.WriteLine("listing=$filter expected=$($counts[$filter])")
            $selection = @(& $exe $filter --list | Where-Object { $_ -match ': test$' })
            $log.WriteLine("listed=$($selection.Count)")
            if ($selection.Count -lt $counts[$filter]) { throw "Incomplete selection $filter" }
            $arguments = @($filter)
            if ($filter -eq 'm7_recovery') { $arguments += '--show-output' }
            Invoke-CheckedFilter $exe $arguments $counts[$filter] $log
            "$filter passed $($counts[$filter])"
        }
    } finally {
        $log.Dispose()
    }
} finally {
    $env:SOUNDPAD_M7_TRACE = $previous
    Pop-Location
}

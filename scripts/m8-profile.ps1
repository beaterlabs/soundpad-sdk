# Measure whole child processes, including the test harness and teardown.
param(
    [ValidateSet('1.100.1','1.88.0')]
    [string]$Toolchain = '1.100.1'
)
$ErrorActionPreference = 'Stop'
if (-not $IsWindows) { throw 'Use a Windows lab host' }

function Measure-M8Child([string]$Harness, [string]$Workload) {
    $child = [Diagnostics.Process]::new()
    $child.StartInfo.FileName = $Harness
    $child.StartInfo.UseShellExecute = $false
    $child.StartInfo.CreateNoWindow = $true
    $child.StartInfo.RedirectStandardOutput = $true
    $child.StartInfo.RedirectStandardError = $true
    $child.StartInfo.Environment['SOUNDPAD_M8_WORKLOAD'] = $Workload
    $child.StartInfo.Arguments = 'test_support::benchmark::m8_profile --exact --ignored --nocapture --test-threads=1'
    $started = $false
    try {
        $timer = [Diagnostics.Stopwatch]::StartNew()
        $started = $child.Start()
        if (-not $started) { throw 'Missing child process' }
        $output = $child.StandardOutput.ReadToEndAsync()
        $errors = $child.StandardError.ReadToEndAsync()
        $samples = 0
        $privateBytes = $workingSet = $handles = $threads = 0L
        while (-not $child.WaitForExit(10)) {
            if ($timer.Elapsed.TotalSeconds -gt 120) { throw "Timeout in $Workload" }
            try {
                $child.Refresh()
                $currentPrivate = $child.PrivateMemorySize64
                $currentWorking = $child.WorkingSet64
                $currentHandles = $child.HandleCount
                $currentThreads = $child.Threads.Count
            }
            catch {
                if ($child.HasExited) { break }
                throw
            }
            $privateBytes = [Math]::Max($privateBytes, $currentPrivate)
            $workingSet = [Math]::Max($workingSet, $currentWorking)
            $handles = [Math]::Max($handles, [long]$currentHandles)
            $threads = [Math]::Max($threads, [long]$currentThreads)
            $samples++
        }
        $timer.Stop()
        if (-not $output.Wait(5000) -or -not $errors.Wait(5000) -or $child.ExitCode -ne 0 -or
            $errors.Result.Length -ne 0 -or $samples -lt 2 -or
            $output.Result -notmatch "M8 completed $Workload\r?\n" -or
            $output.Result -notmatch 'test result: ok\. 1 passed; 0 failed; 0 ignored;') {
            throw "Incomplete measurement in $Workload"
        }
        [pscustomobject]@{
            Workload = $Workload
            Samples = $samples
            WallMs = $timer.ElapsedMilliseconds
            CpuMs = [Math]::Round($child.TotalProcessorTime.TotalMilliseconds, 3)
            PrivateMax = $privateBytes
            WorkingSetMax = $workingSet
            HandlesMax = $handles
            ThreadsMax = $threads
        }
    }
    finally {
        try {
            if ($started -and -not $child.HasExited) {
                $child.Kill()
                if (-not $child.WaitForExit(5000)) { throw 'Synthetic child failed to terminate' }
            }
        }
        finally { $child.Dispose() }
    }
}

Push-Location (Join-Path $PSScriptRoot '..')
try {
    $json = & cargo "+$Toolchain" test --locked --release --lib --no-run --message-format=json
    if ($LASTEXITCODE) { throw 'Optimized harness failed to build' }
    $harness = @($json | ForEach-Object { $_ | ConvertFrom-Json } | Where-Object {
        $_.reason -eq 'compiler-artifact' -and $_.target.name -eq 'soundpad_sdk' -and
        $_.profile.test -and $_.executable
    })
    if ($harness.Count -ne 1) { throw 'Expected one test executable' }
    foreach ($workload in 'scalar','xml','text','queue','pipe') {
        Measure-M8Child $harness[0].executable $workload | ConvertTo-Json -Compress
    }
}
finally { Pop-Location }

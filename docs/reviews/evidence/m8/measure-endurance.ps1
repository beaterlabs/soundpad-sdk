# Run from the checkout root in a dedicated PowerShell 7 process on Windows x64.
[CmdletBinding()]
param([switch]$SmokeOnly)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if (-not $IsWindows) { throw 'Windows required' }
$env:CARGO_NET_OFFLINE = 'true'
$env:RUSTUP_AUTO_INSTALL = '0'
$env:GIT_NO_LAZY_FETCH = '1'
$env:SOUNDPAD_M7_TRACE = '1'
$revision = '167d6b9065ad7e8701d5f10ee9b846703ec03014'
$pins = '1.100.1', '1.88.0'
$dir = "target/endurance-$([guid]::NewGuid().ToString('N'))"
$root = (New-Item -ItemType Directory -Path $dir).FullName
Write-Host "Evidence directory $root"
git archive --format=tar -o "$root/source.tar" $revision Cargo.toml Cargo.lock src README.md
tar.exe -xf "$root/source.tar" -C $root
git apply --directory=$dir --whitespace=error "$PSScriptRoot/endurance.patch"
$probe = "$PSScriptRoot/native-heap.rs"
if ((git hash-object $probe) -ne 'c00d3147ad0daedd5cc72ed9f9d946a74ba12a66') {
    throw 'Expected the reviewed heap probe'
}
$harness = @{}
foreach ($rust in $pins) {
    $env:CARGO_TARGET_DIR = "$root/build-$rust"
    $lib = "$root/libnative_heap-$rust.rlib"
    rustc "+$rust" --crate-name native_heap --crate-type rlib --edition 2024 -O -D warnings $probe -o $lib
    rustc "+$rust" --edition 2024 -O -D warnings --extern "native_heap=$lib" "$PSScriptRoot/heap-control.rs" -o "$root/control-$rust.exe"
    & "$root/control-$rust.exe" > "$root/control-$rust.csv"
    $env:CARGO_ENCODED_RUSTFLAGS = @('-D','warnings','--extern',"native_heap=$lib") -join [char]31
    $json = cargo "+$rust" test --manifest-path "$root/Cargo.toml" --locked --offline --release --lib --no-run --message-format=json-render-diagnostics
    $exe = @($json | ConvertFrom-Json | Where-Object {
        $_.reason -eq 'compiler-artifact' -and $_.target.name -eq 'soundpad_sdk' -and
        $_.profile.test -and $_.executable
    })
    if ($exe.Count -ne 1) { throw 'Expected one optimized harness' }
    $harness[$rust] = [IO.Path]::GetFullPath($exe[0].executable)
    Write-Host "$rust $((Get-FileHash -LiteralPath $harness[$rust]).Hash)"
}

function Measure-Endurance([int]$seconds, [int]$step) {
    $env:SOUNDPAD_M8_DURATION = "$seconds"
    $case = 'transport::windows::tests::m8::resource_ownership::recovery::full_queue_drains_without_replay_after_interrupted_lists'
    $keys = @(for ($due = 0; $due -le $seconds; $due += $step) {
        "full-$due"
        "settled-$due"
    }) + "shutdown-$seconds"
    $runs = @()
    $csv = "$root/checkpoints-$seconds.csv"
    try {
        foreach ($rust in $pins) {
            $work = (New-Item -ItemType Directory -Path "$root/$seconds-$rust").FullName
            $parent = Start-Process -FilePath $harness[$rust] -WindowStyle Hidden -PassThru -WorkingDirectory $work `
                -ArgumentList $case,'--exact','--nocapture','--test-threads=1' `
                -RedirectStandardOutput "$work/test.log" -RedirectStandardError "$work/error.log"
            $runs += @{
                Rust = $rust
                Work = $work
                Parent = $parent
                Timer = [Diagnostics.Stopwatch]::StartNew()
                Next = 0
                Client = $null
                Cycle = 0
                Handles = 0
                LastMs = 0
                LastCpu = 0
            }
        }

        # Poll independently. A faster client must never wait for its sibling.
        do {
            $waiting = $false
            foreach ($run in $runs) {
                if ($run.Next -eq $keys.Count) { continue }
                $waiting = $true
                $rust = $run.Rust
                $work = $run.Work
                $key = $keys[$run.Next]
                $ready = "$work/ready-$key"
                if ($run.Parent.HasExited -or $run.Timer.Elapsed.TotalSeconds -gt ($seconds + 180)) {
                    throw "Missing checkpoint $key in $work"
                }
                if (-not [IO.File]::Exists($ready)) { continue }

                $phase, $slot = $key.Split('-')
                $fields = [IO.File]::ReadAllText($ready).Split(',')
                if ($fields.Count -ne 8) { throw "Bad marker $key in $work" }
                $id, $cycle, $elapsed, $pause, $handles, $allocated, $committed, $reserved = [long[]]$fields
                if (-not $run.Client) { $run.Client = Get-Process -Id $id }
                $client = $run.Client
                $client.Refresh()
                if ($client.Id -ne $id -or $client.HasExited -or $client.Path -ne $harness[$rust] -or $id -eq $run.Parent.Id) {
                    throw "Wrong client at $key in $work"
                }
                $sample = [pscustomobject][ordered]@{
                    rust = $rust
                    phase = $phase
                    due_s = [int]$slot
                    cycle = $cycle
                    active_ms = $elapsed
                    pause_ms = $pause
                    cpu_ms = [long]$client.TotalProcessorTime.TotalMilliseconds
                    handles = $handles
                    threads = $client.Threads.Count
                    private_bytes = $client.PrivateMemorySize64
                    working_set_bytes = $client.WorkingSet64
                    peak_working_set_bytes = $client.PeakWorkingSet64
                    heap_allocated = $allocated
                    heap_committed = $committed
                    heap_reserved = $reserved
                }
                [IO.File]::WriteAllText("$work/continue-$key", '')
                $sample | Export-Csv -LiteralPath $csv -UseQuotes AsNeeded -Append
                if ($elapsed -lt ([long]$slot * 1000) -or $elapsed -lt $run.LastMs -or $sample.cpu_ms -lt $run.LastCpu -or
                    $allocated -le 0 -or $committed -le 0 -or $reserved -le 0 -or $sample.threads -le 0 -or
                    $sample.handles -le 0 -or $sample.private_bytes -le 0 -or $sample.working_set_bytes -le 0) {
                    throw "Invalid readings at $key in $work"
                }
                if ($phase -eq 'full') {
                    if ($cycle -le $run.Cycle) { throw "No progress at $key in $work" }
                    $run.Cycle = $cycle
                } elseif ($cycle -ne $run.Cycle) { throw "Mismatched cycle at $key in $work" }
                if ($phase -eq 'settled') {
                    if (-not $run.Handles) { $run.Handles = $sample.handles }
                    if ($run.Handles -ne $sample.handles) { throw "Handle drift at $key in $work" }
                    Write-Host "$rust $slot/$seconds s, cycle $cycle, private $($sample.private_bytes), heap $allocated, handles $($sample.handles)"
                }
                $run.LastMs = $elapsed
                $run.LastCpu = $sample.cpu_ms
                $run.Next++
            }
            if ($waiting) { [Threading.Thread]::Sleep(10) }
        } while ($waiting)

        foreach ($run in $runs) {
            $work = $run.Work
            $n = $run.Cycle
            if (-not $run.Parent.WaitForExit(10000)) { throw "Timeout in $work" }
            $run.Parent.WaitForExit()
            $log = Get-Content -LiteralPath "$work/test.log" -Raw
            if ($run.Parent.ExitCode -ne 0 -or (Get-Item -LiteralPath "$work/error.log").Length -or
                $log -notmatch 'test result: ok\. 1 passed; 0 failed; 0 ignored;' -or
                -not $log.Contains("(116, $n)") -or -not $log.Contains("(117, $($run.Handles))") -or
                -not $log.Contains("(120, $(32 * $n))") -or -not $log.Contains("(118, $(9 * $n + 1))") -or
                -not $log.Contains("(119, $($run.Handles))")) { throw "Incomplete recovery in $work" }
            Write-Host "PASS $($run.Rust) $seconds s, $n cycles"
        }
    }
    finally {
        foreach ($run in $runs) {
            if (-not $run.Parent.HasExited) { $run.Parent.Kill($true) }
            if ($run.Client) { $run.Client.Dispose() }
            $run.Parent.Dispose()
        }
    }
}

Measure-Endurance 6 2
if (-not $SmokeOnly) { Measure-Endurance 3600 30 }

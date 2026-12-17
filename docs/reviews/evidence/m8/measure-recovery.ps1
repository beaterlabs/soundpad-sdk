# Reproduce the offline memory checkpoints for this revision in a disposable archive.
# Run from the repository root in a dedicated PowerShell 7 process on Windows.
[CmdletBinding(DefaultParameterSetName='Rust')]
param(
    [ValidateSet(100, 1000, 10000)][int]$Cycles = 100,
    [Parameter(ParameterSetName='Rust')][switch]$Allocations,
    [Parameter(ParameterSetName='Windows')][switch]$NativeHeap
)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if (-not $IsWindows) { throw 'Windows required' }
$env:CARGO_NET_OFFLINE = 'true'
$env:RUSTFLAGS = '-D warnings'
$env:SOUNDPAD_M7_TRACE = '1'
$revision = '9a6d59d3f7ffb96b9b85a8f9ffb1a32242475af4'
$orders = 'AB','BA','BA','AB'
$sampleBudgetSeconds = 30
if ($Cycles -eq 10000) {
    # One continuous process per load and compiler. Keep the native watchdog intact.
    $revision = '66305e1a27d316e1dc8b182e2019acf8079eae6b'
    $orders = @('AB')
    $sampleBudgetSeconds = 180
}
$root = (New-Item -ItemType Directory -Path "target/recovery-$([guid]::NewGuid().ToString('N'))").FullName
Write-Host "Evidence directory $root"
git archive --format=tar -o "$root/source.tar" $revision Cargo.toml Cargo.lock src README.md
tar.exe -xf "$root/source.tar" -C $root

# Park only the synthetic SDK child after the idle and handle assertions.
# The marker is published after close. The peer's existing five-second limit still applies.
$path = "$root/src/transport/windows/tests/m8/resource_ownership/recovery.rs"
$source = [IO.File]::ReadAllText($path)
$anchor = '        // Only this distinct getter may open the replacement generation.'
if ($source.Split($anchor, [StringSplitOptions]::None).Count -ne 2) { throw 'Unexpected source' }
$checkpoints = 1,10,25,50,75,100
for ($cycle = 250; $cycle -le $Cycles; $cycle += 250) {
    $checkpoints += $cycle
}
$countAnchor = 'const CYCLES: usize = 100;'
if ($source.Split($countAnchor, [StringSplitOptions]::None).Count -ne 2) { throw 'Unexpected cycle count source' }
$source = $source.Replace($countAnchor, "const CYCLES: usize = $Cycles;")
$pause = @'
        if matches!(cycle, CHECKPOINTS) {
            std::fs::write("pending", std::process::id().to_string()).unwrap();
            std::fs::rename("pending", format!("ready-{cycle}")).unwrap();
            let until = Instant::now() + Duration::from_secs(3);
            let ack = format!("continue-{cycle}");
            while !std::path::Path::new(&ack).try_exists().unwrap() {
                assert!(Instant::now() < until);
                std::thread::sleep(Duration::from_millis(2));
            }
        }
'@
$pause = $pause.Replace('CHECKPOINTS', ($checkpoints -join ' | '))
if ($Allocations) {
    . "$PSScriptRoot/allocation-probe.ps1"
    Initialize-AllocationProbe $root
    $source = Add-AllocationReadings $source
}
if ($NativeHeap) {
    # Use the ordinary Rust allocator. Sample in the child before publishing each marker.
    $checkpoint = @'
fn heap_checkpoint(cycle: impl std::fmt::Display) {
    let [allocated, committed, reserved] = native_heap::snapshot().unwrap();
    let pid = std::process::id();
    std::fs::write("pending", format!("{pid},{allocated},{committed},{reserved}")).unwrap();
    std::fs::rename("pending", format!("ready-{cycle}")).unwrap();
    let until = Instant::now() + Duration::from_secs(3);
    let ack = format!("continue-{cycle}");
    while !std::path::Path::new(&ack).try_exists().unwrap() {
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(2));
    }
}
'@
    $begin = '        tokio::runtime::Builder::new_current_thread()'
    $finish = '        return;'
    $list = '    let list = client'
    $shutdown = '    client.shutdown().await.unwrap();'
    foreach ($key in $begin,$finish,$list,$shutdown) {
        if ($source.Split($key, [StringSplitOptions]::None).Count -ne 2) { throw 'Unexpected runtime anchor' }
    }
    $source = $source.Replace($begin, @'
        heap_checkpoint("before");
        heap_checkpoint("warm");
        tokio::runtime::Builder::new_current_thread()
'@)
    $source = $source.Replace($list, @'
    heap_checkpoint("connected");
    let list = client
'@)
    $source = $source.Replace($shutdown, @'
    heap_checkpoint("list");
    drop(list);
    heap_checkpoint("released");
    client.shutdown().await.unwrap();
'@)
    $source = $source.Replace($finish, @'
        heap_checkpoint("shutdown");
        std::thread::sleep(Duration::from_secs(1));
        heap_checkpoint("idle");
        return;
'@)
    $source += "`n$checkpoint`n"
    $pause = "        if matches!(cycle, $($checkpoints -join ' | ')) { heap_checkpoint(cycle); }"
    $checkpoints = @('before','warm') + $checkpoints + @('connected','list','released','shutdown','idle')
}
[IO.File]::WriteAllText($path, $source.Replace($anchor, $pause + [Environment]::NewLine + $anchor))
$harness = @{}
foreach ($rust in '1.100.1', '1.88.0') {
    $env:CARGO_TARGET_DIR = "$root/build-$rust"
    if ($Allocations) { Build-AllocationCounter $root $rust }
    if ($NativeHeap) {
        $lib = "$root/libnative_heap-$rust.rlib"
        rustc "+$rust" --crate-name native_heap --crate-type rlib --edition 2024 -O -D warnings "$PSScriptRoot/native-heap.rs" -o $lib
        rustc "+$rust" --edition 2024 -O -D warnings --extern "native_heap=$lib" "$PSScriptRoot/heap-control.rs" -o "$root/control-$rust.exe"
        & "$root/control-$rust.exe" > "$root/control-$rust.csv"
        $env:CARGO_ENCODED_RUSTFLAGS = @('-D','warnings','--extern',"native_heap=$lib") -join [char]31
    }
    $json = cargo "+$rust" test --manifest-path "$root/Cargo.toml" --locked --offline --release --lib --no-run --message-format=json
    $executables = @($json | ForEach-Object { $_ | ConvertFrom-Json } | Where-Object {
        $_.reason -eq 'compiler-artifact' -and $_.target.name -eq 'soundpad_sdk' -and
        $_.profile.test -and $_.executable
    })
    if ($executables.Count -ne 1) { throw 'Expected one optimized harness' }
    $harness[$rust] = [IO.Path]::GetFullPath($executables[0].executable)
    Write-Host "$rust $((Get-FileHash -LiteralPath $harness[$rust]).Hash)"
}

function Measure-SettledMemory([string]$rust, [int]$round, [string]$load) {
    $case = if ($load -eq 'full') { 'full_queue_drains_without_replay_after_interrupted_lists' }
            else { 'interrupted_lists_release_resources_before_reconnect' }
    $test = "transport::windows::tests::m8::resource_ownership::recovery::$case"
    $dir = (New-Item -ItemType Directory -Path "$root/$round-$rust-$load").FullName
    $parent = Start-Process -FilePath $harness[$rust] -WindowStyle Hidden -PassThru -WorkingDirectory $dir `
        -ArgumentList $test,'--exact','--nocapture','--test-threads=1' `
        -RedirectStandardOutput "$dir/test.log" -RedirectStandardError "$dir/error.log"
    try {
        $timer = [Diagnostics.Stopwatch]::StartNew()
        $childId = $null
        foreach ($cycle in $checkpoints) {
            $ready = "$dir/ready-$cycle"
            while (-not [IO.File]::Exists($ready)) {
                if ($parent.WaitForExit(2) -or $timer.Elapsed.TotalSeconds -gt $sampleBudgetSeconds) {
                    throw "Missing checkpoint $cycle in $dir"
                }
            }
            $fields = [IO.File]::ReadAllText($ready).Split(',')
            $id = [int]$fields[0]
            if ($childId -and $childId -ne $id) { throw 'Child changed' }
            $childId = $id
            $client = Get-Process -Id $id
            try {
                if ($client.Path -ne $harness[$rust] -or $id -eq $parent.Id) { throw 'Wrong client' }
                $sample = [ordered]@{
                    rust = $rust
                    round = $round
                    load = $load
                    cycle = $cycle
                    private_bytes = $client.PrivateMemorySize64
                    working_set_bytes = $client.WorkingSet64
                }
                if ($NativeHeap) {
                    if ($fields.Count -ne 4 -or [long]$fields[1] -le 0 -or
                        [long]$fields[2] -le 0 -or [long]$fields[3] -le 0) { throw 'Invalid heap sample' }
                    $sample.heap_allocated = [long]$fields[1]
                    $sample.heap_committed = [long]$fields[2]
                    $sample.heap_reserved = [long]$fields[3]
                    $sample.threads = $client.Threads.Count
                    $sample.phase = if ($cycle -is [int]) { 'settled' } else { $cycle }
                    if ($sample.phase -ne 'settled') { $sample.cycle = $null }
                }
                [pscustomobject]$sample
            }
            finally { $client.Dispose() }
            [IO.File]::WriteAllText("$dir/continue-$cycle", '')
            if ($Cycles -eq 10000 -and $cycle -is [int] -and $cycle % 1000 -eq 0) {
                Write-Host "$rust $load cycle $cycle/$Cycles, private bytes $($sample.private_bytes)"
            }
        }
        if (-not $parent.WaitForExit(10000)) { throw "Timeout in $dir" }
        $parent.WaitForExit()
        $log = Get-Content "$dir/test.log" -Raw
        if ($parent.ExitCode -ne 0 -or (Get-Item "$dir/error.log").Length -or
            $log -notmatch 'test result: ok\. 1 passed; 0 failed; 0 ignored;' -or
            -not $log.Contains("(116, $Cycles)") -or -not $log.Contains("(118, $(9 * $Cycles + 1))") -or
            ($load -eq 'full' -and -not $log.Contains("(120, $(32 * $Cycles))"))) {
            throw "Incomplete recovery in $dir"
        }
    }
    finally { $parent.Dispose() }
}

$round = 0
$rows = foreach ($order in $orders) {
    $round++
    foreach ($label in $order.ToCharArray()) {
        $rust = if ($label -eq 'A') { '1.100.1' } else { '1.88.0' }
        Measure-SettledMemory $rust $round empty
        Measure-SettledMemory $rust $round full
    }
}
$outputFile = if ($NativeHeap) { 'heap-checkpoints.csv' } else { 'recovery-memory.csv' }
$rows | Export-Csv -LiteralPath "$root/$outputFile" -UseQuotes AsNeeded
if ($Allocations) {
    Export-AllocationReadings $root $rows $Cycles
    Test-AllocationCounter $root
}

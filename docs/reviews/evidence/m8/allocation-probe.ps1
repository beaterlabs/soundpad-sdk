# Sourced by measure-recovery.ps1 only for the optional offline allocation study.
# The existing external counter is linked into a scratch build, never the SDK checkout.
function Initialize-AllocationProbe([string]$Root) {
    $homeDir = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$HOME/.cargo" }
    $hash = '7B2EF219BA8A21841C133512F3A540F8279A2458304E9BBED7DA81D6091ECD82'
    $file = Get-ChildItem "$homeDir/registry/src/*/crossbeam-channel-0.5.17/tests/golang.rs" -File |
        Where-Object { (Get-FileHash -LiteralPath $_.FullName).Hash -eq $hash } | Select-Object -First 1
    if (-not $file) { throw 'Missing pinned local crossbeam-channel 0.5.17 test source. No download attempted.' }
    $upstream = [IO.File]::ReadAllText($file.FullName)
    $counter = [regex]::Match($upstream, '(?s)struct Counter;.*?static A: Counter = Counter;')
    if (-not $counter.Success) { throw 'Missing external counter' }
    # Keep the upstream implementation intact. Its default realloc copies via alloc/dealloc.
    $imports = 'use std::alloc::{GlobalAlloc, Layout, System}; use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};'
    $reader = 'pub fn live() -> usize { ALLOCATED.load(SeqCst) }'
    [IO.File]::WriteAllLines("$Root/meter.rs", @($imports, $counter.Value, $reader))
}

function Build-AllocationCounter([string]$Root, [string]$Rust) {
    $lib = "$Root/libmeter-$Rust.rlib"
    rustc "+$Rust" --edition 2021 --crate-name meter --crate-type rlib -O -D warnings "$Root/meter.rs" -o $lib
    $env:CARGO_ENCODED_RUSTFLAGS = @('-D', 'warnings', '--extern', "meter=$lib") -join [char]31
}

function Add-AllocationReadings([string]$Source) {
    # Allocate and touch storage before the first snapshot. Write only after runtime drop.
    $setup = @'
        let mut readings = vec![[0usize; 3]; CYCLES];
        std::hint::black_box(&mut readings);
        let start = meter::live();
        let probe = vec![0u8; 262144];
        std::hint::black_box(&probe);
        assert_eq!(meter::live(), start + 262144);
        drop(probe);
        assert_eq!(meter::live(), start);
'@
    $finish = @'
        let end = meter::live();
        use std::io::Write;
        let mut out = std::io::BufWriter::new(std::fs::File::create_new("live.csv").unwrap());
        writeln!(out, "cycle,paused,full,settled,start,end").unwrap();
        for (idx, [paused, full, settled]) in readings.into_iter().enumerate() {
            writeln!(out, "{},{paused},{full},{settled},{start},{end}", idx + 1).unwrap();
        }
        out.flush().unwrap();
'@
    $changes = [ordered]@{
        '        tokio::runtime::Builder::new_current_thread()' = "$setup`n        tokio::runtime::Builder::new_current_thread()"
        '                load,' = "                load,`n                &mut readings,"
        '        return;' = "$finish`n        return;"
        'control: String, load: Load)' = 'control: String, load: Load, readings: &mut [[usize; 3]])'
        '    resume: &mpsc::SyncSender<()>,' = "    resume: &mpsc::SyncSender<()>,`n    row: &mut [usize; 3],"
        'interrupt_with_full_queue(&client, &paused, &resume)' = 'interrupt_with_full_queue(&client, &paused, &resume, &mut readings[cycle - 1])'
        '    paused.notified().await;' = "    paused.notified().await;`n    row[0] = meter::live();"
        '    resume.try_send(()).unwrap();' = "    row[1] = meter::live();`n    resume.try_send(()).unwrap();"
        '        event(117, u64::from(settled));' = "        event(117, u64::from(settled));`n        readings[cycle - 1][2] = meter::live();"
    }
    foreach ($anchor in $changes.Keys) {
        if ($Source.Split($anchor, [StringSplitOptions]::None).Count -ne 2) { throw "Unexpected anchor $anchor" }
        $Source = $Source.Replace($anchor, $changes[$anchor])
    }
    return $Source
}

function Export-AllocationReadings([string]$Root, $Rows, [int]$Cycles) {
    $ranges = [Collections.Generic.List[object]]::new()
    $samples = foreach ($group in ($Rows | Group-Object rust,round,load)) {
        $session = $group.Group[0]
        $prefix = "$($session.round)-$($session.rust)-$($session.load)"
        $live = @(Import-Csv -LiteralPath "$Root/$prefix/live.csv")
        if ($live.Count -ne $Cycles) { throw "Incomplete measurements in $prefix" }
        $isFull = $session.load -eq 'full'
        $range = $null
        for ($i = 0; $i -lt $Cycles; $i++) {
            $row = $live[$i]
            if ([int]$row.cycle -ne ($i + 1) -or [long]$row.settled -le 0 -or
                [long]$row.start -le 0 -or [long]$row.end -le 0 -or
                $row.start -ne $live[0].start -or $row.end -ne $live[0].end -or
                ($isFull -and ([long]$row.paused -le 0 -or [long]$row.full -le [long]$row.paused)) -or
                (-not $isFull -and ($row.paused -ne '0' -or $row.full -ne '0'))) {
                throw "Invalid measurement in $prefix at index $i"
            }
            # Preserve every transition, including single-cycle excursions.
            if (!$range -or $row.paused -ne $range.paused_bytes -or
                $row.full -ne $range.full_bytes -or $row.settled -ne $range.settled_bytes) {
                $range = [pscustomobject]@{
                    rust = $session.rust
                    round = $session.round
                    load = $session.load
                    first_cycle = $row.cycle
                    last_cycle = $row.cycle
                    paused_bytes = $row.paused
                    full_bytes = $row.full
                    settled_bytes = $row.settled
                }
                $ranges.Add($range)
            }
            $range.last_cycle = $row.cycle
        }
        foreach ($sample in $group.Group) {
            $row = $live[$sample.cycle - 1]
            [pscustomobject]@{
                rust = $sample.rust
                round = $sample.round
                load = $sample.load
                cycle = $sample.cycle
                private_bytes = $sample.private_bytes
                working_set_bytes = $sample.working_set_bytes
                paused_bytes = if ($isFull) { $row.paused }
                full_bytes = if ($isFull) { $row.full }
                settled_bytes = $row.settled
                before_runtime_bytes = $row.start
                after_runtime_bytes = $row.end
            }
        }
    }
    if ($samples.Count -ne $Rows.Count) { throw 'Incomplete join' }
    $samples | Export-Csv -LiteralPath "$Root/allocation-checkpoints.csv" -UseQuotes AsNeeded
    $ranges | Export-Csv -LiteralPath "$Root/allocation-summary.csv" -UseQuotes AsNeeded
}

function Test-AllocationCounter([string]$Root) {
    # Same local Tokio artifacts, libtest and meter. No SDK, fake server or client.
    $control = @'
#[test]
fn meter_controls() {
    let start = meter::live();
    let empty = || tokio::runtime::Builder::new_current_thread()
        .enable_all().build().unwrap().block_on(async {});
    empty();
    let first = meter::live();
    for _ in 1..1000 {
        empty();
    }
    let last = meter::live();

    // Positive control. Keep 256 requested bytes per cycle until the final drop.
    let mut held = Vec::with_capacity(1000);
    let base = meter::live();
    for cycle in 1..=1000 {
        held.push(std::hint::black_box(vec![0u8; 256]));
        assert_eq!(meter::live(), base + cycle * 256);
    }
    drop(held);
    assert_eq!(meter::live(), last);
    println!("empty_runtime start={start} first={first} last={last}");
}
'@
    [IO.File]::WriteAllText("$Root/control.rs", $control)
    $rows = foreach ($rust in '1.100.1','1.88.0') {
        $libs = Get-ChildItem -Path "$Root/build-$rust/release" -Filter '*.rlib' -Recurse -File
        $tokio = @($libs | Where-Object Name -Like 'libtokio-*.rlib')
        $pin = @($libs | Where-Object Name -Like 'libpin_project_lite-*.rlib')
        if ($tokio.Count -ne 1 -or $pin.Count -ne 1) { throw 'Ambiguous runtime artifacts' }
        $exe = "$Root/control-$rust.exe"
        rustc "+$rust" --edition 2024 --test -O -D warnings "$Root/control.rs" -o $exe `
            --extern "meter=$Root/libmeter-$rust.rlib" --extern "tokio=$($tokio[0].FullName)" `
            -L "dependency=$($pin[0].DirectoryName)"
        foreach ($round in 1..4) {
            $log = (& $exe --exact meter_controls --nocapture --test-threads=1) -join [Environment]::NewLine
            if ($log -notmatch 'test result: ok\. 1 passed; 0 failed; 0 ignored;' -or
                $log -notmatch 'empty_runtime start=(\d+) first=(\d+) last=(\d+)') {
                throw "Missing control on $rust"
            }
            [pscustomobject]@{
                rust = $rust
                round = $round
                before_bytes = $Matches[1]
                after_one_bytes = $Matches[2]
                after_1000_bytes = $Matches[3]
            }
        }
    }
    $rows | Export-Csv -LiteralPath "$Root/allocation-controls.csv" -UseQuotes AsNeeded
}

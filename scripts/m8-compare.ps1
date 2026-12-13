# Windows synthetic evidence only. Run in a dedicated pwsh process from repo root.
$ErrorActionPreference = 'Stop'
$env:RUSTFLAGS = '-D warnings'
$env:RUSTDOCFLAGS = '-D warnings'
$executables = @{}
foreach ($label in 'M6','M7') {
    # Preserve historical plan labels, substituting main and candidate.
    $base = $label -eq 'M6'
    $manifest = if ($base) {'target/m8-perf-096dbd7/Cargo.toml'} else {'Cargo.toml'}
    $dir = if ($base) {'target/m8-perf-096dbd7/target'} else {'target/m7-verified-1.100.1'}
    $env:CARGO_TARGET_DIR = (Resolve-Path -LiteralPath $dir).Path
    $json = cargo +1.100.1 test --manifest-path $manifest --locked --offline --release --lib --no-run --message-format=json
    if ($LASTEXITCODE) { throw 'build' }
    $exe = @($json | ForEach-Object { $_ | ConvertFrom-Json } | Where-Object {
        $_.reason -eq 'compiler-artifact' -and $_.target.name -eq 'soundpad_sdk' -and $_.executable -and $_.profile.test
    })
    if ($exe.Count -ne 1) { throw 'missing or ambiguous harness' }
    $executables[$label] = $exe[0].executable
    Write-Output "$label $((Get-FileHash -LiteralPath $exe[0].executable).Hash)"
}
$plan = Import-Csv -LiteralPath docs/reviews/evidence/m7/benchmarks/m73-execution-plan.csv
if ($plan.Count -ne 64) { throw 'plan length' }
if (Get-Process -Name cargo,rustc -ErrorAction SilentlyContinue) { throw 'other build active' }
$here = (Get-Process -Id $PID)
$here.ProcessorAffinity = 15
$root = Join-Path (Resolve-Path target).Path ('m8-comparison-' + [Guid]::NewGuid().ToString('N'))
[void](New-Item -ItemType Directory -Path $root)
Write-Output "Output $root"
$i = 0
foreach ($row in $plan) {
    $i++
    Start-Sleep -Milliseconds 250
    $log = Join-Path $root "$i.log"
    $exe = $executables[$row.binary]
    $child = Start-Process -FilePath $exe -WindowStyle Hidden -PassThru -RedirectStandardOutput $log -RedirectStandardError "$log.err" -ArgumentList '--ignored','--exact','test_support::benchmark::m7_bench_samples','--nocapture'
    $affinity = $child.ProcessorAffinity
    if (!$child.WaitForExit(180000)) {
        $child.Kill()
        if (!$child.WaitForExit(5000)) { throw "unconfirmed child exit $i" }
        throw "timeout $i"
    }
    $child.WaitForExit()
    $lines = Get-Content -LiteralPath $log
    if ($child.ExitCode -or $affinity -ne 15 -or !($lines -match '^test result: ok\. 1 passed;') -or
        !($lines -match '^native_fake_process_handles baseline=(\d+) connected=\d+ settled=\1$')) {throw "child $i"}
    $samples = @($lines | Where-Object { $_ -match ' p95_ns=' })
    if ($samples.Count -ne 25) { throw "incomplete samples $i" }
    foreach ($name in 'parse_scalar','parse_structured','parse_cap_adjacent','queue_admission_batch_to_responder','native_fake_round_trip') {
        $values = foreach ($run in 1..5) {
            $match = @($samples -match "^$name run=$run ")
            if ($match.Count -ne 1 -or $match[0] -notmatch ' p95_ns=(\d+) ') { throw "sample $i" }
            [long]$Matches[1]
        }
        [pscustomobject]@{
            invocation=$i
            case=$name
            sample1=$values[0]
            sample2=$values[1]
            sample3=$values[2]
            sample4=$values[3]
            sample5=$values[4]
            median_ns=($values | Sort-Object)[2]
        } | Export-Csv -Append -LiteralPath "$root/p95.csv"
    }
    if ($i % 8 -eq 0) { Write-Output "$i invocations passed" }
}

param(
    [ValidateSet('1.100.1', '1.88.0')]
    [string]$Toolchain = '1.100.1'
)

$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '..')
$previous = [Environment]::GetEnvironmentVariable('SOUNDPAD_M7_BENCH_HARNESS')
try {
    $json = & cargo "+$Toolchain" test --locked --release --lib --no-run --message-format=json
    if ($LASTEXITCODE) { throw 'Optimized harness failed to build' }
    $harness = @($json | ForEach-Object { $_ | ConvertFrom-Json } | Where-Object {
        $_.reason -eq 'compiler-artifact' -and $_.target.name -eq 'soundpad_sdk' -and
        $_.profile.test -and $_.executable
    })
    if ($harness.Count -ne 1) { throw 'Could not identify one private benchmark harness' }
    $env:SOUNDPAD_M7_BENCH_HARNESS = $harness[0].executable
    $samples = & cargo "+$Toolchain" bench --locked --bench sdk
    if ($LASTEXITCODE) { throw 'Benchmark driver failed' }
    $samples | Write-Output
    if (-not ($samples -match '^test result: ok\. 1 passed; 0 failed; 0 ignored;')) {
        throw 'Exact benchmark test did not complete'
    }
    $cases = @{
        parse_scalar = 1000
        parse_structured = 1000
        parse_cap_adjacent = 50
        queue_admission_batch_to_responder = 1000
    }
    if ($IsWindows) { $cases.native_fake_round_trip = 1000 }
    foreach ($case in $cases.GetEnumerator()) {
        for ($run = 1; $run -le 5; $run++) {
            if (@($samples -match "^$($case.Key) run=$run bytes=\d+ n=$($case.Value) p50_ns=").Count -ne 1) {
                throw "Missing or duplicate samples for $($case.Key), run $run"
            }
        }
    }
}
finally {
    [Environment]::SetEnvironmentVariable('SOUNDPAD_M7_BENCH_HARNESS', $previous)
    Pop-Location
}

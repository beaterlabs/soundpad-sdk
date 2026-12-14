param(
    [ValidateSet('1.100.1', '1.88.0')]
    [string]$Toolchain = '1.100.1'
)

$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '..')
$previous = [Environment]::GetEnvironmentVariable('SOUNDPAD_M7_TRACE')
try {
    $json = & cargo "+$Toolchain" test --locked --lib --no-run --message-format=json
    if ($LASTEXITCODE) { throw 'History harness failed to build' }
    $harness = @($json | ForEach-Object { $_ | ConvertFrom-Json } | Where-Object {
        $_.reason -eq 'compiler-artifact' -and $_.target.name -eq 'soundpad_sdk' -and
        $_.profile.test -and $_.executable
    })
    if ($harness.Count -ne 1) { throw 'Could not identify one history harness' }
    $exe = $harness[0].executable
    $cases = @(
        @{ Name = 'l48_worker_abort_during_lazy_reconnect'; Runs = 100; Expected = 1 },
        @{ Name = 'lifecycle'; Runs = 20; Expected = 59 },
        @{ Name = 't17_isolated_subprocess_handle_count'; Runs = 10; Expected = 1 }
    )
    foreach ($case in $cases) {
        $env:SOUNDPAD_M7_TRACE = '1'
        for ($attempt = 1; $attempt -le $case.Runs; $attempt++) {
            $arguments = @($case.Name)
            if ($case.Expected -eq 1) { $arguments += '--nocapture' }
            $captured = & $exe @arguments
            if ($LASTEXITCODE -ne 0 -or
                -not ($captured -match ("^test result: ok\. " + $case.Expected + ' passed;'))) {
                $captured | Write-Output
                throw "$Toolchain $($case.Name) stopped at run $attempt"
            }
            if ($case.Expected -eq 1) { $captured | Where-Object { $_ -like 'isolated synthetic test *' } }
        }
        Write-Output "$Toolchain $($case.Name) passed $($case.Runs) runs"
    }
}
finally {
    [Environment]::SetEnvironmentVariable('SOUNDPAD_M7_TRACE', $previous)
    Pop-Location
}

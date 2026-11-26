param(
    [Parameter(Mandatory = $true)]
    [string] $ScenarioPath,

    [string] $ServerUri = 'http://127.0.0.1:15702/',

    [string] $CaptureFileName
)

$ErrorActionPreference = 'Stop'
$script:RpcId = 0
$projectRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$resolvedScenarioPath = (Resolve-Path $ScenarioPath).Path
$scenario = Get-Content -LiteralPath $resolvedScenarioPath -Raw | ConvertFrom-Json

if ($scenario.schema_version -ne 1) {
    throw "Unsupported scenario schema_version: $($scenario.schema_version)"
}

$runSuffix = [Guid]::NewGuid().ToString('N').Substring(0, 8)
$scenario.scenario_id = "$($scenario.scenario_id)-$runSuffix"

function Invoke-GameRpc {
    param(
        [Parameter(Mandatory = $true)][string] $Method,
        [Parameter(Mandatory = $true)] $Params
    )

    $script:RpcId += 1
    $request = @{
        jsonrpc = '2.0'
        id = $script:RpcId
        method = $Method
        params = $Params
    } | ConvertTo-Json -Depth 32 -Compress

    $response = Invoke-RestMethod -Uri $ServerUri -Method Post `
        -ContentType 'application/json' -Body $request -TimeoutSec 10
    if ($null -ne $response.error) {
        throw "BRP request '$Method' failed: $($response.error | ConvertTo-Json -Compress)"
    }
    return $response.result
}

$submission = Invoke-GameRpc -Method 'game.run_scenario' -Params $scenario
if ($submission.status -ne 'queued') {
    throw "Scenario was rejected: $($submission.message)"
}

$requestIds = @($submission.steps | ForEach-Object { $_.request_id })
$deadline = [DateTime]::UtcNow.AddMinutes(3)
$completed = $false
while ([DateTime]::UtcNow -lt $deadline) {
    $status = Invoke-GameRpc -Method 'game.command_status' -Params @{
        schema_version = 1
        request_ids = $requestIds
    }
    $results = @($status.results)
    $rejected = @($results | Where-Object { $_.status -eq 'rejected' })
    if ($rejected.Count -gt 0) {
        $messages = $rejected | ForEach-Object { "$($_.request_id): $($_.message)" }
        throw "Scenario action rejected: $($messages -join '; ')"
    }
    $completedCount = @($results | Where-Object { $_.status -eq 'completed' }).Count
    if ($completedCount -eq $requestIds.Count) {
        $completed = $true
        break
    }
    Start-Sleep -Milliseconds 100
}
if (-not $completed) {
    throw 'Timed out waiting for scenario actions to complete.'
}

if ([string]::IsNullOrWhiteSpace($CaptureFileName)) {
    $CaptureFileName = "$($scenario.scenario_id).png"
}
$capture = Invoke-GameRpc -Method 'game.capture' -Params @{
    schema_version = 1
    file_name = $CaptureFileName
}
if ($capture.status -ne 'scheduled') {
    throw "Screenshot was rejected: $($capture.message)"
}

$capturePath = Join-Path $projectRoot $capture.path
$captureDeadline = [DateTime]::UtcNow.AddSeconds(20)
$lastLength = -1L
$stablePolls = 0
while ($stablePolls -lt 2 -and [DateTime]::UtcNow -lt $captureDeadline) {
    if (Test-Path -LiteralPath $capturePath) {
        $length = (Get-Item -LiteralPath $capturePath).Length
        if ($length -gt 0 -and $length -eq $lastLength) {
            $stablePolls += 1
        } else {
            $stablePolls = 0
            $lastLength = $length
        }
    }
    Start-Sleep -Milliseconds 100
}
if ($stablePolls -lt 2) {
    throw "Screenshot was scheduled, but the PNG did not finish writing: $capturePath"
}

Get-Item -LiteralPath $capturePath | Select-Object FullName, Length, LastWriteTime

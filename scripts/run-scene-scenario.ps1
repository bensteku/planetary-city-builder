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

$cameraTransitionDeadline = [DateTime]::UtcNow.AddSeconds(5)
do {
    $scene = Invoke-GameRpc -Method 'game.inspect' -Params @{ schema_version = 1 }
    if ($scene.navigation.mode -notin @('focusing', 'returning')) {
        break
    }
    Start-Sleep -Milliseconds 50
} while ([DateTime]::UtcNow -lt $cameraTransitionDeadline)
if ($scene.navigation.mode -in @('focusing', 'returning')) {
    throw "Camera remained in '$($scene.navigation.mode)' mode; skipping screenshot."
}

$camera = $scene.navigation.camera
$cameraTransform = $camera.world_transform
if ($null -eq $cameraTransform) {
    throw 'game.inspect returned no system-camera transform; skipping screenshot.'
}
$selectedBody = @($scene.bodies | Where-Object { $_.id -eq $scene.navigation.selected_body_id }) |
    Select-Object -First 1
if ($null -ne $selectedBody) {
    $bodyX = [double]$selectedBody.display_position[0]
    $bodyY = [double]$selectedBody.display_position[1]
    $bodyZ = [double]$selectedBody.display_position[2]
    $cameraX = [double]$cameraTransform.position[0]
    $cameraY = [double]$cameraTransform.position[1]
    $cameraZ = [double]$cameraTransform.position[2]
    $offsetX = $bodyX - $cameraX
    $offsetY = $bodyY - $cameraY
    $offsetZ = $bodyZ - $cameraZ
    $distance = [Math]::Sqrt($offsetX * $offsetX + $offsetY * $offsetY + $offsetZ * $offsetZ)
    $forwardDot = $offsetX * [double]$cameraTransform.forward[0] +
        $offsetY * [double]$cameraTransform.forward[1] +
        $offsetZ * [double]$cameraTransform.forward[2]
    $forwardCosine = if ($distance -gt 0.0) { $forwardDot / $distance } else { 1.0 }
    Write-Host ("Camera check: mode={0}, position=[{1:N3},{2:N3},{3:N3}], rotation_xyzw=[{4:N4},{5:N4},{6:N4},{7:N4}], target=[{8:N3},{9:N3},{10:N3}], selected={11}, body_position=[{12:N3},{13:N3},{14:N3}], distance={15:N3}, forward_cosine={16:N4}" -f `
        $scene.navigation.mode, `
        $cameraTransform.position[0], $cameraTransform.position[1], $cameraTransform.position[2], `
        $cameraTransform.rotation_xyzw[0], $cameraTransform.rotation_xyzw[1], `
        $cameraTransform.rotation_xyzw[2], $cameraTransform.rotation_xyzw[3], `
        $camera.target[0], $camera.target[1], $camera.target[2], `
        $selectedBody.id, $bodyX, $bodyY, $bodyZ, $distance, $forwardCosine)
    if ($forwardDot -le 0.0) {
        throw "Selected body $($selectedBody.id) is behind the camera forward direction; skipping screenshot."
    }
} else {
    Write-Host ("Camera check: mode={0}, position=[{1:N3},{2:N3},{3:N3}], rotation_xyzw=[{4:N4},{5:N4},{6:N4},{7:N4}], target=[{8:N3},{9:N3},{10:N3}], no selected body." -f `
        $scene.navigation.mode, `
        $cameraTransform.position[0], $cameraTransform.position[1], $cameraTransform.position[2], `
        $cameraTransform.rotation_xyzw[0], $cameraTransform.rotation_xyzw[1], `
        $cameraTransform.rotation_xyzw[2], $cameraTransform.rotation_xyzw[3], `
        $camera.target[0], $camera.target[1], $camera.target[2])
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

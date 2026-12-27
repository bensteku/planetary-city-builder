param(
    [Parameter(Mandatory = $true)]
    [string] $ScenarioPath,

    [string] $ServerUri = 'http://127.0.0.1:15702/'
)

$ErrorActionPreference = 'Stop'
$script:RpcId = 0
$schemaVersion = 5
$scenario = Get-Content -LiteralPath (Resolve-Path $ScenarioPath).Path -Raw | ConvertFrom-Json

if ($scenario.schema_version -ne $schemaVersion) {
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
    } | ConvertTo-Json -Depth 40 -Compress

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
while ([DateTime]::UtcNow -lt $deadline) {
    $status = Invoke-GameRpc -Method 'game.command_status' -Params @{
        schema_version = $schemaVersion
        request_ids = $requestIds
    }
    $results = @($status.results)
    $rejected = @($results | Where-Object { $_.status -eq 'rejected' })
    if ($rejected.Count -gt 0) {
        $messages = $rejected | ForEach-Object { "$($_.request_id): $($_.message)" }
        throw "Scenario action rejected: $($messages -join '; ')"
    }
    if (@($results | Where-Object { $_.status -eq 'completed' }).Count -eq $requestIds.Count) {
        break
    }
    Start-Sleep -Milliseconds 100
}
if ([DateTime]::UtcNow -ge $deadline) {
    throw 'Timed out waiting for scenario actions to complete.'
}

$cameraDeadline = [DateTime]::UtcNow.AddSeconds(10)
do {
    $scene = Invoke-GameRpc -Method 'game.inspect' -Params @{ schema_version = $schemaVersion }
    if ($scene.navigation.mode -notin @('focusing', 'returning')) {
        break
    }
    Start-Sleep -Milliseconds 50
} while ([DateTime]::UtcNow -lt $cameraDeadline)
if ($scene.navigation.mode -in @('focusing', 'returning')) {
    throw "Camera remained in '$($scene.navigation.mode)' mode."
}
if ($scene.scale.mode -ne 'physical') {
    throw "Scenario ended in scale mode '$($scene.scale.mode)', expected 'physical'."
}

$selectedBody = @($scene.bodies | Where-Object { $_.id -eq $scene.navigation.selected_body_id }) |
    Select-Object -First 1
if ($null -eq $selectedBody) {
    throw "Selected body '$($scene.navigation.selected_body_id)' is missing from game.inspect."
}
$fixtureStep = @(
    $scenario.steps | Where-Object { $_.action.type -eq 'regenerate_system' }
) | Select-Object -First 1
if ($null -eq $fixtureStep) {
    throw 'Scenario has no regenerate_system fixture step.'
}
$expectedKind = $fixtureStep.action.config.star_like_object_fixture.Replace('_', '-')
if ($selectedBody.kind -ne $expectedKind) {
    throw "Selected body kind '$($selectedBody.kind)' does not match fixture '$expectedKind'."
}

[pscustomobject]@{
    ScenarioId = $scenario.scenario_id
    ScaleMode = $scene.scale.mode
    NavigationMode = $scene.navigation.mode
    SelectedBody = $selectedBody.id
    Kind = $selectedBody.kind
    RadiusMeters = $selectedBody.radius_m
    LuminosityWatts = $selectedBody.luminosity_w
    CentralObjectPresentation = $selectedBody.central_object_presentation
    Appearance = $selectedBody.appearance
    StellarPointCue = $selectedBody.stellar_point_cue
}

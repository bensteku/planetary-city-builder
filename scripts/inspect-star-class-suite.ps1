param(
    [string] $ServerUri = 'http://127.0.0.1:15702/',
    [UInt64] $FirstSeed = 2026122700
)

$ErrorActionPreference = 'Stop'
$script:RpcId = 0
$runId = [Guid]::NewGuid().ToString('N').Substring(0, 8)
$groups = @(
    @{ Field = 'a_v'; Label = 'A V'; SpectralClass = 'A'; LuminosityClass = 'V' },
    @{ Field = 'f_v'; Label = 'F V'; SpectralClass = 'F'; LuminosityClass = 'V' },
    @{ Field = 'g_v'; Label = 'G V'; SpectralClass = 'G'; LuminosityClass = 'V' },
    @{ Field = 'k_v'; Label = 'K V'; SpectralClass = 'K'; LuminosityClass = 'V' },
    @{ Field = 'm_v'; Label = 'M V'; SpectralClass = 'M'; LuminosityClass = 'V' },
    @{ Field = 'a_iv'; Label = 'A IV'; SpectralClass = 'A'; LuminosityClass = 'IV' },
    @{ Field = 'f_iv'; Label = 'F IV'; SpectralClass = 'F'; LuminosityClass = 'IV' },
    @{ Field = 'g_iv'; Label = 'G IV'; SpectralClass = 'G'; LuminosityClass = 'IV' },
    @{ Field = 'k_iv'; Label = 'K IV'; SpectralClass = 'K'; LuminosityClass = 'IV' },
    @{ Field = 'm_iv'; Label = 'M IV'; SpectralClass = 'M'; LuminosityClass = 'IV' },
    @{ Field = 'k_iii'; Label = 'K III'; SpectralClass = 'K'; LuminosityClass = 'III' },
    @{ Field = 'm_iii'; Label = 'M III'; SpectralClass = 'M'; LuminosityClass = 'III' },
    @{ Field = 'o_v'; Label = 'O V'; SpectralClass = 'O'; LuminosityClass = 'V' },
    @{ Field = 'b_v'; Label = 'B V'; SpectralClass = 'B'; LuminosityClass = 'V' },
    @{ Field = 'o_iv'; Label = 'O IV'; SpectralClass = 'O'; LuminosityClass = 'IV' },
    @{ Field = 'b_iv'; Label = 'B IV'; SpectralClass = 'B'; LuminosityClass = 'IV' },
    @{ Field = 'a_iii'; Label = 'A III'; SpectralClass = 'A'; LuminosityClass = 'III' },
    @{ Field = 'f_iii'; Label = 'F III'; SpectralClass = 'F'; LuminosityClass = 'III' },
    @{ Field = 'g_iii'; Label = 'G III'; SpectralClass = 'G'; LuminosityClass = 'III' },
    @{ Field = 'o_i'; Label = 'O I'; SpectralClass = 'O'; LuminosityClass = 'I' },
    @{ Field = 'b_i'; Label = 'B I'; SpectralClass = 'B'; LuminosityClass = 'I' },
    @{ Field = 'a_i'; Label = 'A I'; SpectralClass = 'A'; LuminosityClass = 'I' },
    @{ Field = 'f_i'; Label = 'F I'; SpectralClass = 'F'; LuminosityClass = 'I' },
    @{ Field = 'g_i'; Label = 'G I'; SpectralClass = 'G'; LuminosityClass = 'I' },
    @{ Field = 'k_i'; Label = 'K I'; SpectralClass = 'K'; LuminosityClass = 'I' },
    @{ Field = 'm_i'; Label = 'M I'; SpectralClass = 'M'; LuminosityClass = 'I' },
    @{ Field = 'o_ii'; Label = 'O II'; SpectralClass = 'O'; LuminosityClass = 'II' },
    @{ Field = 'b_ii'; Label = 'B II'; SpectralClass = 'B'; LuminosityClass = 'II' },
    @{ Field = 'a_ii'; Label = 'A II'; SpectralClass = 'A'; LuminosityClass = 'II' },
    @{ Field = 'f_ii'; Label = 'F II'; SpectralClass = 'F'; LuminosityClass = 'II' },
    @{ Field = 'g_ii'; Label = 'G II'; SpectralClass = 'G'; LuminosityClass = 'II' },
    @{ Field = 'k_ii'; Label = 'K II'; SpectralClass = 'K'; LuminosityClass = 'II' },
    @{ Field = 'm_ii'; Label = 'M II'; SpectralClass = 'M'; LuminosityClass = 'II' },
    @{ Field = 'o_iii'; Label = 'O III'; SpectralClass = 'O'; LuminosityClass = 'III' },
    @{ Field = 'b_iii'; Label = 'B III'; SpectralClass = 'B'; LuminosityClass = 'III' }
)
$weightFields = @(
    'a_v', 'f_v', 'g_v', 'k_v', 'm_v',
    'a_iv', 'f_iv', 'g_iv', 'k_iv', 'm_iv', 'k_iii', 'm_iii',
    'o_v', 'b_v', 'o_iv', 'b_iv', 'a_iii', 'f_iii', 'g_iii',
    'o_i', 'b_i', 'a_i', 'f_i', 'g_i', 'k_i', 'm_i',
    'o_ii', 'b_ii', 'a_ii', 'f_ii', 'g_ii', 'k_ii', 'm_ii',
    'o_iii', 'b_iii'
)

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

function Invoke-GameActionAndWait {
    param(
        [Parameter(Mandatory = $true)][string] $RequestId,
        [Parameter(Mandatory = $true)] $Action
    )

    $submission = Invoke-GameRpc -Method 'game.action' -Params @{
        schema_version = 4
        request_id = $RequestId
        action = $Action
    }
    if ($submission.status -ne 'queued') {
        throw "Action '$RequestId' was rejected: $($submission.message)"
    }

    $deadline = [DateTime]::UtcNow.AddMinutes(3)
    while ([DateTime]::UtcNow -lt $deadline) {
        $status = Invoke-GameRpc -Method 'game.command_status' -Params @{
            schema_version = 4
            request_id = $RequestId
        }
        if ($status.status -eq 'completed') {
            return $status
        }
        if ($status.status -eq 'rejected') {
            throw "Action '$RequestId' failed: $($status.message)"
        }
        Start-Sleep -Milliseconds 100
    }
    throw "Timed out waiting for action '$RequestId'."
}

function Wait-ForCameraTransition {
    $deadline = [DateTime]::UtcNow.AddSeconds(10)
    do {
        $scene = Invoke-GameRpc -Method 'game.inspect' -Params @{ schema_version = 4 }
        if ($scene.navigation.mode -notin @('focusing', 'returning')) {
            return $scene
        }
        Start-Sleep -Milliseconds 50
    } while ([DateTime]::UtcNow -lt $deadline)
    throw 'The camera did not finish its star-focus transition.'
}

$null = Invoke-GameRpc -Method 'game.inspect' -Params @{ schema_version = 4 }
Write-Host 'Star class review suite: each view is generated through game.action and focused on its star.'
Write-Host 'All 35 ordinary MK population groups are included; subtype selection is fixed by each seed.'
Write-Host 'No screenshots are taken. Press Enter after inspecting a view, or enter q to stop.'

for ($index = 0; $index -lt $groups.Count; $index += 1) {
    $group = $groups[$index]
    $weights = @{}
    foreach ($field in $weightFields) {
        $weights[$field] = 0.0
    }
    $weights[$group.Field] = 1.0
    $seed = $FirstSeed + [UInt64]$index
    $requestPrefix = "star-review-$runId-$index"
    $config = @{
        stellar_population = @{ weights = $weights }
        overrides = @{ star_count = @{ min = 1; max = 1 } }
    }

    Write-Host "Generating $($group.Label) with seed $seed..."
    $null = Invoke-GameActionAndWait -RequestId "$requestPrefix-generate" -Action @{
        type = 'regenerate_system'
        seed = $seed
        config = $config
    }
    $null = Invoke-GameActionAndWait -RequestId "$requestPrefix-pause" -Action @{
        type = 'pause_time'
    }
    $null = Invoke-GameActionAndWait -RequestId "$requestPrefix-time" -Action @{
        type = 'set_simulation_time'
        elapsed_seconds = 0.0
    }
    $null = Invoke-GameActionAndWait -RequestId "$requestPrefix-scale" -Action @{
        type = 'set_scale_mode'
        mode = 'presentation'
    }

    $scene = Invoke-GameRpc -Method 'game.inspect' -Params @{ schema_version = 4 }
    $star = @($scene.bodies | Where-Object { $_.kind -eq 'star' }) |
        Select-Object -First 1
    if ($null -eq $star) {
        throw "The generated $($group.Label) system contained no inspectable star."
    }
    $classification = $star.star_presentation.derived_mk_class
    if ($null -eq $classification -or
        $classification.spectral_class -ne $group.SpectralClass -or
        $classification.luminosity_class -ne $group.LuminosityClass) {
        throw "Expected $($group.Label), received '$($classification.label)'."
    }

    $null = Invoke-GameActionAndWait -RequestId "$requestPrefix-focus" -Action @{
        type = 'focus_body'
        body_id = $star.id
    }
    $scene = Wait-ForCameraTransition
    $starId = $star.id
    $star = @($scene.bodies | Where-Object { $_.id -eq $starId }) |
        Select-Object -First 1

    Write-Host ''
    Write-Host "[$($index + 1)/$($groups.Count)] $($classification.label)  seed=$seed"
    Write-Host ("mass={0:G6} kg  radius={1:G6} m  luminosity={2:G6} W  temperature={3:N0} K" -f `
        $star.mass_kg, $star.radius_m, $star.luminosity_w, `
        $star.star_presentation.effective_temperature_k)
    Write-Host ("display radius={0:N4}  population data v{1}  generator v{2}" -f `
        $star.display_radius, $scene.system.stellar_reference_data_version, `
        $scene.system.generator_version)
    Write-Host ("granulation scale={0:N3}  magnetic activity={1:N3}  event rate={2:N3}  color sRGB=[{3:N3},{4:N3},{5:N3}]" -f `
        $star.star_presentation.visual_profile.granulation_scale, `
        $star.star_presentation.visual_profile.magnetic_activity, `
        $star.star_presentation.visual_profile.event_rate, `
        $star.star_presentation.blackbody_color_srgb[0], `
        $star.star_presentation.blackbody_color_srgb[1], `
        $star.star_presentation.blackbody_color_srgb[2])

    $choice = Read-Host 'Inspect this star, then press Enter for the next type (q to stop)'
    if ($choice -eq 'q') {
        break
    }
}

Write-Host 'Star class review suite finished.'

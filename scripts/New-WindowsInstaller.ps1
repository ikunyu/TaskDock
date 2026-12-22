param(
    [Parameter(Mandatory)][string]$Payload,
    [Parameter(Mandatory)][string]$Output
)

$ErrorActionPreference = 'Stop'
$projectRoot = Split-Path -Parent $PSScriptRoot
$payloadPath = (Resolve-Path -LiteralPath $Payload).Path
$outputPath = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Output)
$buildDirectory = Split-Path -Parent $outputPath
New-Item -ItemType Directory -Path $buildDirectory -Force | Out-Null

$iconPath = (Join-Path $projectRoot 'src-tauri/icons/icon.ico').Replace('\', '/')
$resourceScript = Join-Path $buildDirectory 'bootstrap.rc'
$resourceFile = Join-Path $buildDirectory 'bootstrap.res'
Set-Content -LiteralPath $resourceScript -Value ('1 ICON "' + $iconPath + '"') -Encoding Unicode
& rc.exe /nologo "/fo$resourceFile" $resourceScript
if ($LASTEXITCODE -ne 0) { throw 'Could not embed installer icon' }

$previousPayload = $env:TASKDOCK_NSIS_PAYLOAD
try {
    $env:TASKDOCK_NSIS_PAYLOAD = $payloadPath
    & rustc.exe --edition 2021 --target x86_64-pc-windows-msvc -C opt-level=s -C strip=symbols -C panic=abort "-C" "link-arg=$resourceFile" --crate-name taskdock_setup -o $outputPath (Join-Path $projectRoot 'src-tauri/installer/bootstrap.rs')
    if ($LASTEXITCODE -ne 0) { throw 'Could not build the TaskDock installer executable' }
} finally {
    $env:TASKDOCK_NSIS_PAYLOAD = $previousPayload
}

# Dot-source this file to enable project-local tools in the current shell only.
$taskDockRoot = Split-Path -Parent $PSScriptRoot
$taskDockTools = Join-Path $taskDockRoot '.tools'
if (Test-Path -LiteralPath (Join-Path $taskDockTools 'cargo\bin\cargo.exe')) {
  $env:CARGO_HOME = Join-Path $taskDockTools 'cargo'
  $env:RUSTUP_HOME = Join-Path $taskDockTools 'rustup'
  $env:PATH = "$(Join-Path $taskDockTools 'cargo\bin');$env:PATH"
}
$taskDockVsDev = Join-Path $taskDockTools 'vs\Common7\Tools\Launch-VsDevShell.ps1'
# The copied VS layout only works when the Visual Studio installer is present;
# without vswhere it throws instead of degrading, so treat it as best-effort and
# let Initialize-BuildEnvironment fall back to the staged compiler.
$taskDockVswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
if ((Test-Path -LiteralPath $taskDockVsDev) -and (Test-Path -LiteralPath $taskDockVswhere)) {
  try {
    & $taskDockVsDev -Arch amd64 -HostArch amd64 -SkipAutomaticLocation | Out-Null
  } catch {
    Write-Warning "Visual Studio developer shell unavailable: $($_.Exception.Message)"
  }
}

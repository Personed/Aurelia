param(
    [Parameter(Mandatory)][string]$Executable,
    [Parameter(Mandatory)][string]$OutputDirectory
)

$ErrorActionPreference = "Stop"
$gui = (Resolve-Path $Executable).Path
$output = (New-Item -ItemType Directory -Force -Path $OutputDirectory).FullName
$isolated = (New-Item -ItemType Directory -Path (Join-Path $env:RUNNER_TEMP ("aurelia-" + [guid]::NewGuid()))).FullName
$env:AURELIA_CONFIG_DIR = Join-Path $isolated "config"

# Use the packaged executable from an unrelated working directory.
$process = Start-Process -FilePath $gui -ArgumentList @("--check-render", ('"{0}"' -f $output)) -WorkingDirectory $isolated -PassThru
try {
    if (!$process.WaitForExit(50000)) {
        throw "Aurelia did not complete its WebView2 render check."
    }
    $report = Join-Path $output "render.json"
    $errorReport = Join-Path $output "render-error.txt"
    if (Test-Path $report) { Get-Content $report }
    if (Test-Path $errorReport) { Get-Content $errorReport }
    if ($process.ExitCode -ne 0) {
        throw "Aurelia render check failed with exit code $($process.ExitCode)."
    }
    if (!(Test-Path $report) -or !(Test-Path (Join-Path $output "gui-smoke.png"))) {
        throw "Aurelia did not write the render report and screenshot."
    }
} finally {
    if (!$process.HasExited) { Stop-Process -Id $process.Id -Force }
}

[CmdletBinding()]
param()

$ErrorActionPreference = "Stop"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
[Net.ServicePointManager]::Expect100Continue = $false
$ProgressPreference = "SilentlyContinue"
$installerDirectory = Join-Path $env:TEMP "FilePilotSetup"
New-Item -ItemType Directory -Force -Path $installerDirectory | Out-Null

function Update-SessionPath {
    $machinePath = [Environment]::GetEnvironmentVariable("Path", "Machine")
    $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
    $env:Path = "$machinePath;$userPath"
}

function Save-Installer {
    param([string]$Uri, [string]$Name)

    $target = Join-Path $installerDirectory $Name
    Write-Host "Downloading $Name"

    # curl.exe ships with Windows 10+ and survives flaky links far better than
    # Invoke-WebRequest, which aborts the whole transfer with "the underlying
    # connection was closed" whenever the proxy drops a long download.
    $curl = (Get-Command curl.exe -ErrorAction SilentlyContinue).Source
    if ($curl) {
        for ($attempt = 1; $attempt -le 4; $attempt++) {
            $arguments = @(
                "-L", "--fail", "--retry", "5", "--retry-delay", "3", "--retry-all-errors",
                "--connect-timeout", "30", "--max-time", "3600"
            )
            $partial = (Test-Path -LiteralPath $target) -and (Get-Item -LiteralPath $target).Length -gt 0
            if ($partial) { $arguments += @("--continue-at", "-") }
            $arguments += @("-o", $target, $Uri)

            & $curl @arguments
            $exitCode = $LASTEXITCODE

            if ($exitCode -eq 0 -and (Test-Path -LiteralPath $target) -and (Get-Item -LiteralPath $target).Length -gt 0) {
                return $target
            }

            # 33 = server refused the range because the local file is already complete.
            if ($exitCode -eq 33 -and $partial) {
                try {
                    $header = Invoke-WebRequest -UseBasicParsing -Uri $Uri -Method Head -TimeoutSec 60
                    if ((Get-Item -LiteralPath $target).Length -eq [int64]$header.Headers['Content-Length']) {
                        return $target
                    }
                } catch { }
                Remove-Item -LiteralPath $target -Force -ErrorAction SilentlyContinue
            }

            Write-Host "curl attempt $attempt for $Name failed (exit $exitCode)"
            Start-Sleep -Seconds (3 * $attempt)
        }
    }

    for ($attempt = 1; $attempt -le 3; $attempt++) {
        try {
            Invoke-WebRequest -UseBasicParsing -Uri $Uri -OutFile $target -TimeoutSec 3600
            if (Test-Path -LiteralPath $target -and (Get-Item -LiteralPath $target).Length -gt 0) {
                return $target
            }
        } catch {
            Write-Host "Invoke-WebRequest attempt $attempt for $Name failed: $($_.Exception.Message)"
            Start-Sleep -Seconds (3 * $attempt)
        }
    }

    throw "Failed to download $Name from $Uri"
}

function Assert-MicrosoftSignature {
    param([string]$Path)
    $signature = Get-AuthenticodeSignature -LiteralPath $Path
    if ($signature.Status -ne "Valid" -or $signature.SignerCertificate.Subject -notmatch "Microsoft") {
        throw "Microsoft signature validation failed for $Path"
    }
}

function Invoke-SetupProcess {
    param([string]$Path, [string[]]$Arguments, [switch]$Elevated)
    $options = @{ FilePath = $Path; ArgumentList = $Arguments; Wait = $true; PassThru = $true }
    if ($Elevated) { $options.Verb = "RunAs" }
    $process = Start-Process @options
    if ($process.ExitCode -notin 0, 3010) {
        throw "$Path exited with code $($process.ExitCode)"
    }
}

function Test-CppBuildTools {
    $vswhere = Join-Path ${env:ProgramFiles(x86)} "Microsoft Visual Studio\Installer\vswhere.exe"
    if (-not (Test-Path -LiteralPath $vswhere)) { return $false }
    $installation = & $vswhere -products * -latest -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    return [bool]$installation
}

function Test-VSCode {
    if (Get-Command code -ErrorAction SilentlyContinue) { return $true }
    $paths = @(
        (Join-Path $env:LOCALAPPDATA "Programs\Microsoft VS Code\Code.exe"),
        (Join-Path $env:ProgramFiles "Microsoft VS Code\Code.exe")
    )
    return $paths | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
}

function Test-WebView2 {
    $clientId = "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
    $paths = @(
        "HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\$clientId",
        "HKLM:\SOFTWARE\Microsoft\EdgeUpdate\Clients\$clientId",
        "HKCU:\SOFTWARE\Microsoft\EdgeUpdate\Clients\$clientId"
    )
    return [bool]($paths | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1)
}

Update-SessionPath

$rustup = Join-Path $env:USERPROFILE ".cargo\bin\rustup.exe"
if (-not (Test-Path -LiteralPath $rustup)) {
    $installer = Save-Installer "https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-msvc/rustup-init.exe" "rustup-init.exe"
    & $installer -y --default-toolchain stable --profile minimal
    if ($LASTEXITCODE -ne 0) { throw "Rustup installation failed with code $LASTEXITCODE" }
}
Update-SessionPath
& $rustup default stable
& $rustup component add rustfmt clippy

if (-not (Test-CppBuildTools)) {
    $installer = Save-Installer "https://aka.ms/vs/17/release/vs_BuildTools.exe" "vs_BuildTools.exe"
    Assert-MicrosoftSignature $installer
    Write-Host "Installing C++ Build Tools. Approve the UAC prompt and wait for completion."
    Invoke-SetupProcess $installer @("--passive", "--wait", "--norestart", "--add", "Microsoft.VisualStudio.Workload.VCTools", "--includeRecommended") -Elevated
}

if (-not (Test-VSCode)) {
    $installer = Save-Installer "https://code.visualstudio.com/sha/download?build=stable&os=win32-x64-user" "VSCodeUserSetup.exe"
    Assert-MicrosoftSignature $installer
    Invoke-SetupProcess $installer @("/VERYSILENT", "/NORESTART", "/MERGETASKS=!runcode")
}

if (-not (Test-WebView2)) {
    $installer = Save-Installer "https://go.microsoft.com/fwlink/p/?LinkId=2124703" "MicrosoftEdgeWebview2Setup.exe"
    Assert-MicrosoftSignature $installer
    Invoke-SetupProcess $installer @("/silent", "/install") -Elevated
}

Update-SessionPath
$cargo = Join-Path $env:USERPROFILE ".cargo\bin\cargo.exe"
& (Join-Path $env:USERPROFILE ".cargo\bin\rustc.exe") --version
& $cargo --version
node --version
npm.cmd --version
git --version
Write-Host "FilePilot prerequisites are installed. Restart VS Code or your terminal before development."


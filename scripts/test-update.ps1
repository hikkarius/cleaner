# Builds two versions, installs the older one and waits until it has replaced itself with the newer.
# Only for the GitHub runner (update-test.yml): it installs the program for the current account.
$ErrorActionPreference = "Stop"
$PSNativeCommandUseErrorActionPreference = $true
if (-not $env:GITHUB_ACTIONS) { throw "Only for the GitHub runner" }

$port = 8123
$work = Join-Path $env:RUNNER_TEMP "update-test"
New-Item -ItemType Directory -Force $work | Out-Null
$key = Join-Path $work "test.key"
npx tauri signer generate --ci -p "" -w $key | Out-Null
$env:TAURI_SIGNING_PRIVATE_KEY = Get-Content -Raw $key
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = ""

function Build([string]$version) {
    $config = Join-Path $work "$version.json"
    @{
        version = $version
        bundle  = @{ createUpdaterArtifacts = $true }
        plugins = @{ updater = @{
                pubkey                          = (Get-Content -Raw "$key.pub").Trim()
                endpoints                       = @("http://127.0.0.1:$port/latest.json")
                dangerousInsecureTransportProtocol = $true
            }
        }
    } | ConvertTo-Json -Depth 5 | Set-Content $config
    npm run tauri build -- --config $config | Out-Host
    $setup = Get-Item "target/release/bundle/nsis/*_${version}_*-setup.exe"
    Copy-Item $setup, "$setup.sig" $work
    return $setup.Name
}

Add-Type -Namespace Native -Name Window -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool ShowWindow(System.IntPtr window, int how);
[DllImport("user32.dll")] public static extern bool PostMessage(System.IntPtr window, uint message, System.IntPtr w, System.IntPtr l);
'@

# A minimized program must close when its window is asked to, as the taskbar does it. CloseMainWindow is no
# good here: with the window minimized .NET takes another one for the main, a hidden one of the event loop.
function Close-Minimized($process) {
    $window = $process.MainWindowHandle
    [Native.Window]::ShowWindow($window, 6) | Out-Null
    Start-Sleep 20
    $process.Refresh()
    Write-Host "Main window $window, while minimized .NET says $($process.MainWindowHandle)"
    [Native.Window]::PostMessage($window, 0x10, 0, 0) | Out-Null
    if (-not $process.WaitForExit(20000)) { throw "The minimized program did not close" }
    Write-Host "Closed while minimized"
}

$old = Build "0.0.1"
$new = Build "0.0.2"
@{
    version   = "0.0.2"
    platforms = @{ "windows-x86_64" = @{
            url       = "http://127.0.0.1:$port/$new"
            signature = (Get-Content -Raw (Join-Path $work "$new.sig")).Trim()
        }
    }
} | ConvertTo-Json -Depth 5 | Set-Content (Join-Path $work "latest.json")

$log = Join-Path $work "server.log"
$server = Start-Process python -ArgumentList "-m", "http.server", $port, "--bind", "127.0.0.1", "--directory", $work -PassThru -NoNewWindow -RedirectStandardError $log
try {
    Start-Process (Join-Path $work $old) -ArgumentList "/S" -Wait
    $exe = Join-Path $env:LOCALAPPDATA "Cleaner\cleaner-app.exe"
    $version = { (Get-Item $exe).VersionInfo.ProductVersion }
    if ((& $version) -ne "0.0.1") { throw "The old version did not install" }

    $first = Start-Process $exe -PassThru
    $deadline = (Get-Date).AddMinutes(3)
    while ((Get-Date) -lt $deadline) {
        Start-Sleep 2
        $running = Get-Process cleaner-app -ErrorAction SilentlyContinue | Where-Object Id -ne $first.Id
        if ((Test-Path $exe) -and (& $version) -eq "0.0.2" -and $running) {
            Write-Host "Updated to 0.0.2 and opened again"
            # It must now stay as it is, not install the same version over and over.
            Start-Sleep 15
            $still = Get-Process -Id $running[0].Id -ErrorAction SilentlyContinue
            if (-not $still) { throw "The new version closed" }
            Close-Minimized $still
            exit 0
        }
    }
    throw "Still $(& $version) after three minutes"
}
finally {
    Get-Content $log -ErrorAction SilentlyContinue | Out-Host
    Get-Process cleaner-app -ErrorAction SilentlyContinue | Stop-Process
    Stop-Process $server
}

# Runs the S3 checks inside a virtual machine and prints PASS or FAIL.
#   .\check.ps1                 install the filters, check, and leave them installed
#   .\check.ps1 -AfterRestart   check again after a restart, then remove them
#Requires -RunAsAdministrator
param([switch]$AfterRestart, [string]$ResultFile = "$PSScriptRoot\s3-results.txt")
$ErrorActionPreference = 'Stop'

$tool = Join-Path $PSScriptRoot 's3-app-firewall.exe'
$curl = "$env:SystemRoot\System32\curl.exe"
$allowedDir = "$env:ProgramFiles\SemiDLP-S3"
$allowed = "$allowedDir\allowed.exe"
$impostor = "$env:TEMP\allowed.exe"
$url = 'http://example.com/'
$script:failed = 0

function Write-Result([string]$Name, [bool]$Ok, [string]$Detail) {
    if (-not $Ok) { $script:failed++ }
    $line = '{0} {1} ({2})' -f $(if ($Ok) { 'PASS' } else { 'FAIL' }), $Name, $Detail
    Write-Host $line
    Add-Content -Path $ResultFile -Value $line -Encoding utf8
}

function Test-Url([string]$Name, [string]$Exe, [string]$Target, [bool]$ExpectReachable) {
    $code = & $Exe -s -o NUL -m 6 -w '%{http_code}' $Target
    Write-Result $Name (($code -eq '200') -eq $ExpectReachable) "http=$code exit=$LASTEXITCODE"
}

function Test-Blocked([string]$When) {
    Test-Url "$When unlisted app is blocked" $curl $url $false
    Test-Url "$When listed app gets through" $allowed $url $true
    Test-Url "$When same file name in another folder is blocked" $impostor $url $false
}

$os = Get-CimInstance Win32_OperatingSystem
Add-Content $ResultFile "--- $($os.Caption) $($os.Version) AfterRestart=$AfterRestart" -Encoding utf8

if ($AfterRestart) {
    Test-Blocked 'after restart:'
    & $tool remove
    Test-Url 'removed: network works again' $curl $url $true
    Remove-Item $allowedDir -Recurse -Force -Confirm:$false
    Remove-Item $impostor -Force -Confirm:$false
} else {
    New-Item $allowedDir -ItemType Directory -Force | Out-Null
    Copy-Item $curl $allowed -Force
    Copy-Item $curl $impostor -Force
    Test-Url 'before: network works' $curl $url $true

    & $tool install $allowed
    if ($LASTEXITCODE -ne 0) { throw 'install failed' }
    Test-Blocked 'installed:'

    & ping.exe -n 1 -w 3000 1.1.1.1 | Out-Null
    Write-Result 'ping is blocked' ($LASTEXITCODE -ne 0) "exit=$LASTEXITCODE"

    $client = New-Object Net.Sockets.TcpClient
    try { $reached = $client.ConnectAsync('1.1.1.1', 443).Wait(4000) } catch { $reached = $false } finally { $client.Dispose() }
    Write-Result 'PowerShell socket is blocked' (-not $reached) "connected=$reached"

    $bits = "$env:TEMP\s3-bits.tmp"
    $job = Start-BitsTransfer -Source $url -Destination $bits -Asynchronous
    Start-Sleep -Seconds 6
    $state = (Get-BitsTransfer -JobId $job.JobId).JobState
    Get-BitsTransfer -JobId $job.JobId | Remove-BitsTransfer
    Write-Result 'BITS cannot fetch on behalf of an app' ($state -notin 'Transferred', 'Transferring') "state=$state"

    # A standard-user token must not be able to remove the filters.
    $log = "$env:TEMP\s3-remove.txt"
    Remove-Item $log -ErrorAction SilentlyContinue
    & runas.exe /trustlevel:0x20000 "cmd.exe /c `"`"$tool`" remove > `"$log`" 2>&1`"" | Out-Null
    Start-Sleep -Seconds 3
    $message = if (Test-Path $log) { (Get-Content $log -Raw).Trim() } else { 'no output' }
    Write-Result 'standard user cannot remove filters' ($message -match 'access denied') $message

    Write-Host 'Restart the virtual machine, then run: .\check.ps1 -AfterRestart'
}
Write-Host "$script:failed failed. Results: $ResultFile"
exit $script:failed

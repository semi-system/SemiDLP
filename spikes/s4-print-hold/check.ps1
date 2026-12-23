# Spike S4: can print jobs be held, inspected and only then released?
# Adds a temporary printer that writes to a file. Only runs inside a VM.
#Requires -RunAsAdministrator
param([string]$ResultFile = "$PSScriptRoot\s4-results.txt")
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression

$system = Get-CimInstance Win32_ComputerSystem
if ("$($system.Manufacturer) $($system.Model)" -notmatch 'VMware|Virtual Machine|VirtualBox|QEMU|KVM') {
    throw 'This does not look like a virtual machine.'
}

$printer = 'SemiDLP S4'
$driver = 'Microsoft Print To PDF'
$output = "$env:TEMP\semidlp-s4.pdf"
$canary = 'SEMIDLP-CANARY-7F3A'
$spool = "$env:SystemRoot\System32\spool\PRINTERS"
$script:failed = 0

function Write-Result([string]$Name, [bool]$Ok, [string]$Detail) {
    if (-not $Ok) { $script:failed++ }
    $line = '{0} {1} ({2})' -f $(if ($Ok) { 'PASS' } else { 'FAIL' }), $Name, $Detail
    Write-Host $line
    Add-Content $ResultFile $line -Encoding utf8
}
function Wait-For([scriptblock]$Condition, [int]$Seconds = 10) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    while (-not (& $Condition)) {
        if ($clock.Elapsed.TotalSeconds -gt $Seconds) { return $false }
        Start-Sleep -Milliseconds 100
    }
    return $true
}
function Invoke-Printer([string]$Method) {
    $target = Get-CimInstance Win32_Printer -Filter "Name='$printer'"
    (Invoke-CimMethod $target -MethodName $Method).ReturnValue
}
function Get-Job { Get-PrintJob -PrinterName $printer | Select-Object -First 1 }

# Reads the job from the spool folder. XPS jobs are ZIP files with XML pages.
function Get-SpoolText([int]$JobId) {
    $path = Join-Path $spool ('{0:D5}.SPL' -f $JobId)
    $stream = [IO.File]::Open($path, 'Open', 'Read', 'ReadWrite, Delete')
    try {
        $zip = New-Object IO.Compression.ZipArchive $stream, 'Read'
        $text = foreach ($entry in $zip.Entries | Where-Object FullName -like '*.fpage*') {
            $reader = New-Object IO.StreamReader $entry.Open(), ([Text.Encoding]::UTF8), $true
            $reader.ReadToEnd()
            $reader.Dispose()
        }
        return $text -join ''
    } finally { $stream.Dispose() }
}
function Send-Text([string]$Text) {
    $Text | Out-Printer -Name $printer
    if (-not (Wait-For { $job = Get-Job; $job -and "$($job.JobStatus)" -notmatch 'Spooling' })) { throw 'The job never reached the queue' }
    return Get-Job
}

Add-Content $ResultFile "--- $((Get-CimInstance Win32_OperatingSystem).Version)" -Encoding utf8
Remove-Item $output -Force -ErrorAction SilentlyContinue
if (-not (Get-PrinterDriver -Name $driver -ErrorAction SilentlyContinue)) { throw "Driver '$driver' is missing" }
Add-PrinterPort -Name $output -ErrorAction SilentlyContinue
Add-Printer -Name $printer -DriverName $driver -PortName $output
try {
    Write-Result 'queue can be paused' ((Invoke-Printer 'Pause') -eq 0) 'Win32_Printer.Pause'

    $job = Send-Text $canary
    Start-Sleep -Seconds 2
    Write-Result 'nothing is printed while paused' (-not (Test-Path $output)) "job=$($job.Id)"
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $text = Get-SpoolText $job.Id
    Write-Result 'sensitive text is found in the spool file' ($text.Contains($canary)) "$($clock.ElapsedMilliseconds) ms, $($text.Length) characters"
    Remove-PrintJob -PrinterName $printer -ID $job.Id
    Write-Result 'sensitive job can be deleted' (Wait-For { -not (Get-Job) }) 'queue empty'

    # By default Windows lets the signed-in user manage any local printer, even
    # one created by SYSTEM. Check both: the default is open, the fix closes it.
    $report = "$env:PUBLIC\semidlp-s4-user.txt"
    $attack = "`$p = Get-CimInstance Win32_Printer -Filter `"Name='$printer'`"; 'resume=' + (`$p | Invoke-CimMethod -MethodName Resume).ReturnValue | Set-Content '$report'"
    $encoded = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($attack))
    function Get-UserResume {
        Remove-Item $report -Force -ErrorAction SilentlyContinue
        & runas.exe /trustlevel:0x20000 "powershell.exe -NoProfile -EncodedCommand $encoded" | Out-Null
        # Without a report the attack never ran, so the check proves nothing.
        if (-not (Wait-For { (Test-Path $report) -and (Get-Item $report).Length -gt 0 } 20)) { return 'no report' }
        return (Get-Content $report -Raw).Trim()
    }
    $default = Get-UserResume
    Write-Host "INFO default permissions: standard user $default (0 = released, 5 = denied)"
    [void](Invoke-Printer 'Pause')
    Set-Printer -Name $printer -PermissionSDDL 'O:SYG:SYD:(A;;LCSWSDRCWDWO;;;BA)(A;OIIO;GA;;;BA)(A;;LCSWSDRCWDWO;;;SY)(A;OIIO;GA;;;SY)(A;;SWRC;;;WD)(A;OIIO;RC;;;CO)'
    $locked = Get-UserResume
    Write-Result 'standard user cannot release a locked-down queue' ($locked -eq 'resume=5') $locked
    Remove-Item $report -Force -ErrorAction SilentlyContinue
    if ("$((Get-Printer -Name $printer).PrinterStatus)" -notmatch 'Paused') { [void](Invoke-Printer 'Pause') }

    $job = Send-Text 'ordinary text'
    $clean = -not (Get-SpoolText $job.Id).Contains($canary)
    $clock.Restart()
    [void](Invoke-Printer 'Resume')
    $printed = Wait-For { (Test-Path $output) -and (Get-Item $output).Length -gt 0 -and -not (Get-Job) }
    Write-Result 'ordinary job is released and printed' ($clean -and $printed) "$($clock.ElapsedMilliseconds) ms"
} finally {
    Get-PrintJob -PrinterName $printer -ErrorAction SilentlyContinue | Remove-PrintJob -ErrorAction SilentlyContinue
    Remove-Printer -Name $printer -ErrorAction SilentlyContinue
    Start-Sleep -Seconds 1
    Remove-PrinterPort -Name $output -ErrorAction SilentlyContinue
    Remove-Item $output -Force -ErrorAction SilentlyContinue
}
Write-Host "$script:failed failed. Results: $ResultFile"
exit $script:failed

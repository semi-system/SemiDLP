# Checks the loaded S2 driver inside a virtual machine and prints PASS or FAIL.
# A small virtual disk stands in for a USB drive. Every step uses a new process,
# so that this script itself never gets marked.
#Requires -RunAsAdministrator
param([string]$ResultFile = "$PSScriptRoot\s2-results.txt")
$ErrorActionPreference = 'Stop'

$system = Get-CimInstance Win32_ComputerSystem
if ("$($system.Manufacturer) $($system.Model)" -notmatch 'VMware|Virtual Machine|VirtualBox|QEMU|KVM') {
    throw 'This does not look like a virtual machine.'
}
if (-not (& fltmc.exe filters | Select-String semidlps2)) { throw 'The driver is not loaded. Run .\setup.ps1 first.' }

$secretDir = 'C:\SemiDLP-Secret'
$work = 'C:\semidlp-s2-work'
$disk = "$env:TEMP\semidlp-s2.vhd"
$exit = 'X:'
$script:failed = 0

function Write-Result([string]$Name, [bool]$Ok) {
    if (-not $Ok) { $script:failed++ }
    $line = '{0} {1}' -f $(if ($Ok) { 'PASS' } else { 'FAIL' }), $Name
    Write-Host $line
    Add-Content $ResultFile $line -Encoding utf8
}
function Invoke-Cmd([string]$Command) {
    # A blocked command prints an error. That is expected and must not stop the script.
    $ErrorActionPreference = 'Continue'
    & cmd.exe /d /c $Command 2>&1 | Out-Null
}
function Invoke-DiskPart([string[]]$Lines) {
    $file = "$env:TEMP\semidlp-s2-diskpart.txt"
    Set-Content $file $Lines -Encoding ascii
    & diskpart.exe /s $file | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "diskpart failed: $($Lines -join '; ')" }
}
function Test-Copy([string]$Name, [string]$Command, [string]$Output, [bool]$ExpectCreated) {
    Invoke-Cmd $Command
    # Check for data, not only for an error: an empty file is not a leak.
    $created = (Test-Path $Output) -and (Get-Item $Output).Length -gt 0
    Write-Result $Name ($created -eq $ExpectCreated)
}

if (Test-Path "$exit\") { throw "Drive $exit is already in use" }
Add-Content $ResultFile "--- $((Get-CimInstance Win32_OperatingSystem).Version)" -Encoding utf8
Remove-Item $disk -Force -ErrorAction SilentlyContinue
Invoke-DiskPart "create vdisk file=`"$disk`" maximum=64", "select vdisk file=`"$disk`"", 'attach vdisk', 'create partition primary', 'format fs=fat32 quick', 'assign letter=X'
try {
    New-Item $secretDir, $work -ItemType Directory -Force | Out-Null
    Invoke-Cmd "echo SEMIDLP-CANARY-7F3A made-up secret> $secretDir\secret.txt"
    Set-Content "$work\clean.txt" 'ordinary text'

    Test-Copy 'clean file can be copied out' "copy $work\clean.txt $exit\clean.txt" "$exit\clean.txt" $true
    Test-Copy 'secret file cannot be copied out' "copy $secretDir\secret.txt $exit\1.txt" "$exit\1.txt" $false
    Test-Copy 'marked process can still work on the system drive' "type $secretDir\secret.txt > nul & copy $work\clean.txt $work\2.txt" "$work\2.txt" $true
    Test-Copy 'marked process cannot write anything out' "type $secretDir\secret.txt > nul & copy $work\clean.txt $exit\3.txt" "$exit\3.txt" $false
    Test-Copy 'child of a marked process cannot write out' "type $secretDir\secret.txt > nul & cmd /d /c copy $work\clean.txt $exit\4.txt" "$exit\4.txt" $false

    Invoke-Cmd "copy $secretDir\secret.txt $work\copy.txt"
    Test-Copy 'local copy keeps the label' "copy $work\copy.txt $exit\5.txt" "$exit\5.txt" $false
    Invoke-Cmd "tar -czf $work\packed.tgz -C $secretDir secret.txt"
    Test-Copy 'archive keeps the label' "copy $work\packed.tgz $exit\6.tgz" "$exit\6.tgz" $false
    Invoke-Cmd "ren $work\packed.tgz holiday.jpg"
    Test-Copy 'renamed archive keeps the label' "copy $work\holiday.jpg $exit\7.jpg" "$exit\7.jpg" $false
    Invoke-Cmd "certutil -encode $secretDir\secret.txt $work\encoded.txt"
    Test-Copy 'base64 copy keeps the label' "copy $work\encoded.txt $exit\8.txt" "$exit\8.txt" $false
    Invoke-Cmd "mklink /h $work\link.txt $work\copy.txt"
    Test-Copy 'hard link keeps the label' "copy $work\link.txt $exit\9.txt" "$exit\9.txt" $false

    # Open the exit first and read the secret afterwards.
    $script = "`$out = [IO.File]::OpenWrite('$exit\10.txt'); try { `$b = [IO.File]::ReadAllBytes('$secretDir\secret.txt'); `$out.Write(`$b, 0, `$b.Length) } catch { } finally { `$out.Close() }"
    $encoded = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($script))
    Test-Copy 'exit opened before the secret stays empty' "powershell -NoProfile -EncodedCommand $encoded" "$exit\10.txt" $false
} finally {
    Invoke-DiskPart "select vdisk file=`"$disk`"", 'detach vdisk'
    Remove-Item $disk -Force -ErrorAction SilentlyContinue
    Remove-Item $secretDir, $work -Recurse -Force -Confirm:$false -ErrorAction SilentlyContinue
}
Write-Host "$script:failed failed. Results: $ResultFile"
exit $script:failed

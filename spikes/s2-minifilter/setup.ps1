# Installs the S2 test driver. Only runs inside a virtual machine.
#   .\setup.ps1 -Prepare   enable test signing (Secure Boot must be off), then restart
#   .\setup.ps1            sign, install and load the driver
#   .\setup.ps1 -Remove    unload and remove it
#Requires -RunAsAdministrator
param([switch]$Prepare, [switch]$Remove)
$ErrorActionPreference = 'Stop'

$system = Get-CimInstance Win32_ComputerSystem
if ("$($system.Manufacturer) $($system.Model)" -notmatch 'VMware|Virtual Machine|VirtualBox|QEMU|KVM') {
    throw 'This does not look like a virtual machine. Refusing to load a test driver.'
}

$name = 'semidlps2'
$key = "HKLM:\SYSTEM\CurrentControlSet\Services\$name"
$target = "$env:SystemRoot\System32\drivers\$name.sys"
$subject = 'CN=SemiDLP S2 test only'

if ($Prepare) {
    & bcdedit.exe /set testsigning on
    if ($LASTEXITCODE -ne 0) { throw 'Could not enable test signing. Turn Secure Boot off in the VM settings first.' }
    'Restart the virtual machine, then run .\setup.ps1'
    return
}

if (Test-Path $key) {
    & fltmc.exe unload $name | Out-Null
    & sc.exe delete $name | Out-Null
}
Remove-Item $target -Force -ErrorAction SilentlyContinue
if ($Remove) {
    foreach ($store in 'My', 'Root', 'TrustedPublisher') {
        Get-ChildItem "Cert:\LocalMachine\$store" | Where-Object Subject -eq $subject | Remove-Item -Force
    }
    'Driver and test certificate removed.'
    return
}

$certificate = Get-ChildItem Cert:\LocalMachine\My | Where-Object Subject -eq $subject | Select-Object -First 1
if (-not $certificate) {
    $certificate = New-SelfSignedCertificate -Type CodeSigningCert -Subject $subject -CertStoreLocation Cert:\LocalMachine\My
    foreach ($storeName in 'Root', 'TrustedPublisher') {
        $store = New-Object Security.Cryptography.X509Certificates.X509Store $storeName, 'LocalMachine'
        $store.Open('ReadWrite')
        $store.Add($certificate)
        $store.Close()
    }
}
Copy-Item (Join-Path $PSScriptRoot "$name.sys") $target
$signature = Set-AuthenticodeSignature $target -Certificate $certificate -HashAlgorithm SHA256
if ($signature.Status -ne 'Valid') { throw "Signing failed: $($signature.StatusMessage)" }

& sc.exe create $name type= filesys start= demand error= normal binPath= "System32\drivers\$name.sys" group= 'FSFilter Content Screener' depend= FltMgr | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'Could not create the service' }
# This altitude is for lab use only. Microsoft must assign one before release.
New-Item "$key\Instances\Default" -Force | Out-Null
New-ItemProperty "$key\Instances" -Name DefaultInstance -Value Default -Force | Out-Null
New-ItemProperty "$key\Instances\Default" -Name Altitude -Value '265000.7391' -Force | Out-Null
New-ItemProperty "$key\Instances\Default" -Name Flags -Value 0 -PropertyType DWord -Force | Out-Null
& fltmc.exe load $name
if ($LASTEXITCODE -ne 0) { throw 'Could not load the driver' }
& fltmc.exe instances -f $name

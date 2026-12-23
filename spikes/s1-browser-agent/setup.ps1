# Configures browser policies for spike S1. Only runs inside a virtual machine.
#   .\setup.ps1            set the policies
#   .\setup.ps1 -Remove    remove them
#Requires -RunAsAdministrator
param([switch]$Remove)
$ErrorActionPreference = 'Stop'

$system = Get-CimInstance Win32_ComputerSystem
if ("$($system.Manufacturer) $($system.Model)" -notmatch 'VMware|Virtual Machine|VirtualBox|QEMU|KVM') {
    throw 'This does not look like a virtual machine. Refusing to change browser policies.'
}

$connector = '[{"service_provider":"local_system_agent","enable":[{"url_list":["*"],"tags":["dlp"]}],"block_until_verdict":1,"default_action":"block"}]'
$connectorNames = 'OnFileAttachedEnterpriseConnector', 'OnBulkDataEntryEnterpriseConnector', 'OnPrintEnterpriseConnector'
$chromium = 'HKLM:\SOFTWARE\Policies\Microsoft\Edge', 'HKLM:\SOFTWARE\Policies\Google\Chrome'
$firefox = 'HKLM:\SOFTWARE\Policies\Mozilla\Firefox\ContentAnalysis'

if ($Remove) {
    foreach ($key in $chromium) {
        foreach ($name in $connectorNames) {
            Remove-ItemProperty -Path $key -Name $name -ErrorAction SilentlyContinue
        }
    }
    if (Test-Path $firefox) { Remove-Item $firefox -Recurse -Force -Confirm:$false }
    'Policies removed. Restart the browsers.'
    return
}

foreach ($key in $chromium) {
    if (-not (Test-Path $key)) { New-Item $key -Force | Out-Null }
    foreach ($name in $connectorNames) {
        New-ItemProperty -Path $key -Name $name -Value $connector -PropertyType String -Force | Out-Null
    }
}

if (-not (Test-Path $firefox)) { New-Item $firefox -Force | Out-Null }
$strings = @{ AgentName = 'SemiDLP'; PipePathName = 'SemiDLP' }
# DefaultResult and TimeoutResult 0 = deny when the agent is missing or slow.
$numbers = @{ Enabled = 1; IsPerUser = 0; AgentTimeout = 30; DefaultResult = 0; TimeoutResult = 0 }
foreach ($name in $strings.Keys) { New-ItemProperty $firefox -Name $name -Value $strings[$name] -PropertyType String -Force | Out-Null }
foreach ($name in $numbers.Keys) { New-ItemProperty $firefox -Name $name -Value $numbers[$name] -PropertyType DWord -Force | Out-Null }

'Policies set. Restart the browsers, then check edge://policy, chrome://policy and about:policies.'

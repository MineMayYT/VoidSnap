#Requires -Version 5.1
[CmdletBinding(SupportsShouldProcess=$true,ConfirmImpact='High')]
param()
$ErrorActionPreference = 'Stop'
$package = Get-AppxPackage -Name Microsoft.ScreenSketch |
    Where-Object { $_.PackageFamilyName -eq 'Microsoft.ScreenSketch_8wekyb3d8bbwe' }
if (-not $package) {
    Write-Output 'The Store version of Snipping Tool is not installed for this user.'
    return
}
foreach ($app in $package) {
    if ($app.NonRemovable) { throw 'Windows reports this package as non-removable.' }
    if ($PSCmdlet.ShouldProcess($app.PackageFullName, 'Uninstall Snipping Tool for the current Windows user')) {
        Remove-AppxPackage -Package $app.PackageFullName -ErrorAction Stop
        if (Get-AppxPackage -Name Microsoft.ScreenSketch) {
            throw 'Windows still reports the package as installed. Close Snipping Tool and try again.'
        }
        Write-Output 'Snipping Tool was removed for this account. Run Restore-SnippingTool.ps1 to install it again.'
    }
}

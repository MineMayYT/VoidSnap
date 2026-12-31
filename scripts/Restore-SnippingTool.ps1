#Requires -Version 5.1
[CmdletBinding(SupportsShouldProcess=$true)]
param([switch]$Store)
$ErrorActionPreference = 'Stop'
$product = '9MZ95KL8MR0L'
if (Get-AppxPackage -Name Microsoft.ScreenSketch) {
    Write-Output 'Snipping Tool is already installed. Exit VoidSnap to release Win + Shift + S.'
    return
}
if (-not $PSCmdlet.ShouldProcess("Snipping Tool ($product)", 'Install from Microsoft Store for this user')) { return }
$winget = Get-Command winget.exe -ErrorAction SilentlyContinue
if ($winget -and -not $Store) {
    & $winget.Source install --id $product --exact --source msstore
    if (($LASTEXITCODE -eq 0) -and (Get-AppxPackage -Name Microsoft.ScreenSketch)) {
        Write-Output 'Snipping Tool is installed. Exit VoidSnap to release Win + Shift + S.'
        return
    }
    Write-Warning 'Installation could not be verified. Opening the Store page.'
}
try { Start-Process "ms-windows-store://pdp/?ProductId=$product" }
catch { Start-Process "https://apps.microsoft.com/detail/$product" }
Write-Output 'Choose Install in Microsoft Store. Exit VoidSnap before testing Win + Shift + S.'

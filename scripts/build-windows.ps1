<#P
.SYNOPSIS
    PROMETHEUS OS - Windows Build Orchestrator
.DESCRIPTION
    Downloads antiX ISO, creates build VM, orchestrates ISO build
.NOTES
    Requires: VirtualBox 7.x, 20+ GB free disk space, 8+ GB RAM
    Run as Administrator
#>

param(
    [switch]$DownloadOnly,
    [switch]$SkipDownload,
    [switch]$Headless,
    [string]$Version = "1.0.0"
)

$Red = "`033[0;31m"
$Green = "`033[0;32m"
$Yellow = "`033[1;33m"
$Blue = "`033[0;34m"
$NC = "`033[0m"

function Write-Color([string]$Message, [string]$Color) { Write-Host "$Color$Message$NC" }

function Check-Admin {
    $identity = [System.Security.Principal.WindowsIdentity]::GetCurrent()
    $principal = [System.Security.Principal.WindowsPrincipal] $identity
    return $principal.IsInRole([System.Security.Principal.WindowsBuiltInRole]::Administrator)
}

function Check-VirtualBox {
    $vboxPath = "C:\Program Files\Oracle\VirtualBox\VBoxManage.exe"
    if (-not (Test-Path $vboxPath)) {
        Write-Color "VirtualBox not found at $vboxPath" $Red
        Write-Color "Install: winget install Oracle.VirtualBox" $Yellow
        return $false
    }
    Write-Color "VirtualBox found: $vboxPath" $Green
    return $true
}

function Download-AntiXISO {
    $assetsDir = "C:\Users\rajan\PROMETHEUS-OS\assets"
    $isoPath = "$assetsDir\antiX-23.2_x64-full.iso"
    $url = "https://sourceforge.net/projects/antix-linux/files/Final/antiX-23.2/antiX-23.2_x64-full.iso/download"

    if (Test-Path $isoPath) {
        Write-Color "antiX ISO already exists at $isoPath" $Green
        return $isoPath
    }

    Write-Color "Downloading antiX 23.2 64-bit full ISO..." $Blue
    Write-Color "URL: $url" $Yellow
    Write-Color "Size: ~1.1 GB - this may take a while..." $Yellow

    try {
        $bitsJob = Start-BitsTransfer -Source $url -Destination $isoPath -DisplayName "antiX ISO" -Priority High
        Write-Color "Download complete: $isoPath" $Green
        return $isoPath
    }
    catch {
        Write-Color "Download failed: $($_.Exception.Message)" $Red
        Write-Color "Manual download: https://sourceforge.net/projects/antix-linux/files/Final/antiX-23.2/" $Yellow
        exit 1
    }
}

function Create-BuildVM {
    $vmName = "prometheus-build"
    $isoPath = "C:\Users\rajan\PROMETHEUS-OS\assets\antiX-23.2_x64-full.iso"
    $projectRoot = "C:\Users\rajan\PROMETHEUS-OS"
    $vboxManage = "C:\Program Files\Oracle\VirtualBox\VBoxManage.exe"

    Write-Color "Creating build VM: $vmName" $Blue

    if (& $vboxManage list vms | Select-String $vmName) {
        Write-Color "Removing existing VM..." $Yellow
        & $vboxManage unregistervm $vmName --delete
    }

    & $vboxManage createvm --name $vmName --ostype Debian_64 --register
    & $vboxManage modifyvm $vmName --memory 4096 --cpus 2 --vram 128 --firmware bios
    & $vboxManage createhd --filename "$vmName.vdi" --size 30720 --format VDI
    & $vboxManage storagectl $vmName --name "SATA" --add sata --controller IntelAHCI
    & $vboxManage storageattach $vmName --storagectl "SATA" --port 0 --device 0 --type hdd --medium "$vmName.vdi"
    & $vboxManage storagectl $vmName --name "IDE" --add ide
    & $vboxManage storageattach $vmName --storagectl "IDE" --port 0 --device 0 --type dvddrive --medium $isoPath
    & $vboxManage modifyvm $vmName --boot1 dvd --boot2 disk --boot3 none --boot4 none
    & $vboxManage sharedfolder add $vmName --name "shared" --hostpath "C:\Users\rajan\PROMETHEUS-OS" --automount
    & $vboxManage modifyvm $vmName --nic1 nat --nictype1 virtio

    Write-Color "Build VM created successfully" $Green
}

function Start-BuildVM {
    $vmName = "prometheus-build"
    $vboxManage = "C:\Program Files\Oracle\VirtualBox\VBoxManage.exe"
    Write-Color "Starting build VM..." $Blue
    $vmType = if ($Headless) { "headless" } else { "gui" }
    & $vboxManage startvm $vmName --type $vmType
    Write-Color "VM started. Connect to it and run the build script inside the VM." $Green
    Write-Color "Inside VM, run: sudo /mnt/shared/PROMETHEUS-OS/scripts/build-iso.sh" $Yellow
}

function Verify-ISO {
    $releaseDir = "C:\Users\rajan\PROMETHEUS-OS\release"
    $isoFiles = Get-ChildItem "$releaseDir\prometheus-os-*.iso" | Sort-Object LastWriteTime -Descending

    if (-not $isoFiles) {
        Write-Color "No ISO found in $releaseDir" $Red
        return
    }

    $latestIso = $isoFiles[0]
    Write-Color "Verifying: $($latestIso.Name)" $Blue
    Write-Color "Size: $(($latestIso.Length / 1GB)) GB" $Green

    $sha256 = Get-FileHash -Algorithm SHA256 $latestIso.FullName
    Write-Color "SHA256: $($sha256.Hash)" $Green

    $sha256.Hash + "  " + $latestIso.Name | Out-File "$($latestIso.FullName).sha256"
    Write-Color "Checksum saved to $($latestIso.FullName).sha256" $Green
}

# Main
Write-Color "=== PROMETHEUS OS Windows Build Orchestrator ===" $Blue
Write-Color "Version: $Version" $Blue
Write-Color ""

if (-not (Check-Admin)) {
    Write-Color "Please run PowerShell as Administrator" $Red
    exit 1
}

if (-not (Check-VirtualBox)) {
    exit 1
}

if (-not $SkipDownload) {
    Download-AntiXISO
    if ($DownloadOnly) {
        Write-Color "Download complete. Exiting." $Green
        exit 0
    }
}

Create-BuildVM
Start-BuildVM

Write-Color "" $NC
Write-Color "=== NEXT STEPS (inside the VM) ===" $Blue
Write-Color "1. Login to antiX live (demo/demo or root/root)" $Yellow
Write-Color "2. Open terminal" $Yellow
Write-Color "3. Run: sudo /mnt/shared/PROMETHEUS-OS/scripts/build-iso.sh" $Yellow
Write-Color "4. Wait for build to complete (~15-30 min)" $Yellow
Write-Color "5. ISO will appear in: C:\Users\rajan\PROMETHEUS-OS\release\" $Yellow
Write-Color "" $NC
Write-Color "After build completes, run this script again to verify the ISO." $Blue
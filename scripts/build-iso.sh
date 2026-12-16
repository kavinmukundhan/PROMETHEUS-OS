#!/bin/bash
# OMNIS OS — ISO Build Script
# Runs on host (GitHub runner) as root
# Produces: OMNIS-os-<version>-<date>-amd64.iso

set -euo pipefail

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

# Get script directory
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$SCRIPT_DIR"
BUILD_DIR="$PROJECT_ROOT/build"
RELEASE_DIR="$PROJECT_ROOT/release"
ASSETS_DIR="$PROJECT_ROOT/../assets"

ANTIX_ISO="$ASSETS_DIR/antiX-23.2_x64-full.iso"
TIMESTAMP=$(date +%Y%m%d)
VERSION="1.0.0"
ISO_NAME="OMNIS-os-${VERSION}-${TIMESTAMP}-amd64.iso"
OUTPUT_ISO="$RELEASE_DIR/${ISO_NAME}"

echo -e "${BLUE}=== OMNIS OS ISO Build ===${NC}"
echo "Version: $VERSION"
echo "Timestamp: $TIMESTAMP"
echo "Output: $OUTPUT_ISO"
echo ""

# ============================================================
# PRE-BUILD CHECKS
# ============================================================
echo -e "${BLUE}=== Pre-Build Checks ===${NC}"

if [ "$EUID" -ne 0 ]; then
    echo -e "${RED}This script must run as root${NC}"
    exit 1
fi

if [ ! -f "$ANTIX_ISO" ]; then
    echo -e "${RED}antiX ISO not found: $ANTIX_ISO${NC}"
    exit 1
fi
echo -e "${GREEN}âœ“ antiX ISO found${NC}"

for tool in xorriso mksquashfs unsquashfs rsync; do
    if ! command -v $tool &> /dev/null; then
        echo -e "${RED}Missing tool: $tool${NC}"
        exit 1
    fi
done
echo -e "${GREEN}âœ“ Build tools available${NC}"

AVAILABLE=$(df /mnt/shared | tail -1 | awk '{print $4}')
AVAILABLE_GB=$((AVAILABLE / 1024 / 1024))
if [ $AVAILABLE_GB -lt 15 ]; then
    echo -e "${RED}Insufficient disk space: ${AVAILABLE_GB} GB${NC}"
    exit 1
fi
echo -e "${GREEN}âœ“ Disk space OK${NC}"

# ============================================================
# STEP 1: EXTRACT BASE ISO
# ============================================================
echo -e "${BLUE}=== Step 1: Extract Base ISO ===${NC}"

cd /mnt/shared
rm -rf build
mkdir -p build/iso
cd build

echo "Extracting antiX ISO..."
xorriso -osirrox on -indev "$ANTIX_ISO" -extract / iso

echo "Extracting squashfs filesystem..."
mkdir -p squashfs-root
unsquashfs -d squashfs-root iso/antiX/linuxfs

echo -e "${GREEN}âœ“ Base system extracted${NC}"

# ============================================================
# STEP 2: PREPARE CHROOT
# ============================================================
echo -e "${BLUE}=== Step 2: Prepare Chroot ===${NC}"

mount --bind /dev squashfs-root/dev
mount --bind /proc squashfs-root/proc
mount --bind /sys squashfs-root/sys
mount --bind /run squashfs-root/run
cp /etc/resolv.conf squashfs-root/etc/resolv.conf

echo -e "${GREEN}âœ“ Chroot prepared${NC}"

# ============================================================
# STEP 3: CUSTOMIZE IN CHROOT
# ============================================================
echo -e "${BLUE}=== Step 3: Customize System (Chroot) ===${NC}"

cat > squashfs-root/chroot-customize.sh << 'CHROOT_EOF'
#!/bin/bash
set -euo pipefail

export DEBIAN_FRONTEND=noninteractive

# 1. Hostname
echo "OMNIS" > /etc/hostname

# 2. APT sources
cat > /etc/apt/sources.list << 'APT_EOF'
deb http://deb.debian.org/debian bookworm main contrib non-free non-free-firmware
deb http://deb.debian.org/debian bookworm-updates main contrib non-free non-free-firmware
deb http://security.debian.org/debian-security bookworm-security main contrib non-free non-free-firmware
deb http://iso.mxrepo.com/antix/bookworm bookworm main
APT_EOF

# Add antiX key
wget -qO- https://iso.mxrepo.com/antix/key.gpg | apt-key add -

# 3. Update & install packages
apt update

# Core packages (minimal, < 400MB target)
apt install -y --no-install-recommends \
    linux-image-antix.1-amd64 \
    linux-headers-antix.1-amd64 \
    firmware-linux \
    firmware-linux-nonfree \
    intel-microcode \
    sysvinit-core \
    runit \
    initramfs-tools \
    plymouth \
    plymouth-theme-spinner \
    xserver-xorg \
    xserver-xorg-video-intel \
    xserver-xorg-video-fbdev \
    xserver-xorg-input-libinput \
    icewm \
    pcmanfm-qt \
    alacritty \
    firefox-esr \
    firefox-esr-l10n-en-us \
    featherpad \
    xarchiver \
    ristretto \
    mpv \
    qpdfview \
    qpdfview-djvu-plugin \
    qpdfview-ps-plugin \
    rofi \
    dunst \
    htop \
    btop \
    hardinfo \
    pavucontrol-qt \
    pulseaudio \
    pulseaudio-utils \
    alsa-utils \
    network-manager-gnome \
    nm-tray \
    network-manager-openvpn-gnome \
    wireguard-tools \
    zram-tools \
    bfq-iosched \
    clipit \
    flameshot \
    baobab \
    synaptic \
    update-manager \
    fonts-jetbrains-mono \
    fonts-inter \
    papirus-icon-theme \
    bibata-cursor-theme \
    plymouth-theme-spinner \
    lightdm \
    lightdm-gtk-greeter \
    zram-tools \
    intel-microcode \
    linux-image-antix.1-amd64 \
    # Build dependencies for OMNIS apps \
    cargo \
    rustc \
    libgtk-4-dev \
    libadwaita-1-dev \
    libgstreamer1.0-dev \
    libgstreamer-plugins-base1.0-dev \
    libgstreamer-plugins-bad1.0-dev \
    gstreamer1.0-plugins-base \
    gstreamer1.0-plugins-good \
    gstreamer1.0-plugins-bad \
    gstreamer1.0-plugins-ugly \
    libpoppler-glib-dev \
    libepub-dev \
    libgdk-pixbuf-2.0-dev \
    libsysinfo-dev \
    pkg-config \
    cmake

# Remove unwanted packages
apt purge -y \
    rox-filer \
    spacefm \
    dillo \
    links2 \
    xpdf \
    leafpad \
    mtpaint \
    sylpheed \
    transmission-gtk \
    gnome-mplayer \
    2>/dev/null || true

apt autoremove -y
apt clean

# 4. Disable services
for svc in bluetooth cups avahi-daemon ModemManager modemmanager pppd-dns saned speech-dispatcher; do
    systemctl disable "$svc" 2>/dev/null || true
done

# 5. zram
cat > /etc/default/zramswap << 'ZRAM_EOF'
ZRAM_PERCENT=75
ZRAM_PRIORITY=100
ZRAM_ALGO=zstd
ZRAM_STREAMS=4
ZRAM_EOF
systemctl enable zramswap 2>/dev/null || true

# 6. Sysctl
cat > /etc/sysctl.d/99-OMNIS-swap.conf << 'SYSCTL_EOF'
vm.swappiness = 10
vm.vfs_cache_pressure = 50
vm.dirty_background_ratio = 5
vm.dirty_ratio = 10
vm.dirty_expire_centisecs = 3000
vm.dirty_writeback_centisecs = 1000
vm.overcommit_memory = 0
vm.overcommit_ratio = 50
vm.min_free_kbytes = 32768
vm.panic_on_oom = 0
vm.oom_kill_allocating_task = 0
SYSCTL_EOF

# 7. Udev rules
cat > /etc/udev/rules.d/60-ioscheduler.rules << 'UDEV_EOF'
ACTION=="add|change", KERNEL=="sd[a-z]", ATTR{queue/rotational}=="1", ATTR{queue/scheduler}="bfq"
ACTION=="add|change", KERNEL=="sd[a-z]", ATTR{queue/rotational}=="1", ATTR{queue/read_ahead_kb}="1024"
ACTION=="add|change", KERNEL=="sd[a-z]", ATTR{queue/rotational}=="1", ATTR{queue/write_cache}="write back"
UDEV_EOF

# 7. GRUB â€” Bay Trail C-state freeze fix + standard params
sed -i 's/^GRUB_TIMEOUT=.*/GRUB_TIMEOUT=2/' /etc/default/grub
sed -i 's/^GRUB_CMDLINE_LINUX_DEFAULT=.*/GRUB_CMDLINE_LINUX_DEFAULT="quiet splash loglevel=3 intel_idle.max_cstate=1 processor.max_cstate=1"/' /etc/default/grub
update-grub

# 8. APT optimization
cat > /etc/apt/apt.conf.d/99OMNIS << 'APT_EOF'
APT::Install-Recommends "false";
APT::Install-Suggests "false";
APT::AutoRemove::RecommendsImportant "false";
APT::AutoRemove::SuggestsImportant "false";
Acquire::Languages "none";
Acquire::CompressionTypes::Order:: "gz";
Acquire::CompressionTypes::Order:: "xz";
Acquire::CompressionTypes::Order:: "bz2";
APT_EOF

# 9. Journald
mkdir -p /etc/systemd/journald.conf.d
cat > /etc/systemd/journald.conf.d/OMNIS.conf << 'JOURNALD_EOF'
[Journal]
Storage=persistent
Compress=yes
CompressLevel=6
SystemMaxUse=100M
SystemKeepFree=200M
SystemMaxFileSize=25M
RuntimeMaxUse=50M
RuntimeKeepFree=100M
RuntimeMaxFileSize=10M
MaxRetentionSec=2week
MaxFileSec=1week
ForwardToSyslog=no
ForwardToKMsg=no
ForwardToConsole=no
ForwardToWall=no
SyncIntervalSec=60
JOURNALD_EOF

# 10. Logrotate
cat > /etc/logrotate.d/OMNIS << 'LOGROTATE_EOF'
/var/log/syslog
/var/log/auth.log
/var/log/kern.log
/var/log/user.log
/var/log/daemon.log
{
    rotate 4
    weekly
    missingok
    notifempty
    compress
    delaycompress
    sharedscripts
    postrotate
        /usr/lib/rsyslog/rsyslog-rotate
    endscript
}
LOGROTATE_EOF

# 11. Locale
sed -i '/^# en_US.UTF-8/s/^# //' /etc/locale.gen
locale-gen

# 12. zram
cat > /etc/default/zramswap << 'ZRAM_EOF'
ZRAM_PERCENT=75
ZRAM_PRIORITY=100
ZRAM_ALGO=zstd
ZRAM_STREAMS=4
ZRAM_EOF
systemctl enable zramswap

# 13. Blacklist modules
cat > /etc/modprobe.d/OMNIS-blacklist.conf << 'BLACKLIST_EOF'
blacklist btusb
blacklist bluetooth
blacklist bnep
blacklist rfcomm
blacklist hid_logitech_hidpp
blacklist hid_logitech_dj
BLACKLIST_EOF

# 13b. i915 Bay Trail GPU stability
cat > /etc/modprobe.d/i915-baytrail.conf << 'I915_EOF'
options i915 enable_rc6=0 enable_fbc=0 semaphores=1
I915_EOF

# 14. GRUB config â€” Bay Trail C-state freeze fix + standard params
sed -i 's/^GRUB_TIMEOUT=.*/GRUB_TIMEOUT=2/' /etc/default/grub
sed -i 's/^GRUB_CMDLINE_LINUX_DEFAULT=.*/GRUB_CMDLINE_LINUX_DEFAULT="quiet splash loglevel=3 intel_idle.max_cstate=1 processor.max_cstate=1"/' /etc/default/grub
update-grub

# 15. APT optimization
cat > /etc/apt/apt.conf.d/99OMNIS << 'APT_EOF'
APT::Install-Recommends "false";
APT::Install-Suggests "false";
APT::AutoRemove::RecommendsImportant "false";
APT::AutoRemove::SuggestsImportant "false";
Acquire::Languages "none";
Acquire::CompressionTypes::Order:: "gz";
Acquire::CompressionTypes::Order:: "xz";
Acquire::CompressionTypes::Order:: "bz2";
APT_EOF

# 16. Plymouth
plymouth-set-default-theme spinner 2>/dev/null || true

# 17. APT cleanup
apt clean
rm -rf /var/lib/apt/lists/*
mkdir -p /var/lib/apt/lists/partial

# 18. Remove docs
find /usr/share/doc -type f ! -name "copyright" -delete 2>/dev/null || true
find /usr/share/doc -type d -empty -delete 2>/dev/null || true
rm -rf /usr/share/info/* 2>/dev/null || true

# 19. Compress man pages
find /usr/share/man -type f -name "*.[0-9]" -exec gzip -9 {} \; 2>/dev/null || true

# 20. Temp cleanup
rm -rf /tmp/* /var/tmp/* 2>/dev/null || true
mkdir -p /tmp /var/tmp
chmod 1777 /tmp /var/tmp

echo "Chroot customization complete"
CHROOT_EOF

chmod +x squashfs-root/chroot-customize.sh

# Enter chroot
echo "Entering chroot for customization..."
chroot squashfs-root /chroot-customize.sh

# Cleanup chroot script
rm squashfs-root/chroot-customize.sh

# ============================================================
# STEP 4: APPLY THEME & CONFIGS
# ============================================================
echo -e "${BLUE}=== Step 4: Apply Theme & Configs ===${NC}"

# Theme
mkdir -p squashfs-root/usr/share/icewm/themes/OMNIS
cp -r "$PROJECT_ROOT/branding/themes/OMNIS/"* squashfs-root/usr/share/icewm/themes/OMNIS/

# IceWM configs
cp "$PROJECT_ROOT/desktop/icewm/preferences" squashfs-root/etc/icewm/
cp "$PROJECT_ROOT/desktop/icewm/toolbar" squashfs-root/etc/icewm/
cp "$PROJECT_ROOT/desktop/icewm/menu" squashfs-root/etc/icewm/
cp "$PROJECT_ROOT/desktop/icewm/keys" squashfs-root/etc/icewm/
cp "$PROJECT_ROOT/desktop/icewm/winoptions" squashfs-root/etc/icewm/

# User skeleton
mkdir -p squashfs-root/etc/skel/.icewm
cp "$PROJECT_ROOT/desktop/icewm/preferences" squashfs-root/etc/skel/.icewm/
cp "$PROJECT_ROOT/desktop/icewm/toolbar" squashfs-root/etc/skel/.icewm/
cp "$PROJECT_ROOT/desktop/icewm/menu" squashfs-root/etc/skel/.icewm/
cp "$PROJECT_ROOT/desktop/icewm/keys" squashfs-root/etc/skel/.icewm/
cp "$PROJECT_ROOT/desktop/icewm/winoptions" squashfs-root/etc/skel/.icewm/

# Alacritty
cp "$PROJECT_ROOT/desktop/terminal/alacritty.yml" squashfs-root/etc/alacritty.yml
mkdir -p squashfs-root/etc/skel/.config/alacritty
cp "$PROJECT_ROOT/desktop/terminal/alacritty.yml" squashfs-root/etc/skel/.config/alacritty/alacritty.yml

# Rofi
mkdir -p squashfs-root/usr/share/rofi/themes
cp "$PROJECT_ROOT/desktop/launcher/rofi.rasi" squashfs-root/usr/share/rofi/themes/OMNIS.rasi
mkdir -p squashfs-root/etc/skel/.config/rofi
cp "$PROJECT_ROOT/desktop/launcher/rofi.rasi" squashfs-root/etc/skel/.config/rofi/OMNIS.rasi

# Dunst
mkdir -p squashfs-root/etc/dunst
cat > squashfs-root/etc/dunst/dunstrc << 'DUNST_EOF'
[global]
    monitor = 0
    follow = mouse
    geometry = "350x5-20+20"
    indicate_hidden = yes
    shrink = no
    transparency = 0
    separator_height = 1
    padding = 12
    horizontal_padding = 16
    frame_width = 1
    frame_color = "#8B0000"
    separator_color = frame
    sort = yes
    idle_threshold = 120
    font = Inter 10
    markup = full
    format = "<b>%s</b>\n%b"
    alignment = left
    show_age_threshold = 60
    word_wrap = yes
    ignore_newline = no
    stack_duplicates = true
    hide_duplicate_count = false
    show_indicators = yes
    icon_position = left
    min_icon_size = 32
    max_icon_size = 64
    icon_path = /usr/share/icons/Papirus-Dark:/usr/share/icons/hicolor

[urgency_low]
    background = "#0D0D0D"
    foreground = "#E8E8E8"
    frame_color = "#8B0000"
    timeout = 5

[urgency_normal]
    background = "#1A1A1A"
    foreground = "#E8E8E8"
    frame_color = "#8B0000"
    timeout = 8

[urgency_critical]
    background = "#0D0000"
    foreground = "#FF2400"
    frame_color = "#FF2400"
    timeout = 0
DUNST_EOF
mkdir -p squashfs-root/etc/skel/.config/dunst
cp squashfs-root/etc/dunst/dunstrc squashfs-root/etc/skel/.config/dunst/dunstrc

# Picom
mkdir -p squashfs-root/etc/xdg
cat > squashfs-root/etc/xdg/picom.conf << 'PICOM_EOF'
backend = "glx";
vsync = true;
shadow = true;
no-dock-shadow = true;
no-dnd-shadow = true;
clear-shadow = true;
shadow-radius = 8;
shadow-offset-x = -4;
shadow-offset-y = -4;
shadow-opacity = 0.3;
shadow-exclude = [
    "class_g = 'rofi'",
    "class_g = 'dunst'",
    "class_g = 'Alacritty'",
    "_GTK_FRAME_EXTENTS@:c"
];
fading = true;
fade-in-step = 0.05;
fade-out-step = 0.05;
fade-delta = 4;
no-fading-openclose = true;
inactive-opacity = 0.95;
active-opacity = 1.0;
frame-opacity = 1.0;
inactive-opacity-override = false;
vsync = true;
glx-no-stencil = true;
glx-copy-from-front = false;
glx-use-copysubbuffermesa = true;
mark-wmwin-focused = true;
mark-ovredir-focused = true;
detect-rounded-corners = true;
detect-client-opacity = true;
refresh-rate = 0;
PICOM_EOF
mkdir -p squashfs-root/etc/skel/.config/picom
cp squashfs-root/etc/xdg/picom.conf squashfs-root/etc/skel/.config/picom.conf

# LightDM
mkdir -p squashfs-root/etc/lightdm
cat > squashfs-root/etc/lightdm/lightdm-gtk-greeter.conf << 'LIGHTDM_EOF'
[greeter]
theme-name = Adwaita-dark
icon-theme-name = Papirus-Dark
font-name = Inter 10
background = #0D0D0D
panel-position = bottom
clock-format = %H:%M  %a %d %b
indicators = ~host;~spacer;~clock;~spacer;~session;~a11y;~power
LIGHTDM_EOF

# OMNIS Apps - Desktop Entries
mkdir -p squashfs-root/usr/share/applications

cat > squashfs-root/usr/share/applications/omnis-audio.desktop << 'DESKTOP_EOF'
[Desktop Entry]
Type=Application
Name=OMNIS Audio
Comment=Minimalist audio player
Exec=omnis-audio
Icon=audio-x-generic
Terminal=false
Categories=AudioVideo;Audio;Player;
StartupNotify=true
DESKTOP_EOF

cat > squashfs-root/usr/share/applications/omnis-image.desktop << 'DESKTOP_EOF'
[Desktop Entry]
Type=Application
Name=OMNIS Image
Comment=Minimalist image viewer
Exec=omnis-image
Icon=image-x-generic
Terminal=false
Categories=Graphics;Viewer;
StartupNotify=true
DESKTOP_EOF

cat > squashfs-root/usr/share/applications/omnis-docs.desktop << 'DESKTOP_EOF'
[Desktop Entry]
Type=Application
Name=OMNIS Docs
Comment=Document viewer (PDF, TXT, EPUB)
Exec=omnis-docs
Icon=applications-office
Terminal=false
Categories=Office;Viewer;
StartupNotify=true
DESKTOP_EOF

cat > squashfs-root/usr/share/applications/omnis-calc.desktop << 'DESKTOP_EOF'
[Desktop Entry]
Type=Application
Name=OMNIS Calc
Comment=Scientific & Programmer calculator
Exec=omnis-calc
Icon=accessories-calculator
Terminal=false
Categories=Education;Math;
StartupNotify=true
DESKTOP_EOF

cat > squashfs-root/usr/share/applications/omnis-notes.desktop << 'DESKTOP_EOF'
[Desktop Entry]
Type=Application
Name=OMNIS Notes
Comment=Markdown notes with search & tags
Exec=omnis-notes
Icon=note
Terminal=false
Categories=Office;Utility;
StartupNotify=true
DESKTOP_EOF

cat > squashfs-root/usr/share/applications/omnis-link.desktop << 'DESKTOP_EOF'
[Desktop Entry]
Type=Application
Name=OMNIS Link
Comment=Device link manager (Syncthing, KDE Connect, Barrier)
Exec=omnis-link
Icon=network-workgroup
Terminal=false
Categories=Settings;Network;
StartupNotify=true
DESKTOP_EOF

cat > squashfs-root/usr/share/applications/omnis-control.desktop << 'DESKTOP_EOF'
[Desktop Entry]
Type=Application
Name=OMNIS Control
Comment=Quick settings panel
Exec=omnis-control
Icon=preferences-system
Terminal=false
Categories=Settings;System;
StartupNotify=true
DESKTOP_EOF

cat > squashfs-root/usr/share/applications/omnis-monitor.desktop << 'DESKTOP_EOF'
[Desktop Entry]
Type=Application
Name=OMNIS Monitor
Comment=System monitor dashboard
Exec=omnis-monitor
Icon=utilities-system-monitor
Terminal=false
Categories=System;Monitor;
StartupNotify=true
DESKTOP_EOF

cat > squashfs-root/usr/share/applications/omnis-optimize.desktop << 'DESKTOP_EOF'
[Desktop Entry]
Type=Application
Name=OMNIS Optimize
Comment=One-click performance profiles
Exec=omnis-optimize
Icon=system-run
Terminal=false
Categories=Settings;System;
StartupNotify=true
DESKTOP_EOF

cat > squashfs-root/usr/share/applications/omnis-dash.desktop << 'DESKTOP_EOF'
[Desktop Entry]
Type=Application
Name=OMNIS Dash
Comment=Dashboard & application launcher
Exec=omnis-dash
Icon=applications-accessories
Terminal=false
Categories=System;Launcher;
StartupNotify=true
DESKTOP_EOF

# Build OMNIS Apps (Rust)
echo "Building OMNIS apps..."
cd "$PROJECT_ROOT/apps"
for app in omnis-audio omnis-image omnis-docs omnis-calc omnis-notes omnis-link omnis-control omnis-monitor omnis-optimize omnis-dash; do
    if [ -d "$app" ] && [ -f "$app/Cargo.toml" ]; then
        echo "Building $app..."
        cd "$app"
        cargo build --release 2>&1 | tail -20
        if [ -f "target/release/$app" ]; then
            cp "target/release/$app" "$PROJECT_ROOT/build/squashfs-root/usr/local/bin/"
            echo "Installed $app"
        else
            echo "Warning: $app build failed"
        fi
        cd "$PROJECT_ROOT/apps"
    fi
done

# Plymouth
plymouth-set-default-theme spinner 2>/dev/null || true

# Default theme
echo 'Theme="OMNIS"' > squashfs-root/etc/icewm/theme

echo -e "${GREEN}âœ“ Theme & configs applied${NC}"

# ============================================================
# STEP 5: CLEANUP CHROOT MOUNTS
# ============================================================
echo -e "${BLUE}=== Step 5: Cleanup Chroot ===${NC}"

umount squashfs-root/dev squashfs-root/proc squashfs-root/sys squashfs-root/run 2>/dev/null || true

rm -f squashfs-root/chroot-customize.sh

echo -e "${GREEN}âœ“ Chroot cleaned up${NC}"

# ============================================================
# STEP 6: REPACKAGE SQUASHFS
# ============================================================
echo -e "${BLUE}=== Step 6: Repackage Squashfs ===${NC}"

rm -f iso/antiX/linuxfs

echo "Creating compressed filesystem (this takes a few minutes)..."
mksquashfs squashfs-root iso/antiX/linuxfs \
    -comp xz -Xbcj x86 -b 1M -noappend -processors 2

echo -e "${GREEN}âœ“ Squashfs created${NC}"

# ============================================================
# STEP 7: UPDATE ISO METADATA
# ============================================================
echo -e "${BLUE}=== Step 7: Update ISO Metadata ===${NC}"

echo "OMNIS OS 1.0.0 $(date +%Y%m%d)" > iso/antiX/version

# Update boot labels
if [ -f iso/boot/grub/grub.cfg ]; then
    sed -i 's/antiX/OMNIS OS/g' iso/boot/grub/grub.cfg
fi
if [ -f iso/boot/syslinux/syslinux.cfg ]; then
    sed -i 's/antiX/OMNIS OS/g' iso/boot/syslinux/syslinux.cfg
fi
if [ -f iso/isolinux/isolinux.cfg ]; then
    sed -i 's/antiX/OMNIS OS/g' iso/isolinux/isolinux.cfg
fi

echo -e "${GREEN}âœ“ ISO metadata updated${NC}"

# ============================================================
# STEP 8: BUILD FINAL ISO
# ============================================================
echo -e "${BLUE}=== Step 8: Build Final ISO ===${NC}"

TIMESTAMP=$(date +%Y%m%d)
VERSION="1.0.0"
ISO_NAME="OMNIS-os-1.0.0-${TIMESTAMP}-amd64.iso"
OUTPUT_ISO="$RELEASE_DIR/${ISO_NAME}"

echo "Building ISO: $ISO_NAME"

xorriso -as mkisofs \
    -iso-level 3 \
    -full-iso9660-filenames \
    -volid "OMNIS_OS" \
    -publisher "OMNIS OS" \
    -preparer "Built on $(date)" \
    -J -joliet-long -rational-rock \
    -output "$OUTPUT_ISO" \
    -eltorito-boot boot/grub/efi.img \
    -no-emul-boot -boot-load-size 4 -boot-info-table \
    --eltorito-catalog boot/grub/boot.cat \
    --grub2-boot-info \
    --grub2-mbr /usr/lib/grub/i386-pc/boot_hybrid.img \
    -partition_offset 16 \
    -m ".git" -m ".gitignore" \
    iso/

echo -e "${GREEN}âœ“ ISO built: $OUTPUT_ISO${NC}"

# ============================================================
# STEP 9: VERIFY ISO
# ============================================================
echo -e "${BLUE}=== Step 9: Verify ISO ===${NC}"

cd "$RELEASE_DIR"

sha256sum "$ISO_NAME" > SHA256SUMS
echo "SHA256: $(cat SHA256SUMS | cut -d' ' -f1)"

ISO_SIZE=$(du -h "$ISO_NAME" | cut -f1)
echo "ISO Size: $ISO_SIZE"

echo -e "${GREEN}âœ“ ISO created successfully${NC}"
echo ""
echo "=== BUILD COMPLETE ==="
echo "ISO: $OUTPUT_ISO"
echo "SHA256: $(cat SHA256SUMS | cut -d' ' -f1)"
echo "Size: $ISO_SIZE"

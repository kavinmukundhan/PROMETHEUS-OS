#!/bin/bash
set -euo pipefail

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

# Dynamic project root determination
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
BUILD_DIR="$PROJECT_ROOT/build"
RELEASE_DIR="$PROJECT_ROOT/release"
ASSETS_DIR="$PROJECT_ROOT/assets"

ANTIX_ISO="$ASSETS_DIR/antiX-23.2_x64-full.iso"
TIMESTAMP=$(date +%Y%m%d)
VERSION="1.0.0"
ISO_NAME="OMNIS-os-${VERSION}-${TIMESTAMP}-amd64.iso"
OUTPUT_ISO="$RELEASE_DIR/${ISO_NAME}"

# Cleanup trap for chroot mounts
cleanup() {
    echo -e "${YELLOW}Cleaning up mounts...${NC}"
    umount -l squashfs-root/dev/pts 2>/dev/null || true
    umount -l squashfs-root/dev 2>/dev/null || true
    umount -l squashfs-root/proc 2>/dev/null || true
    umount -l squashfs-root/sys 2>/dev/null || true
    umount -l squashfs-root/run 2>/dev/null || true
}
trap cleanup EXIT

echo -e "${BLUE}=== OMNIS OS ISO Build ===${NC}"
echo "Version: $VERSION"
echo "Timestamp: $TIMESTAMP"
echo "Output: $OUTPUT_ISO"
echo ""

echo -e "${BLUE}=== Pre-Build Checks ===${NC}"

if [ "$EUID" -ne 0 ]; then
    echo -e "${RED}This script must run as root${NC}"
    exit 1
fi

if [ ! -f "$ANTIX_ISO" ]; then
    echo -e "${RED}antiX ISO not found: $ANTIX_ISO${NC}"
    exit 1
fi
echo -e "${GREEN}✓ antiX ISO found${NC}"

for tool in xorriso mksquashfs unsquashfs rsync; do
    if ! command -v $tool &> /dev/null; then
        echo -e "${RED}Missing tool: $tool${NC}"
        exit 1
    fi
done
echo -e "${GREEN}✓ Build tools available${NC}"

AVAILABLE=$(df "$PROJECT_ROOT" | tail -1 | awk '{print $4}')
AVAILABLE_GB=$((AVAILABLE / 1024 / 1024))
if [ $AVAILABLE_GB -lt 15 ]; then
    echo -e "${RED}Insufficient disk space: ${AVAILABLE_GB} GB${NC}"
    exit 1
fi
echo -e "${GREEN}✓ Disk space OK${NC}"

echo -e "${BLUE}=== Step 1: Extract Base ISO ===${NC}"

cd "$PROJECT_ROOT"
rm -rf build
mkdir -p build/iso
cd build

echo "Extracting antiX ISO..."
xorriso -osirrox on -indev "$ANTIX_ISO" -extract / iso

echo "Extracting squashfs filesystem..."
mkdir -p squashfs-root
unsquashfs -d squashfs-root iso/antiX/linuxfs

echo -e "${GREEN}✓ Base system extracted${NC}"

echo -e "${BLUE}=== Step 2: Prepare Chroot ===${NC}"

mount --bind /dev squashfs-root/dev
mount --bind /dev/pts squashfs-root/dev/pts
mount --bind /proc squashfs-root/proc
mount --bind /sys squashfs-root/sys
mount --bind /run squashfs-root/run

# Handle dangling resolv.conf symlink
# Set antiX's own file aside: the build host's DNS must not ship in the image.
if [ -e squashfs-root/etc/resolv.conf ] || [ -L squashfs-root/etc/resolv.conf ]; then
    mv squashfs-root/etc/resolv.conf resolv.conf.antix
fi
cp /etc/resolv.conf squashfs-root/etc/resolv.conf

# Stage the OMNIS app sources for an in-chroot build (see Step 3). Building
# inside the chroot, rather than on the CI runner, matches the target
# rootfs's glibc/GTK4/libadwaita ABI - a binary built on the runner's newer
# Ubuntu base is not guaranteed to run on this Debian bookworm image.
mkdir -p squashfs-root/opt/omnis-build
cp -r "$PROJECT_ROOT/apps" squashfs-root/opt/omnis-build/apps

echo -e "${GREEN}✓ Chroot prepared${NC}"

echo -e "${BLUE}=== Step 3: Customize System (Chroot) ===${NC}"

cat > squashfs-root/chroot-customize.sh << 'CHROOT_EOF'
#!/bin/bash
set -euo pipefail
set -x

export DEBIAN_FRONTEND=noninteractive

echo "DEBUG: Starting chroot customization"
echo "omnis" > /etc/hostname

# Rebrand the distro identity read by neofetch, lightdm, and anything else
# that consults /etc/os-release. ID/ID_LIKE/VERSION_* are left untouched so
# package-manager and compatibility checks that key off Debian still work.
sed -i -E 's/^PRETTY_NAME=.*/PRETTY_NAME="OMNIS OS"/; s/^NAME=.*/NAME="OMNIS OS"/' /etc/os-release

# Qt apps (pcmanfm-qt, qpdfview, pavucontrol-qt) only pick up the qt5ct
# theme/palette shipped below if they're told to use it as their platform theme.
echo "QT_QPA_PLATFORMTHEME=qt5ct" >> /etc/environment

cat > /etc/apt/sources.list << 'APT_EOF'
deb http://deb.debian.org/debian bookworm main contrib non-free non-free-firmware
deb http://deb.debian.org/debian bookworm-updates main contrib non-free non-free-firmware
deb http://security.debian.org/debian-security bookworm-security main contrib non-free non-free-firmware
APT_EOF

# antiX repo already exists in /etc/apt/sources.list.d/antix.list from base system
# Use it as-is (already has correct key).

# Hold kernel packages to prevent version skew (critical for boot)
apt-mark hold linux-image-amd64 linux-headers-amd64 linux-libc-dev 2>/dev/null || true

# Fix hash sum mismatches by using --fix-missing and retrying
for i in 1 2 3 4 5; do
    apt update && break || {
        echo "DEBUG: apt update failed, attempt $i/5 - cleaning and retrying"
        rm -rf /var/lib/apt/lists/*
        mkdir -p /var/lib/apt/lists/partial
        sleep 3
    }
done

# Kernel is already in the base antiX squashfs - skip reinstall
# Install packages with --fix-missing to handle hash sum mismatches
# Exclude packages with known hash mismatches from la.mxrepo.com
apt install -y --no-install-recommends --fix-missing \
    firmware-linux \
    firmware-linux-nonfree \
    intel-microcode \
    sysvinit-core \
    runit \
    initramfs-tools \
    xserver-xorg \
    xserver-xorg-video-intel \
    xserver-xorg-video-fbdev \
    xserver-xorg-input-libinput \
    icewm \
    pcmanfm-qt \
    alacritty \
    firefox-esr \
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
    neofetch \
    feh \
    pavucontrol-qt \
    pulseaudio \
    pulseaudio-utils \
    alsa-utils \
    wireguard-tools \
    zram-tools \
    clipit \
    flameshot \
    baobab \
    synaptic \
    fonts-jetbrains-mono \
    fonts-inter \
    papirus-icon-theme \
    bibata-cursor-theme \
    lightdm \
    lightdm-gtk-greeter \
    zram-tools \
    intel-microcode \
    libgtk-4-1 \
    libadwaita-1-0 \
    gstreamer1.0-plugins-base \
    gstreamer1.0-plugins-good \
    gstreamer1.0-plugins-bad \
    gstreamer1.0-plugins-ugly \
    gstreamer1.0-pulseaudio \
    qt5ct \
    libreoffice-writer \
    libreoffice-calc \
    libreoffice-impress \
    libreoffice-draw \
    libreoffice-math \
    libreoffice-gtk3 \
    libreoffice-style-sifr \
    webext-ublock-origin-firefox \
    netsurf-gtk \
    xdotool \
    gnome-keyring \
    pocketsphinx \
    pocketsphinx-en-us \
    libnotify-bin \
    libnss3 \
    libgbm1 \
    libasound2 \
    libgtk-3-0

# --- Build the OMNIS apps, in-chroot (matching glibc/GTK4/libadwaita ABI) ---
# Toolchain is build-only: everything apt-installs here is purged again below
# once the binaries are copied out, so it doesn't bloat the final image.
OMNIS_APPS="omnis-audio omnis-notes omnis-calc omnis-monitor omnis-dash"

# NOTE: Debian bookworm's apt `rustc` package is 1.63.0, too old for the
# gtk4-rs/glib/libadwaita/gstreamer-player crate versions these apps use.
# Install a current stable toolchain via rustup instead; it's removed below
# along with everything else in this block once the binaries are built.
BUILD_DEPS="curl ca-certificates build-essential pkg-config libgtk-4-dev
    libadwaita-1-dev libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev
    libgstreamer-plugins-bad1.0-dev"
# Only purge afterwards what antiX did not already ship.
BUILD_ADDED=""
for pkg in $BUILD_DEPS; do
    dpkg-query -W -f='${Status}' "$pkg" 2>/dev/null | grep -q "ok installed" || BUILD_ADDED="$BUILD_ADDED $pkg"
done
# antiX's linux-libc-dev comes down as an empty file from its mirror every time.
# It only supplies kernel headers for compiling, so take Debian's instead.
printf 'Package: linux-libc-dev\nPin: origin la.mxrepo.com\nPin-Priority: -1\n' \
    > /etc/apt/preferences.d/omnis-build-headers
# The antiX mirror sometimes returns an empty file (hash mismatch), so fetch
# everything first, with retries, and only then install.
for attempt in 1 2 3 4 5; do
    apt-get -o Acquire::Retries=5 install -y --no-install-recommends --download-only $BUILD_DEPS && break
    [ "$attempt" -lt 5 ] || { echo "ERROR: could not download build dependencies"; exit 1; }
    sleep $((attempt * 30))
    apt-get update
done
apt-get install -y --no-install-recommends $BUILD_DEPS

export RUSTUP_HOME=/opt/omnis-build/rustup
export CARGO_HOME=/opt/omnis-build/cargo
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- \
    -y --default-toolchain stable --profile minimal --no-modify-path
# shellcheck disable=SC1091
. "$CARGO_HOME/env"

BUILD_OK=""
BUILD_FAILED=""
for app in $OMNIS_APPS; do
    echo "DEBUG: Building $app"
    if (cd "/opt/omnis-build/apps/$app" && "$CARGO_HOME/bin/cargo" build --release); then
        install -m 755 "/opt/omnis-build/apps/$app/target/release/$app" "/usr/local/bin/$app"
        BUILD_OK="$BUILD_OK $app"
    else
        echo "WARNING: $app failed to build - the build will stop after trying the rest"
        BUILD_FAILED="$BUILD_FAILED $app"
    fi
done
echo "DEBUG: apps built OK:$BUILD_OK"
echo "DEBUG: apps failed:${BUILD_FAILED:- (none)}"
# A missing app is a broken image, not a warning.
[ -z "$BUILD_FAILED" ] || exit 1

rm -f /etc/apt/preferences.d/omnis-build-headers

# Remove the build toolchain and sources; keep only the installed binaries.
[ -z "$BUILD_ADDED" ] || apt purge -y $BUILD_ADDED || true
apt autoremove -y
rm -rf /opt/omnis-build /root/.cargo /root/.rustup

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

# Disable services using sysvinit (antiX uses sysvinit, not systemd)
for svc in bluetooth cups avahi-daemon modemmanager pppd-dns saned speech-dispatcher; do
    update-rc.d -f "$svc" remove 2>/dev/null || true
done

cat > /etc/default/zramswap << 'ZRAM_EOF'
ZRAM_PERCENT=75
ZRAM_PRIORITY=100
ZRAM_ALGO=zstd
ZRAM_STREAMS=4
ZRAM_EOF
# Enable zramswap via sysvinit
update-rc.d zramswap enable 2>/dev/null || true

cat > /etc/sysctl.d/99-prometheus-swap.conf << 'SYSCTL_EOF'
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

cat > /etc/udev/rules.d/60-ioscheduler.rules << 'UDEV_EOF'
ACTION=="add|change", KERNEL=="sd[a-z]", ATTR{queue/rotational}=="1", ATTR{queue/scheduler}="bfq"
ACTION=="add|change", KERNEL=="sd[a-z]", ATTR{queue/rotational}=="1", ATTR{queue/read_ahead_kb}="1024"
ACTION=="add|change", KERNEL=="sd[a-z]", ATTR{queue/rotational}=="1", ATTR{queue/write_cache}="write back"
UDEV_EOF

sed -i 's/^GRUB_TIMEOUT=.*/GRUB_TIMEOUT=2/' /etc/default/grub
sed -i 's/^GRUB_CMDLINE_LINUX_DEFAULT=.*/GRUB_CMDLINE_LINUX_DEFAULT="quiet splash loglevel=3 intel_idle.max_cstate=1 processor.max_cstate=1"/' /etc/default/grub
update-grub

cat > /etc/apt/apt.conf.d/99prometheus << 'APT_EOF'
APT::Install-Recommends "false";
APT::Install-Suggests "false";
APT::AutoRemove::RecommendsImportant "false";
APT::AutoRemove::SuggestsImportant "false";
Acquire::Languages "none";
Acquire::CompressionTypes::Order:: "gz";
Acquire::CompressionTypes::Order:: "xz";
Acquire::CompressionTypes::Order:: "bz2";
APT_EOF

# antiX uses sysvinit + runit, not systemd
# Configure log rotation for sysvinit systems
cat > /etc/logrotate.d/prometheus << 'LOGROTATE_EOF'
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
        /etc/init.d/rsyslog reload > /dev/null 2>&1 || true
    endscript
}
LOGROTATE_EOF

sed -i '/^# en_US.UTF-8/s/^# //' /etc/locale.gen
locale-gen

cat > /etc/modprobe.d/prometheus-blacklist.conf << 'BLACKLIST_EOF'
blacklist btusb
blacklist bluetooth
blacklist bnep
blacklist rfcomm
blacklist hid_logitech_hidpp
blacklist hid_logitech_dj
BLACKLIST_EOF

cat > /etc/modprobe.d/i915-baytrail.conf << 'I915_EOF'
options i915 enable_rc6=0 enable_fbc=0 semaphores=1
I915_EOF

# Skip plymouth - depends on systemd, antiX uses sysvinit

apt clean
rm -rf /var/lib/apt/lists/*
mkdir -p /var/lib/apt/lists/partial

find /usr/share/doc -type f ! -name "copyright" -delete 2>/dev/null || true
find /usr/share/doc -type d -empty -delete 2>/dev/null || true
rm -rf /usr/share/info/* 2>/dev/null || true

find /usr/share/man -type f -name "*.[0-9]" -exec gzip -9 {} \; 2>/dev/null || true

rm -rf /tmp/* /var/tmp/* 2>/dev/null || true
mkdir -p /tmp /var/tmp
chmod 1777 /tmp /var/tmp

echo "Chroot customization complete"
CHROOT_EOF

chmod +x squashfs-root/chroot-customize.sh

echo "Entering chroot for customization..."
echo "DEBUG: Checking chroot script..."
ls -la squashfs-root/chroot-customize.sh
head -5 squashfs-root/chroot-customize.sh

echo "DEBUG: Entering chroot..."
# Start from a clean environment: the host's USER (e.g. CI's "runner") leaks
# into antiX's menu triggers otherwise and crashes dpkg inside the chroot.
env -i HOME=/root USER=root LOGNAME=root TERM=dumb \
    PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin \
    DEBIAN_FRONTEND=noninteractive \
    chroot squashfs-root /chroot-customize.sh || {
    echo -e "${RED}Chroot customization failed with exit code $?${NC}"
    exit 1
}

rm squashfs-root/chroot-customize.sh

echo -e "${BLUE}=== Step 4: Apply Theme & Configs ===${NC}"

# Create target directories
mkdir -p squashfs-root/usr/share/icewm/themes/OMNIS
mkdir -p squashfs-root/etc/icewm
mkdir -p squashfs-root/etc/skel/.icewm
mkdir -p squashfs-root/etc/skel/.config/alacritty
mkdir -p squashfs-root/usr/share/rofi/themes
mkdir -p squashfs-root/etc/skel/.config/rofi
mkdir -p squashfs-root/etc/dunst
mkdir -p squashfs-root/etc/skel/.config/dunst
mkdir -p squashfs-root/etc/xdg
mkdir -p squashfs-root/etc/skel/.config/picom
mkdir -p squashfs-root/etc/lightdm
mkdir -p squashfs-root/usr/share/backgrounds/omnis
mkdir -p squashfs-root/usr/share/omnis/branding
mkdir -p squashfs-root/etc/skel/.config/neofetch
mkdir -p squashfs-root/usr/share/qt5ct/colors
mkdir -p squashfs-root/etc/skel/.config/qt5ct

# Create dunst config FIRST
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

# Create picom config FIRST
cat > squashfs-root/etc/xdg/picom.conf << 'PICOM_EOF'
backend = "glx"
vsync = true
shadow = true
no-dock-shadow = true
no-dnd-shadow = true
clear-shadow = true
shadow-radius = 8
shadow-offset-x = -4
shadow-offset-y = -4
shadow-opacity = 0.3
shadow-exclude = [
    "class_g = 'rofi'",
    "class_g = 'dunst'",
    "class_g = 'Alacritty'",
    "_GTK_FRAME_EXTENTS@:c"
]
fading = true
fade-in-step = 0.05
fade-out-step = 0.05
fade-delta = 4
no-fading-openclose = true
inactive-opacity = 0.95
active-opacity = 1.0
frame-opacity = 1.0
inactive-opacity-override = false
vsync = true
glx-no-stencil = true
glx-copy-from-front = false
glx-use-copysubbuffermesa = true
mark-wmwin-focused = true
mark-ovredir-focused = true
detect-rounded-corners = true
detect-client-opacity = true
refresh-rate = 0
PICOM_EOF

# Copy theme
cp -r "$PROJECT_ROOT/branding/themes/omnis/"* squashfs-root/usr/share/icewm/themes/OMNIS/

# Copy IceWM configs
cp "$PROJECT_ROOT/desktop/icewm/preferences" squashfs-root/etc/icewm/
cp "$PROJECT_ROOT/desktop/icewm/toolbar" squashfs-root/etc/icewm/
cp "$PROJECT_ROOT/desktop/icewm/menu" squashfs-root/etc/icewm/
cp "$PROJECT_ROOT/desktop/icewm/keys" squashfs-root/etc/icewm/
cp "$PROJECT_ROOT/desktop/icewm/winoptions" squashfs-root/etc/icewm/

# Copy to skel
cp "$PROJECT_ROOT/desktop/icewm/preferences" squashfs-root/etc/skel/.icewm/
cp "$PROJECT_ROOT/desktop/icewm/toolbar" squashfs-root/etc/skel/.icewm/
cp "$PROJECT_ROOT/desktop/icewm/menu" squashfs-root/etc/skel/.icewm/
cp "$PROJECT_ROOT/desktop/icewm/keys" squashfs-root/etc/skel/.icewm/
cp "$PROJECT_ROOT/desktop/icewm/winoptions" squashfs-root/etc/skel/.icewm/

# Alacritty
cp "$PROJECT_ROOT/desktop/terminal/alacritty.yml" squashfs-root/etc/alacritty.yml
cp "$PROJECT_ROOT/desktop/terminal/alacritty.yml" squashfs-root/etc/skel/.config/alacritty/alacritty.yml

# Rofi
cp "$PROJECT_ROOT/desktop/launcher/rofi.rasi" squashfs-root/usr/share/rofi/themes/OMNIS.rasi
cp "$PROJECT_ROOT/desktop/launcher/rofi.rasi" squashfs-root/etc/skel/.config/rofi/OMNIS.rasi

# Dunst (copy after creating)
cp squashfs-root/etc/dunst/dunstrc squashfs-root/etc/skel/.config/dunst/dunstrc

# Picom (copy after creating)
cp squashfs-root/etc/xdg/picom.conf squashfs-root/etc/skel/.config/picom.conf

# Wallpaper (IceWM desktop, via icewmbg's DesktopBackgroundImage in
# desktop/icewm/preferences) and LightDM greeter, same artwork for both.
cp "$PROJECT_ROOT"/branding/wallpaper/omnis-*.png \
    squashfs-root/usr/share/backgrounds/omnis/

# neofetch: custom ASCII logo shipped system-wide (so it works regardless of
# per-user skel copying), config shipped to skel so new users get it.
cp "$PROJECT_ROOT/branding/neofetch/omnis-ascii.txt" \
    squashfs-root/usr/share/omnis/branding/neofetch-ascii.txt
cp "$PROJECT_ROOT/branding/neofetch/config.conf" \
    squashfs-root/etc/skel/.config/neofetch/config.conf

# Show the banner on interactive shell start (appended, not overwritten -
# Debian's default skel .bashrc already exists and should be kept).
cat >> squashfs-root/etc/skel/.bashrc << 'BASHRC_EOF'

# OMNIS OS: show the system banner in new interactive terminals
if [ -n "$PS1" ] && command -v neofetch >/dev/null 2>&1; then
    neofetch
fi
BASHRC_EOF

# qt5ct: theme Qt apps (pcmanfm-qt, qpdfview, pavucontrol-qt) dark/crimson.
# Needs QT_QPA_PLATFORMTHEME=qt5ct (set in /etc/environment, chroot step) to
# actually be picked up by those apps.
cp "$PROJECT_ROOT/branding/qt5ct/omnis-colors.conf" \
    squashfs-root/usr/share/qt5ct/colors/omnis.conf
cp "$PROJECT_ROOT/branding/qt5ct/qt5ct.conf" \
    squashfs-root/etc/skel/.config/qt5ct/qt5ct.conf

# GTK4 (the OMNIS apps) reads its icon theme from here
mkdir -p squashfs-root/etc/skel/.config/gtk-4.0
printf '[Settings]\ngtk-icon-theme-name=Papirus-Dark\ngtk-font-name=Inter 10\ngtk-application-prefer-dark-theme=0\n' \
    > squashfs-root/etc/skel/.config/gtk-4.0/settings.ini

# LightDM
cat > squashfs-root/etc/lightdm/lightdm-gtk-greeter.conf << 'LIGHTDM_EOF'
[greeter]
theme-name = Adwaita-dark
icon-theme-name = Papirus-Dark
font-name = Inter 10
background = /usr/share/backgrounds/omnis/omnis-wallpaper-greeter.png
panel-position = bottom
clock-format = %H:%M  %a %d %b
indicators = ~host;~spacer;~clock;~spacer;~session;~a11y;~power
LIGHTDM_EOF

rm -f squashfs-root/usr/share/icewm/themes/OMNIS/make_assets.py
echo 'Theme="OMNIS/default.theme"' > squashfs-root/etc/icewm/theme
# a per-user theme file wins over /etc, so set it for new users too
cp squashfs-root/etc/icewm/theme squashfs-root/etc/skel/.icewm/theme

# Firefox: lighter defaults, OMNIS start page and chrome
install -D -m 644 "$PROJECT_ROOT/branding/firefox/policies.json" squashfs-root/etc/firefox/policies/policies.json
install -D -m 644 "$PROJECT_ROOT/branding/firefox/start.html" squashfs-root/usr/share/omnis/start/index.html
# LibreOffice splash
install -m 644 "$PROJECT_ROOT/branding/libreoffice/intro.png" squashfs-root/usr/lib/libreoffice/program/intro.png

# Per-user files go to new users (skel) and to users the base image already has.
for home in squashfs-root/etc/skel squashfs-root/home/*; do
    [ -d "$home" ] || continue
    owner=$(stat -c '%u:%g' "$home")
    ff="$home/.mozilla/firefox"
    if [ ! -f "$ff/profiles.ini" ]; then
        mkdir -p "$ff"
        printf '[General]\nStartWithLastProfile=1\n\n[Profile0]\nName=omnis\nIsRelative=1\nPath=omnis.default-esr\nDefault=1\n' > "$ff/profiles.ini"
    fi
    sed -n 's/^Path=//p' "$ff/profiles.ini" | while read -r profile; do
        install -D -m 644 "$PROJECT_ROOT/branding/firefox/userChrome.css" "$ff/$profile/chrome/userChrome.css"
    done
    install -D -m 644 "$PROJECT_ROOT/branding/libreoffice/registrymodifications.xcu" \
        "$home/.config/libreoffice/4/user/registrymodifications.xcu"
    install -D -m 644 "$PROJECT_ROOT/branding/libreoffice/gtk3.css" "$home/.config/gtk-3.0/gtk.css"
    ini="$home/.config/gtk-3.0/settings.ini"
    [ -f "$ini" ] || printf '[Settings]\n' > "$ini"
    sed -i '/^gtk-application-prefer-dark-theme/d; /^\[Settings\]/a gtk-application-prefer-dark-theme=1' "$ini"
    chown -R "$owner" "$home/.mozilla" "$home/.config"
done

# Freefall, preinstalled. It runs as the logged-in user and starts only when asked.
cp -r "$PROJECT_ROOT/freefall" squashfs-root/opt/freefall
chown -R root:root squashfs-root/opt/freefall
chmod -R go-w squashfs-root/opt/freefall
chmod 4755 squashfs-root/opt/freefall/chrome-sandbox  # Chromium's sandbox needs this
ln -s /opt/freefall/freefall squashfs-root/usr/local/bin/freefall
missing=$(chroot squashfs-root ldd /opt/freefall/freefall | grep 'not found' || true)
if [ -n "$missing" ]; then
    echo -e "${RED}Freefall is missing libraries:${NC}\n$missing"
    exit 1
fi
install -D -m 644 "$PROJECT_ROOT/freefall.png" squashfs-root/usr/share/pixmaps/freefall.png
mkdir -p squashfs-root/usr/share/applications
printf '[Desktop Entry]\nType=Application\nName=Freefall\nComment=Control your desktop by voice or text\nExec=freefall\nIcon=freefall\nTerminal=false\nCategories=Utility;\n' \
    > squashfs-root/usr/share/applications/freefall.desktop

# antiX draws its own wallpaper and conky panel on top of ours. Turn them off
# in its session settings, and apply ours after its session has started.
install -m 755 "$PROJECT_ROOT/desktop/session/omnis-wallpaper" squashfs-root/usr/local/bin/omnis-wallpaper
install -m 755 "$PROJECT_ROOT/desktop/session/omnis-wake" squashfs-root/usr/local/bin/omnis-wake
install -D -m 644 -t squashfs-root/usr/share/omnis/wake "$PROJECT_ROOT"/desktop/wake/*
wall=/usr/share/backgrounds/omnis/omnis-blossom.png
for dir in squashfs-root/etc/desktop-session squashfs-root/etc/skel/.desktop-session \
           squashfs-root/home/*/.desktop-session \
           squashfs-root/etc/skel/.icewm squashfs-root/home/*/.icewm; do
    [ -d "$dir" ] || continue
    echo "DEBUG: session settings in $dir: $(ls "$dir" | tr '\n' ' ')"
    for f in desktop-session.conf wallpaper.conf wallpaper-list.conf startup; do
        [ -f "$dir/$f" ] || continue
        echo "DEBUG: --- $dir/$f before ---"
        grep -vE '^[[:space:]]*(#|$)' "$dir/$f" || true
    done
    [ ! -f "$dir/desktop-session.conf" ] || \
        sed -i 's/^LOAD_CONKY=.*/LOAD_CONKY="false"/' "$dir/desktop-session.conf"
    [ ! -f "$dir/wallpaper.conf" ] || \
        sed -i 's/^TYPE=.*/TYPE=static/; s/^STYLE=.*/STYLE=fill/' "$dir/wallpaper.conf"
    [ ! -f "$dir/wallpaper-list.conf" ] || \
        sed -i -E "s|^([^#=[:space:]]+)=.*|\1=$wall|" "$dir/wallpaper-list.conf"
    if [ ! -s "$dir/startup" ]; then
        printf '#!/bin/bash\n' > "$dir/startup"
        chmod 755 "$dir/startup"
        chown --reference="$dir" "$dir/startup"
    fi
    # before any "exit" line, so it always runs
    sed -i '1a /usr/local/bin/omnis-wallpaper \&' "$dir/startup"
    # one session-wide copy: the listener exits if another is already running
    sed -i '1a /usr/local/bin/omnis-wake \&' "$dir/startup"
done

echo -e "${GREEN}✓ Theme & configs applied${NC}"

echo -e "${BLUE}=== Step 5: Cleanup Chroot ===${NC}"

umount squashfs-root/dev/pts squashfs-root/dev squashfs-root/proc squashfs-root/sys squashfs-root/run 2>/dev/null || true

rm -f squashfs-root/chroot-customize.sh

rm -f squashfs-root/etc/resolv.conf
if [ -e resolv.conf.antix ] || [ -L resolv.conf.antix ]; then
    mv resolv.conf.antix squashfs-root/etc/resolv.conf
fi

# antiX networks with connman; a second network manager fights it.
if [ -e squashfs-root/usr/sbin/NetworkManager ]; then
    echo -e "${RED}NetworkManager ended up in the image${NC}"
    exit 1
fi
install -m 755 "$PROJECT_ROOT/desktop/session/omnis-network" squashfs-root/usr/local/bin/omnis-network

echo -e "${GREEN}✓ Chroot cleaned up${NC}"

echo -e "${BLUE}=== Step 6: Repackage Squashfs ===${NC}"

rm -f iso/antiX/linuxfs

echo "Creating compressed filesystem (this takes a few minutes)..."
mksquashfs squashfs-root iso/antiX/linuxfs \
    -comp zstd -Xcompression-level 19 -b 1M -noappend -processors 2

echo -e "${GREEN}✓ Squashfs created${NC}"

echo -e "${BLUE}=== Step 7: Update ISO Metadata ===${NC}"

echo "OMNIS OS ${VERSION} $(date +%Y%m%d)" > iso/antiX/version

# Rebrand boot-menu titles only. Replacing every occurrence of "antiX" can
# also rewrite kernel/initrd paths and identifiers required by the bootloader.
shopt -s nullglob
BOOT_CFGS=(iso/boot/grub/*.cfg iso/boot/isolinux/*.cfg iso/boot/syslinux/*.cfg iso/isolinux/*.cfg)
shopt -u nullglob
for cfg in "${BOOT_CFGS[@]}"; do
    # GRUB: change antiX only in menuentry/submenu titles.
    sed -i -E \
        -e ':g' -e 's/^([[:space:]]*(menuentry|submenu)[[:space:]]+[^\"]*\"[^\"]*)antiX(-[0-9][0-9.]*)?/\1OMNIS OS/; tg' \
        -e ':i' -e 's/^([[:space:]]*MENU[[:space:]]+(LABEL|TITLE)[[:space:]].*)antiX(-[0-9][0-9.]*)?/\1OMNIS OS/I; ti' \
        "$cfg"
done
echo "Boot configs touched: ${#BOOT_CFGS[@]}"

echo -e "${GREEN}✓ ISO metadata updated${NC}"

echo -e "${BLUE}=== Step 8: Build Final ISO ===${NC}"

TIMESTAMP=$(date +%Y%m%d)
ISO_NAME="OMNIS-os-${VERSION}-${TIMESTAMP}-amd64.iso"
OUTPUT_ISO="$RELEASE_DIR/${ISO_NAME}"

mkdir -p "$RELEASE_DIR"
rm -f "$OUTPUT_ISO"

echo "Building ISO: $ISO_NAME"

# Replay antiX's original hybrid MBR, El Torito and EFI boot setup. Rebuilding
# from scratch with mkisofs can omit the hybrid MBR boot code needed by legacy
# BIOS when the ISO is written directly to a USB stick.
XORRISO_MAPS=(-map iso/antiX/linuxfs /antiX/linuxfs -map iso/antiX/version /antiX/version)
for cfg in "${BOOT_CFGS[@]}"; do
    XORRISO_MAPS+=(-map "$cfg" "/${cfg#iso/}")
done

xorriso -indev "$ANTIX_ISO" -outdev "$OUTPUT_ISO" \
    -boot_image any replay \
    -overwrite on \
    "${XORRISO_MAPS[@]}" \
    -commit

echo -e "${GREEN}✓ ISO built: $OUTPUT_ISO${NC}"

echo -e "${BLUE}=== Step 9: Verify ISO ===${NC}"

cd "$RELEASE_DIR"

sha256sum "$ISO_NAME" > SHA256SUMS
echo "SHA256: $(cat SHA256SUMS | cut -d' ' -f1)"

ISO_SIZE=$(du -h "$ISO_NAME" | cut -f1)
echo "ISO Size: $ISO_SIZE"

echo -e "${GREEN}✓ ISO created successfully${NC}"
echo ""
echo "=== BUILD COMPLETE ==="
echo "ISO: $OUTPUT_ISO"
echo "SHA256: $(cat SHA256SUMS | cut -d' ' -f1)"
echo "Size: $ISO_SIZE"
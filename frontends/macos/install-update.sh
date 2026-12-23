#!/bin/sh
# Installs what `te-plugin download-update` left in a folder. The settings window runs it as
# root, behind the administrator prompt (docs/adr/0051-automatic-updates.md). What it writes to
# standard error is what the window shows.
# 用法：install-update.sh <folder> <release|dev>
set -eu
umask 077

HELPER="/Library/Input Methods/TeIME.app/Contents/Helpers/te-plugin"

fail() {
    echo "$1" >&2
    exit 1
}

# A link could name a file that only root can read.
require_file() {
    if [ -L "$1" ] || [ ! -f "$1" ]; then
        fail "找不到下載的 ${1##*/}"
    fi
}

[ "$#" -eq 2 ] || fail "參數不正確"
FOLDER=$1
CHANNEL=$2
case $CHANNEL in
release | dev) ;;
*) fail "更新來源不正確" ;;
esac
require_file "$FOLDER/update.ini"
require_file "$FOLDER/te.ime.pkg"

WORK=$(/usr/bin/mktemp -d /private/var/root/te.ime-update.XXXXXX)
trap '/bin/rm -rf "$WORK"' EXIT

# Anything running as the user can change the download after te-plugin first checked it, so
# what is verified and installed is a copy that only root can write. -RP copies a link put
# there meanwhile as a link, which is then refused.
/bin/cp -RP "$FOLDER/update.ini" "$FOLDER/te.ime.pkg" "$WORK/"
require_file "$WORK/update.ini"
require_file "$WORK/te.ime.pkg"
"$HELPER" verify-update "$WORK" --channel "$CHANNEL" >/dev/null
/usr/sbin/installer -pkg "$WORK/te.ime.pkg" -target / >&2

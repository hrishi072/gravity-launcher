#!/bin/bash
# End-to-end test with Google's real packages. Run as root in a throwaway
# Tumbleweed container, never on a real system; docs/TESTING.md has the command.
# /seed may hold already downloaded packages, named like the user cache.
set -uo pipefail
[ -e /run/.containerenv ] || [ -e /.dockerenv ] || { echo "refusing to run outside a container" >&2; exit 1; }

fails=0
check() { # check NAME COMMAND...
    local name=$1; shift
    if out=$("$@" 2>&1); then echo "ok    $name"; else echo "FAIL  $name"; echo "$out" | tail -n 8 | sed 's/^/      /'; fails=$((fails + 1)); fi
}
as_user() { setpriv --reuid tester --regid users --init-groups env HOME=/home/tester USER=tester "$@"; }
gl() { as_user gravity-launcher "$@"; }
fails_with() { local text=$1; shift; local out; out=$("$@" 2>&1) && return 1; echo "$out"; grep -qi -- "$text" <<<"$out"; }
prints() { local text=$1; shift; local out; out=$("$@" 2>&1); echo "$out"; grep -q -- "$text" <<<"$out"; }

# Asks the kernel, not the command line: a sandboxed Chromium child runs under a
# seccomp filter. The container itself must run without one (--privileged).
sandboxed() {
    local app=$1 pid filtered=0
    pgrep -u tester -af -- ' --no-sandbox' && return 1
    for pid in $(pgrep -u tester -f "/$app/"); do
        grep -q '^Seccomp:[[:space:]]*2' "/proc/$pid/status" && filtered=$((filtered + 1))
    done
    echo "$filtered filtered processes"
    [ "$filtered" -gt 0 ]
}

id tester >/dev/null 2>&1 || useradd -m -g users tester
mkdir -p /home/tester/.cache/gravity-launcher /run/dbus
cp /seed/* /home/tester/.cache/gravity-launcher/ 2>/dev/null
chown -R tester:users /home/tester
dbus-daemon --system --fork
/usr/libexec/polkit-1/polkitd --no-debug >/dev/null 2>&1 &
sleep 2

base=/opt/gravity-launcher
check "status reaches all feeds" gl status
check "install without permission is refused" fails_with "permission was not granted" gl install cli
check "nothing was installed" test ! -e $base/antigravity-cli
check "helper refuses to run as a user" fails_with "administrator" as_user /usr/libexec/gravity-launcher/helper uninstall cli

# From here on the policy says yes, so the real pkexec path can be tested.
cat > /etc/polkit-1/rules.d/00-test.rules <<'EOF'
polkit.addRule(function(action, subject) {
    if (action.id == "io.github.hrishi072.GravityLauncher.manage" && subject.user == "tester") return polkit.Result.YES;
});
EOF
sleep 2

helper() { as_user pkexec /usr/libexec/gravity-launcher/helper "$@"; }
echo junk > /home/tester/junk
check "tampered package is refused" fails_with "checksum mismatch" helper install cli < /home/tester/junk
check "a pipe is refused" fails_with "not a regular file" helper install cli < <(cat /home/tester/junk)
check "unknown app name is refused" fails_with "unknown app" helper install ../../etc < /home/tester/junk

check "install all three" gl install desktop ide cli
check "agy runs" as_user agy --version
check "IDE command runs" as_user antigravity-ide --version
check "doctor is happy" gl doctor
check "no setuid files" prints '^0$' sh -c "find $base -perm /6000 | wc -l"
check "all files belong to root" prints '^0$' sh -c "find $base ! -user root | wc -l"
check "nothing is writable by others" prints '^0$' sh -c "find $base /usr/local -perm -o+w ! -type l | wc -l"
check "menu entries are valid" sh -c 'desktop-file-validate /usr/local/share/applications/antigravity*.desktop'
check "download cache is empty again" prints '^0$' sh -c 'ls -A /home/tester/.cache/gravity-launcher | wc -l'

# Pretend an older version is installed, then update for real.
new=$(readlink $base/antigravity-cli/current)
mv $base/antigravity-cli/"$new" $base/antigravity-cli/1.0.0-1 && ln -sfn 1.0.0-1 $base/antigravity-cli/current
check "update is offered" prints "available" gl status
check "update" gl update
check "new version is active" test "$(readlink $base/antigravity-cli/current)" = "$new"
check "update again does nothing" prints "up to date" gl update cli
check "rollback" gl rollback cli
check "old version is active" test "$(readlink $base/antigravity-cli/current)" = 1.0.0-1
check "unattended update respects the hold" prints "held" gravity-launcher update --unattended
check "explicit update ends the hold" gl update cli
check "new version is active again" test "$(readlink $base/antigravity-cli/current)" = "$new"

# Do the Electron apps start, sandboxed, without --no-sandbox?
if command -v Xvfb >/dev/null; then
    Xvfb :77 >/dev/null 2>&1 &
    for app in antigravity antigravity-ide; do
        as_user env DISPLAY=:77 "$app" --disable-gpu --verbose >"/tmp/$app.log" 2>&1 &
        sleep 12
        check "$app stays open, sandbox on" sandboxed "$app"
        pkill -u tester; sleep 2
    done
fi

echo mine > /usr/local/bin/foreign
check "uninstall" gl uninstall desktop ide cli
check "only the lock file is left in /opt" prints '^.lock$' ls -A $base
check "nothing is left in /usr/local" prints '^/usr/local/bin/foreign$' sh -c 'find /usr/local -type f -o -type l | grep -v mimeinfo.cache'

echo "failures: $fails"
exit "$fails"

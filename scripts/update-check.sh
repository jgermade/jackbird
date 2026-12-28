#!/bin/sh
# Updating a service installed with the system, on a real systemd (crates/service/src/helper.rs):
#
#   sudo sh scripts/update-check.sh target/debug/jackbird-service
#
# The binary is built with `--features try-updates`: its helper takes releases from a folder, their
# signature not checked (that is provenance.rs' tests' and the release workflow's). It installs the
# service for a person of its own, and asks for: what is not a later version; a release whose
# binary is not the one listed; one that breaks the databases and does not start; and a good one.
# It leaves nothing behind, and does not run where jackbird is installed already.
set -eu
bin=$(realpath "$1")
[ "$(id -u)" = 0 ] || { echo "run it as root"; exit 1; }
if [ -e /etc/systemd/system/jackbird.service ] || id jbtry >/dev/null 2>&1; then
  echo "jackbird, or a person called jbtry, is here already"
  exit 1
fi
port=4796
installed=/usr/local/lib/jackbird/jackbird-service
status=/run/jackbird-update.status
# Not in /tmp: the helper has its own.
work=$(mktemp -d /var/lib/jbtry-XXXXXX)
chmod 755 "$work"
failures=0

finish() {
  [ "$failures" = 0 ] || journalctl --no-pager -n 80 -u 'jackbird*' || :
  "$bin" uninstall --user jbtry --home /home/jbtry >/dev/null 2>&1 || :
  rm -rf /etc/systemd/system/jackbird-update@.service.d "$work"
  systemctl daemon-reload || :
  userdel -r jbtry >/dev/null 2>&1 || :
}
trap finish EXIT

check() { # check WHAT GOT WANTED
  if [ "$2" = "$3" ]; then echo "ok   $1"; else
    echo "FAIL $1: got '$2', not '$3'"
    failures=$((failures + 1))
  fi
}
get() { curl -fsS -m 40 "http://127.0.0.1:$port/api/$1" 2>/dev/null || :; }
field() { python3 -c 'import json,sys
value = json.load(sys.stdin)
for name in sys.argv[1].split("."): value = (value or {}).get(name)
print(value)' "$1" 2>/dev/null || echo none; }
running() { get info | field version; }
# ask PERSON VERSION: what the helper says.
ask() { runuser -u "$1" -- python3 -c 'import socket,sys
with socket.socket(socket.AF_UNIX) as s:
    s.settimeout(20)
    s.connect("/run/jackbird-update.sock")
    s.sendall(sys.argv[1].encode())
    s.shutdown(socket.SHUT_WR)
    print(s.recv(9).decode().strip() or "refused")' "$2" 2>/dev/null || echo unreachable; }
wait_for() { # how the update to $1 went
  for _ in $(seq 120); do
    if [ "$(field target <$status)" = "$1" ] && [ "$(field busy <$status)" = False ]; then break; fi
    sleep 0.5
  done
  field phase <$status
}

current=$("$bin" --version)
later=9${current#?}   # as long as the current one, to be written over it in the binary
broken=8${current#?}
case "$(uname -m)" in x86_64) arch=x64 ;; *) arch=arm64 ;; esac
file=jackbird-service-linux-$arch-static
release() { mkdir -p "$work/v$1" && (cd "$work/v$1" && cat >"$file" && sha256sum "$file" >SHA256SUMS); }

useradd -m jbtry
folder=/home/jbtry/.config/jackbird
runuser -u jbtry -- mkdir -p "$folder"
echo "{\"port\":$port}" | runuser -u jbtry -- tee "$folder/service.json" >/dev/null
"$bin" install --with-system --user jbtry --uid "$(id -u jbtry)" --home /home/jbtry >/dev/null
mkdir -p /etc/systemd/system/jackbird-update@.service.d
printf '[Service]\nEnvironment=JACKBIRD_TRY_RELEASES=%s JACKBIRD_TRY_READY=8\n' "$work" \
  >/etc/systemd/system/jackbird-update@.service.d/try.conf
systemctl daemon-reload
for _ in $(seq 40); do [ "$(running)" = "$current" ] && break; sleep 0.25; done
check "installed and running" "$(running)" "$current"
check "the app may update it" "$(get update | field can)" yes
check "another person cannot ask" "$(ask nobody "$later")" unreachable

for bad in 0.0.1 "$current" "v$later" "$later/../x"; do
  check "refused: $bad" "$(ask jbtry "$bad")" refused
done

pid=$(systemctl show -p MainPID --value jackbird)
cp "$bin" "$work/plain"
sed "s/$(echo "$current" | sed 's/\./\\./g')/$later/g" "$work/plain" | release "$later"
echo tampered >>"$work/v$later/$file"
check "a changed binary: taken" "$(ask jbtry "$later")" OK
check "a changed binary: not installed" "$(wait_for "$later")" failed
check "a changed binary: why" "$(field error <$status)" "$file's SHA-256 is not the release's"
check "a changed binary: never stopped" "$(systemctl show -p MainPID --value jackbird)" "$pid"
check "the app is told" "$(get update | field job.phase)" failed

database=$folder/jackbird.db
catalogue=/home/jbtry/.local/share/jackbird/library/catalogue.db
release "$broken" <<BROKEN
#!/bin/sh
[ "\$1" = --version ] && { echo $broken; exit; }
echo broken >"$database"; echo broken >"$catalogue"; echo broken >"$database-wal"
exit 1
BROKEN
check "one that does not start: taken" "$(ask jbtry "$broken")" OK
check "one that does not start: put back" "$(wait_for "$broken")" rolledBack
check "one that does not start: why" "$(field error <$status)" "$broken did not answer in 8 s"
check "the old one runs" "$(running)" "$current"
for one in "$database" "$catalogue"; do
  check "$(basename "$one") is back" "$(head -c 15 "$one")" "SQLite format 3"
  check "$(basename "$one") is the person's" "$(stat -c %U "$one")" jbtry
done

sed "s/$(echo "$current" | sed 's/\./\\./g')/$later/g" "$work/plain" | release "$later"
check "a good one: taken" "$(ask jbtry "$later")" OK
check "a good one: installed" "$(wait_for "$later")" success
check "the new one runs" "$(running)" "$later"
check "its binary is root's" "$(stat -c '%U %a' $installed)" "root 755"
check "nothing is left beside" "$(find "$folder" /usr/local/lib/jackbird /var/lib/jackbird-update "$(dirname "$catalogue")" -maxdepth 1 \( -name '*.before-update*' -o -name '*.new' -o -name previous \))" ""

# One installed before there was a helper: updated by hand once, it has it.
systemctl disable --now jackbird-update.socket 2>/dev/null
rm /etc/systemd/system/jackbird-update.socket /etc/systemd/system/jackbird-update@.service
check "without the helper, it says so" "$(get update | field can)" system
"$bin" update >/dev/null
sleep 2
check "updated by hand, it has the helper" "$(get update | field can)" yes
check "… for whoever it runs as" "$(ask jbtry 0.0.1)" refused

"$bin" uninstall --user jbtry --home /home/jbtry >/dev/null
check "uninstalled, nothing is left" "$(ls -d /etc/systemd/system/jackbird*.s* $installed /run/jackbird-update* /var/lib/jackbird-update 2>/dev/null | grep -v service.d)" ""
[ "$failures" = 0 ] && echo "all well"
exit "$failures"

#!/usr/bin/env bash
# Check a published release the way somebody receiving it would.
#
#   ci/verify-release.sh [version]
#   ci/verify-release.sh --self-test
#
# Installs from the release with the same one-liner the README gives, into a
# throwaway directory, and then asks the installed binaries to demonstrate the
# things that have broken before. Every check here exists because something it
# covers shipped broken once:
#
#   - cache statistics vanished when the network process was killed rather than
#     asked to stop, so a hit was served and never recorded
#   - the proxy forwarded connection headers into HTTP/2, and every strict
#     HTTP/2 server (Google's hosts, where it was found) answered 502
#   - binaries were installed into separate directories and could not find each
#     other
#   - the headline renderer, syndeo-webkit, was in the tarball and never
#     installed, while syndeo-servo was in the tarball and should not have been
#
# What the release must contain is decided by the version asked for, and only
# by that: the installer is the thing under test, so what it says about itself
# is checked, never believed. With no version given, the installed syndeo's own
# report is used instead.
#
# Knobs:
#
#   SYNDEO_EXPECT_SIGNED  yes | no (default: no). On macOS, whether the binaries
#                         must be signed and notarized command-line tools, or
#                         carry no Developer ID at all. The check fails when the
#                         release is not what this says, in either direction,
#                         and when it is half of each.
#   MACOS_TEAM_ID         with SYNDEO_EXPECT_SIGNED=yes on macOS, required: the
#                         ten-character team every binary must be signed by.
#   SYNDEO_INSTALLER      the install.sh to run: a URL or a local path (default:
#                         main's, from GitHub, as the README gives it). A path is
#                         how a change to the installer is checked before it
#                         reaches main.
#
# A signed release's binaries are command-line tools, not apps. Apple signs
# those with a Developer ID Application certificate and notarizes them, but
# Gatekeeper's execute assessment, spctl -a -t execute, is for app bundles and
# rejects every one ("the code is valid but does not seem to be an app"), so it
# is not asked. Each binary is held instead to what a notarized command-line
# tool is: Developer ID Application of MACOS_TEAM_ID, chained to Apple Root
# CA; a strict verification; the hardened runtime and a secure timestamp; no
# entitlements; notarized, as codesign --check-notarization -R=notarized
# finds; and it runs, saying its name and exactly this release. Gatekeeper
# still judges the deliverable it is for, the package: see ci/verify-pkg.sh.
#
# --self-test checks this script's own judgement against stand-ins, with no
# network and no real installer, codesign, spctl, uname or curl.
#
# Exits non-zero if any check fails, so it can gate a release rather than
# decorate one.
set -uo pipefail

REPO="SUM-INNOVATION/syndeo"
CORE="syndeo syndeo-net syndeo-keystore syndeo-agent syndeo-proxy syndeo-ui"
# The version syndeo-webkit is installed from, on macOS. Kept the same as
# install.sh's WEBKIT_SINCE.
WEBKIT_SINCE="0.1.3"

pass=0; fail=0; failures=""
ok()   { printf '  \033[32mPASS\033[0m  %s\n' "$1"; pass=$((pass+1)); }
bad()  {
  printf '  \033[31mFAIL\033[0m  %s — %s\n' "$1" "$2"
  fail=$((fail+1))
  failures="${failures}${1} — ${2}"$'\n'
}
note() { printf '\n  %s\n' "$1"; }
report() { printf '\n  %d passed, %d failed\n\n' "$pass" "$fail"; }

# The same comparison install.sh makes: major.minor.patch as numbers, anything
# after `-` or `+` ignored, and anything malformed never at least anything.
version_at_least() {
  local have="${1%%[-+]*}" want="$2" rest
  case "$have" in
    *[!0-9.]* | .* | *. | *..*) return 1 ;;
  esac
  case "$have" in
    *.*.*.*) return 1 ;;
    *.*.*) ;;
    *) return 1 ;;
  esac
  local have_major="${have%%.*}"; rest="${have#*.}"
  local have_minor="${rest%%.*}" have_patch="${rest#*.}"
  local want_major="${want%%.*}"; rest="${want#*.}"
  local want_minor="${rest%%.*}" want_patch="${rest#*.}"
  if [ "$have_major" -ne "$want_major" ]; then [ "$have_major" -gt "$want_major" ]; return; fi
  if [ "$have_minor" -ne "$want_minor" ]; then [ "$have_minor" -gt "$want_minor" ]; return; fi
  [ "$have_patch" -ge "$want_patch" ]
}

well_formed_version() {
  version_at_least "$1" 0.0.0
}

# Run the installer into $BIN. Sets $banner to the version it said it
# installed, which is kept for comparison and never trusted.
install_release() {
  note "installing from the published release, as a user would"
  local command
  case "$INSTALLER" in
    http://* | https://*) command="curl -fsSL '$INSTALLER' | sh" ;;
    *) command="sh '$INSTALLER'" ;;
  esac
  if ! SYNDEO_INSTALL_DIR="$BIN" SYNDEO_HOME="$HOME_DIR" SYNDEO_VERSION="$VERSION" \
       sh -c "$command" >"$WORK/install.log" 2>&1; then
    bad "install.sh completes" "$(tail -3 "$WORK/install.log" | tr '\n' ' ')"
    return 1
  fi
  ok "install.sh completes, verifying the checksum"
  banner=$(sed -n 's/^Syndeo \([^ ]*\) for .*/\1/p' "$WORK/install.log" | head -1)
}

# Decide which release this is meant to be: the version asked for, or else
# the one the installed syndeo reports. Sets $expected and $expected_ok.
resolve_version() {
  local source
  expected=""; expected_ok=no
  if [ -n "$VERSION" ]; then
    expected="${VERSION#v}"
    source="the version asked for"
  elif [ -x "$BIN/syndeo" ]; then
    expected=$("$BIN/syndeo" --version 2>/dev/null | awk '{print $2}')
    source="what the installed syndeo reports"
  else
    source="nothing: no version was asked for and syndeo is not installed"
  fi
  if [ -n "$expected" ] && well_formed_version "$expected"; then
    expected_ok=yes
    ok "judging the release as ${expected}, from ${source}"
  else
    bad "release version" "no valid version to judge against (${expected:-none}, from ${source})"
  fi
}

check_artifacts() {
  local os missing b reported
  os="$(uname -s)"
  note "what it installed (${expected:-unknown version}, $os)"

  missing=""
  for b in $CORE; do
    [ -x "$BIN/$b" ] || missing="$missing $b"
  done
  if [ -z "$missing" ]; then
    ok "every core binary is present and executable"
  else
    bad "binaries present" "missing:$missing"
  fi

  if [ -e "$BIN/syndeo-servo" ]; then
    bad "syndeo-servo is not installed" "it is at $BIN/syndeo-servo"
  else
    ok "syndeo-servo is not installed"
  fi

  if [ "$expected_ok" != yes ]; then
    bad "syndeo-webkit expectation" "cannot be decided without a valid release version"
  elif [ "$os" = Darwin ] && version_at_least "$expected" "$WEBKIT_SINCE"; then
    if [ -x "$BIN/syndeo-webkit" ] && [ -x "$BIN/syndeo-proxy" ]; then
      ok "syndeo-webkit is installed beside syndeo-proxy"
    else
      bad "syndeo-webkit beside syndeo-proxy" "not both executable in $BIN"
    fi
    if "$BIN/syndeo-webkit" --help >/dev/null 2>&1; then
      ok "syndeo-webkit --help answers"
    else
      bad "syndeo-webkit --help" "exited non-zero"
    fi
  elif [ -e "$BIN/syndeo-webkit" ]; then
    bad "syndeo-webkit is not installed" "$expected on $os does not include it"
  else
    ok "syndeo-webkit is not installed, as $expected on $os expects"
  fi

  # The installer's own account, checked against the release it was asked for.
  if [ "$expected_ok" = yes ]; then
    if [ "$banner" = "$expected" ]; then
      ok "the installer says it installed $expected"
    else
      bad "installer banner" "it said ${banner:-nothing}, the release is $expected"
    fi
  fi

  reported=$("$BIN/syndeo" --version 2>/dev/null | awk '{print $2}')
  if [ "$expected_ok" = yes ] && [ "$reported" = "$expected" ]; then
    ok "syndeo reports version $expected"
  elif [ "$expected_ok" = yes ]; then
    bad "version" "syndeo reports ${reported:-nothing}, the release is $expected"
  fi
}

# A team identifier: ten capital letters and digits, whatever the locale.
TEAM_RE='^[ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789]{10}$'

# developer_id VALUE TEAM: VALUE is "Developer ID Application: <name> (TEAM)".
developer_id() {
  [[ "$1" =~ ^Developer\ ID\ Application:\ .+\ \(([ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789]{10})\)$ ]] && [ "${BASH_REMATCH[1]}" = "$2" ]
}

# notarized_tool B: why $BIN/B is not a signed, notarized command-line tool of
# $TEAM that runs as $expected, as "; "-ended reasons, or nothing if it is.
notarized_tool() {
  local b="$1" out first last status problems=""
  out="$(codesign -dv --verbose=4 "$BIN/$b" 2>&1)"
  first="$(printf '%s\n' "$out" | sed -n 's/^Authority=//p' | head -n 1)"
  last="$(printf '%s\n' "$out" | sed -n 's/^Authority=//p' | tail -n 1)"
  developer_id "$first" "$TEAM" || problems="$problems signed by '${first:-nobody}';"
  [ "$last" = "Apple Root CA" ] || problems="$problems not chained to Apple Root CA;"
  # Each line is looked for in a here-string, never piped from printf, which
  # writes a line at a time: grep -q stops at the line it looks for, printf
  # is killed by SIGPIPE if a line is still to be written, and pipefail then
  # fails the check with its line there.
  grep -qx "TeamIdentifier=$TEAM" <<<"$out" ||
    problems="$problems TeamIdentifier '$(printf '%s\n' "$out" | sed -n 's/^TeamIdentifier=//p')';"
  codesign --verify --strict "$BIN/$b" >/dev/null 2>&1 || problems="$problems does not verify strictly;"
  grep -qE '^CodeDirectory .*flags=0x[0-9a-f]+\([^)]*runtime[^)]*\)' <<<"$out" || problems="$problems no hardened runtime;"
  grep -q '^Timestamp=' <<<"$out" || problems="$problems no secure timestamp;"
  # Read whole before it is looked at: grep -q stopping at its first match
  # would kill a writer still writing, and pipefail would then count the
  # pipeline as failed.
  out="$(codesign -d --entitlements - --xml "$BIN/$b" 2>/dev/null)"
  case "$out" in
    *'<key>'*) problems="$problems has entitlements, and no shipped executable may;" ;;
  esac
  codesign --verify --strict --check-notarization -R=notarized "$BIN/$b" >/dev/null 2>&1 || problems="$problems not notarized;"
  out="$(perl -e 'alarm 60; exec @ARGV' "$BIN/$b" --version 2>&1)" && status=0 || status=$?
  out="${out%%$'\n'*}"
  if [ "$status" != 0 ] || [ "$out" != "$b $expected" ]; then
    problems="$problems --version exited $status saying '$out', not '$b $expected';"
  fi
  printf '%s' "${problems# }"
}

# Every executable the installer put in $BIN, assessed once each by codesign
# before anything is compared with what was expected; never by Gatekeeper's
# execute assessment, which is for apps (see the top of this script).
check_signing() {
  local executables="" f b out problems valid="" invalid="" unsigned=""
  note "signing (expected: $([ "$EXPECT_SIGNED" = yes ] && echo "notarized command-line tools, Developer ID Application of ${TEAM:-?}" || echo "unsigned"))"

  for f in "$BIN"/*; do
    if [ -f "$f" ] && [ -x "$f" ]; then
      executables="$executables ${f##*/}"
    fi
  done
  if [ -z "$executables" ]; then
    bad "signing" "no executables were installed to assess"
    return
  fi
  printf '        assessed:%s\n' "$executables"

  if [ "$EXPECT_SIGNED" = yes ]; then
    if [ "$expected_ok" != yes ]; then
      bad "signed executables" "cannot be judged without a valid release version"
      return
    fi
    for b in $executables; do
      problems="$(notarized_tool "$b")"
      if [ -z "$problems" ]; then
        ok "$b: Developer ID Application of $TEAM, verifies strictly, hardened runtime, secure timestamp, no entitlements, notarized, runs as $expected"
      else
        bad "$b" "$problems"
      fi
    done
    return
  fi

  for b in $executables; do
    # Whole, for the same reason as the entitlements above.
    out="$(codesign -dv --verbose=4 "$BIN/$b" 2>&1)"
    if case $'\n'"$out" in *$'\n'"Authority=Developer ID Application"*) true ;; *) false ;; esac; then
      if codesign --verify --strict "$BIN/$b" >/dev/null 2>&1; then
        valid="$valid $b"
      else
        invalid="$invalid $b"
      fi
    else
      unsigned="$unsigned $b"
    fi
  done
  printf '        no Developer ID:%s\n' "${unsigned:- none}"
  if [ -z "$valid" ] && [ -z "$invalid" ]; then
    ok "no executable carries a Developer ID signature, as expected for an unsigned release"
  else
    bad "unsigned release" "Developer ID signature found on:${valid}${invalid} (set SYNDEO_EXPECT_SIGNED=yes if that is intended)"
  fi
}

# What `syndeo doctor` says about the installed release, for a home with no
# keys in it: the only kind this script makes, since making keys would write
# the machine's credential store. Its stderr is kept, because when the
# keystore cannot start that is where the reason is.
check_doctor() {
  local os doctor missing
  os="$(uname -s)"
  note "the process model"
  doctor=$(SYNDEO_HOME="$HOME_DIR" "$BIN/syndeo" doctor 2>"$WORK/doctor.err")
  if grep -q 'NOT FOUND' <<<"$doctor"; then
    bad "the shell finds its sibling processes" "$(echo "$doctor" | grep 'NOT FOUND' | tr '\n' ' ')"
  else
    ok "the shell finds its sibling processes"
  fi
  if grep -q 'keystore .*initialized' <<<"$doctor"; then
    ok "the keystore starts and answers"
  else
    bad "the keystore starts" "$(echo "$doctor" | grep -i keystore | head -1 | tr -s ' ')"
    if [ -s "$WORK/doctor.err" ]; then
      printf '        doctor said on stderr:\n'
      tail -n 5 "$WORK/doctor.err" | sed 's/^/        | /'
    fi
    # Which libraries the loader cannot find, for the reader: never a verdict,
    # since what ldd prints differs from one libc to another.
    if [ "$os" = Linux ] && command -v ldd >/dev/null 2>&1; then
      missing=$(ldd "$BIN/syndeo-keystore" 2>&1 | grep 'not found')
      printf '        ldd syndeo-keystore: %s\n' "${missing:-every library found}"
    fi
  fi

  # The boundaries are the keystore's own account of this session. 0.1.3
  # printed a fixed list whatever the platform or session could do.
  if grep -q 'the seed is forgotten on idleness, on sleep, and on screen lock' <<<"$doctor"; then
    bad "doctor states facts, not a fixed list" "it prints 0.1.3's fixed seed-retention claim"
  elif grep -q 'no seed exists: the keystore is not initialized' <<<"$doctor"; then
    ok "doctor says no seed exists, for a home with no keys"
  else
    bad "doctor states facts, not a fixed list" "no seed-retention line for an uninitialized keystore"
  fi
  if [ "$os" = Linux ]; then
    if grep -q 'on screen lock' <<<"$doctor"; then
      bad "no screen-lock claim on Linux" "$(echo "$doctor" | grep 'on screen lock' | head -1 | sed 's/^ *//')"
    else
      ok "doctor claims nothing about screen lock on Linux"
    fi
  fi
  if [ "$os" = Darwin ]; then
    if grep -q 'syndeo-webkit is outside that' <<<"$doctor" \
       && grep -q 'localhost and loopback' <<<"$doctor"; then
      ok "doctor says WebKit is outside the net process, and names the loopback bypass"
    else
      bad "the WebKit line" "doctor does not say WebKit is outside the net process, with its loopback bypass"
    fi
  fi
}

check_runtime() {
  local out stats proxy_pid host code
  check_doctor

  note "fetching, and the cache"
  out=$(SYNDEO_HOME="$HOME_DIR" "$BIN/syndeo" browse https://www.rust-lang.org/ --twice 2>/dev/null)
  if grep -qE '^  200' <<<"$out"; then
    ok "fetches a page over the network"
  else
    bad "fetch" "no 200 in the output"
  fi
  if grep -q 'again   cache' <<<"$out"; then
    ok "the second fetch is served from cache"
  else
    bad "cache hit" "the second fetch was not a hit"
  fi

  # The regression that nearly shipped: the hit is served and then forgotten,
  # because the process holding the cache is killed before it can write.
  stats=$(SYNDEO_HOME="$HOME_DIR" "$BIN/syndeo" stats 2>/dev/null | head -1)
  if grep -qE 'hits [1-9]' <<<"$stats"; then
    ok "the hit survives the process that served it"
  else
    bad "statistics persist" "$stats"
  fi

  note "the proxy, on hosts that have broken it before"
  SYNDEO_HOME="$HOME_DIR" "$BIN/syndeo-proxy" run >"$WORK/proxy.log" 2>&1 &
  proxy_pid=$!
  sleep 4
  CA="$HOME_DIR/proxy/syndeo-ca.pem"
  # Google's hosts, where the connection-header bug was found, are no longer
  # probed. These three answer over HTTP/2 and, measured on 2026-12-14 with a
  # hand-made HTTP/2 request, reset a stream that carries Connection,
  # Keep-Alive or Proxy-Connection with PROTOCOL_ERROR: the strictness that
  # made forwarded connection headers a 502. Each is asked as curl asks, and
  # again over HTTP/1.1 with the connection headers a browser sends, which the
  # proxy must not pass on; and the proxy's log must show each was fetched
  # from its origin over h2.
  #
  # On its own this does not catch forwardable() forwarding those headers
  # again: hyper's HTTP/2 client strips them too, and these sites accept a
  # Host that matches :authority, so a proxy that forwarded every header was
  # measured to get 200 from all three. forwardable()'s unit test, and the
  # WebSocket tunnel test, are what fail then.
  HOSTS="https://www.wikipedia.org/ https://www.debian.org/ https://github.com/"
  for host in $HOSTS; do
    code=$(curl -s --cacert "$CA" -x http://127.0.0.1:8899 -o /dev/null --max-time 30 -w '%{http_code}' "$host" 2>/dev/null)
    shaped=$(curl -s --http1.1 --cacert "$CA" -x http://127.0.0.1:8899 -o /dev/null --max-time 30 -w '%{http_code}' \
      -H 'Connection: keep-alive, X-Hop' -H 'Keep-Alive: timeout=5' -H 'Proxy-Connection: keep-alive' -H 'X-Hop: 1' \
      "$host" 2>/dev/null)
    if [ "$code" = "200" ] && [ "$shaped" = "200" ]; then
      ok "proxy serves $host, and again with a browser's connection headers"
    else
      bad "proxy $host" "HTTP ${code:-no answer}; with connection headers, HTTP ${shaped:-no answer}"
    fi
  done
  kill "$proxy_pid" 2>/dev/null
  # Reaped here, so the shell does not report the kill it was asked for.
  wait "$proxy_pid" 2>/dev/null
  # One line per request: "origin  h2  200  ...  <url>", coloured.
  fetched=$(perl -pe 's/\e\[[0-9;]*m//g' "$WORK/proxy.log" 2>/dev/null)
  for host in $HOSTS; do
    if grep -qE " origin +h2 +200 .* ${host}\$" <<<"$fetched"; then
      ok "the proxy fetched $host from its origin over HTTP/2"
    else
      bad "proxy $host over HTTP/2" "no h2 200 from the origin in its log"
    fi
  done

  note "privacy defaults"
  if out="$("$BIN/syndeo-net" --help 2>&1)" && grep -q 'doh:cloudflare' <<<"$out"; then
    ok "DNS resolves over HTTPS by default"
  else
    bad "DoH default" "not the default"
  fi
  if out="$("$BIN/syndeo-net" --help 2>&1)" && grep -q 'unpartitioned-cache' <<<"$out"; then
    ok "the cache is partitioned, with a documented opt-out"
  else
    bad "partitioning" "no opt-out flag"
  fi
}

main() {
  VERSION="${1:-}"
  EXPECT_SIGNED="${SYNDEO_EXPECT_SIGNED:-no}"
  INSTALLER="${SYNDEO_INSTALLER:-https://raw.githubusercontent.com/${REPO}/main/install.sh}"
  case "$EXPECT_SIGNED" in
    yes | no) ;;
    *) echo "SYNDEO_EXPECT_SIGNED must be yes or no, not '$EXPECT_SIGNED'" >&2; exit 2 ;;
  esac
  TEAM="${MACOS_TEAM_ID:-}"
  if [ "$EXPECT_SIGNED" = yes ] && [ "$(uname -s)" = Darwin ] && ! [[ "$TEAM" =~ $TEAM_RE ]]; then
    echo "SYNDEO_EXPECT_SIGNED=yes needs MACOS_TEAM_ID, the ten-character team the release is signed by, not '$TEAM'" >&2
    exit 2
  fi

  WORK="$(mktemp -d)"
  trap 'rm -rf "$WORK"' EXIT
  BIN="$WORK/bin"
  HOME_DIR="$WORK/home"
  banner=""

  if ! install_release; then
    report; exit 1
  fi
  resolve_version
  check_artifacts
  if [ "$(uname -s)" = Darwin ]; then
    check_signing
  fi
  check_runtime
  report
  [ "$fail" -eq 0 ]
}

# ------------------------------------------------------------------ self-test

# Stand-ins for everything the checks above ask the system, each writing every
# call it receives to $FAKE_LOG. Nothing here reaches the network or the real
# codesign, spctl, uname or curl.
write_stand_ins() {
  local dir="$1"
  cat >"$dir/uname" <<'EOF'
#!/bin/sh
echo "uname $*" >>"$FAKE_LOG"
case "$1" in -s) echo "$FAKE_OS" ;; -m) echo arm64 ;; *) echo "$FAKE_OS" ;; esac
EOF
  # codesign, for the executables named in FAKE_SIGNED and FAKE_INVALID: a
  # notarized command-line tool of AB12CD34EF, except where one of the other
  # FAKE_* lists names it. Anything else is ad hoc.
  cat >"$dir/codesign" <<'EOF'
#!/bin/sh
echo "codesign $*" >>"$FAKE_LOG"
for last; do :; done
name="${last##*/}"
listed() { case " $1 " in *" $name "*) return 0 ;; esac; return 1; }
case "$1" in
  -dv)
    if listed "${FAKE_SIGNED:-} ${FAKE_INVALID:-}"; then
      team=AB12CD34EF
      if listed "${FAKE_OTHER_TEAM:-}"; then team=ZZ99ZZ99ZZ; fi
      if listed "${FAKE_NOT_DEVID:-}"; then
        echo "Authority=Apple Development: Example Org ($team)" >&2
      else
        echo "Authority=Developer ID Application: Example Org ($team)" >&2
      fi
      echo "Authority=Developer ID Certification Authority" >&2
      listed "${FAKE_NO_ROOT:-}" || echo "Authority=Apple Root CA" >&2
      if listed "${FAKE_NO_TIMESTAMP:-}"; then
        echo "Signed Time=10 Oct 2026 at 12:00:00" >&2
      else
        echo "Timestamp=10 Oct 2026 at 12:00:00" >&2
      fi
      echo "TeamIdentifier=$team" >&2
      if listed "${FAKE_NO_RUNTIME:-}"; then
        echo "CodeDirectory v=20400 size=100 flags=0x0(none) hashes=1+2 location=embedded" >&2
      else
        echo "CodeDirectory v=20500 size=100 flags=0x10000(runtime) hashes=1+2 location=embedded" >&2
      fi
    else
      echo "Signature=adhoc" >&2
    fi ;;
  -d)
    if listed "${FAKE_ENTITLED:-}"; then
      printf '%s' '<?xml version="1.0"?><plist version="1.0"><dict><key>com.apple.security.get-task-allow</key><true/></dict></plist>'
    fi ;;
  --verify)
    listed "${FAKE_INVALID:-}" && exit 1
    case " $* " in
      *" --check-notarization "*) listed "${FAKE_UNNOTARIZED:-} ${FAKE_INVALID:-}" && exit 1 ;;
    esac ;;
esac
exit 0
EOF
  cat >"$dir/spctl" <<'EOF'
#!/bin/sh
echo "spctl $*" >>"$FAKE_LOG"
if [ "$1" = --status ]; then
  echo "assessments $FAKE_GATEKEEPER"
  exit 0
fi
for last; do :; done
case " $FAKE_ACCEPTED " in *" ${last##*/} "*) exit 0 ;; esac
exit 3
EOF
  cat >"$dir/curl" <<'EOF'
#!/bin/sh
echo "curl $*" >>"$FAKE_LOG"
exit 97
EOF
  # The installer under test in each case: says $FAKE_BANNER, and installs
  # $FAKE_INSTALL, each saying its name and $FAKE_REPORTS whatever it is asked,
  # except those in $FAKE_VERSION_OFF, which say 0.0.0.
  cat >"$dir/installer" <<'EOF'
#!/bin/sh
echo "Syndeo $FAKE_BANNER for fake-target"
mkdir -p "$SYNDEO_INSTALL_DIR"
for b in $FAKE_INSTALL; do
  v="$FAKE_REPORTS"
  case " ${FAKE_VERSION_OFF:-} " in *" $b "*) v=0.0.0 ;; esac
  printf '#!/bin/sh\necho "%s %s"\n' "$b" "$v" >"$SYNDEO_INSTALL_DIR/$b"
  chmod 755 "$SYNDEO_INSTALL_DIR/$b"
done
EOF
  cat >"$dir/ldd" <<'EOF'
#!/bin/sh
echo "ldd $*" >>"$FAKE_LOG"
echo "	libdbus-1.so.3 => not found"
echo "	libc.so.6 => /lib/x86_64-linux-gnu/libc.so.6"
EOF
  chmod 755 "$dir/uname" "$dir/codesign" "$dir/spctl" "$dir/curl" "$dir/installer" "$dir/ldd"
}

# A doctor that says what $FAKE_DOCTOR holds on stdout and $FAKE_DOCTOR_ERR on
# stderr, installed as <dir>/syndeo.
fake_doctor() {
  mkdir -p "$1"
  cat >"$1/syndeo" <<'EOF'
#!/bin/sh
printf '%s\n' "$FAKE_DOCTOR"
[ -n "${FAKE_DOCTOR_ERR:-}" ] && printf '%s\n' "$FAKE_DOCTOR_ERR" >&2
exit 0
EOF
  chmod 755 "$1/syndeo"
}

self_test() {
  local stand_ins cases=0 wrong=0
  # Not local: the EXIT trap runs after this function has returned, and has to
  # still be able to name the directory it removes.
  root="$(mktemp -d)"
  trap 'rm -rf "$root"' EXIT
  stand_ins="$root/stand-ins"
  mkdir -p "$stand_ins"
  write_stand_ins "$stand_ins"

  # run_case <name> <pass|fail> <version or ""> <failure texts, "|"-separated>
  # The fixture comes from the FAKE_* variables set on the call. Expected
  # assessments are derived from $FAKE_INSTALL, the executables it installs.
  run_case() {
    local name="$1" want="$2" version="$3" texts="$4" dir result n b expected_verify text problems=""
    cases=$((cases+1))
    dir="$root/case-$cases"
    mkdir -p "$dir"
    export FAKE_LOG="$dir/calls.log"
    : >"$FAKE_LOG"
    result=$(
      PATH="$stand_ins:$PATH"
      VERSION="$version"
      EXPECT_SIGNED="${FAKE_EXPECT:-no}"
      TEAM=AB12CD34EF
      INSTALLER="$stand_ins/installer"
      WORK="$dir"; BIN="$dir/bin"; HOME_DIR="$dir/home"; banner=""
      pass=0; fail=0; failures=""
      {
        if install_release; then
          resolve_version
          check_artifacts
          if [ "$(uname -s)" = Darwin ]; then
            check_signing
          fi
        fi
      } >"$dir/output.log" 2>&1
      printf '%s\n%s' "$fail" "$failures"
    )
    n="${result%%$'\n'*}"
    if [ "$want" = pass ] && [ "$n" != 0 ]; then
      problems="$problems; expected to pass, $n failed"
    elif [ "$want" = fail ] && [ "$n" = 0 ]; then
      problems="$problems; expected to fail, passed"
    fi
    # Each expected failure text must be among those reported.
    while [ -n "$texts" ]; do
      text="${texts%%|*}"
      case "$result" in
        *"$text"*) ;;
        *) problems="$problems; no failure reading '$text'" ;;
      esac
      [ "$texts" = "$text" ] && break
      texts="${texts#*|}"
    done
    if grep -q '^curl' "$FAKE_LOG"; then
      problems="$problems; curl was called"
    fi
    # On macOS with signing assessed: every installed executable described by
    # codesign exactly once, and, for a signed release, its notarization
    # checked exactly once; and nothing that was not installed.
    if [ "$FAKE_OS" = Darwin ] && [ "${FAKE_ASSESSED:-yes}" = yes ]; then
      for b in $FAKE_INSTALL; do
        n=$(grep -c "^codesign -dv --verbose=4 .*/bin/$b\$" "$FAKE_LOG")
        [ "$n" = 1 ] || problems="$problems; codesign -dv on $b $n times"
        expected_verify=0
        [ "${FAKE_EXPECT:-no}" = yes ] && expected_verify=1
        n=$(grep -c "^codesign --verify --strict --check-notarization -R=notarized .*/bin/$b\$" "$FAKE_LOG")
        [ "$n" = "$expected_verify" ] || problems="$problems; the notarization of $b checked $n times, not $expected_verify"
      done
      n=$(grep -c '^codesign -dv' "$FAKE_LOG")
      [ "$n" = "$(echo "$FAKE_INSTALL" | wc -w | tr -d ' ')" ] || problems="$problems; codesign -dv ran $n times"
    elif [ "$FAKE_OS" != Darwin ] && grep -qE '^(codesign|spctl)' "$FAKE_LOG"; then
      problems="$problems; signing was assessed off macOS"
    fi
    # Gatekeeper's execute assessment is for apps; a command-line tool is
    # never put to it, signed or not.
    if grep -q '^spctl' "$FAKE_LOG"; then
      problems="$problems; spctl was asked about a command-line tool"
    fi
    if [ -z "$problems" ]; then
      printf '  ok    %s\n' "$name"
    else
      printf '  WRONG %s%s\n' "$name" "$problems"
      sed 's/^/          | /' "$dir/output.log"
      wrong=$((wrong+1))
    fi
  }

  local six="$CORE" seven="$CORE syndeo-webkit"
  export FAKE_OS=Darwin FAKE_GATEKEEPER=disabled FAKE_SIGNED="" FAKE_INVALID="" FAKE_ACCEPTED="" FAKE_EXPECT=no FAKE_ASSESSED=yes

  printf '\n  which release it is\n'
  FAKE_BANNER=0.1.2 FAKE_REPORTS=0.1.2 FAKE_INSTALL="$six" \
    run_case "0.1.2 as asked: six core binaries, no WebKit" pass 0.1.2 ""
  FAKE_BANNER=0.1.3 FAKE_REPORTS=0.1.3 FAKE_INSTALL="$seven" \
    run_case "0.1.3 as asked: WebKit beside the proxy" pass 0.1.3 ""
  FAKE_BANNER=0.1.3 FAKE_REPORTS=0.1.3 FAKE_INSTALL="$seven" \
    run_case "a leading v on the version asked for is stripped" pass v0.1.3 ""
  FAKE_BANNER=0.1.2 FAKE_REPORTS=0.1.3 FAKE_INSTALL="$six" \
    run_case "asked for 0.1.3, installer says 0.1.2, no WebKit" fail 0.1.3 "syndeo-webkit beside syndeo-proxy|installer banner"
  FAKE_BANNER=0.1.3 FAKE_REPORTS=0.1.2 FAKE_INSTALL="$seven" \
    run_case "asked for 0.1.2, installer says 0.1.3, WebKit installed" fail 0.1.2 "syndeo-webkit is not installed|installer banner"
  FAKE_BANNER=0.1.3 FAKE_REPORTS=0.1.3 FAKE_INSTALL="$seven" \
    run_case "no version asked for: judged by what syndeo reports (0.1.3)" pass "" ""
  FAKE_BANNER=0.1.3 FAKE_REPORTS=0.1.3 FAKE_INSTALL="$six" \
    run_case "no version asked for, syndeo reports 0.1.3, no WebKit" fail "" "syndeo-webkit beside syndeo-proxy"
  FAKE_BANNER=0.1.3 FAKE_REPORTS=0.1.2 FAKE_INSTALL="$six" \
    run_case "no version asked for, syndeo reports 0.1.2, installer said 0.1.3" fail "" "installer banner"
  FAKE_BANNER=0.1 FAKE_REPORTS=0.1 FAKE_INSTALL="$six" \
    run_case "a malformed version asked for decides nothing" fail 0.1 "release version|syndeo-webkit expectation"
  FAKE_BANNER=0.1.3 FAKE_REPORTS=0.1.3 FAKE_INSTALL="syndeo-net syndeo-keystore syndeo-agent syndeo-proxy syndeo-ui" \
    run_case "no version asked for and no syndeo installed" fail "" "release version|syndeo-webkit expectation|binaries present"
  FAKE_BANNER=0.1.3 FAKE_REPORTS=garbage FAKE_INSTALL="$six" \
    run_case "no version asked for and syndeo reports nonsense" fail "" "release version|syndeo-webkit expectation"
  FAKE_BANNER=0.1.3 FAKE_REPORTS=0.1.3 FAKE_INSTALL="$six syndeo-servo" \
    run_case "syndeo-servo installed" fail 0.1.3 "syndeo-servo is not installed|syndeo-webkit beside syndeo-proxy"
  FAKE_OS=Linux FAKE_BANNER=0.1.3 FAKE_REPORTS=0.1.3 FAKE_INSTALL="$six" \
    run_case "Linux 0.1.3: no WebKit, and signing not assessed" pass 0.1.3 ""
  FAKE_OS=Linux FAKE_BANNER=0.1.3 FAKE_REPORTS=0.1.3 FAKE_INSTALL="$seven" \
    run_case "Linux 0.1.3 with WebKit installed" fail 0.1.3 "syndeo-webkit is not installed"

  printf '\n  signing: notarized command-line tools, or none at all\n'
  export FAKE_BANNER=0.1.3 FAKE_REPORTS=0.1.3 FAKE_INSTALL="$seven"
  run_case "unsigned expected: none signed" pass 0.1.3 ""
  FAKE_EXPECT=yes FAKE_SIGNED="$seven" \
    run_case "signed expected: all seven notarized command-line tools of the team, run as 0.1.3" pass 0.1.3 ""
  FAKE_EXPECT=yes FAKE_SIGNED="$seven" FAKE_GATEKEEPER=enabled \
    run_case "signed expected: Gatekeeper, which rejects every bare tool, is not asked" pass 0.1.3 ""
  FAKE_EXPECT=yes FAKE_SIGNED="$seven" FAKE_NOT_DEVID="syndeo-ui" \
    run_case "signed expected, one signed by a development certificate" fail 0.1.3 "syndeo-ui — signed by 'Apple Development: Example Org (AB12CD34EF)'"
  FAKE_EXPECT=yes FAKE_SIGNED="$seven" FAKE_OTHER_TEAM="syndeo-net" \
    run_case "signed expected, one of another team" fail 0.1.3 "syndeo-net — signed by 'Developer ID Application: Example Org (ZZ99ZZ99ZZ)'; TeamIdentifier 'ZZ99ZZ99ZZ';"
  FAKE_EXPECT=yes FAKE_SIGNED="$seven" FAKE_NO_ROOT="syndeo-agent" \
    run_case "signed expected, one not chained to Apple Root CA" fail 0.1.3 "syndeo-agent — not chained to Apple Root CA;"
  FAKE_EXPECT=yes FAKE_SIGNED="syndeo syndeo-net syndeo-agent syndeo-proxy syndeo-ui syndeo-webkit" FAKE_INVALID="syndeo-keystore" \
    run_case "signed expected, one that does not verify strictly" fail 0.1.3 "syndeo-keystore — does not verify strictly;"
  FAKE_EXPECT=yes FAKE_SIGNED="$seven" FAKE_NO_RUNTIME="syndeo-proxy" \
    run_case "signed expected, one without the hardened runtime" fail 0.1.3 "syndeo-proxy — no hardened runtime;"
  FAKE_EXPECT=yes FAKE_SIGNED="$seven" FAKE_NO_TIMESTAMP="syndeo-webkit" \
    run_case "signed expected, one without a secure timestamp" fail 0.1.3 "syndeo-webkit — no secure timestamp;"
  FAKE_EXPECT=yes FAKE_SIGNED="$seven" FAKE_ENTITLED="syndeo-keystore" \
    run_case "signed expected, one with an entitlement" fail 0.1.3 "syndeo-keystore — has entitlements, and no shipped executable may;"
  FAKE_EXPECT=yes FAKE_SIGNED="$seven" FAKE_UNNOTARIZED="syndeo" \
    run_case "signed expected, one not notarized" fail 0.1.3 "syndeo — not notarized;"
  FAKE_EXPECT=yes FAKE_SIGNED="$seven" FAKE_VERSION_OFF="syndeo-agent" \
    run_case "signed expected, one that says another version" fail 0.1.3 "syndeo-agent — --version exited 0 saying 'syndeo-agent 0.0.0', not 'syndeo-agent 0.1.3';"
  FAKE_EXPECT=yes FAKE_SIGNED="syndeo syndeo-net syndeo-keystore syndeo-agent syndeo-proxy syndeo-webkit" \
    run_case "signed expected, one without a signature" fail 0.1.3 "syndeo-ui — signed by 'nobody'"
  FAKE_SIGNED="syndeo-net" \
    run_case "unsigned expected, one signed" fail 0.1.3 "unsigned release — Developer ID signature found on: syndeo-net"
  FAKE_INVALID="syndeo-keystore" \
    run_case "unsigned expected, one with an invalid Developer ID signature" fail 0.1.3 "unsigned release — Developer ID signature found on: syndeo-keystore"
  FAKE_INSTALL="" FAKE_ASSESSED=no \
    run_case "unsigned expected, nothing installed to assess" fail 0.1.3 "signing — no executables were installed to assess"
  FAKE_INSTALL="" FAKE_ASSESSED=no FAKE_EXPECT=yes \
    run_case "signed expected, nothing installed to assess" fail 0.1.3 "signing — no executables were installed to assess"

  # Without the team to hold a signed release to, nothing is installed or
  # judged: the run stops at once, saying why.
  cases=$((cases+1))
  local out status
  out="$(env -u MACOS_TEAM_ID FAKE_LOG="$root/no-team.log" FAKE_OS=Darwin PATH="$stand_ins:$PATH" \
    SYNDEO_EXPECT_SIGNED=yes SYNDEO_INSTALLER="$root/no-such-installer" bash "$0" 0.1.3 2>&1)" && status=0 || status=$?
  if [ "$status" = 2 ] && grep -q 'needs MACOS_TEAM_ID' <<<"$out"; then
    printf '  ok    %s\n' "signed expected on macOS without MACOS_TEAM_ID: refused before anything runs"
  else
    printf '  WRONG %s; exit %s: %s\n' "signed expected on macOS without MACOS_TEAM_ID: refused before anything runs" "$status" "$(printf '%s' "$out" | tail -n 2 | tr '\n' ' ')"
    wrong=$((wrong+1))
  fi

  # doctor_case <name> <os> <pass|fail> <failure texts> <shown texts>, each
  # list "|"-separated. The doctor's output is $FAKE_DOCTOR, its stderr
  # $FAKE_DOCTOR_ERR.
  doctor_case() {
    local name="$1" want="$3" texts="$4" shown="$5" dir result n text problems=""
    cases=$((cases+1))
    dir="$root/case-$cases"
    mkdir -p "$dir"
    export FAKE_LOG="$dir/calls.log"
    : >"$FAKE_LOG"
    fake_doctor "$dir/bin"
    result=$(
      PATH="$stand_ins:$PATH"
      FAKE_OS="$2"
      WORK="$dir"; BIN="$dir/bin"; HOME_DIR="$dir/home"
      pass=0; fail=0; failures=""
      check_doctor >"$dir/output.log" 2>&1
      printf '%s\n%s' "$fail" "$failures"
    )
    n="${result%%$'\n'*}"
    if [ "$want" = pass ] && [ "$n" != 0 ]; then
      problems="$problems; expected to pass, $n failed"
    elif [ "$want" = fail ] && [ "$n" = 0 ]; then
      problems="$problems; expected to fail, passed"
    fi
    while [ -n "$texts" ]; do
      text="${texts%%|*}"
      case "$result" in *"$text"*) ;; *) problems="$problems; no failure reading '$text'" ;; esac
      [ "$texts" = "$text" ] && break
      texts="${texts#*|}"
    done
    while [ -n "$shown" ]; do
      text="${shown%%|*}"
      grep -qF -- "$text" "$dir/output.log" || problems="$problems; the output does not show '$text'"
      [ "$shown" = "$text" ] && break
      shown="${shown#*|}"
    done
    if [ -z "$problems" ]; then
      printf '  ok    %s\n' "$name"
    else
      printf '  WRONG %s%s\n' "$name" "$problems"
      sed 's/^/          | /' "$dir/output.log"
      wrong=$((wrong+1))
    fi
  }

  local head="version         0.1.4
syndeo-net      /x/syndeo-net
syndeo-keystore /x/syndeo-keystore
syndeo-agent    /x/syndeo-agent"
  local uninitialized="keystore        initialized false, unsealed false
                passphrase required true
boundaries
  the shell's renderers (syndeo-ui, syndeo-servo) and the agent fetch only through the net process
  the agent has no keystore socket and no session secret
  the keystore signs only what the shell confirmed, once, for one payload
  no seed exists: the keystore is not initialized"
  local webkit="  syndeo-webkit is outside that: WebKit sends traffic to syndeo-proxy by its proxy setting, which does not cover every transport, and was seen to bypass it for localhost and loopback addresses (see the README)"
  local fixed="keystore        initialized false, unsealed false
boundaries
  renderers and the agent reach the network only through the net process
  the agent has no keystore socket and no session secret
  the keystore signs only what the shell confirmed, once, for one payload
  the seed is forgotten on idleness, on sleep, and on screen lock"
  local unreachable="keystore        not reachable: syndeo-keystore exited before it was ready (exit status: 127)
boundaries
  seed retention unknown: the keystore is not reachable"

  printf '\n  what doctor says\n'
  FAKE_DOCTOR="$head
$uninitialized" \
    doctor_case "Linux, no keys: facts, and no screen-lock claim" Linux pass "" ""
  FAKE_DOCTOR="$head
$uninitialized
$webkit" \
    doctor_case "macOS, no keys, with the WebKit line and its loopback bypass" Darwin pass "" ""
  FAKE_DOCTOR="$head
$uninitialized" \
    doctor_case "macOS without the WebKit line" Darwin fail "the WebKit line" ""
  FAKE_DOCTOR="$head
$uninitialized
  syndeo-webkit is outside that: WebKit sends traffic to syndeo-proxy by its proxy setting" \
    doctor_case "macOS, the WebKit line without the loopback bypass" Darwin fail "the WebKit line" ""
  FAKE_DOCTOR="$head
$fixed" \
    doctor_case "Linux, 0.1.3's fixed claims" Linux fail "0.1.3's fixed seed-retention claim|no screen-lock claim on Linux" ""
  FAKE_DOCTOR="$head
$uninitialized
  once unsealed, the seed is forgotten on sleep, on screen lock" \
    doctor_case "Linux, a screen-lock claim" Linux fail "no screen-lock claim on Linux" ""
  FAKE_DOCTOR="$head
$unreachable" FAKE_DOCTOR_ERR="syndeo-keystore: error while loading shared libraries: libdbus-1.so.3: cannot open shared object file" \
    doctor_case "Linux, the keystore cannot start: its stderr and ldd are shown" Linux fail \
      "the keystore starts|no seed-retention line" \
      "doctor said on stderr:|libdbus-1.so.3: cannot open shared object file|ldd syndeo-keystore: 	libdbus-1.so.3 => not found"
  FAKE_DOCTOR="$head
$unreachable" FAKE_DOCTOR_ERR="" \
    doctor_case "macOS, the keystore cannot start: no ldd" Darwin fail "the keystore starts" ""
  if grep -q '^ldd' "$root/case-$cases/calls.log"; then
    printf '  WRONG ldd was run on macOS\n'
    wrong=$((wrong+1))
  fi

  printf '\n  %d cases, %d wrong\n\n' "$cases" "$wrong"
  [ "$wrong" -eq 0 ]
}

if [ "${1:-}" = "--self-test" ]; then
  self_test
  exit
fi
main "$@"

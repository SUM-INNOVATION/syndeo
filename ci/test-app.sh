#!/usr/bin/env bash
# Syndeo.app on a disposable macOS runner, started the way a person starts it.
#
#   ci/test-app.sh launch <Syndeo.app>
#   ci/test-app.sh refuse <Syndeo.app whose proxy cannot start>
#   ci/test-app.sh mutant <name> <Syndeo.app with that safeguard taken out>
#   ci/test-app.sh routes <Syndeo.app>
#   ci/test-app.sh customer <installed Syndeo.app> [again]
#   ci/test-app.sh realtime <Syndeo.app>
#   ci/test-app.sh agents <Syndeo.app>
#   ci/test-app.sh looks <Syndeo.app>
#   ci/test-app.sh tabs <Syndeo.app>
#   ci/test-app.sh downloads <Syndeo.app>
#   ci/test-app.sh agent-downloads <Syndeo.app>
#   ci/test-app.sh sidebar <Syndeo.app>
#   ci/test-app.sh measure
#
# launch, which gates: open the app with `open`, never by running its
# executable, and require that:
#   - Launch Services has it running as com.sum.syndeo, from this bundle's
#     Contents/MacOS/Syndeo, with an on-screen window;
#   - its one child is the proxy, from this bundle's Contents/Helpers, and no
#     keystore process exists;
#   - its window holds a web view and no error;
#   - its controls are its sidebar's, beside the page, in this order: Hide
#     Sidebar, Back, Forward and Reload across its top, the address field
#     below them with Copy Link at its end, the tabs' rows, New Tab the last,
#     and Downloads at its foot, each by the identifier it always had or by
#     what it says; AppKit's own tab bar is hidden; and the address field's
#     route, in it, says Through Syndeo for a page that came through the
#     proxy, with its help tag those words first;
#   - ⌘S hides the sidebar, the page taking its room, and shows it again as
#     it was; whether the route still shows anywhere while it is hidden is
#     measured, not gated;
#   - its menus have the usual shortcuts, read from the menu items;
#   - in it, as a person uses it — File > Open Location…, then the address
#     typed as keystrokes and Return: an address opens and shows the page's
#     own text, and the count on the proxy's own page, which only the proxy
#     answers, rises for it (example.com, with a query of this instance's
#     own, so that no copy WebKit cached for another instance stands in for
#     it); Back and Forward
#     work, by the sidebar's button and by History > Forward; a file: address
#     is refused with Syndeo's own page; File > New Tab opens the command bar
#     over the page, its field empty and with the keys, and no tab; Escape
#     puts it away, opening nothing; Return there with nothing typed opens a
#     tab with the start page, beside the first in one window, its row in
#     the sidebar after the first's and in front, AppKit's tab bar still
#     hidden; and File's one enabled ⌘W item, whatever AppKit titles it
#     (Close, or Close Tab once it has seen the tabs), closes that tab and no
#     other, letting its window go and leaving the first as it was; an
#     address typed in the command bar and Return opens in a new tab;
#     pressing the first tab's row shows that tab; what is typed in the
#     command bar suggests the open tab whose title has it, and choosing it
#     brings that tab to the front, opening none;
#   - search: Syndeo > Settings… offers DuckDuckGo, Brave Search and Off,
#     with Off shown before anyone chooses, and a word then refused with
#     Syndeo's own page while the proxy's count does not move; Brave Search
#     and Off, chosen, are kept, and with Off a word is refused the same way;
#     a stored Google, Bing or Startpage, offered until 0.3.0, is shown as
#     Off, left stored as it was, and a word is refused with a page saying
#     searches were not moved to another engine; with DuckDuckGo, words
#     typed, and the field then left, send nothing, and Return opens
#     DuckDuckGo's fixed https address with them encoded, through the proxy;
#     the log says a search was made with DuckDuckGo and nothing of what was
#     searched for;
#   - nothing of a visited page's path or query is in the app's log or its
#     proxy's, for a page that opened and one whose host does not exist, nor
#     the query of any example.com page opened;
#   - https://example.com opens, and the proxy's count shows it fetched it,
#     though Syndeo's authority is in no trust settings: the window's own
#     delegate anchors it, and the trust settings are checked unchanged at
#     the end;
#   - on a page this test serves, each link and script to a scheme a window
#     may not show (file, mailto, ftp, blob, data), in the window or in a new
#     tab, leaves the page as it was, opens no tab, shows nothing of what it
#     points at and starts no other application, judged against what ran
#     just before that attempt (an application it did start is quit, and has
#     to be gone before the next attempt); and its link to a web page
#     in a new tab opens one;
#   - an address typed while a page loads is not overwritten when it arrives,
#     leaving the field shows the page's address again, and the field then
#     follows navigation as before; and while that page loads, the address
#     field shows its loading progress, which is gone once it has loaded;
#   - it says in its log that passkeys are not available in this copy, which
#     holds no entitlement, and asked nothing of anyone: no sheet, and its
#     one window its own;
#   - asked by another application to open an address, as `open -a` asks:
#     an http and an https address, each with this instance's own query,
#     open in a new tab beside the window, the bar saying Through Syndeo, and
#     the proxy's count rising for each, the https one with Syndeo's
#     authority in no trust settings; an ftp address and a file are each
#     refused in a tab of their own with the words typing them gets, showing
#     nothing of the file and starting no other application; and the log has
#     each one's scheme and nothing else of it;
#   - asked to quit as the Quit menu item would, it exits, and its proxy
#     with it;
#   - with its last window closed, through the window's own close button, the
#     window is let go, the same app and the same proxy keep running, and
#     opening the bundle again brings a window back in that same process, with
#     that same proxy;
#   - opened by another application asking it to open an https address, as
#     a link clicked elsewhere opens a browser that is not running: that page
#     opens, after launch has decided it can browse, with Syndeo's authority
#     in no trust settings, the bar saying Through Syndeo; whether a start
#     page opens beside it is measured, not gated;
#   - opened again, all of that holds again, and quitting again leaves nothing;
#   - it made no keystore changes: no keystore in its home and no keychain
#     item for one;
#   - the user's trust settings are as they were, and the search engine it
#     chose is removed again.
#
# customer, which gates: the part of ci/test-journey.sh's customer journey
# that happens in the app, on the Syndeo.app the package installed, and
# nothing of launch's breadth. Opened by its path, as Finder opens it: running
# as com.sum.syndeo from that bundle, with an on-screen window, its proxy the
# one helper, from the bundle, and no keystore process; the window holds a web
# view and shows the start page; https://example.com, typed with this
# instance's own query, shows its own text and the proxy's count rises (the
# journey requires the trust settings and keychains unchanged around it);
# asked to quit, it exits with its proxy. Then opened again, and all of that
# again. With `again`, after a reinstall: one opening, the same checks. It
# made no keystore changes.
# In the first opening, Reload: a fresh https page, then the sidebar's
# Reload, pressed as a person presses it. The address and the page have to stay the
# page's. The reload has to consult the origin through Syndeo's proxy:
# - the proxy's revalidations or misses rise, whether the origin then
#   answers 304 or a new page;
# - and nothing is answered from the proxy's cache alone: its hits rise no
#   more than its revalidations, and it serves nothing stale.
# A reload the proxy answered from its cache, even with a miss beside it for
# something else, fails. The proxy's counters are read in a tab of their own,
# opened from the command bar (File > New Tab, the proxy's page typed there),
# then closed, so they bracket the reload and nothing else. No exact count is
# required, since what a page loads and how its server marks it can vary.
# Kept in reload.txt too.
#
# refuse, which gates: a bundle whose proxy cannot start opens all the same,
# its window says it cannot browse and holds no web view, and no helper runs.
#
# launch also measures, without gating: a page on this runner's own loopback,
# and whether the proxy's count moved for it; and how the proxy logged the
# fetch that failed.
#
# mutant, which gates: the app given is one of ci/macos-app/mutants.py's,
# with one safeguard taken out, and this passes only if the checks meant to
# catch it fail, at least one, and no other check does: https, typed and
# asked for by another application, for no-pinning-delegate (while http,
# rendered and counted, still works), a
# page's links in the window for no-navigation-policy, in a new tab for
# any-scheme-in-a-new-tab, an ftp address and a file another application
# asks Syndeo to open refused for asked-any-scheme, typing kept through a
# page's arrival for no-editing-guard, the bar for a name for direct-for-every-name, a link to
# an IPv6 address with a zone for zoned-links-followed, Reload consulting
# the origin for reload-from-cache, Clear Browsing Data forgetting the
# closed tabs and a session kept from a last quit (which it writes first)
# for tabs-kept-after-clear, and a WebSocket through Syndeo for
# websocket-headers-stripped. For the agents' four, the part of agents each
# has to fail, after agents are turned on: the prompts (approval:) and
# JavaScript refused (grants:) for agent-approval-skipped, what a grant allows
# (grants:) for agent-grant-unenforced, root refused (peer:) for
# agent-peer-unchecked, and the agent's https page through the proxy,
# pinned (agent traffic:), for agent-unproxied-tab. For
# agent-downloads-allowed, agent-downloads' checks (agent downloads:), after
# the prompt; for download-challenge-unpinned, downloads' files arriving
# over TLS connections of their own, their challenges answered with
# Syndeo's authority (downloads:). For favorites-in-agent-windows and
# agent-tabs-follow-spaces, with the person's favorites and spaces written
# first, an agent's window showing no favorite tile and its tab's menu
# offering no Add to Favorites, and its tabs still listed after the person
# switches spaces (apart:). For subframe-downloads-allowed, the window's
# rule's hidden frames alone (downloads: a hidden cross-origin iframe); for
# automatic-downloads-unlimited, its page trying three automatic downloads,
# and what the person asks for there, alone (downloads: a page that tries
# three automatic downloads); for downloads-kept-after-clear, Clear Browsing
# Data and the downloads alone (downloads: Clear Browsing Data). For
# spaces-take-out-unlisted, with the sidebar's two spaces written first and
# no session, sidebar's spaces check, to its first failure: what each space
# shows after Next Space, Previous Space, its emoji and Delete Space
# (spaces:). Any other failure is a failure.
#
# agents, which gates programs on this Mac driving Syndeo with the person's
# leave: see the section of that name below.
#
# downloads and agent-downloads, which gate downloads in a person's window
# and none in an agent's tab: see the section named downloads below.
#
# routes, which gates: the bar's route against what WebKit actually does,
# the proxy caching nothing from this Mac, and Clear Browsing Data. From a
# fresh WebKit state (Syndeo's WebKit caches and storage removed first) and
# with a fresh token in every address, so that no cached copy stands in for a
# fetch, it types each address and requires what address::route says:
#   - Direct, the bar saying "Direct — not cached by Syndeo", and WebKit's own
#     networking process, not the proxy, seen by the origin
#     (ci/macos-app/route-origin.py): localhost and localhost., 127.0.0.1,
#     [::1], [::ffff:127.0.0.1], and 127/8's last host address and 127.0.0.2,
#     aliased on lo0 for the time it gates; and 127.0.0.5, which is not
#     assigned, by the proxy's count not moving;
#   - Through Syndeo, the bar saying "Through Syndeo", and the proxy seen:
#     every name, whatever it resolves to — this Mac's .local name, a public
#     name for 127.0.0.1, a single label (in /etc/hosts for that time), a
#     name under .localhost; and, by the proxy's own count, a genuinely
#     remote public address (example.com's, never aliased) and the IPv4
#     addresses just outside each range, the bar saying so on the proxy's
#     own page;
#   - Local, where which way WebKit goes varies and is recorded, not
#     asserted: the bar saying "Local — not cached by Syndeo", and the
#     proxy's cache taking nothing from a page any cache may keep — this
#     Mac's LAN address and every local-network address aliased on lo0
#     (10/8, 172.16/12, 192.168/16, 169.254/16 and 100.64/10 addresses,
#     each range's first and last host address, IPv6 unique local ones, and
#     one carried in IPv6 as ::ffff:10.255.42.1);
#     and, by the proxy's count, local-network addresses that are not this
#     Mac's, the bar saying Local if a page comes back;
#   - after a redirect, the final page's route: a name redirecting to
#     127.0.0.1 is Direct, one redirecting to 10.255.42.1 is Local, and
#     127.0.0.1 redirecting to a public page is Through Syndeo;
#   - an IPv6 address with a zone is refused, typed and followed from a
#     page's link, with the same words, and the origin hears of neither;
#   - an https image from another host, on a page this Mac serves, comes
#     through the proxy with Syndeo's authority in no trust settings.
# It measures, without gating, [::], a public address carried in IPv6, and
# IPv6 addresses this runner has no route to: just outside the ranges, and
# unique local and link-local ones.
# Then: a public page is cached by the proxy, and a cacheable page from this
# Mac, reached through the proxy by a name, is not; and Settings > Clear
# Browsing Data asks first, then empties the proxy's cache (the same proxy
# runs on) and website storage, and WebKit's cache stops answering for a page
# it had kept. It puts lo0 and /etc/hosts back and requires them, and the
# trust settings, exactly as they were.
#
# realtime, which gates WebSockets through Syndeo and WebRTC around it,
# against ci/macos-app/realtime-origin.py, which logs every handshake it is
# sent, with its Upgrade and Connection headers and the process it came from,
# and every STUN datagram, with the process it came from. Each case is a page
# on this Mac's loopback, which WebKit reaches by itself, whose script says
# what happened; kept in realtime.txt with what the origin saw and the
# proxy's count before and after:
#   - the start page says that WebRTC connects directly, not through
#     Syndeo, and that Syndeo is not a VPN;
#   - a WebSocket to 127.0.0.1, which WebKit opens itself, opens, carries a
#     ping back and closes cleanly;
#   - a WebSocket through Syndeo, by a public name for 127.0.0.1, does the
#     same, and reaches the origin from the proxy with Upgrade: websocket,
#     answered 101; and the proxy's count does not move, since a WebSocket
#     never goes near its cache;
#   - WebRTC is there, and goes around Syndeo, as the start page says: STUN
#     at this Mac's LAN address and at 127.0.0.1 reaches this Mac's server,
#     none of it from the proxy, and the proxy's count does not move.
# Measured, not gated, because what they do is theirs: a WebSocket to a
# public echo server by ws:// and wss://, what a public STUN server answered,
# and whether two connections in one page join.
#
# looks, which gates the window's controls and browsing in light and in dark
# appearance, the runner's own, set through System Events for each opening
# and put back as it was at the end, which is gated too; and keeps pictures
# of what it looks like: in each, the start page, a page that came through
# Syndeo, a page on this Mac's loopback (Direct), Syndeo's own page for an
# address it refuses, and Settings, each a looks-*.png in the logs, with how
# light its top and the content below it are (ci/macos-app/luma.py),
# measured and not gated.
#
# tabs, which gates tabs, from no kept session and with macOS's own "keep
# windows" setting as the runner has it, on pages this Mac serves, reached
# through Syndeo by a public name for 127.0.0.1:
# The tabs are read as a person sees them, from the sidebar's rows in the
# window in front: in order, which is in front, pinned, icon and loading.
#   - History > Reopen Last Closed Tab is ⇧⌘T and View > Show All Tabs ⇧⌘\;
#     View has Show Tab Bar and Show All Tabs, once each; with several tabs,
#     File has AppKit's
#     Close Other Tabs, once; Window has Duplicate Tab and Pin Tab, and
#     History Reopen All Windows from Last Session and Recently Closed;
#   - the window takes its title from its page, and so does its tab's row;
#   - with the mouse, as a person clicks: ⌘-click and a middle-click on a
#     link each open it in a tab behind the page, which stays in front, the
#     tabs after it in the order they were opened, with their pages' titles;
#     ⇧⌘-click opens one in front, right after the page; each tab's page came
#     through Syndeo; ⌘-click on a file: link opens no tab, leaves the page
#     and shows nothing of the file; AppKit's own tab bar stays hidden;
#   - ⌘1, ⌘2 and ⌘3 show those tabs, and ⌘9 the last; pressing a tab's row
#     shows that tab;
#   - a tab's row shows the icon its page names, a globe for a page that
#     names none, and that it is loading, until its page has arrived;
#   - Window > Duplicate Tab opens the page again in front, right after it,
#     with its history; Window > Pin Tab puts the tab first, its row
#     marked with a pin; a secondary click on a tab's row
#     opens Syndeo's menu for it, Unpin Tab for a pinned one, and its
#     Duplicate Tab duplicates that tab; a Control-click on a row, which
#     macOS makes a secondary click, opens the same menu, choosing no tab;
#   - File > Close Other Tabs closes all but the pinned one, which says no to
#     closing, and this one;
#     History > Recently Closed lists them by title; ⇧⌘T opens the last one
#     closed again, and Recently Closed > Page A that one;
#   - ⇧⌘\ and View > Show All Tabs show AppKit's overview, and each, again,
#     leaves it, as does Escape: gated on AppKit's own state, the tab group's
#     isOverviewVisible, which the app logs before each request and a second
#     after, since on the runner the overview is not a window to
#     Accessibility;
#   - quit: the session is kept, readable by this user alone, with one tab
#     pinned; opened again, the pinned tab is first, beside the start page,
#     and opens its page when shown; History > Reopen All Windows from Last
#     Session opens the rest, in a window of their own;
#   - quit with macOS set to keep windows (NSQuitAlwaysKeepsWindows, for
#     this application only): opened again, every window's tabs are back;
#   - Clear Browsing Data forgets the closed tabs and the session: History >
#     Reopen Last Closed Tab and Reopen All Windows from Last Session are not
#     offered, Recently Closed is empty, and the session file is gone.
# It measures, without gating, memory per tab, as README's Memory section
# measures memory: the same page in one tab and in five, each tab past the
# first opened from the command bar, sampled over the same interval; kept in
# tabs-memory.txt. It removes the setting it made and the session.
#
# sidebar, which gates the sidebar's rows being made only in the window in
# front of its tab group, and what the sidebar shows as the person changes
# spaces, and measures the app's memory with many tabs. First, in an
# opening of its own with two spaces, the second empty (sidebar_spaces):
# Next Space into the empty one opens a tab there whose sidebar shows that
# space's name, its row and New Tab; Previous Space, the second space's
# emoji pressed in the switcher, and Delete Space each show the space then
# current, its name and its tabs, the one in front marked, and New Tab; and
# the app then holds one row a tab of the window in front. Then, on
# pages this Mac serves (sidebar-1.html to sidebar-50.html, each titled
# "Sidebar page I"), each asked for by another application, as `open -a`
# asks, so that each opens in a tab of its own, in front, after the last;
# after 10, 30 and 50 of them, every tab is visited in turn by pressing its
# row in the sidebar of the window in front, as a person clicks it, and has
# to come to the front. Then, with 30, it requires that:
#   - the window in front lists every tab, in order, by its title, then New
#     Tab, each by syndeo.sidebar-tab;
#   - Accessibility finds no row in any other window it has: it has one
#     window for each tab group, the tab in front's, so this cannot see the
#     other tabs' windows, and the next checks are the ones that can;
#   - the app holds one row for each tab between all its windows' sidebars,
#     not one in each window (N, not N²), which it logs ("sidebar rows
#     held=…") each time rows are made, let go or handed to the tab
#     brought to the front; and the rows that exist, New Tab's included,
#     are under twice that, a bound that tells N from N² and no measured
#     limit;
#   - each tab's row was made once, all told: none made again when a tab
#     comes to the front;
#   - the app's physical footprint (below) grew under
#     $SIDEBAR_GROWTH MB from one tab to 30, each visited: what a bitmap of
#     the window's size behind each tab's page, kept while it is behind
#     another, would pass (see SIDEBAR_GROWTH for what was measured).
# It measures, without gating, the app's physical footprint
# (proc_pid_rusage's phys_footprint, what Activity Monitor calls Memory)
# after 10, 30 and 50 tabs, each visited, with `footprint`'s categories for
# each kept in sidebar-footprint-*.txt, and how long opening and visiting
# took; all of it kept in sidebar.txt.
#
# measure, which only reports: what this runner allows a test to do —
# Accessibility, Apple Events to System Events, and whether a user-domain
# trust change raises an interactive authorization dialog — so the
# onboarding test is designed against what was seen, not assumed. The probe
# certificate it trusts is a throwaway, removed afterwards, and the trust
# settings have to be exactly as they were or this fails.
#
# Every mode changes the user's state, so each refuses unless
# SYNDEO_ALLOW_APP_TEST=yes, which only CI's disposable runners set.
set -uo pipefail

ID=com.sum.syndeo
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
LOGS="${RUNNER_TEMP:-${TMPDIR:-/tmp}}/syndeo-app-test"
fails=0

say() { printf 'test-app: %s\n' "$*"; }
ok() { printf '  PASS  %s\n' "$1"; }
FAILED=''
bad() {
  printf '  FAIL  %s — %s\n' "$1" "$2"
  fails=$((fails + 1))
  FAILED="$FAILED$1"$'\n'
}
must() { [ "$1" = yes ] && ok "$2" || bad "$2" "${3:-}"; }

[ "$(uname -s)" = Darwin ] || { say "macOS only"; exit 2; }
[ "${SYNDEO_ALLOW_APP_TEST:-}" = yes ] || {
  say "refusing: this opens an application and changes the user's state; only on a disposable runner, with SYNDEO_ALLOW_APP_TEST=yes"
  exit 2
}
mkdir -p "$LOGS"
APPCTL="$LOGS/appctl"
swiftc -O -o "$APPCTL" "$here/macos-app/appctl.swift" >"$LOGS/swiftc.log" 2>&1 || { say "could not build appctl"; cat "$LOGS/swiftc.log"; exit 2; }

# The path of the image pid runs, as the kernel has it.
image_of() {
  python3 -I -c '
import ctypes, sys
proc = ctypes.CDLL("/usr/lib/libproc.dylib")
buf = ctypes.create_string_buffer(4096)
n = proc.proc_pidpath(int(sys.argv[1]), buf, 4096)
print(buf.value.decode() if n > 0 else "")' "$1"
}
alive() { kill -0 "$1" 2>/dev/null; }
# wait_for SECONDS COMMAND...: until COMMAND succeeds, or the time is up.
wait_for() {
  local until=$((SECONDS + $1))
  shift
  while ! "$@" >/dev/null 2>&1; do
    [ "$SECONDS" -lt "$until" ] || return 1
    sleep 0.5
  done
}
gone() { ! alive "$1"; }
no_app() { [ -z "$("$APPCTL" pids "$ID")" ]; }
keystore_item() { security find-generic-password -s com.sum.syndeo.keystore >/dev/null 2>&1 && echo present || echo absent; }

CANNOT_BROWSE="Syndeo can't open websites right now."
# This instance's query for example.com (see started).
FRESH=''
# The log of the application started last (see started).
APP_LOG=''
# Arguments started hands the application through open, after --args when
# set: none, unless a check says otherwise.
OPEN_ARGS=()
# Environment started gives the application, as open's --env options:
# none, unless a check says otherwise.
OPEN_ENV=()

# What example.com's page itself says. Its <title> is "Example Domain", and
# the window takes its title from the page through its controller, so that is
# no proof the page was shown; this sentence is in the page's body.
EXAMPLE_BODY='This domain is for use in documentation examples'

# started APP ROUND [ADDRESS]: open APP, asking it to open ADDRESS if one is
# given, as another application would, and check what is running: Launch Services has
# it as $ID, from APP, with an on-screen window, and its one child is the
# proxy from APP's Contents/Helpers; no keystore process exists. Sets PID and
# HELPER; returns non-zero if there is no app to check further.
#
# The count and the pid come from one answer of Launch Services per poll,
# never from two: an application in one answer and missing from the next
# would otherwise pass as exactly one, with no pid, and every check after
# would ask about nothing.
started() {
  local app="$1" round="$2" children image windows pids='' until
  PID='' HELPER=''
  APP_LOG="$LOGS/app-$round.stderr"
  # This instance's own query for example.com: random, and nothing else.
  # WebKit's cache persists from one instance to the next, so a page another
  # instance opened could otherwise be shown without this one fetching it.
  FRESH="fresh$(od -An -N8 -tx1 /dev/urandom | tr -d ' \n')"
  if [ -n "${3:-}" ]; then
    open --stdout "$LOGS/app-$round.stdout" --stderr "$LOGS/app-$round.stderr" ${OPEN_ENV[@]+"${OPEN_ENV[@]}"} -a "$app" "$3" || { bad "open ($round)" "open failed"; return 1; }
  else
    open --stdout "$LOGS/app-$round.stdout" --stderr "$LOGS/app-$round.stderr" ${OPEN_ENV[@]+"${OPEN_ENV[@]}"} "$app" ${OPEN_ARGS[@]+"${OPEN_ARGS[@]}"} || { bad "open ($round)" "open failed"; return 1; }
  fi
  until=$((SECONDS + 30))
  while :; do
    pids="$("$APPCTL" pids "$ID")"
    if [ -n "$pids" ] && [ "$(printf '%s\n' "$pids" | wc -l | tr -d ' ')" = 1 ]; then
      PID="$pids"
      break
    fi
    [ "$SECONDS" -lt "$until" ] || break
    sleep 0.5
  done
  if [ -z "$PID" ]; then
    bad "running ($round)" "not exactly one running application is $ID 30 s after open; Launch Services' last answer: [$(printf '%s' "$pids" | tr '\n' ' ')]"
    return 1
  fi
  ok "one running application is $ID ($round, pid $PID)"
  # Asked of Launch Services for that pid, which it may answer only once the
  # application has checked in: CI 39872069798 listed the pid 0.1 s after
  # open, and asked 0.04 s later, before the application had logged anything,
  # it had no identifier for it yet; 0.5 s later it had com.sum.syndeo.
  if wait_for 10 sh -c '[ "$("$1" bundle "$2")" = "$3" ]' _ "$APPCTL" "$PID" "$ID"; then
    ok "Launch Services has pid $PID as $ID ($round)"
  else
    bad "Launch Services has pid $PID as $ID ($round)" "it has '$("$APPCTL" bundle "$PID")' 10 s after listing the pid"
  fi
  image="$(image_of "$PID")"
  must "$([ "$image" = "$app/Contents/MacOS/Syndeo" ] && echo yes)" "it runs $app/Contents/MacOS/Syndeo ($round)" "$image"
  if wait_for 30 "$APPCTL" windows "$PID"; then
    windows="$("$APPCTL" windows "$PID" | tr '\n' ';')"
    ok "it has an on-screen window: $windows ($round)"
  else
    bad "window ($round)" "no on-screen window 30 s after open"
  fi
  must "$(pgrep -x syndeo-keystore >/dev/null && echo no || echo yes)" "no keystore process exists ($round)" "$(pgrep -lx syndeo-keystore)"
  return 0
}

# helper_of ROUND: require pid PID's one child to be APP's proxy; sets HELPER.
helper_of() {
  local app="$1" round="$2" children image
  wait_for 15 pgrep -P "$PID" || true
  children="$(pgrep -P "$PID" | tr '\n' ' ')"
  # shellcheck disable=SC2086 # pids, split on purpose
  set -- $children
  must "$([ "$#" = 1 ] && echo yes)" "exactly one helper runs under it ($round)" "children: ${children:-none}"
  HELPER="${1:-}"
  if [ -n "$HELPER" ]; then
    image="$(image_of "$HELPER")"
    must "$([ "$image" = "$app/Contents/Helpers/syndeo-proxy" ] && echo yes)" "that helper is $app/Contents/Helpers/syndeo-proxy ($round)" "$image"
  fi
}

# browses ROUND: PID's window holds a web view (an AXWebArea) and no error.
has_web_area() { "$APPCTL" ax-tree "$PID" | grep -q '^AXWebArea'; }
browses() {
  if wait_for 20 has_web_area; then ok "its window holds a web view ($1)"; else bad "web view ($1)" "no AXWebArea in its window: $("$APPCTL" ax-tree "$PID" | cut -f1 | sort | uniq -c | tr '\n' ' ')"; fi
  must "$("$APPCTL" ax-tree "$PID" | grep -qF "$CANNOT_BROWSE" && echo no || echo yes)" "and no error ($1)"
}

# stopped ROUND: ask the app to quit, as the Quit menu item would, and
# require it and its helper gone.
stopped() {
  local round="$1"
  "$APPCTL" quit "$ID" || bad "quit ($round)" "nothing was asked to quit"
  if [ -n "$PID" ]; then
    if wait_for 20 gone "$PID"; then ok "asked to quit, it exited ($round)"; else bad "quit ($round)" "pid $PID still running 20 s later"; fi
  fi
  if [ -n "$HELPER" ]; then
    if wait_for 10 gone "$HELPER"; then ok "its helper exited with it ($round)"; else bad "helper ($round)" "pid $HELPER still running 10 s after the app"; fi
  fi
  if wait_for 10 no_app; then ok "nothing runs as $ID ($round)"; else bad "after quit ($round)" "$("$APPCTL" pids "$ID" | tr '\n' ' ')"; fi
}

# The front window, as Accessibility has it; its address field; its page.
front() { "$APPCTL" front-tree "$PID"; }
address() { "$APPCTL" value "$PID" syndeo.address; }
page_says() { front | grep -qE "$1"; }
# at ADDRESS PAGE: there is an address field, it says ADDRESS, and the page says PAGE.
at() {
  local said
  said="$(address)" || return 1
  [ "$said" = "$1" ] && page_says "$2"
}
page_text() { front | grep -E '^AX(StaticText|Heading)' | cut -f2,3 | tr '\t\n' '  ' | head -c 300; }
controls() { printf 'Back %s, Forward %s' "$("$APPCTL" enabled "$PID" syndeo.back)" "$("$APPCTL" enabled "$PID" syndeo.forward)"; }

# placed MODE: judge the front window's parts, as appctl frames prints them
# on stdin; prints a verdict, which starts with "in order" or "placed" when
# all is as MODE requires:
#   order:  the sidebar's controls beside the page, left of it, in this
#           order: Hide Sidebar, Back, Forward and Reload in a row across
#           its top, left to right; the address field below them, with Copy
#           Link at its trailing end; the tabs' rows below that, top to
#           bottom, New Tab the last; Downloads at its foot;
#   route:  the route inside the address field, before Copy Link, beside
#           the page;
#   banner: an agent's banner, its words and its Stop, across the top of
#           the page: above it, within its width, and over none of it;
#           neither over nor under the traffic lights, any of the sidebar's
#           controls or rows, or AppKit's tab bar if that shows; and nothing
#           over either, as a click in its middle finds it; with at least
#           two tabs' rows.
placed() {
  python3 -I -c '
import sys
mode = sys.argv[1]
parts, many, covered = {}, {}, []
for line in sys.stdin:
    name, _, rest = line.rstrip("\n").partition(" ")
    if name == "covered":
        covered.append(rest)
        continue
    box = rest.split("\t")[0].split()
    if len(box) != 4:
        continue
    box = [int(v) for v in box]
    many.setdefault(name, []).append(box)
    parts.setdefault(name, box)
def need(*names):
    missing = [n for n in names if n not in parts]
    if missing:
        sys.exit("missing: " + " ".join(missing) + "; found: " + " ".join(sorted(parts)))
def right(b): return b[0] + b[2]
def bottom(b): return b[1] + b[3]
def middle(b): return (b[0] + b[2] / 2, b[1] + b[3] / 2)
def inside(b, outer):
    x, y = middle(b)
    return outer[0] <= x <= right(outer) and outer[1] <= y <= bottom(outer)
def overlap(a, b):
    return a[0] < right(b) and b[0] < right(a) and a[1] < bottom(b) and b[1] < bottom(a)
if mode == "order":
    need("page", "hide", "back", "forward", "reload", "address", "copy", "new-tab", "downloads")
    page = parts["page"]
    rows = many.get("row", [])
    if not rows:
        sys.exit("no tab rows")
    controls = [(n, b) for n in ("hide", "back", "forward", "reload", "address", "copy", "new-tab", "downloads") for b in many[n]]
    controls += [("row", b) for b in rows]
    for name, b in controls:
        if right(b) > page[0] + 1:
            sys.exit("%s is not beside the page, left of it: %r, the page %r" % (name, b, page))
    nav = [parts[n] for n in ("hide", "back", "forward", "reload")]
    for (a, b), names in zip(zip(nav, nav[1:]), ("hide back", "back forward", "forward reload")):
        if not (a[0] < b[0] and abs(middle(a)[1] - middle(b)[1]) <= 4):
            sys.exit("not in a row, left to right: %s %r %r" % (names, a, b))
    addr = parts["address"]
    if addr[1] < max(bottom(b) for b in nav) - 1:
        sys.exit("the address field is not below Back, Forward and Reload: %r" % (addr,))
    copy = parts["copy"]
    if not (inside(copy, addr) and middle(copy)[0] > middle(addr)[0]):
        sys.exit("Copy Link is not at the end of the address field: %r, %r" % (copy, addr))
    if rows[0][1] < bottom(addr) - 1:
        sys.exit("the first row is not below the address field: %r, %r" % (rows[0], addr))
    for a, b in zip(rows, rows[1:]):
        if b[1] <= a[1]:
            sys.exit("the rows are not top to bottom: %r, %r" % (a, b))
    new = parts["new-tab"]
    if new[1] <= rows[-1][1]:
        sys.exit("New Tab is not the last row: %r, %r" % (new, rows[-1]))
    down = parts["downloads"]
    if down[1] < bottom(new) - 1:
        sys.exit("Downloads is not at the foot, below New Tab: %r, %r" % (down, new))
    print("in order, with %d tab rows" % len(rows))
elif mode == "route":
    need("page", "address", "route", "copy")
    route, addr, copy, page = parts["route"], parts["address"], parts["copy"], parts["page"]
    if not inside(route, addr):
        sys.exit("the route is not in the address field: %r, %r" % (route, addr))
    if right(route) > copy[0] + 1:
        sys.exit("the route is not before Copy Link: %r, %r" % (route, copy))
    if right(route) > page[0] + 1:
        sys.exit("the route is not beside the page: %r, %r" % (route, page))
    print("in order: in the address field, before Copy Link")
elif mode == "banner":
    need("indicator", "stop", "page", "address")
    ind, page = parts["indicator"], parts["page"]
    banner = [("its words", ind), ("its Stop", parts["stop"])]
    for what, b in banner:
        if overlap(b, page):
            sys.exit("the banner is over the page: %s %r, the page %r" % (what, b, page))
        if bottom(b) > page[1] + 1 or b[0] < page[0] - 1 or right(b) > right(page) + 1:
            sys.exit("the banner is not across the top of the page: %s %r, the page %r" % (what, b, page))
    if covered:
        sys.exit("the banner is covered: " + "; ".join(covered))
    for name in ("lights", "hide", "back", "forward", "reload", "address", "route", "copy", "favorite", "folder", "row", "new-tab", "downloads", "space", "tab-bar"):
        for what, b in banner:
            for c in many.get(name, []):
                if overlap(b, c):
                    sys.exit("the banner and the %s overlap: %s %r, the %s %r" % (name, what, b, name, c))
    rows = many.get("row", [])
    print("placed, with %d tabs in the sidebar" % len(rows))
' "$1" 2>&1
}

# chrome WHEN: the front window's controls are its sidebar's, beside the
# page, in the order `placed order` says, each found by the identifier it
# always had or by what it says; Reload says Reload; and AppKit's own tab
# bar is hidden.
chrome() {
  local frames verdict
  frames="$("$APPCTL" frames "$PID" 2>&1)"
  printf '%s\n' "$frames" >"$LOGS/chrome-$1.txt"
  verdict="$(printf '%s\n' "$frames" | placed order)"
  must "$(printf '%s' "$verdict" | grep -q '^in order' && echo yes)" \
    "the controls are in the sidebar, beside the page, in this order: Hide Sidebar, Back, Forward, Reload; the address field, with Copy Link; the tabs' rows, New Tab last; Downloads ($1)" \
    "$verdict; $(tr '\n' ';' <"$LOGS/chrome-$1.txt")"
  must "$("$APPCTL" describe "$PID" syndeo.reload | grep -q 'Reload' && echo yes)" "the sidebar's Reload says Reload ($1)" \
    "it says '$("$APPCTL" describe "$PID" syndeo.reload)'"
  must "$("$APPCTL" tab-bar "$PID" >/dev/null 2>&1 && echo yes)" "AppKit's own tab bar is hidden ($1)" "$("$APPCTL" tab-bar "$PID" 2>&1)"
}

# route_words WHEN: the front window's page came through Syndeo, and the
# address field's route, in the sidebar, says so: Through Syndeo, with its
# help tag those words first, then what each route means.
route_words() {
  local help verdict
  must "$([ "$(bar)" = "$SYNDEO_LABEL" ] && echo yes)" "the address field's route says '$SYNDEO_LABEL' ($1)" "it says '$(bar)'"
  verdict="$("$APPCTL" frames "$PID" 2>&1 | placed route)"
  must "$(printf '%s' "$verdict" | grep -q '^in order' && echo yes)" "and it is in the address field, in the sidebar ($1)" "$verdict"
  help="$("$APPCTL" describe "$PID" syndeo.route | cut -f2)"
  must "$([[ "$help" == "$SYNDEO_LABEL. How this page was reached."* ]] && echo yes)" \
    "and its help tag is its words, then what each route means ($1)" "help: '${help:-none}'"
}

# look NAME: a picture of PID's front window, the one Accessibility has in
# front, which the checks before it used, kept as looks-NAME.png in the
# logs, and how light its top and the content below it are; measured, never
# gated, since what a runner lets a picture show is the runner's.
look() {
  local id file="$LOGS/looks-$1.png"
  id="$("$APPCTL" front-window-id "$PID")"
  rm -f "$file"
  if [ -n "$id" ] && screencapture -x -o -l "$id" "$file" 2>/dev/null && [ -s "$file" ]; then
    printf '  MEASURE  %s: looks-%s.png, %s\n' "$1" "$1" "$(python3 -I "$here/macos-app/luma.py" "$file" 2>&1 | head -c 160)"
  else
    printf '  MEASURE  %s: no picture of the window could be taken (window %s)\n' "$1" "${id:-not found}"
  fi
}

# arrive ADDRESS PAGE WHAT: within 30 s the front window's address field says
# ADDRESS and its page says PAGE, an extended regular expression.
arrive() {
  if wait_for 30 at "$1" "$2"; then ok "$3"; else bad "$3" "address field: '$(address)'; page: $(page_text); $(controls)"; fi
}

# choose MENU ITEM: bring the app to the front and press MENU > ITEM.
choose() {
  "$APPCTL" activate "$PID" >/dev/null || true
  "$APPCTL" menu "$PID" "$1" "$2" || bad "$1 > $2" "no such menu item to press; $1 has: $("$APPCTL" menu-items "$PID" "$1" | tr '\n' '|')"
}

# close_tab WHEN: press File's one enabled item whose shortcut is exactly
# Command-W, whatever AppKit titles it at that moment: Close, or Close Tab
# once it has seen the window's tabs.
close_tab() {
  local title
  "$APPCTL" activate "$PID" >/dev/null || true
  if title="$("$APPCTL" menu-key "$PID" File W)"; then
    ok "File has one enabled ⌘W item, '$title', and it was pressed ($1)"
  else
    bad "File's ⌘W item ($1)" "$title; File has: $("$APPCTL" menu-items "$PID" File | tr '\n' '|')"
  fi
}

# bar_open TEXT WHAT: File > New Tab, which shows the command bar over the
# page, then TEXT typed there and Return, as a person would; WHAT is that the
# app then reports one more window, the new tab, within 15 s. Returns
# non-zero if it does not.
bar_open() {
  local opened
  opened="$(grep -c 'a window opened' "$APP_LOG")"
  choose File "New Tab"
  if ! wait_for 10 "$APPCTL" bar "$PID"; then
    bad "$2" "File > New Tab showed no command bar: $("$APPCTL" titles "$PID" | tr '\n' '|')"
    return 1
  fi
  if ! "$APPCTL" bar-type "$PID" "$1" >/dev/null; then
    bad "$2" "nothing could be typed in the command bar"
    return 1
  fi
  if wait_for 15 opened_since "$APP_LOG" "$opened"; then
    ok "$2"
  else
    bad "$2" "the app reports no new window: $(grep 'a window' "$APP_LOG" | tail -n 2 | tr '\n' ' ')"
    return 1
  fi
}

# The app's log, its proxy's lines included, without terminal colours.
plain_log() { perl -pe 's/\e\[[0-9;]*m//g' "$1"; }

# visit TEXT ADDRESS PAGE WHAT: File > Open Location…, then TEXT typed and
# Return, as a person would; then require arrive ADDRESS PAGE.
visit() {
  choose File "Open Location…"
  if "$APPCTL" type "$PID" "$1" >/dev/null; then arrive "$2" "$3" "$4"; else bad "$4" "pid $PID could not be brought to the front to type into"; fi
}

# shortcuts: each menu item a person reaches by keyboard has its shortcut,
# Command and one key, as AppKit has it.
shortcuts() {
  local menu item key have
  while IFS='|' read -r menu item key; do
    have="$("$APPCTL" shortcut "$PID" "$menu" "$item")"
    must "$([ "$(printf '%s' "$have" | tr '[:lower:]' '[:upper:]')" = "$key 0" ] && echo yes)" "$menu > $item is ⌘$key" "${have:-no such item}"
  done <<'EOF'
Syndeo|Settings…|,
Syndeo|Quit Syndeo|Q
File|New Tab|T
File|New Window|N
File|Open Location…|L
File|Close|W
View|Reload Page|R
View|Stop Loading|.
View|Toggle Sidebar|S
History|Back|[
History|Forward|]
EOF
}

# The free port of a loopback origin this test starts, and its pid. A plain
# TCPServer: http.server's own looks this host's name up when it binds, which
# on the runner took longer than the test waits. Its /slow.html answers 8 s
# after it is asked for, with SYNDEO-SLOW-PAGE. It serves policy.html: a
# page whose links and scripts go to schemes a window's main frame may not
# show, in the window and in a new tab, and one link to a web page in a new
# tab. What they point at says SYNDEO-...-PAGE, or is /etc/passwd.
ORIGIN_PORT='' ORIGIN_PID=''
origin() {
  local dir="$LOGS/origin"
  [ -n "$ORIGIN_PORT" ] && return 0
  mkdir -p "$dir"
  cat >"$dir/policy.html" <<'EOF'
<!doctype html><meta charset="utf-8"><title>Policy test</title>
<h1>Policy test</h1>
<p><a href="file:///etc/passwd">file link</a></p>
<p><a href="mailto:someone@example.com">mail link</a></p>
<p><a href="ftp://example.com/">ftp link</a></p>
<p><button onclick="location.href = URL.createObjectURL(new Blob(['<h1>SYNDEO-BLOB-PAGE</h1>'], {type: 'text/html'}))">blob navigation</button></p>
<p><button onclick="location.href = 'data:text/html,<h1>SYNDEO-DATA-PAGE</h1>'">data navigation</button></p>
<p><a href="file:///etc/passwd" target="_blank">file in a new tab</a></p>
<p><a href="mailto:someone@example.com" target="_blank">mail in a new tab</a></p>
<p><button onclick="window.open(URL.createObjectURL(new Blob(['<h1>SYNDEO-BLOB-PAGE</h1>'], {type: 'text/html'})))">blob in a new tab</button></p>
<p><button onclick="window.open('data:text/html,<h1>SYNDEO-DATA-PAGE</h1>')">data in a new tab</button></p>
<p><a href="http://example.com/" target="_blank">Example in a new tab</a></p>
EOF
  # What agents act on: a field, a button, a form, a link, and room to scroll.
  cat >"$dir/agent.html" <<'EOF'
<!doctype html><meta charset="utf-8"><title>Agent test</title>
<h1>Agent test</h1>
<form onsubmit="event.preventDefault(); document.getElementById('out').textContent = 'SUBMITTED ' + this.who.value">
<p><label>Name <input name="who" id="who"></label>
<button type="button" onclick="document.getElementById('out').textContent = 'CLICKED ' + document.getElementById('who').value">Say it</button></p>
</form>
<p id="out">nothing yet</p>
<p><a href="/second.html">Second page</a></p>
<div style="height: 4000px"></div>
EOF
  printf '<!doctype html><meta charset="utf-8"><title>Second</title><p>SYNDEO-SECOND-PAGE</p>\n' >"$dir/second.html"
  python3 -I -u -c '
import http.server, os, socketserver, sys, time
os.chdir(sys.argv[1])
class Handler(http.server.SimpleHTTPRequestHandler):
    def do_GET(self):
        if not self.path.startswith("/slow.html"):
            return super().do_GET()
        time.sleep(8)
        body = b"<!doctype html><title>Slow page</title><p>SYNDEO-SLOW-PAGE</p>"
        self.send_response(200)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)
class Server(socketserver.ThreadingTCPServer):
    daemon_threads = True
    # A client that hangs up, before its request is read or while it is
    # answered, is no failure of this origin: a line in its log, and no
    # traceback. Anything else still prints one, which fails the test.
    def handle_error(self, request, client_address):
        error = sys.exc_info()[1]
        if not isinstance(error, (ConnectionResetError, BrokenPipeError, ConnectionAbortedError)):
            return super().handle_error(request, client_address)
        print("a client hung up: %s:%s" % client_address[:2], type(error).__name__, error, flush=True)
server = Server(("127.0.0.1", 0), Handler)
print("port", server.server_address[1], flush=True)
server.serve_forever()' "$dir" >"$LOGS/origin.log" 2>&1 &
  ORIGIN_PID=$!
  wait_for 10 grep -q '^port [0-9]' "$LOGS/origin.log" || { bad "loopback origin" "it did not start: $(head -c 200 "$LOGS/origin.log")"; return 1; }
  ORIGIN_PORT="$(sed -n 's/^port \([0-9][0-9]*\)$/\1/p' "$LOGS/origin.log" | head -n 1)"
}
# raised LOG: what the tracebacks in LOG raised, each told once: the line a
# traceback ends with, its exception and message, and not the source or the
# carets Python 3.13 and later print above it. For a traceback cut short,
# the log's last line instead.
raised() {
  local said
  said="$(awk '
    /^Traceback \(most recent call last\):/ { t = 1; next }
    t && /^[^ \t]/ { if (!seen[$0]++) printf "%s%s", (n++ ? "; " : ""), $0; t = 0 }' "$1")"
  [ -n "$said" ] || said="a traceback with no exception after it; its log ends: $(tail -n 1 "$1")"
  printf '%s' "${said:0:400}"
}

# origin_stop: stop the loopback origin, which has to be running until then
# and stop for the SIGTERM sent, and nothing else. Reaped here, so the shell
# does not report the stop it was asked for; any other end, or a traceback in
# its log, is a failure. A client hanging up prints none (see origin).
origin_stop() {
  local status
  [ -n "$ORIGIN_PID" ] || return 0
  if kill -0 "$ORIGIN_PID" 2>/dev/null; then
    kill "$ORIGIN_PID"
    wait "$ORIGIN_PID" 2>/dev/null
    status=$?
    [ "$status" = 143 ] || bad "loopback origin" "it ended with status $status, not from the SIGTERM sent: $(tail -n 3 "$LOGS/origin.log" | tr '\n' ' ')"
  else
    wait "$ORIGIN_PID" 2>/dev/null
    status=$?
    bad "loopback origin" "it had already ended, status $status, before it was stopped: $(tail -n 3 "$LOGS/origin.log" | tr '\n' ' ')"
  fi
  if grep -q 'Traceback' "$LOGS/origin.log"; then
    bad "loopback origin" "it raised: $(raised "$LOGS/origin.log")"
  fi
  ORIGIN_PORT='' ORIGIN_PID=''
}

# counted WHEN: open the proxy's own page, which only the proxy answers, and
# set COUNTED to the requests it has counted so far, and ENTRIES to how many
# entries its cache holds.
COUNTED='' ENTRIES=''
counted() {
  visit "http://syndeo.local/stats" "http://syndeo.local/stats" 'requests [0-9]+' "the proxy's own page opens ($1)"
  COUNTED="$(front | grep -oE 'requests [0-9]+' | head -n 1 | cut -d' ' -f2)"
  ENTRIES="$(front | grep -oE 'entries [0-9]+' | head -n 1 | cut -d' ' -f2)"
}

# settings_open WHEN: Syndeo > Settings…, and the Settings window in front.
settings_open() {
  choose Syndeo "Settings…"
  if wait_for 10 "$APPCTL" value "$PID" syndeo.search; then
    ok "Syndeo > Settings… opens Settings ($1)"
  else
    bad "Settings ($1)" "no Settings window in front: $("$APPCTL" titles "$PID" | tr '\n' '|')"
  fi
}

# settings_close WHEN: close the Settings window as File > Close would,
# leaving a browser window in front.
settings_close() {
  "$APPCTL" activate "$PID" >/dev/null || true
  "$APPCTL" menu-key "$PID" File W >/dev/null || bad "closing Settings ($1)" "File has not exactly one enabled ⌘W item"
  if wait_for 10 "$APPCTL" value "$PID" syndeo.address; then
    ok "closing Settings leaves a browser window in front ($1)"
  else
    bad "closing Settings ($1)" "no address field in front: $("$APPCTL" titles "$PID" | tr '\n' '|')"
  fi
}

# chosen ENGINE: the stored search engine is ENGINE.
chosen() { [ "$(defaults read "$ID" SearchEngine 2>/dev/null)" = "$1" ]; }

# setting KEY: what Syndeo keeps under KEY, quoted, or "not set": the value
# alone, never the line defaults logs on stderr for a key that is missing.
setting() {
  local value
  if value="$(defaults read "$ID" "$1" 2>/dev/null)"; then printf "'%s'" "$value"; else printf 'not set'; fi
}

# searching LOG: Settings offers DuckDuckGo, Brave Search and Off, and shows
# Off before anyone chose, since no engine is chosen for anybody: a word is
# then refused and nothing is sent. Brave Search and Off, chosen, are kept,
# and with Off a word is refused the same way. A stored Google, Bing or
# Startpage, offered until 0.3.0, as a Mac that chose one keeps it: Settings
# shows Off, the stored id is left as it was, and a word is refused with a
# page saying searches were not moved to another engine, and nothing is
# sent. With DuckDuckGo, words typed are sent nowhere, and leaving the field
# sends nothing either, until Return, which opens DuckDuckGo's fixed https
# address with them encoded, through the proxy; and nothing of what was
# searched for is in a log.
searching() {
  local log="$1" before items said gone word query='syndeo search & test' expected='https://duckduckgo.com/?q=syndeo+search+%26+test'
  must "$(defaults read "$ID" SearchEngine >/dev/null 2>&1 && echo no || echo yes)" "no search engine has been chosen yet" "it is $(setting SearchEngine)"
  settings_open "search"
  must "$([ "$("$APPCTL" value "$PID" syndeo.search)" = 'Off — Syndeo does not search' ] && echo yes)" \
    "Settings shows search Off before anyone chose an engine: none is chosen for them" "it shows '$("$APPCTL" value "$PID" syndeo.search)'"
  items="$("$APPCTL" popup-items "$PID" syndeo.search | tr '\n' '|')"
  must "$([ "$items" = 'DuckDuckGo|Brave Search|Off — Syndeo does not search|' ] && echo yes)" \
    "it offers DuckDuckGo, Brave Search and Off, and not Google, Bing or Startpage" "$items"
  settings_close "search, nothing chosen"
  counted "before a word, with nothing chosen"
  before="$COUNTED"
  visit "bread" "bread" 'does not search' "with nothing chosen, a word is refused by Syndeo's own page, which says it was not sent anywhere"
  counted "after a word, with nothing chosen"
  must "$([ -n "$before" ] && [ "$COUNTED" = "$before" ] && echo yes)" "and nothing was sent with nothing chosen: the proxy's count stayed at ${before:-?}" "now ${COUNTED:-?}"

  settings_open "search, choosing"
  said="$("$APPCTL" pick "$PID" syndeo.search "Brave Search")" || bad "choosing Brave Search" "${said:-appctl pick failed, saying nothing}"
  if wait_for 5 chosen brave; then ok "choosing Brave Search is kept"; else bad "choosing Brave Search" "the setting is $(setting SearchEngine)"; fi
  said="$("$APPCTL" pick "$PID" syndeo.search "Off — Syndeo does not search")" || bad "choosing Off" "${said:-appctl pick failed, saying nothing}"
  if wait_for 5 chosen off; then ok "choosing Off is kept"; else bad "choosing Off" "the setting is $(setting SearchEngine)"; fi
  settings_close "search off"
  counted "before a word, with search off"
  before="$COUNTED"
  visit "oat" "oat" 'does not search' "with search off, a word is refused by Syndeo's own page, which says it was not sent anywhere"
  counted "after a word, with search off"
  must "$([ -n "$before" ] && [ "$COUNTED" = "$before" ] && echo yes)" "and nothing was sent: the proxy's count stayed at ${before:-?}" "now ${COUNTED:-?}"

  # Google, Bing and Startpage, offered until 0.3.0, as a Mac that chose
  # one keeps them: each reads as Off, so words go to no engine nobody
  # chose, and the page says so.
  for gone in google bing startpage; do
    word="rye$gone"
    defaults write "$ID" SearchEngine "$gone"
    settings_open "search stored as $gone"
    must "$([ "$("$APPCTL" value "$PID" syndeo.search)" = 'Off — Syndeo does not search' ] && echo yes)" \
      "a stored $gone, no longer offered, shows as Off" "it shows '$("$APPCTL" value "$PID" syndeo.search)'"
    settings_close "search stored as $gone"
    counted "before a word, with $gone stored"
    before="$COUNTED"
    visit "$word" "$word" 'were not moved to another engine' \
      "with $gone stored, a word is refused by Syndeo's own page, which says searches were not moved to another engine"
    counted "after a word, with $gone stored"
    must "$([ -n "$before" ] && [ "$COUNTED" = "$before" ] && echo yes)" "and nothing was sent with $gone stored: the proxy's count stayed at ${before:-?}" "now ${COUNTED:-?}"
    must "$(chosen "$gone" && echo yes)" "and the stored $gone is left as it was, not rewritten to another engine" "it is $(setting SearchEngine)"
  done

  settings_open "search on"
  said="$("$APPCTL" pick "$PID" syndeo.search "DuckDuckGo")" || bad "choosing DuckDuckGo" "${said:-appctl pick failed, saying nothing}"
  if wait_for 5 chosen duckduckgo; then ok "choosing DuckDuckGo is kept"; else bad "choosing DuckDuckGo" "the setting is $(setting SearchEngine)"; fi
  settings_close "search on"
  counted "before typing words"
  before="$COUNTED"
  choose File "Open Location…"
  "$APPCTL" type-only "$PID" "$query" >/dev/null || bad "typing words" "pid $PID could not be brought to the front"
  sleep 3
  "$APPCTL" tab "$PID" >/dev/null || bad "Tab" "pid $PID could not be brought to the front"
  arrive "http://syndeo.local/stats" 'requests [0-9]+' "words typed, then the field left without Return: the page stays, and the field shows its address again"
  counted "after typing words without Return"
  must "$([ -n "$before" ] && [ "$COUNTED" = "$before" ] && echo yes)" \
    "nothing was sent while the words were typed or when the field was left: the proxy's count stayed at ${before:-?}" "now ${COUNTED:-?}"
  visit "$query" "$expected" '^AXWebArea' "words, on Return, are a search at DuckDuckGo's fixed https address, encoded: $expected"
  sleep 3
  counted "after a search"
  risen "$before" "and the search went through the proxy"
  must "$(grep 'a search, on Return' "$log" | grep -qE 'engine="?duckduckgo' && echo yes)" "the app logged a search with DuckDuckGo, and which engine only" \
    "$(grep 'a search' "$log" | tail -n 1)"
  must "$(grep -qiE 'syndeo( |\+|%20)search' "$log" && echo no || echo yes)" "nothing of what was searched for is in the app's log or its proxy's" \
    "$(grep -ciE 'syndeo( |\+|%20)search' "$log") lines"
}

# pinned: https through the proxy, whose authority is in no trust settings
# (they are checked unchanged at the end), opens only because the window's
# own delegate answers the challenge with that authority as the anchor. The
# proxy's count shows the window reached it through the proxy.
pinned() {
  local before
  counted "before https"
  before="$COUNTED"
  visit "https://example.com/?$FRESH" "https://example.com/?$FRESH" "$EXAMPLE_BODY" \
    "https://example.com opens, with this instance's own query, and shows its own text, with Syndeo's authority in no trust settings"
  counted "after https"
  risen "$before" "and the proxy fetched it over https"
}

# preloaded LOG: sites macOS refuses through Syndeo's proxy, and one it does
# not (#58). On macOS 15 and earlier, macOS accepts only a publicly trusted
# certificate for the sites on its built-in HSTS preload list: it asks the
# window, which vouches for the proxy's, and fails the connection anyway.
# Syndeo then sends that host directly, for the rest of the session, and
# loads the page again, once. From macOS 26 macOS lets them through Syndeo.
# In order, each with this instance's query, so nothing WebKit kept answers:
# - a page on this runner's loopback whose image comes from
#   en.wikipedia.org, which is on the list: the image loads, on 15 once the
#   proxy has said macOS refused it;
# - https://github.com, on the list: its own page shows, and the bar says
#   Direct on 15, Through Syndeo from 26;
# - https://example.com, not on it: Through Syndeo, fetched by the proxy,
#   and nothing sent directly for it, even after the look Syndeo takes again
#   a second after a page.
# LOG is the app's log, which says that hosts were sent directly but never
# which.
preloaded() {
  local log="$1" major part sent before
  major="$(sw_vers -productVersion | cut -d. -f1)"
  origin || return 0
  part="preloaded-part-$FRESH.html"
  cat >"$LOGS/origin/$part" <<EOF
<!doctype html><meta charset="utf-8"><title>Preloaded part</title>
<p id="said">SYNDEO-PART-WAITING</p>
<img alt="" src="https://en.wikipedia.org/static/favicon/wikipedia.ico?$FRESH"
 onload="document.getElementById('said').textContent = 'SYNDEO-PART-LOADED'"
 onerror="document.getElementById('said').textContent = 'SYNDEO-PART-FAILED'">
EOF
  if [ "$major" -le 15 ]; then
    visit "http://127.0.0.1:$ORIGIN_PORT/$part" "http://127.0.0.1:$ORIGIN_PORT/$part" 'SYNDEO-PART-LOADED' \
      "on macOS $major, a page's image from en.wikipedia.org, on macOS's HSTS preload list, loads, sent directly once the proxy said macOS refused it"
    must "$(grep -q 'sent hosts a page loaded from directly' "$log" && echo yes)" "and the log says hosts a page loaded from were sent directly"
    visit "https://github.com/" "https://github.com/" 'Sign in' \
      "on macOS $major, https://github.com, on macOS's HSTS preload list, opens and shows its own page, sent directly once macOS refused it"
    must "$(wait_for 5 bar_is "$DIRECT_LABEL" && echo yes)" "and the bar says $DIRECT_LABEL" "the bar says \"$(bar)\""
    must "$(grep -q 'sent a host directly' "$log" && echo yes)" "and the log says it sent a host directly"
  else
    visit "http://127.0.0.1:$ORIGIN_PORT/$part" "http://127.0.0.1:$ORIGIN_PORT/$part" 'SYNDEO-PART-LOADED' \
      "on macOS $major, a page's image from en.wikipedia.org, on macOS's HSTS preload list, loads"
    visit "https://github.com/" "https://github.com/" 'Sign in' "on macOS $major, https://github.com opens and shows its own page"
    must "$(wait_for 5 bar_is "$SYNDEO_LABEL" && echo yes)" "and the bar says $SYNDEO_LABEL" "the bar says \"$(bar)\""
    must "$(grep -qE 'sent (a host|hosts a page loaded from) directly' "$log" && echo no || echo yes)" "and nothing was sent directly"
  fi
  must "$(grep -E 'sent (a host|hosts a page loaded from) directly' "$log" | grep -qiE 'github|wikipedia' && echo no || echo yes)" \
    "the log names no host it sent directly"
  counted "before https://example.com, again"
  before="$COUNTED"
  sent="$(grep -cE 'sent (a host|hosts a page loaded from) directly' "$log")"
  visit "https://example.com/?$FRESH-again" "https://example.com/?$FRESH-again" "$EXAMPLE_BODY" \
    "https://example.com, not on macOS's HSTS preload list, opens"
  # Past the look Syndeo takes again a second after a page.
  sleep 3
  must "$(bar_is "$SYNDEO_LABEL" && echo yes)" "https://example.com stays $SYNDEO_LABEL" "the bar says \"$(bar)\""
  must "$([ "$(grep -cE 'sent (a host|hosts a page loaded from) directly' "$log")" = "$sent" ] && echo yes)" \
    "and nothing was sent directly for it"
  counted "after https://example.com, again"
  risen "$before" "and the proxy fetched it"
}

# preloaded_only APP: `preloaded` on its own, for a runner of another macOS:
# open APP, check it browses, run it, quit, and require nothing left.
preloaded_only() {
  local app
  [ -d "${1:-}" ] || { say "usage: $0 preloaded <Syndeo.app>"; exit 2; }
  app="$(cd "$1" && pwd -P)"
  no_app || { say "refusing: $ID is already running"; exit 2; }
  printf '\nSites macOS refuses through Syndeo, on macOS %s\n' "$(sw_vers -productVersion)"
  if started "$app" preloaded; then
    helper_of "$app" preloaded
    browses preloaded
    preloaded "$LOGS/app-preloaded.stderr"
  fi
  origin_stop
  stopped preloaded
  printf '\n%d failed\n' "$fails"
  [ "$fails" = 0 ]
}

# risen BEFORE WHAT: COUNTED, the proxy's count read since, is above BEFORE.
risen() {
  must "$([ -n "$1" ] && [ -n "$COUNTED" ] && [ "$COUNTED" -gt "$1" ] && echo yes)" \
    "$2: the proxy's count went from ${1:-?} to ${COUNTED:-?}"
}

# plain_http: http://example.com, typed with this instance's own query, opens
# and shows its own text, and the proxy's count shows the window reached it
# through the proxy.
plain_http() {
  local before
  counted "before http"
  before="$COUNTED"
  visit "http://example.com/?$FRESH" "http://example.com/?$FRESH" "$EXAMPLE_BODY" \
    "http://example.com, typed with this instance's own query, opens on Return and shows its own text"
  counted "after http"
  risen "$before" "and the proxy fetched it over http"
}

# unlogged LOG: this instance's query, on every example.com page it opened,
# is in no log line of the app's or its proxy's.
unlogged() {
  must "$([ -n "$FRESH" ] && ! grep -q "$FRESH" "$1" && echo yes)" \
    "the query of each example.com page opened is in no log, the app's or its proxy's" "$(grep -c "$FRESH" "$1") lines"
}

# private LOG: visit a page with a path and a query, and one whose host does
# not exist, and require nothing of either path or query in LOG, the app's
# log, which holds its proxy's lines too.
private() {
  local log="$1"
  visit "http://example.com/syndeo-private-path?syndeo-private-query=1" \
    "http://example.com/syndeo-private-path?syndeo-private-query=1" '^AXWebArea' "a page with a path and a query opens"
  visit "http://nonexistent.invalid/syndeo-private-path?syndeo-private-query=2" \
    "http://nonexistent.invalid/syndeo-private-path?syndeo-private-query=2" '^AXWebArea' "a page whose host does not exist is tried"
  must "$(grep -q 'proxy up' "$log" && echo yes)" "the proxy's own log lines are in the app's log"
  must "$(grep -q 'syndeo-private' "$log" && echo no || echo yes)" \
    "no path or query of either is in the app's log or its proxy's" "$(plain_log "$log" | grep 'syndeo-private' | head -n 2 | tr '\n' ' ')"
  printf '  MEASURE  the failed fetch, as the proxy logged it: %s\n' "$(plain_log "$log" | grep 'fetch failed' | tail -n 1 | cut -c1-220)"
}

# policy LOG: on policy.html, each link and script to another scheme has to
# leave the page as it was, open no tab, show nothing of what it points at,
# and start no other application; and the link to a web page in a new tab
# opens one, made as every tab is.
policy() {
  local log="$1" page label where opened apps started_now problems id how
  origin || return 1
  page="http://127.0.0.1:$ORIGIN_PORT/policy.html"
  visit "$page" "$page" 'Policy test' "a page with links and scripts to other schemes opens"
  while IFS='|' read -r label where; do
    at "$page" 'Policy test' || visit "$page" "$page" 'Policy test' "the page with links and scripts, again"
    opened="$(grep -c 'a window opened' "$log")"
    # What runs, taken immediately before this attempt and for it alone.
    apps="$("$APPCTL" apps)"
    if ! "$APPCTL" press-web "$PID" "$label"; then
      bad "policy: $label is refused $where" "no such link or button on the page: $(page_text | head -c 160)"
      continue
    fi
    sleep 3
    problems=''
    [ "$(grep -c 'a window opened' "$log")" = "$opened" ] || problems="$problems a tab opened;"
    at "$page" 'Policy test' || problems="$problems the window left the page (address '$(address)', page: $(page_text | head -c 120));"
    if "$APPCTL" ax-tree "$PID" | grep -qE 'root:|SYNDEO-(BLOB|DATA)-PAGE'; then problems="$problems what it points at is shown;"; fi
    started_now="$(comm -13 <(printf '%s\n' "$apps") <("$APPCTL" apps))"
    [ -z "$started_now" ] || problems="$problems another application started: $(printf '%s' "$started_now" | tr '\n' ' ');"
    if [ -z "$problems" ]; then ok "policy: $label is refused $where"; else bad "policy: $label is refused $where" "$problems"; fi
    # Any application it started, and only those, is quit, and has to be
    # gone before the next attempt; one that will not go is a failure.
    for id in $started_now; do
      if how="$("$APPCTL" stop "$id")"; then
        printf '        %s, started by %s, was stopped (%s)\n' "$id" "$label" "$how"
      else
        bad "cleanup after $label" "$id, which it started, is $how"
      fi
    done
    # A tab it opened is closed again, so the next attempt starts as this one
    # did: its opening has already been counted against it.
    if [ "$(grep -c 'a window opened' "$log")" != "$opened" ]; then
      "$APPCTL" activate "$PID" >/dev/null || true
      "$APPCTL" menu-key "$PID" File W >/dev/null 2>&1 || true
      sleep 1
    fi
  done <<'EOF'
file link|in the window
mail link|in the window
ftp link|in the window
blob navigation|in the window
data navigation|in the window
file in a new tab|and opens no tab
mail in a new tab|and opens no tab
blob in a new tab|and opens no tab
data in a new tab|and opens no tab
EOF
  at "$page" 'Policy test' || visit "$page" "$page" 'Policy test' "the page with links and scripts, again"
  opened="$(grep -c 'a window opened' "$log")"
  "$APPCTL" press-web "$PID" "Example in a new tab" || bad "a link to a web page in a new tab opens one" "no such link on the page"
  if wait_for 15 sh -c '[ "$(grep -c "a window opened" "$1")" -gt "$2" ]' _ "$log" "$opened"; then
    ok "a link to a web page in a new tab opens one"
  else
    bad "a link to a web page in a new tab opens one" "the app reports no new window: $(grep 'a window' "$log" | tail -n 2 | tr '\n' ' ')"
  fi
  arrive "http://example.com/" "$EXAMPLE_BODY" "and the new tab shows that page"
  close_tab "the tab a link opened"
  arrive "$page" 'Policy test' "closing it leaves the page with the link as it was"
}

# editing: what someone types in the address field while a page loads stays
# theirs. From a page this test serves, /slow.html is opened, and while it
# loads (it answers 8 s later) another address is typed and not given. When
# the page arrives, the field still says what was typed; leaving it with Tab
# shows the page's address again; and the field follows navigation as before,
# Back showing the page before.
editing() {
  local first slow typed="http://example.com/typed-while-loading" said
  origin || return 1
  first="http://127.0.0.1:$ORIGIN_PORT/policy.html"
  slow="http://127.0.0.1:$ORIGIN_PORT/slow.html"
  visit "$first" "$first" 'Policy test' "a page to start from opens"
  choose File "Open Location…"
  "$APPCTL" type "$PID" "$slow" >/dev/null || bad "typing $slow" "pid $PID could not be brought to the front"
  if wait_for 5 "$APPCTL" value "$PID" syndeo.progress; then
    ok "while a page loads, the address field shows its loading progress"
  else
    bad "loading progress" "no progress in the address field while $slow loads"
  fi
  choose File "Open Location…"
  "$APPCTL" type-only "$PID" "$typed" >/dev/null || bad "typing while it loads" "pid $PID could not be brought to the front"
  if wait_for 30 page_says 'SYNDEO-SLOW-PAGE'; then
    ok "the slow page arrives while the field holds an address typed and not given"
  else
    bad "the slow page arrives" "not within 30 s: $(page_text)"
  fi
  # Every report of its arrival (commit, finish) made by now.
  sleep 2
  said="$("$APPCTL" value "$PID" syndeo.address)"
  must "$([ "$said" = "$typed" ] && echo yes)" \
    "typing in the address field while a page loads: the page's arrival leaves what was typed" "the field says '$said'"
  must "$("$APPCTL" value "$PID" syndeo.progress >/dev/null 2>&1 && echo no || echo yes)" "once that page has loaded, its progress is gone"
  "$APPCTL" tab "$PID" >/dev/null || bad "Tab" "pid $PID could not be brought to the front"
  arrive "$slow" 'SYNDEO-SLOW-PAGE' "leaving the field with Tab shows the page's address again"
  "$APPCTL" press "$PID" syndeo.back || bad "Back" "no Back button to press in the front window"
  arrive "$first" 'Policy test' "and the field follows navigation again: Back shows the page before"
}

# What the log says of passkeys in a copy without Apple's browser passkey
# entitlement, which no copy CI builds holds (see the passkeys module).
PASSKEYS_NONE="passkeys: not available in this copy of Syndeo, which does not hold com.apple.developer.web-browser.public-key-credential; a page's passkey requests fail, and nothing was asked of anyone"

# passkeys_unavailable LOG ROUND: the app says so, once, and asked nothing of
# anyone: no sheet in its window, and its one window its own.
passkeys_unavailable() {
  local said
  wait_for 10 grep -qF "$PASSKEYS_NONE" "$1" || true
  said="$(plain_log "$1" | grep -c 'passkeys: ')"
  must "$(plain_log "$1" | grep -qF "$PASSKEYS_NONE" && [ "$said" = 1 ] && echo yes)" \
    "it says passkeys are not available in this copy, which holds no entitlement, and that it asked nothing ($2)" \
    "$said passkeys lines: $(plain_log "$1" | grep 'passkeys: ' | head -n 2 | cut -c1-200 | tr '\n' ' ')"
  must "$("$APPCTL" ax-tree "$PID" | grep -q '^AXSheet' && echo no || echo yes)" "and nothing is asked of anyone: no sheet in its window ($2)"
  must "$([ "$("$APPCTL" titles "$PID" | grep -c .)" = 1 ] && echo yes)" "and its one window is its own ($2)" "$("$APPCTL" titles "$PID" | tr '\n' '|')"
}

# opened_since LOG N: the app reports more than N windows opened.
opened_since() { [ "$(grep -c 'a window opened' "$1")" -gt "$2" ]; }

# asked_web APP LOG SCHEME: another application asks Syndeo to open
# SCHEME://example.com with this instance's own query, as `open -a` asks. It
# opens in a new tab beside the window, shows the page, the bar says Through
# Syndeo, and the proxy's count rises for it; for https, with Syndeo's
# authority in no trust settings. The checks are named "an SCHEME address
# another application asks Syndeo to open", which, for https, is what the
# no-pinning-delegate mutant has to fail.
asked_web() {
  local app="$1" log="$2" scheme="$3" page what opened before on_screen
  page="$scheme://example.com/?$FRESH-asked-$scheme"
  what="an $scheme address another application asks Syndeo to open"
  counted "before $what"
  before="$COUNTED"
  opened="$(grep -c 'a window opened' "$log")"
  open -a "$app" "$page" || bad "$what opens in a new tab" "open -a failed"
  if wait_for 15 opened_since "$log" "$opened"; then ok "$what opens in a new tab"; else bad "$what opens in a new tab" "the app reports no new window: $(grep 'a window' "$log" | tail -n 2 | tr '\n' ' ')"; fi
  arrive "$page" "$EXAMPLE_BODY" "$what shows its page, with Syndeo's authority in no trust settings"
  must "$([ "$(bar)" = "$SYNDEO_LABEL" ] && echo yes)" "$what: the bar says $SYNDEO_LABEL" "the bar says $(bar)"
  on_screen="$("$APPCTL" windows "$PID" | wc -l | tr -d ' ')"
  must "$([ "$on_screen" = 1 ] && echo yes)" "$what: a tab beside the window, one window on screen" "$on_screen on screen"
  counted "after $what"
  risen "$before" "$what: the proxy fetched it"
  close_tab "the tab $what opened"
}

# asked_refused APP LOG: another application asks Syndeo to open an ftp
# address, and a file, as `open -a` asks: /private/etc/passwd, by its real
# path, since Launch Services hands an application a file by that, and
# /etc/passwd arrives as file:///private/etc/passwd (CI 39664605039). Each is
# refused in a tab of its own
# with the words typing it gets, shows nothing of what it points at, and
# starts no other application; the log names each by its scheme alone. The
# checks are named "an ftp address ... is refused" and "a file ... is
# refused", which is what the asked-any-scheme mutant has to fail.
asked_refused() {
  local app="$1" log="$2" what address words shown opened apps started_now id how
  while IFS='|' read -r what address shown words; do
    opened="$(grep -c 'a window opened' "$log")"
    apps="$("$APPCTL" apps)"
    open -a "$app" "$address" || bad "$what is refused in a tab of its own" "open -a failed"
    if wait_for 15 opened_since "$log" "$opened"; then ok "$what is refused in a tab of its own"; else bad "$what is refused in a tab of its own" "the app reports no new window"; fi
    arrive "$shown" "$words" "$what is refused with the words typing it gets"
    must "$(page_says 'root:' && echo no || echo yes)" "$what is refused, and nothing of what it points at is shown"
    started_now="$(comm -13 <(printf '%s\n' "$apps") <("$APPCTL" apps))"
    must "$([ -z "$started_now" ] && echo yes)" "$what is refused, and starts no other application" "$(printf '%s' "$started_now" | tr '\n' ' ')"
    for id in $started_now; do
      how="$("$APPCTL" stop "$id")" || bad "cleanup after $what" "$id, which it started, is $how"
    done
    if opened_since "$log" "$opened"; then close_tab "the tab $what opened"; fi
  done <<'ASKED'
an ftp address another application asks Syndeo to open|ftp://example.com/|ftp://example.com/|not ftp: ones
a file another application asks Syndeo to open|/private/etc/passwd|file:///private/etc/passwd|not file: ones
ASKED
  must "$(plain_log "$log" | grep -q 'refused an address another application asked to open scheme=ftp' &&
    plain_log "$log" | grep -q 'refused an address another application asked to open scheme=file' && echo yes)" \
    "the log names each address another application asked for by its scheme alone" \
    "$(plain_log "$log" | grep 'another application asked' | cut -c1-160 | tr '\n' ' ')"
}

# asked_launch APP: open APP by asking it to open an https address, as a link
# clicked elsewhere opens a browser that is not running. The page opens,
# after launch has decided it can browse, with Syndeo's authority in no trust
# settings, the bar saying Through Syndeo. Whether the address reaches it
# before launch finishes, and so whether a start page opens beside it, is
# AppKit's to decide: measured, not gated.
asked_launch() {
  local app="$1" round=asked page log
  page="https://example.com/?$(od -An -N8 -tx1 /dev/urandom | tr -d ' \n')-asked-launch"
  say "opened to open an address"
  started "$app" "$round" "$page" || return
  helper_of "$app" "$round"
  browses "$round"
  log="$LOGS/app-$round.stderr"
  arrive "$page" "$EXAMPLE_BODY" "opened to open an https address, it shows that page, with Syndeo's authority in no trust settings"
  must "$([ "$(bar)" = "$SYNDEO_LABEL" ] && echo yes)" "and the bar says $SYNDEO_LABEL ($round)" "the bar says $(bar)"
  must "$([ "$(plain_log "$log" | grep -c 'opening an address another application asked to open scheme=https')" = 1 ] && echo yes)" \
    "the log says it opened the one address it was asked for, by its scheme alone ($round)"
  printf '  MEASURE  opened to open an address: %s window(s) opened; %s\n' \
    "$(grep -c 'a window opened' "$log")" \
    "$(plain_log "$log" | awk '/opening an address another application asked/ && !asked {asked = NR} /a window opened open=1/ && !first {first = NR} END {print (asked && first && asked < first) ? "the address came before launch finished, so no start page" : "the address came after launch had opened the start page"}')"
  stopped "$round"
}

# sidebar_toggles WHEN: on a page that came through Syndeo, ⌘S hides the
# sidebar: none of its controls or rows is left in the window, and the page
# takes its room, reaching further left; ⌘S again shows it as it was, the
# page beside it where it was, and the route saying Through Syndeo again.
# Whether the route still shows anywhere while the sidebar is hidden is
# measured, not gated.
sidebar_toggles() {
  local before hidden after left_before left_hidden left_after
  before="$("$APPCTL" frames "$PID" 2>&1)"
  printf '%s\n' "$before" >"$LOGS/sidebar-$1-shown.txt"
  left_before="$(printf '%s\n' "$before" | awk '$1 == "page" {print $2; exit}')"
  press_keys s cmd
  wait_for 5 sh -c '! "$1" value "$2" syndeo.address' _ "$APPCTL" "$PID" || true
  sleep 1
  hidden="$("$APPCTL" frames "$PID" 2>&1)"
  printf '%s\n' "$hidden" >"$LOGS/sidebar-$1-hidden.txt"
  left_hidden="$(printf '%s\n' "$hidden" | awk '$1 == "page" {print $2; exit}')"
  must "$(! printf '%s\n' "$hidden" | grep -qE '^(hide|back|forward|reload|address|copy|row|new-tab|downloads) ' &&
    [ -n "$left_before" ] && [ -n "$left_hidden" ] && [ "$left_hidden" -lt "$left_before" ] && echo yes)" \
    "⌘S hides the sidebar, its controls and rows with it, and the page takes its room ($1)" \
    "the page's left edge ${left_before:-?} then ${left_hidden:-?}; left in the window: $(printf '%s\n' "$hidden" | cut -d' ' -f1 | sort | uniq -c | tr '\n' ' ')"
  if printf '%s\n' "$hidden" | grep -q '^route ' || "$APPCTL" value "$PID" syndeo.route >/dev/null 2>&1; then
    printf '  MEASURE  with the sidebar hidden, the route still shows: %s\n' "$("$APPCTL" value "$PID" syndeo.route 2>&1)"
  else
    printf '  MEASURE  with the sidebar hidden, the window shows no route: it went with the address field (%s)\n' "$1"
  fi
  press_keys s cmd
  wait_for 5 "$APPCTL" value "$PID" syndeo.address || true
  sleep 1
  after="$("$APPCTL" frames "$PID" 2>&1)"
  printf '%s\n' "$after" >"$LOGS/sidebar-$1-shown-again.txt"
  left_after="$(printf '%s\n' "$after" | awk '$1 == "page" {print $2; exit}')"
  must "$(printf '%s\n' "$after" | placed order | grep -q '^in order' && [ "$left_after" = "$left_before" ] && echo yes)" \
    "⌘S again shows the sidebar as it was, the page beside it ($1)" \
    "the page's left edge ${left_before:-?} then ${left_after:-?}; $(printf '%s\n' "$after" | placed order)"
  must "$(bar_is "$SYNDEO_LABEL" && echo yes)" "and the route in it says '$SYNDEO_LABEL' again ($1)" "it says '$(bar)'"
}

# Browse as a person would, in the first window and a tab beside it.
browsing() {
  local app="$1" round=browse log on_screen have before opened tab_page
  say "browse: addresses, Back and Forward, refusals, a tab, privacy, https, a page's own links"
  started "$app" "$round" || return
  helper_of "$app" "$round"
  browses "$round"
  log="$LOGS/app-$round.stderr"
  shortcuts
  arrive "" 'Welcome to Syndeo' "a new window shows the start page, with an empty address field ($round)"
  chrome "$round"
  plain_http
  route_words "$round"
  sidebar_toggles "$round"
  "$APPCTL" press "$PID" syndeo.back || bad "Back" "no Back button to press in the front window"
  arrive "http://example.com/?$FRESH" "$EXAMPLE_BODY" "the sidebar's Back button goes back"
  choose History Forward
  arrive "http://syndeo.local/stats" 'requests [1-9]' "History > Forward goes forward"
  searching "$log"
  visit "file:///etc/passwd" "file:///etc/passwd" 'not file: ones' "a file: address is refused"
  must "$(page_says 'root:' && echo no || echo yes)" "and nothing of that file is shown"

  # New Tab: the command bar over the page, and no tab until something is
  # typed there.
  opened="$(grep -c 'a window opened' "$log")"
  choose File "New Tab"
  if wait_for 10 "$APPCTL" bar "$PID"; then
    ok "File > New Tab opens the command bar"
  else
    bad "File > New Tab opens the command bar" "no command bar shows: $("$APPCTL" titles "$PID" | tr '\n' '|')"
  fi
  must "$("$APPCTL" bar "$PID" >"$LOGS/browse-bar.txt" 2>&1 && [ -z "$(cat "$LOGS/browse-bar.txt")" ] && "$APPCTL" bar-focused "$PID" >/dev/null 2>&1 && echo yes)" \
    "its field is empty, and has the keys" "it says '$(cat "$LOGS/browse-bar.txt")'; $("$APPCTL" bar-focused "$PID" 2>&1)"
  must "$([ "$(grep -c 'a window opened' "$log")" = "$opened" ] && echo yes)" "and it opens no tab by itself" "$(grep 'a window' "$log" | tail -n 2 | tr '\n' ' ')"
  "$APPCTL" bar-key "$PID" escape >/dev/null || bad "Escape in the command bar" "no command bar to press it in"
  if wait_for 5 sh -c '! "$1" bar "$2"' _ "$APPCTL" "$PID"; then
    ok "Escape puts the command bar away"
  else
    bad "Escape puts the command bar away" "it still shows, saying '$("$APPCTL" bar "$PID")'"
  fi
  sleep 1
  must "$([ "$(grep -c 'a window opened' "$log")" = "$opened" ] && at "file:///etc/passwd" 'not file: ones' && echo yes)" \
    "and opens nothing, leaving the page as it was" "address field: '$(address)'; $(grep 'a window' "$log" | tail -n 2 | tr '\n' ' ')"

  # Return there with nothing typed: a tab with the start page, as New Tab
  # opened before there was a command bar.
  choose File "New Tab"
  wait_for 10 "$APPCTL" bar "$PID" || bad "File > New Tab, again" "no command bar shows"
  "$APPCTL" bar-key "$PID" return >/dev/null || bad "Return in the command bar" "no command bar to press it in"
  if wait_for 15 grep -q 'a window opened open=2' "$log"; then ok "File > New Tab, and Return in its empty command bar, opens a second tab"; else bad "New Tab" "the app does not report two windows: $(grep 'a window' "$log" | tail -n 3 | tr '\n' ' ')"; fi
  arrive "" 'Welcome to Syndeo' "the new tab shows the start page, with an empty address field"
  on_screen="$("$APPCTL" windows "$PID" | wc -l | tr -d ' ')"
  must "$([ "$on_screen" = 1 ] && echo yes)" "the two are tabs of one window: one window on screen" "$on_screen on screen"
  if wait_for 10 sh -c '"$1" tabs "$2" | tr "\n" "|" | grep -qE "^  [^|]+[|][*] [^|]+[|]\$"' _ "$APPCTL" "$PID"; then
    ok "the sidebar has both tabs' rows, the new one after the first, in front"
  else
    bad "the sidebar has both tabs' rows, the new one after the first, in front" "tabs: $(tab_list)"
  fi
  must "$("$APPCTL" tab-bar "$PID" >/dev/null 2>&1 && echo yes)" "with two tabs, AppKit's own tab bar stays hidden" "$("$APPCTL" tab-bar "$PID" 2>&1)"
  "$APPCTL" titles "$PID" >"$LOGS/browse-tabs.txt" 2>&1
  "$APPCTL" front-tree "$PID" >"$LOGS/browse-two-tabs-tree.txt" 2>&1
  "$APPCTL" frames "$PID" >"$LOGS/browse-two-tabs-frames.txt" 2>&1
  "$APPCTL" rows "$PID" >"$LOGS/browse-two-tabs-rows.txt" 2>&1
  "$APPCTL" menu-items "$PID" File >"$LOGS/browse-two-tabs-file-menu.txt" 2>&1
  close_tab "with two tabs"
  if wait_for 15 grep -q 'a window closed open=1' "$log"; then ok "it closes the tab in front, one window and no other, and the app lets it go"; else bad "Close" "the app does not report one window: $(grep 'a window' "$log" | tail -n 3 | tr '\n' ' ')"; fi
  arrive "file:///etc/passwd" 'not file: ones' "the first tab is in front again, as it was left"

  # An address typed there: a new tab with that page.
  tab_page="http://example.com/?$FRESH-tab"
  bar_open "$tab_page" "an address typed in the command bar opens, on Return, in a new tab"
  arrive "$tab_page" "$EXAMPLE_BODY" "the new tab shows that page"
  if wait_for 10 sh -c '"$1" tabs "$2" | tr "\n" "|" | grep -qE "^  [^|]+[|][*] Example Domain[|]\$"' _ "$APPCTL" "$PID"; then
    ok "its row is after the first tab's, in front, with its page's title"
  else
    bad "its row is after the first tab's, in front, with its page's title" "tabs: $(tab_list)"
  fi
  # A tab by its row, and the command bar's suggestion of an open tab.
  "$APPCTL" tab-press "$PID" 1 || bad "pressing the first tab's row" "there is no such row: $(tab_list)"
  arrive "file:///etc/passwd" 'not file: ones' "pressing the first tab's row in the sidebar shows that tab"
  opened="$(grep -c 'a window opened' "$log")"
  choose File "New Tab"
  wait_for 10 "$APPCTL" bar "$PID" || bad "File > New Tab, again" "no command bar shows"
  "$APPCTL" bar-type-only "$PID" "Example" >/dev/null || bad "typing in the command bar" "nothing could be typed in it"
  if wait_for 5 sh -c '"$1" bar-suggestions "$2" | cut -f1,2 | grep -qx "Switch to tab	Example Domain"' _ "$APPCTL" "$PID"; then
    ok "what is typed in the command bar suggests the open tab whose title has it, to switch to"
  else
    bad "what is typed in the command bar suggests the open tab whose title has it, to switch to" \
      "suggestions: $("$APPCTL" bar-suggestions "$PID" 2>&1 | tr '\t\n' ' |')"
  fi
  "$APPCTL" bar-pick "$PID" "Example Domain" >"$LOGS/browse-bar-pick.txt" 2>&1 || bad "choosing the suggestion" "$(cat "$LOGS/browse-bar-pick.txt")"
  arrive "$tab_page" "$EXAMPLE_BODY" "choosing it brings that tab to the front"
  must "$([ "$(grep -c 'a window opened' "$log")" = "$opened" ] && ! "$APPCTL" bar "$PID" >/dev/null 2>&1 && echo yes)" \
    "and opens no tab, the command bar put away" "$(grep 'a window' "$log" | tail -n 2 | tr '\n' ' '); the bar: $("$APPCTL" bar "$PID" 2>&1)"
  close_tab "the tab the command bar opened"
  opens "$log" 1 "it closes that tab, and the app lets it go"
  arrive "file:///etc/passwd" 'not file: ones' "the first tab is in front again, as it was left, once more"
  must "$([ "$("$APPCTL" tabs "$PID" | grep -c .)" = 1 ] && echo yes)" "its row the one tab in the sidebar" "tabs: $(tab_list)"
  on_screen="$("$APPCTL" windows "$PID" | wc -l | tr -d ' ')"
  must "$([ "$on_screen" = 1 ] && echo yes)" "and its window is still the one on screen" "$on_screen on screen"
  must "$(alive "$PID" && [ "$(pgrep -P "$PID" | tr -d '\n')" = "$HELPER" ] && echo yes)" "the app and its proxy run on (pids $PID, $HELPER)"

  private "$log"
  pinned
  preloaded "$log"
  passkeys_unavailable "$log" "$round"
  asked_web "$app" "$log" http
  asked_web "$app" "$log" https
  asked_refused "$app" "$log"
  unlogged "$log"

  # Measured, not gated: a page on this runner's loopback, and the proxy's
  # count around it.
  if origin; then
    counted "before a loopback page"
    before="$COUNTED"
    visit "http://127.0.0.1:$ORIGIN_PORT/policy.html" "http://127.0.0.1:$ORIGIN_PORT/policy.html" 'Policy test' "a page on this runner's loopback opens"
    counted "after a loopback page"
    printf '  MEASURE  http://127.0.0.1:%s/: the origin saw %s request(s); the proxy'"'"'s count went from %s to %s\n' \
      "$ORIGIN_PORT" "$(grep -c 'GET /policy.html ' "$LOGS/origin.log")" "${before:-?}" "${COUNTED:-?}"
  fi
  policy "$log"
  editing
  origin_stop
  stopped "$round"
}

# One launch: open, check everything, quit, and require nothing left.
one_launch() {
  local app="$1" round="$2"
  say "launch $round"
  started "$app" "$round" || return
  helper_of "$app" "$round"
  browses "$round"
  stopped "$round"
}

# The Dock's way back: close the last window without quitting, require the
# same app and proxy to stay, then open the bundle again, as a Dock click or
# Finder would, and require a window back in that same process, with that
# same proxy.
reopened() {
  local app="$1" round=reopen pid helper
  say "close the last window, then open again"
  started "$app" "$round" || return
  helper_of "$app" "$round"
  pid="$PID" helper="$HELPER"
  "$APPCTL" ax-close "$pid" || bad "close ($round)" "no window had a close button to press"
  if wait_for 15 sh -c '! "$1" windows "$2"' _ "$APPCTL" "$pid"; then ok "its last window closed ($round)"; else bad "close ($round)" "a window is still on screen"; fi
  if wait_for 10 grep -q 'a window closed open=0' "$LOGS/app-$round.stderr"; then ok "and the app let that window go ($round)"; else bad "close ($round)" "the app does not report no windows: $(grep 'a window' "$LOGS/app-$round.stderr" | tail -n 3 | tr '\n' ' ')"; fi
  sleep 2
  must "$(alive "$pid" && [ "$("$APPCTL" pids "$ID")" = "$pid" ] && echo yes)" "with no window, the same app runs on (pid $pid)" "$("$APPCTL" pids "$ID" | tr '\n' ' ')"
  must "$([ -n "$helper" ] && alive "$helper" && echo yes)" "and so does its proxy (pid $helper)"
  open "$app" || bad "open again ($round)" "open failed"
  if wait_for 30 "$APPCTL" windows "$pid"; then ok "opened again, a window is back in pid $pid ($round)"; else bad "reopen ($round)" "no window 30 s after open"; fi
  must "$([ "$("$APPCTL" pids "$ID" | tr -d '\n')" = "$pid" ] && echo yes)" "it is still the one application, pid $pid ($round)" "$("$APPCTL" pids "$ID" | tr '\n' ' ')"
  must "$([ "$(pgrep -P "$pid" | tr -d '\n')" = "$helper" ] && echo yes)" "with the same proxy, pid $helper ($round)" "children: $(pgrep -P "$pid" | tr '\n' ' ')"
  must "$([ "$(grep -c 'a window opened open=1' "$LOGS/app-$round.stderr")" = 2 ] && echo yes)" "a new window, the second this process opened ($round)" "$(grep 'a window' "$LOGS/app-$round.stderr" | tr '\n' ' ')"
  browses "$round"
  stopped "$round"
}

launch() {
  local app keystore_before home
  [ -d "${1:-}" ] || { say "usage: $0 launch <Syndeo.app>"; exit 2; }
  app="$(cd "$1" && pwd -P)"
  home="$HOME/Library/Application Support/Syndeo"
  no_app || { say "refusing: $ID is already running"; exit 2; }
  security dump-trust-settings >"$LOGS/trust-before.txt" 2>&1 || true
  keystore_before="$(keystore_item)"
  printf '\nSyndeo.app, opened as a person opens it: %s\n' "$app"
  one_launch "$app" first
  browsing "$app"
  reopened "$app"
  asked_launch "$app"
  one_launch "$app" again
  printf '\nwhat it left\n'
  must "$([ ! -e "$home/.keystore" ] && echo yes)" "no keystore in its home ($home)" "$(ls -la "$home/.keystore" 2>&1 | head -3)"
  must "$([ "$keystore_before" = absent ] && [ "$(keystore_item)" = absent ] && echo yes)" "no keychain item for a keystore, before or after" "before: $keystore_before, after: $(keystore_item)"
  security dump-trust-settings >"$LOGS/trust-after.txt" 2>&1 || true
  must "$(cmp -s "$LOGS/trust-before.txt" "$LOGS/trust-after.txt" && echo yes)" "the user's trust settings are as they were" "$(diff "$LOGS/trust-before.txt" "$LOGS/trust-after.txt" | head -5)"
  defaults delete "$ID" SearchEngine >/dev/null 2>&1 || true
  must "$(defaults read "$ID" SearchEngine >/dev/null 2>&1 && echo no || echo yes)" "the search engine this test chose is removed again"
  printf '\n%d failed\n' "$fails"
  [ "$fails" = 0 ]
}

# stats_now WHEN: the proxy's own page, opened as counted opens it, and its
# counters on one line, "requests N hits N stale N misses N revalidations N
# 304 N entries N", a ? for any not found. Sets STATS (and, through
# counted, COUNTED and ENTRIES).
STATS=''
stats_now() {
  local tree k v
  counted "$1"
  tree="$(front)"
  STATS=''
  for k in requests hits stale misses revalidations '304:' entries; do
    v="$(printf '%s\n' "$tree" | grep -oE "$k [0-9]+" | head -n 1 | awk '{print $NF}')"
    STATS="$STATS${STATS:+ }${k%:} ${v:-?}"
  done
}

# stat_of NAME STATS: one counter's value in a STATS line, or ?.
stat_of() { printf '%s\n' "$2" | awk -v k="$1" '{ for (i = 1; i < NF; i += 2) if ($i == k) { print $(i + 1); exit } } END { if (NR == 0) print "?" }'; }

# rose NAME BEFORE AFTER: counter NAME is higher in AFTER than in BEFORE.
rose() {
  local was is
  was="$(stat_of "$1" "$2")" is="$(stat_of "$1" "$3")"
  [ -n "$was" ] && [ -n "$is" ] && [ "$was" != '?' ] && [ "$is" != '?' ] && [ "$is" -gt "$was" ]
}

# cached_alone BEFORE AFTER: how many more answers came from the proxy's
# cache without asking the origin: hits beyond revalidations, which count as
# hits too, and stale serves. Prints ? for a counter it cannot read.
cached_alone() {
  local h0 h1 r0 r1 s0 s1 v
  h0="$(stat_of hits "$1")" h1="$(stat_of hits "$2")"
  r0="$(stat_of revalidations "$1")" r1="$(stat_of revalidations "$2")"
  s0="$(stat_of stale "$1")" s1="$(stat_of stale "$2")"
  for v in "$h0" "$h1" "$r0" "$r1" "$s0" "$s1"; do
    [[ "$v" =~ ^[0-9]+$ ]] || { echo '?'; return; }
  done
  echo $(( (h1 - h0) - (r1 - r0) + (s1 - s0) ))
}

# change BEFORE AFTER: each counter's change between two STATS lines.
change() {
  awk -v a="$1" -v b="$2" 'BEGIN {
    n = split(a, x, " "); split(b, y, " "); s = ""
    for (i = 1; i < n; i += 2) {
      d = (x[i + 1] ~ /^[0-9]+$/ && y[i + 1] ~ /^[0-9]+$/) ? sprintf("%+d", y[i + 1] - x[i + 1]) : "?"
      s = s (s == "" ? "" : " ") x[i] " " d
    }
    print s
  }'
}

# stats_aside ADDRESS PAGE WHEN: the proxy's counters, read in a tab of their
# own, opened from the command bar, which is then closed, leaving the front
# tab's page, at ADDRESS and saying PAGE, as it was. Sets STATS.
stats_aside() {
  bar_open "http://syndeo.local/stats" "a tab of its own for the proxy's counters, from the command bar ($3)"
  stats_now "$3"
  close_tab "$3"
  arrive "$1" "$2" "the page's tab in front again, as it was ($3)"
}

# reload_gate: see the top of this script.
reload_gate() {
  local a b at pressed=no stop_seen=no reloaded=no consulted=no alone out="$LOGS/reload.txt"
  FRESH="fresh$(od -An -N8 -tx1 /dev/urandom | tr -d ' \n')"
  at="https://example.com/?$FRESH"
  visit "$at" "$at" "$EXAMPLE_BODY" "a fresh https page opens, to reload"
  stats_aside "$at" "$EXAMPLE_BODY" "before Reload"
  a="$STATS"
  if "$APPCTL" press "$PID" syndeo.reload; then
    pressed=yes
    if wait_for 5 sh -c '"$1" describe "$2" syndeo.reload | grep -q "Stop"' _ "$APPCTL" "$PID"; then stop_seen=yes; fi
    if wait_for 30 sh -c '"$1" describe "$2" syndeo.reload | grep -q "Reload"' _ "$APPCTL" "$PID"; then reloaded=yes; fi
  fi
  must "$pressed" "the sidebar's Reload is pressed" "no Reload button to press in the front window"
  arrive "$at" "$EXAMPLE_BODY" "after Reload, the address is still the page's, and the page shows its own text"
  stats_aside "$at" "$EXAMPLE_BODY" "after Reload"
  b="$STATS"
  alone="$(cached_alone "$a" "$b")"
  if { rose revalidations "$a" "$b" || rose misses "$a" "$b"; } && [ "$alone" = 0 ]; then consulted=yes; fi
  {
    printf 'a fresh https page, then the sidebar'"'"'s Reload\n  before: %s\n  after:  %s\n  change: %s\n' "$a" "$b" "$(change "$a" "$b")"
    printf 'Reload pressed: %s; it showed Stop then: %s; it read Reload again within 30 s: %s\n' "$pressed" "$stop_seen" "$reloaded"
    printf 'answers from the cache alone (hits beyond revalidations, and stale): %s\n' "$alone"
    printf 'the origin consulted through the proxy (revalidations or misses rose, and nothing from the cache alone): %s\n' "$consulted"
  } >"$out"
  sed 's/^/  RELOAD  /' "$out"
  must "$consulted" "the reload consulted the origin through Syndeo's proxy: its revalidations or misses rose, and nothing came from its cache alone ($(change "$a" "$b"))" \
    "a reload the proxy answered, in part or whole, from its own cache alone"
}

# customer_round APP ROUND [reload]: one opening, as customer describes it.
customer_round() {
  local app="$1" round="$2"
  started "$app" "$round" || return
  helper_of "$app" "$round"
  browses "$round"
  arrive "" 'Welcome to Syndeo' "the window shows the start page, with an empty address field ($round)"
  pinned
  if [ "${3:-}" = reload ]; then reload_gate; fi
  stopped "$round"
}

# customer APP [again]: see the top of this script.
customer() {
  local app keystore_before home
  [ -d "${1:-}" ] || { say "usage: $0 customer <Syndeo.app> [again]"; exit 2; }
  app="$(cd "$1" && pwd -P)"
  home="$HOME/Library/Application Support/Syndeo"
  no_app || { say "refusing: $ID is already running"; exit 2; }
  keystore_before="$(keystore_item)"
  if [ "${2:-}" = again ]; then
    printf '\nSyndeo.app, installed again, opened once more: %s\n' "$app"
    customer_round "$app" customer-again
  else
    printf '\nSyndeo.app, opened as a customer opens it: %s\n' "$app"
    customer_round "$app" customer-first reload
    printf '\nquit, and opened again\n'
    customer_round "$app" customer-reopened
  fi
  printf '\nwhat it left\n'
  must "$([ ! -e "$home/.keystore" ] && echo yes)" "no keystore in its home ($home)" "$(ls -la "$home/.keystore" 2>&1 | head -3)"
  must "$([ "$keystore_before" = absent ] && [ "$(keystore_item)" = absent ] && echo yes)" "no keychain item for a keystore, before or after" "before: $keystore_before, after: $(keystore_item)"
  printf '\n%d failed\n' "$fails"
  [ "$fails" = 0 ]
}

# refuse APP: APP's helper cannot start. The app has to open all the same,
# and its window has to say it cannot browse, hold no web view, and leave no
# helper running.
refuse() {
  local app
  [ -d "${1:-}" ] || { say "usage: $0 refuse <Syndeo.app>"; exit 2; }
  app="$(cd "$1" && pwd -P)"
  no_app || { say "refusing: $ID is already running"; exit 2; }
  printf '\nSyndeo.app whose proxy cannot start: %s\n' "$app"
  started "$app" refuse || { printf '\n%d failed\n' "$fails"; return 1; }
  if wait_for 20 sh -c '"$1" ax-tree "$2" | grep -qF "$3"' _ "$APPCTL" "$PID" "$CANNOT_BROWSE"; then
    ok "its window says: $CANNOT_BROWSE"
  else
    bad "error view" "no '$CANNOT_BROWSE' in its window: $("$APPCTL" ax-tree "$PID" | head -5 | tr '\n' ' ')"
  fi
  "$APPCTL" ax-tree "$PID" >"$LOGS/refuse-ax-tree.txt"
  must "$(grep -q '^AXWebArea' "$LOGS/refuse-ax-tree.txt" && echo no || echo yes)" "and holds no web view" "$(grep -c '^AXWebArea' "$LOGS/refuse-ax-tree.txt") web areas"
  if wait_for 10 sh -c '[ -z "$(pgrep -P "$1")" ]' _ "$PID"; then ok "and no helper runs under it"; else bad "helper" "children: $(pgrep -P "$PID" | tr '\n' ' ')"; fi
  HELPER=''
  stopped refuse
  printf '\n%d failed\n' "$fails"
  [ "$fails" = 0 ]
}

# mutant NAME APP: APP is Syndeo.app with NAME's safeguard taken out. Run what
# should catch it, and pass only if the checks meant to catch it failed, at
# least one of them, and nothing else did: every other check, from launch
# through quitting, is the mutant's isolation, and an unrelated failure is a
# failure here too. For no-pinning-delegate that includes http through the
# proxy, rendered and counted, so it is the pinning that failed.
mutant() {
  local name="${1:-}" app intended log caught unrelated session="$HOME/Library/Application Support/Syndeo/session.txt"
  [ -n "$name" ] && [ -d "${2:-}" ] || { say "usage: $0 mutant <name> <Syndeo.app>"; exit 2; }
  app="$(cd "$2" && pwd -P)"
  no_app || { say "refusing: $ID is already running"; exit 2; }
  printf '\nSyndeo.app with a safeguard taken out (%s): %s\n' "$name" "$app"
  case "$name" in
    no-pinning-delegate) intended='^(https://example\.com opens|and the proxy fetched it over https:|an https address another application asks Syndeo to open( shows|: the bar|: the proxy))' ;;
    no-navigation-policy) intended='^policy: .* is refused in the window$' ;;
    any-scheme-in-a-new-tab) intended='^policy: .* is refused and opens no tab$' ;;
    asked-any-scheme) intended='^(an? (ftp address|file) another application asks Syndeo to open is refused with the words typing it gets|the log names each address another application asked for by its scheme alone)$' ;;
    no-editing-guard) intended="^typing in the address field while a page loads" ;;
    direct-for-every-name) intended='^the bar for a name' ;;
    zoned-links-followed) intended='^a link to an IPv6 address with a zone' ;;
    reload-from-cache) intended="^the reload consulted the origin through Syndeo's proxy" ;;
    tabs-kept-after-clear) intended='^Clear Browsing Data forgets' ;;
    sidebar-rows-in-every-window) intended='^sidebar (rows|memory):' ;;
    backdrop-draws-bitmap) intended='^sidebar memory:' ;;
    websocket-headers-stripped) intended='^a WebSocket through Syndeo' ;;
    agent-approval-skipped) intended='^(approval|grants):' ;;
    agent-grant-unenforced) intended='^grants:' ;;
    agent-peer-unchecked) intended='^peer:' ;;
    agent-unproxied-tab) intended='^agent traffic:' ;;
    agent-tabs-in-session) intended='^session:' ;;
    agent-tabs-recently-closed) intended='^closed:' ;;
    direct-for-every-host) intended='^(https://example\.com stays Through Syndeo|and nothing was sent directly for it)$' ;;
    never-retry-direct) intended='^(on macOS [0-9]+, https://github\.com, on macOS.s HSTS preload list, opens|and the bar says Direct — not cached by Syndeo|and the log says it sent a host directly)' ;;
    agent-downloads-allowed) intended='^agent downloads:' ;;
    favorites-in-agent-windows) intended='^apart: an agent.s (window shows no favorite tiles|tab.s own menu offers no Add to Favorites)' ;;
    agent-tabs-follow-spaces) intended='^apart: after the person switches spaces, an agent.s window still lists all its tabs$' ;;
    spaces-take-out-unlisted) intended='^spaces: ' ;;
    download-challenge-unpinned) intended='^downloads: a file an https page links ' ;;
    subframe-downloads-allowed) intended='^downloads: a hidden cross-origin iframe ' ;;
    automatic-downloads-unlimited) intended='^downloads: a page that tries three automatic downloads ' ;;
    downloads-kept-after-clear) intended='^downloads: Clear Browsing Data ' ;;
    *) say "no mutant $name"; exit 2 ;;
  esac
  # What a mutant that downloads saves in ~/Downloads is removed again.
  case "$name" in *download*) dl_snapshot ;; esac
  # Agents off, as they are until someone turns them on.
  defaults delete "$ID" AgentControl >/dev/null 2>&1 || true
  if [ "$name" = tabs-kept-after-clear ]; then
    # A session kept from a last quit, as the app writes it, to be cleared.
    mkdir -p "$(dirname "$session")"
    printf 'syndeo-session 1\nwindow\t0\ntab\t-\thttps://example.com/\tExample Domain\n' >"$session"
  fi
  # The person's favorites and spaces, for those an agent's window has to
  # show none of, and ignore.
  case "$name" in favorites-in-agent-windows | agent-tabs-follow-spaces) apart_defaults ;; esac
  # Two spaces, the second empty, for the sidebar's spaces check.
  case "$name" in spaces-*)
    rm -f "$session"
    defaults write "$ID" SyndeoSpaces -string "$SIDEBAR_SPACES"
    ;;
  esac
  if started "$app" "mutant-$name"; then
    helper_of "$app" "mutant-$name"
    browses "mutant-$name"
    log="$LOGS/app-mutant-$name.stderr"
    case "$name" in
      no-pinning-delegate) plain_http; pinned; asked_web "$app" "$log" https; unlogged "$log" ;;
      asked-any-scheme) asked_refused "$app" "$log" ;;
      no-editing-guard) editing ;;
      direct-for-every-name | zoned-links-followed) routes_lite ;;
      reload-from-cache) reload_gate ;;
      tabs-kept-after-clear) tabs_cleared "$session" ;;
      websocket-headers-stripped) realtime_origin && rt_through_syndeo ;;
      agent-* | favorites-in-agent-windows) agents_mutant "$name" "$app" ;;
      direct-for-every-host | never-retry-direct) preloaded "$log" ;;
      download-*) dl_original "$log" ;;
      subframe-downloads-allowed) dl_origin && dl_frames "$log" "$(token)" ;;
      automatic-downloads-unlimited) dl_origin && dl_automatic "$log" "$(token)" ;;
      downloads-kept-after-clear) dl_origin && dl_clear "$log" "$(token)" ;;
      sidebar-* | backdrop-*) sidebar_rounds "$app" "$log" "$SIDEBAR_GATE" ;;
      spaces-*) sidebar_spaces "$app" "$log" first ;;
      *) policy "$log" ;;
    esac
  fi
  origin_stop
  route_origin_stop
  realtime_origin_stop
  dl_origin_stop
  stopped "mutant-$name"
  dl_put_back
  defaults delete "$ID" AgentControl >/dev/null 2>&1 || true
  case "$name" in favorites-in-agent-windows | agent-tabs-follow-spaces) apart_forget ;; esac
  case "$name" in spaces-*)
    defaults delete "$ID" SyndeoSpaces >/dev/null 2>&1 || true
    rm -f "$session"
    ;;
  esac
  # What it kept, which a clear would have forgotten.
  [ "$name" = tabs-kept-after-clear ] && rm -f "$session"
  printf '\n'
  caught="$(printf '%s' "$FAILED" | grep -E "$intended")"
  unrelated="$(printf '%s' "$FAILED" | grep -vE "$intended")"
  if [ -n "$unrelated" ]; then
    printf 'MUTANT WRONG  %s: a check it was not meant to fail failed: %s\n' "$name" "$(printf '%s' "$unrelated" | tr '\n' ';')"
    return 1
  fi
  if [ -z "$caught" ]; then
    printf 'MUTANT SURVIVED  %s: no check matching /%s/ failed\n' "$name" "$intended"
    return 1
  fi
  printf 'MUTANT CAUGHT  %s, by: %s\n' "$name" "$(printf '%s' "$caught" | tr '\n' ';')"
  return 0
}

# The routing origin (ci/macos-app/route-origin.py): its port, whether it
# also answers on ::1, and its pid.
ROUTE_PORT='' ROUTE_V6='' ROUTE_PID=''
route_origin() {
  : >"$LOGS/routes-origin.jsonl"
  python3 -I -u "$here/macos-app/route-origin.py" "$LOGS/routes-origin.jsonl" >"$LOGS/routes-origin.out" 2>&1 &
  ROUTE_PID=$!
  if ! wait_for 10 grep -q '^port [0-9]' "$LOGS/routes-origin.out"; then
    bad "routing origin" "it did not start: $(head -c 200 "$LOGS/routes-origin.out")"
    return 1
  fi
  ROUTE_PORT="$(sed -n 's/^port \([0-9][0-9]*\) v6 .*/\1/p' "$LOGS/routes-origin.out")"
  ROUTE_V6="$(sed -n 's/^port [0-9]* v6 \(.*\)$/\1/p' "$LOGS/routes-origin.out")"
}
route_origin_stop() {
  local status
  [ -n "$ROUTE_PID" ] || return 0
  if kill -0 "$ROUTE_PID" 2>/dev/null; then
    kill "$ROUTE_PID"
    wait "$ROUTE_PID" 2>/dev/null
    status=$?
    [ "$status" = 143 ] || bad "routing origin" "it ended with status $status, not from the SIGTERM sent"
  else
    wait "$ROUTE_PID" 2>/dev/null
    bad "routing origin" "it had already ended, status $?, before it was stopped: $(tail -n 3 "$LOGS/routes-origin.out" | tr '\n' ' ')"
  fi
  if grep -q 'Traceback' "$LOGS/routes-origin.out"; then
    bad "routing origin" "it raised: $(raised "$LOGS/routes-origin.out")"
  fi
  ROUTE_PID=''
}

# A fresh token, for one address: random, and nothing else.
token() { printf 'r%s' "$(od -An -N6 -tx1 /dev/urandom | tr -d ' \n')"; }

# The origin's log lines so far, to read only what comes after.
origin_lines() { wc -l <"$LOGS/routes-origin.jsonl" | tr -d ' '; }

# seen FROM TOKEN...: what the origin was asked, after its first FROM log
# lines, for these tokens: each path, how many times, and from which process.
seen() {
  python3 -I - "$LOGS/routes-origin.jsonl" "$@" <<'PY'
import collections, json, sys
log, start, tokens = sys.argv[1], int(sys.argv[2]), set(sys.argv[3:])
counts = collections.Counter()
with open(log, encoding="utf-8") as f:
    for line in f.readlines()[start:]:
        entry = json.loads(line)
        if entry["t"] in tokens:
            counts[(entry["path"], entry["process"])] += 1
print("; ".join(f"{n}x {path} from {process}" for (path, process), n in sorted(counts.items())) or "nothing")
PY
}

# way FROM TOKEN: which way the requests for TOKEN after the origin's first
# FROM lines came: "direct" if every one came from WebKit's own networking
# process, "syndeo" if every one came from the proxy, "none" if there were
# none, and what there was otherwise.
way() {
  python3 -I - "$LOGS/routes-origin.jsonl" "$1" "$2" <<'PY'
import json, sys
log, start, token = sys.argv[1], int(sys.argv[2]), sys.argv[3]
with open(log, encoding="utf-8") as f:
    found = {json.loads(line)["process"] for line in f.readlines()[start:] if json.loads(line)["t"] == token}
names = {"com.apple.WebKit.Networking": "direct", "syndeo-proxy": "syndeo"}
print("none" if not found else names.get(next(iter(found)), "other") if len(found) == 1 else "both")
PY
}

# times FROM TOKEN: how many requests for TOKEN the origin saw after its
# first FROM lines.
times() {
  python3 -I - "$LOGS/routes-origin.jsonl" "$1" "$2" <<'PY'
import json, sys
log, start, token = sys.argv[1], int(sys.argv[2]), sys.argv[3]
with open(log, encoding="utf-8") as f:
    print(sum(1 for line in f.readlines()[start:] if json.loads(line)["t"] == token))
PY
}

# resolution NAME: what this Mac resolves NAME to, or "an address" when NAME
# is an address itself.
resolution() {
  local found
  case "$1" in
    *[!0-9.]*) ;;
    *) echo "an address"; return ;;
  esac
  case "$1" in *:*) echo "an address"; return ;; esac
  found="$(dscacheutil -q host -a name "$1" 2>/dev/null | awk '/_address:/ {print $2}' | tr '\n' ' ')"
  echo "${found:-nothing}"
}

# What the bar says the front window's page came by: see address::Route.
DIRECT_LABEL='Direct — not cached by Syndeo'
LOCAL_LABEL='Local — not cached by Syndeo'
SYNDEO_LABEL='Through Syndeo'
label_for() { case "$1" in direct) printf '%s' "$DIRECT_LABEL" ;; local) printf '%s' "$LOCAL_LABEL" ;; syndeo) printf '%s' "$SYNDEO_LABEL" ;; *) printf '(nothing)' ;; esac; }
# bar: what the bar says, or "(nothing)" when it says nothing.
bar() {
  local said
  said="$("$APPCTL" value "$PID" syndeo.route 2>/dev/null)"
  printf '%s' "${said:-(nothing)}"
}
# The bar says nothing: hidden, or empty.
bar_empty() { [ "$(bar)" = '(nothing)' ]; }
# bar_is LABEL: the bar says exactly LABEL.
bar_is() { [ "$(bar)" = "$1" ]; }
# The bar says something.
bar_said() { [ "$(bar)" != '(nothing)' ]; }

# blank: about:blank, typed, so that the bar says nothing until the next page.
blank() {
  choose File "Open Location…"
  "$APPCTL" type "$PID" "about:blank" >/dev/null || true
  wait_for 10 bar_empty || bad "about:blank" "the bar still says \"$(bar)\""
}

# record LABEL TYPED EXPECTED MEASURED BAR DETAIL: a line of the gate's table.
record() {
  printf '%s\t%s\t%s\t%s\t%s\t%s\n' "$@" >>"$LOGS/routes.tsv"
  printf '  ROUTE  %s\n         typed: %s; expected: %s; WebKit went: %s; the bar: %s; %s\n' "$@"
}

# by_origin LABEL TYPED EXPECT TOKEN [measure]: a page the routing origin
# serves, typed, whose route is one of the two that do not vary. Which way
# WebKit went is the process the origin saw the request from — its own
# networking process, or the proxy — and that, and what the bar then says,
# must both be EXPECT (direct or syndeo). With "measure", the two are
# recorded and compared, and nothing fails.
by_origin() {
  local label="$1" typed="$2" expect="$3" t="$4" mode="${5:-gate}" from shown went said
  from="$(origin_lines)"
  choose File "Open Location…"
  "$APPCTL" type "$PID" "$typed" >/dev/null || true
  if wait_for 20 page_says "ROUTE-PAGE-$t"; then shown=yes; else shown=no; fi
  # Its arrival reported, and the bar set from it.
  sleep 1
  went="$(way "$from" "$t")"
  said="$(bar)"
  record "$label" "$typed" "$expect" "$went" "$said" "shown: $shown; the origin saw: $(seen "$from" "$t")"
  if [ "$mode" = measure ]; then
    printf '  MEASURE  %s: WebKit went %s, the bar says "%s" (%s)\n' "$label" "$went" "$said" \
      "$([ "$said" = "$(label_for "$went")" ] && echo agreeing || echo NOT agreeing)"
    return 0
  fi
  must "$([ "$shown" = yes ] && [ "$went" = "$expect" ] && echo yes)" "the route for $label: $expect" "shown: $shown; WebKit went: $went"
  must "$([ "$said" = "$(label_for "$expect")" ] && echo yes)" "the bar for $label says \"$(label_for "$expect")\"" "it says \"$said\""
}

# by_local LABEL ORIGIN: a local-network address, typed, whose route may
# vary: ORIGIN/cached?t=<token>, a page the routing origin serves that any
# cache may keep. Which way WebKit
# went is recorded and not asserted. The bar must say "Local — not cached by
# Syndeo", and the proxy's cache must hold no more entries afterwards,
# whichever way it went. ENTRIES is the proxy's entries just before, and is
# left as they are after.
by_local() {
  local label="$1" origin="$2" t from shown went said before
  before="$ENTRIES"
  t="$(token)"
  from="$(origin_lines)"
  choose File "Open Location…"
  "$APPCTL" type "$PID" "$origin/cached?t=$t" >/dev/null || true
  if wait_for 20 page_says "ROUTE-CACHED-$t"; then shown=yes; else shown=no; fi
  sleep 1
  went="$(way "$from" "$t")"
  said="$(bar)"
  counted "after: $label"
  record "$label" "$origin/cached?t=$t" local "$went" "$said" "shown: $shown; the origin saw: $(seen "$from" "$t"); the proxy's entries: ${before:-?} -> ${ENTRIES:-?}"
  must "$([ "$shown" = yes ] && [ "$said" = "$LOCAL_LABEL" ] && echo yes)" "the bar for $label says \"$LOCAL_LABEL\"" "shown: $shown; it says \"$said\""
  must "$([ -n "$before" ] && [ "$ENTRIES" = "$before" ] && echo yes)" \
    "and the proxy did not cache it, though it may be cached: its entries stayed at ${before:-?} (WebKit went $went)" "now ${ENTRIES:-?}"
}

# conns ADDRESS: the processes holding a TCP connection to ADDRESS, by name,
# one a line.
conns() {
  local at="$1"
  case "$at" in *:*) at="[$at]" ;; esac
  lsof +c 0 -nP -iTCP@"$at" -Fc 2>/dev/null | sed -n 's/^c//p' | sort -u
}

# settled: the page in front came from the address, or failed to.
settled() { bar_said || page_says "couldn't open"; }

# by_count LABEL TYPED EXPECT ADDRESS: an address nothing here serves, typed,
# from about:blank, with COUNTED and ENTRIES the proxy's count and entries
# just before. Which way WebKit went is whether the proxy's count rose for
# it; the processes seen holding a connection to ADDRESS in the first 6 s
# are recorded too. Then, by EXPECT:
#   - syndeo: it must have gone through the proxy, and the bar must say
#     "Through Syndeo" on the proxy's own page, once the proxy gives up on
#     the address;
#   - direct: it must not have reached the proxy, no page comes from it, and
#     the bar must say nothing; a load WebKit is still trying is stopped;
#   - local: which way it went is recorded, not asserted; the proxy's cache
#     must hold no more entries, and if a page came back, the bar must say
#     "Local — not cached by Syndeo"; a load still being tried after 25 s is
#     stopped;
#   - measure: recorded, and nothing asserted.
# Leaves COUNTED and ENTRIES the proxy's count and entries after.
by_count() {
  local label="$1" typed="$2" expect="$3" address="$4" before entries seen_by='' said went now
  before="$COUNTED" entries="$ENTRIES"
  blank
  choose File "Open Location…"
  "$APPCTL" type "$PID" "$typed" >/dev/null || true
  for _ in $(seq 1 12); do
    now="$(conns "$address" | tr '\n' ' ')"
    [ -z "$now" ] || seen_by="$seen_by $now"
    sleep 0.5
  done
  seen_by="$(printf '%s\n' $seen_by | sort -u | tr '\n' ' ')"
  case "$expect" in
    syndeo) wait_for 30 bar_said || true ;;
    local | measure) wait_for 25 settled || true ;;
  esac
  if ! settled; then
    "$APPCTL" activate "$PID" >/dev/null || true
    "$APPCTL" menu "$PID" View "Stop Loading" >/dev/null 2>&1 || true
  fi
  said="$(bar)"
  counted "after: $label"
  went=unknown
  if [ -n "$before" ] && [ -n "$COUNTED" ]; then
    if [ "$COUNTED" -gt "$before" ]; then went=syndeo; else went="not the proxy"; fi
  fi
  record "$label" "$typed" "$expect" "$went" "$said" "the proxy's count: ${before:-?} -> ${COUNTED:-?}; its entries: ${entries:-?} -> ${ENTRIES:-?}; holding a connection to $address: ${seen_by:-nothing seen}"
  case "$expect" in
    syndeo)
      must "$([ "$went" = syndeo ] && echo yes)" "the route for $label: syndeo" "WebKit went: $went; connections: ${seen_by:-none seen}"
      must "$([ "$said" = "$SYNDEO_LABEL" ] && echo yes)" "the bar for $label says \"$SYNDEO_LABEL\"" "it says \"$said\""
      ;;
    direct)
      must "$([ "$went" = "not the proxy" ] && echo yes)" "the route for $label: direct, not the proxy" "WebKit went: $went; connections: ${seen_by:-none seen}"
      must "$([ "$said" = '(nothing)' ] && echo yes)" "the bar for $label says nothing: no page came from it" "it says \"$said\""
      ;;
    local)
      must "$([ -n "$entries" ] && [ "$ENTRIES" = "$entries" ] && echo yes)" \
        "the proxy's cache is unchanged by $label (WebKit went $went)" "its entries: ${entries:-?} -> ${ENTRIES:-?}"
      if [ "$said" != '(nothing)' ]; then
        must "$([ "$said" = "$LOCAL_LABEL" ] && echo yes)" "the bar for $label says \"$LOCAL_LABEL\"" "it says \"$said\""
      fi
      ;;
    measure)
      printf '  MEASURE  %s: the proxy'"'"'s count %s -> %s, connections: %s, the bar: "%s"\n' "$label" "${before:-?}" "${COUNTED:-?}" "${seen_by:-none seen}" "$said"
      ;;
  esac
}

# The addresses routes adds to this runner for the time it gates, and puts
# back: on lo0, the four measured before, and each direct range's first and
# last host addresses; and a single-label name in /etc/hosts.
ALIASES4="10.255.42.1 172.31.42.1 169.254.42.1 100.64.42.1 127.0.0.2 127.255.255.254 10.0.0.1 10.255.255.254 172.16.0.1 172.31.255.254 192.168.0.1 192.168.255.254 169.254.0.1 169.254.255.254 100.64.0.1 100.127.255.254"
ALIASES6="fd42:5a7e:6e5d::1 fc00::1 fdff:ffff:ffff:ffff:ffff:ffff:ffff:fffe"
SINGLE="syndeoprobe"
ADDED=''

# lo0's addresses, one a line, sorted.
lo0_addresses() { ifconfig lo0 | awk '$1 == "inet" || $1 == "inet6" {print $1, $2}' | sort; }

add_addresses() {
  local a
  lo0_addresses >"$LOGS/lo0-before.txt"
  cp /etc/hosts "$LOGS/hosts-before"
  for a in $ALIASES4; do
    if sudo ifconfig lo0 alias "$a" netmask 255.255.255.255; then ADDED="$ADDED $a"; else bad "alias $a" "could not alias it on lo0"; fi
  done
  for a in $ALIASES6; do
    if sudo ifconfig lo0 inet6 "$a" prefixlen 128 alias; then ADDED="$ADDED $a"; else bad "alias $a" "could not alias it on lo0"; fi
  done
  if printf '127.0.0.1\t%s\n' "$SINGLE" | sudo tee -a /etc/hosts >/dev/null; then ADDED="$ADDED $SINGLE"; fi
  sudo dscacheutil -flushcache
  sudo killall -HUP mDNSResponder 2>/dev/null || true
  printf '  added for the time it gates:%s\n' "$ADDED"
}

# put_back: remove what add_addresses added, and require lo0 and /etc/hosts
# to be exactly as they were and the single-label name to resolve to nothing.
# Says so either way; returns non-zero if anything is not back.
put_back() {
  local a back=yes
  [ -f "$LOGS/hosts-before" ] || return 0
  for a in $ALIASES4; do
    if lo0_addresses | grep -qx "inet $a"; then sudo ifconfig lo0 -alias "$a" || true; fi
  done
  for a in $ALIASES6; do
    if lo0_addresses | grep -q "^inet6 $a\$"; then sudo ifconfig lo0 inet6 "$a" -alias || true; fi
  done
  if ! cmp -s /etc/hosts "$LOGS/hosts-before"; then sudo cp "$LOGS/hosts-before" /etc/hosts || true; fi
  sudo dscacheutil -flushcache
  sudo killall -HUP mDNSResponder 2>/dev/null || true
  lo0_addresses >"$LOGS/lo0-after.txt"
  if cmp -s "$LOGS/lo0-before.txt" "$LOGS/lo0-after.txt"; then ok "lo0's addresses are exactly as they were"; else bad "put back" "lo0: $(diff "$LOGS/lo0-before.txt" "$LOGS/lo0-after.txt" | grep '^[<>]' | tr '\n' ' ')"; back=no; fi
  if cmp -s /etc/hosts "$LOGS/hosts-before"; then ok "/etc/hosts is byte for byte as it was"; else bad "put back" "/etc/hosts differs"; back=no; fi
  if [ "$(resolution "$SINGLE")" = nothing ]; then ok "$SINGLE resolves to nothing again"; else bad "put back" "$SINGLE still resolves to $(resolution "$SINGLE")"; back=no; fi
  rm -f "$LOGS/hosts-before"
  [ "$back" = yes ]
}

added() { case " $ADDED " in *" $1 "*) return 0 ;; *) return 1 ;; esac; }

# The text Syndeo shows for an IPv6 address with a zone (address::ZONED).
ZONED_TEXT="link-local addresses that name a network interface"

# zoned P: an IPv6 address with a zone (lo0's own link-local address, on
# which the routing origin answers) is refused typed, and refused followed
# from a page's link, with the same words, and the origin hears of neither.
zoned() {
  local P="$1" t s from
  t="$(token)"
  from="$(origin_lines)"
  visit "http://[fe80::1%25lo0]:$P/page?t=$t" "http://[fe80::1%25lo0]:$P/page?t=$t" "$ZONED_TEXT" \
    "an IPv6 address with a zone, typed, is refused with Syndeo's own page"
  must "$(bar_empty && echo yes)" "and the bar says nothing of a route" "it says \"$(bar)\""
  must "$([ "$(times "$from" "$t")" = 0 ] && echo yes)" "and the origin did not hear of it" "the origin saw: $(seen "$from" "$t")"
  t="$(token)"; s="$(token)"
  from="$(origin_lines)"
  choose File "Open Location…"
  "$APPCTL" type "$PID" "http://127.0.0.1:$P/links?t=$t&href=http://[fe80::1%2525lo0]:$P/page?t=$s" >/dev/null || true
  if wait_for 20 page_says "ROUTE-LINKS-$t"; then ok "a page with a link to an IPv6 address with a zone opens"; else bad "a page with a link to an IPv6 address with a zone opens" "page: $(page_text)"; fi
  "$APPCTL" press-web "$PID" "go" || bad "a link to an IPv6 address with a zone is followed" "no link to press: $(page_text)"
  if wait_for 10 page_says "$ZONED_TEXT"; then
    ok "a link to an IPv6 address with a zone is refused with the same words as typing it"
  else
    bad "a link to an IPv6 address with a zone is refused with the same words as typing it" "address field: '$(address)'; page: $(page_text)"
  fi
  sleep 1
  must "$([ "$(times "$from" "$s")" = 0 ] && echo yes)" \
    "a link to an IPv6 address with a zone reaches nothing: the origin did not hear of it" "the origin saw: $(seen "$from" "$t" "$s")"
}

# entries: the proxy's cache entries, from its own page, which counted read.
ENTRIES=''

# cached LABEL HOST P: a page this test serves that any cache may keep, by a
# name for this Mac that only the proxy reaches: the proxy fetches it, and
# its cache has no more entries afterwards. Sets CACHED to the token.
CACHED=''
cached() {
  local label="$1" host="$2" P="$3" t from before
  counted "before: $label"
  before="$ENTRIES"
  t="$(token)"; CACHED="$t"
  from="$(origin_lines)"
  visit "http://$host:$P/cached?t=$t" "http://$host:$P/cached?t=$t" "ROUTE-CACHED-$t" "$label opens"
  sleep 1
  must "$([ "$(way "$from" "$t")" = syndeo ] && echo yes)" "and it came through the proxy" "the origin saw: $(seen "$from" "$t")"
  counted "after: $label"
  must "$([ -n "$before" ] && [ "$ENTRIES" = "$before" ] && echo yes)" \
    "and the proxy did not cache it: its cache's entries stayed at ${before:-?}" "now ${ENTRIES:-?}"
}

# routes APP: see the top of this script.
routes() {
  local app d iface lan local_name public t s a from P status=0 before repeat_hits after_hits proxy_pid
  [ -d "${1:-}" ] || { say "usage: $0 routes <Syndeo.app>"; exit 2; }
  app="$(cd "$1" && pwd -P)"
  no_app || { say "refusing: $ID is already running"; exit 2; }
  printf '\nthe route bar, against what WebKit does; the proxy caching nothing from this Mac; Clear Browsing Data\n'
  security dump-trust-settings >"$LOGS/routes-trust-before.txt" 2>&1 || true
  # A fresh WebKit state: nothing an earlier instance cached or stored.
  for d in "$HOME/Library/Caches/$ID" "$HOME/Library/WebKit/$ID" "$HOME/Library/HTTPStorages/$ID" "$HOME/Library/HTTPStorages/$ID.binarycookies"; do
    if [ -e "$d" ]; then rm -rf "$d" && printf '  cleared %s\n' "$d"; fi
  done
  : >"$LOGS/routes.tsv"
  trap 'put_back >/dev/null 2>&1' EXIT
  add_addresses
  if route_origin; then
    P="$ROUTE_PORT"
    iface="$(/sbin/route -n get default 2>/dev/null | awk '/interface:/ {print $2}')"
    lan="$([ -n "$iface" ] && ipconfig getifaddr "$iface" 2>/dev/null)"
    local_name="$(scutil --get LocalHostName 2>/dev/null)"
    local_name="${local_name:+$local_name.local}"
    public="$(dig +short A example.com 2>/dev/null | grep -E '^[0-9]+(\.[0-9]+){3}$' | head -n 1)"
    printf '  this runner: the default route on %s, address %s; %s; example.com resolves to %s; the origin on port %s, IPv6 %s\n' \
      "${iface:-?}" "${lan:-none}" "${local_name:-no .local name}" "${public:-nothing}" "$P" "$ROUTE_V6"
    if started "$app" routes; then
      helper_of "$app" routes
      browses routes
      proxy_pid="$HELPER"

      # Direct, by what the origin saw: localhost, with and without its final
      # dot, loopback by IPv4, IPv6 and IPv4 in IPv6, and 127/8's edges,
      # aliased on lo0 for the time it gates.
      t="$(token)"; by_origin "127.0.0.1" "http://127.0.0.1:$P/page?t=$t" direct "$t"
      t="$(token)"; by_origin "[::1]" "http://[::1]:$P/page?t=$t" direct "$t"
      t="$(token)"; by_origin "[::ffff:127.0.0.1], IPv4 loopback in IPv6" "http://[::ffff:127.0.0.1]:$P/page?t=$t" direct "$t"
      t="$(token)"; by_origin "localhost" "http://localhost:$P/page?t=$t" direct "$t"
      t="$(token)"; by_origin "localhost., with its final dot" "http://localhost.:$P/page?t=$t" direct "$t"
      for a in 127.0.0.2 127.255.255.254; do
        added "$a" || continue
        t="$(token)"; by_origin "$a, on lo0" "http://$a:$P/page?t=$t" direct "$t"
      done

      # Through Syndeo, by what the origin saw: every name, whatever it
      # resolves to.
      if [ -n "$local_name" ]; then t="$(token)"; by_origin "a name: this Mac's .local name" "http://$local_name:$P/page?t=$t" syndeo "$t"; fi
      t="$(token)"; by_origin "a name for 127.0.0.1 (127.0.0.1.nip.io)" "http://127.0.0.1.nip.io:$P/page?t=$t" syndeo "$t"
      if added "$SINGLE"; then t="$(token)"; by_origin "a name of one label, $SINGLE (in /etc/hosts)" "http://$SINGLE:$P/page?t=$t" syndeo "$t"; fi
      t="$(token)"; by_origin "a name under .localhost" "http://syndeo-probe.localhost:$P/page?t=$t" syndeo "$t"

      # After a redirect, the bar is the final page's: a name that redirects
      # to 127.0.0.1 ends direct.
      t="$(token)"; s="$(token)"
      by_origin "a name redirecting to 127.0.0.1, the page it ends on" "http://127.0.0.1.nip.io:$P/redirect?t=$t&to=http://127.0.0.1:$P/page?t=$s" direct "$s"

      # Measured, not gated: the unspecified IPv6 address just below ::1,
      # which WebKit may refuse outright.
      t="$(token)"; by_origin "[::], the edge below ::1" "http://[::]:$P/page?t=$t" syndeo "$t" measure

      # Local, whichever way WebKit goes: the bar says so, and the proxy's
      # cache takes nothing from a page any cache may keep. This Mac's LAN
      # address, every local-network address aliased on lo0 (each range's
      # first and last host address among them), and a name redirecting to
      # one, which ends local.
      counted "before the local addresses"
      if [ -n "$lan" ]; then by_local "this Mac's LAN address, $lan" "http://$lan:$P"; fi
      for a in $ALIASES4; do
        case "$a" in 127.*) continue ;; esac
        added "$a" || continue
        by_local "$a, on lo0" "http://$a:$P"
      done
      for a in $ALIASES6; do
        added "$a" || continue
        by_local "[$a], on lo0" "http://[$a]:$P"
      done
      if added 10.255.42.1; then by_local "[::ffff:10.255.42.1], a local address carried in IPv6" "http://[::ffff:10.255.42.1]:$P"; fi
      # The redirect's own target is the page by_local asks for: what
      # follows "to=" is that page's address.
      if added 10.255.42.1; then
        by_local "a name redirecting to 10.255.42.1, the page it ends on" "http://127.0.0.1.nip.io:$P/redirect?t=$(token)&to=http://10.255.42.1:$P"
      fi

      # Addresses nothing here serves, by the proxy's count, from about:blank.
      counted "before the addresses nothing here serves"
      # Through Syndeo: a genuinely remote public address, then the IPv4
      # addresses just outside each range.
      if [ -n "$public" ]; then by_count "a public address, $public (example.com's)" "http://$public/" syndeo "$public"; fi
      for a in 126.255.255.254 128.0.0.1 9.255.255.254 11.0.0.1 172.15.255.254 172.32.0.1 192.167.255.254 192.169.0.1 169.253.255.254 169.255.0.1 100.63.255.254 100.128.0.1; do
        by_count "$a, just outside a range" "http://$a:$P/" syndeo "$a"
      done
      # Direct: loopback that is not this Mac's assigned address.
      by_count "127.0.0.5, loopback, not assigned" "http://127.0.0.5:$P/" direct 127.0.0.5
      # Local: local-network addresses that are not this Mac's own. The
      # proxy's cache takes nothing, whichever way WebKit goes.
      for a in 10.200.200.200 172.20.200.200 192.168.200.200 169.254.200.200 100.100.100.100; do
        by_count "$a, local, not this Mac's" "http://$a:$P/" local "$a"
      done
      # Measured, not gated: a public address carried in IPv6, whose route
      # has not been measured, and IPv6 addresses this runner has no route to.
      if [ -n "$public" ]; then by_count "[::ffff:$public], a public address carried in IPv6" "http://[::ffff:$public]/" measure "$public"; fi
      for a in fbff:ffff:ffff:ffff:ffff:ffff:ffff:ffff fe00::1 fe7f:ffff:ffff:ffff:ffff:ffff:ffff:ffff fec0::1 ::2 fd00:5a7e::5 fe80::5; do
        by_count "[$a], unreachable IPv6" "http://[$a]:$P/" measure "$a"
      done

      # A redirect from 127.0.0.1 to a public page ends through Syndeo.
      t="$(token)"
      before="$COUNTED"
      visit "http://127.0.0.1:$P/redirect?t=$t&to=http://example.com/?$t" "http://example.com/?$t" "$EXAMPLE_BODY" \
        "127.0.0.1 redirecting to a public page ends on that page"
      a="$(bar)"
      counted "after the redirect to a public page"
      record "127.0.0.1 redirecting to example.com, the page it ends on" "http://127.0.0.1:$P/redirect?..." syndeo \
        "$([ -n "$before" ] && [ "${COUNTED:-0}" -gt "$before" ] && echo syndeo || echo direct)" "$a" "the proxy's count: ${before:-?} -> ${COUNTED:-?}"
      must "$([ "$a" = "$SYNDEO_LABEL" ] && echo yes)" "the bar for the page a redirect to a public page ends on says \"$SYNDEO_LABEL\"" "it says \"$a\""

      zoned "$P"

      # No trust settings needed for a page's parts either: an https image
      # from another host, on a page this Mac serves, comes through the
      # proxy, though Syndeo's authority is in no trust settings. The proxy
      # counts a request only once TLS inside its tunnel has succeeded, so its
      # count rising says WebKit accepted the proxy's certificate for it.
      counted "before a page with an https image from another host"
      before="$COUNTED"
      t="$(token)"; s="$(token)"
      choose File "Open Location…"
      "$APPCTL" type "$PID" "http://127.0.0.1:$P/page?t=$t&sub=https://example.com/?$s" >/dev/null || true
      if wait_for 20 page_says "ROUTE-PAGE-$t"; then ok "a page from this Mac with an https image from example.com opens"; else bad "a page with an https image opens" "page: $(page_text)"; fi
      sleep 3
      counted "after a page with an https image from another host"
      must "$([ -n "$before" ] && [ -n "$COUNTED" ] && [ "$COUNTED" -gt "$before" ] && echo yes)" \
        "its https image from another host came through the proxy, with Syndeo's authority in no trust settings: the proxy's count went from ${before:-?} to ${COUNTED:-?}"

      # The proxy caches what came from the public internet, and nothing
      # from this Mac, reached by name.
      counted "before a public page"
      before="$ENTRIES"
      visit "http://example.com/?$FRESH" "http://example.com/?$FRESH" "$EXAMPLE_BODY" "a public page opens"
      counted "after a public page"
      must "$([ -n "$before" ] && [ -n "$ENTRIES" ] && [ "$ENTRIES" -gt "$before" ] && echo yes)" \
        "and the proxy cached it: its cache's entries went from ${before:-?} to ${ENTRIES:-?}"
      cached "a cacheable page from this Mac, by a name under .localhost" syndeo-probe.localhost "$P"
      cached "a cacheable page from this Mac, by a public name for 127.0.0.1" 127.0.0.1.nip.io "$P"

      # Clear Browsing Data. Before it: a page in WebKit's cache, opened
      # again (measured: whether WebKit's own cache answered), and a value
      # in website storage.
      from="$(origin_lines)"
      visit "http://127.0.0.1.nip.io:$P/cached?t=$CACHED" "http://127.0.0.1.nip.io:$P/cached?t=$CACHED" "ROUTE-CACHED-$CACHED" "the cacheable page, opened again"
      repeat_hits="$(times "$from" "$CACHED")"
      printf '  MEASURE  opened again, the origin was asked %s time(s): %s\n' "$repeat_hits" \
        "$([ "$repeat_hits" = 0 ] && echo "WebKit's own cache answered" || echo "WebKit asked again")"
      t="$(token)"; s="$(token)"
      visit "http://127.0.0.1:$P/storage?t=$t" "http://127.0.0.1:$P/storage?t=$t" "ROUTE-STORAGE-new:$t" "a page keeps a value in website storage"
      visit "http://127.0.0.1:$P/storage?t=$s" "http://127.0.0.1:$P/storage?t=$s" "ROUTE-STORAGE-$t" "and finds it there on its next visit"

      settings_open "before clearing"
      if "$APPCTL" press "$PID" syndeo.clear; then ok "Settings > Clear Browsing Data… is pressed"; else bad "Clear Browsing Data…" "no button to press"; fi
      if wait_for 10 "$APPCTL" press "$PID" syndeo.clear-confirm; then ok "and asks first; Clear is pressed"; else bad "Clear Browsing Data" "no Clear in a sheet to press: $(front | head -c 300)"; fi
      if wait_for 40 sh -c '"$1" value "$2" syndeo.clear-status | grep -q "^Browsing data cleared"' _ "$APPCTL" "$PID"; then
        ok "Settings says the browsing data is cleared"
      else
        bad "Clear Browsing Data" "Settings says: $("$APPCTL" value "$PID" syndeo.clear-status)"
      fi
      must "$(grep -q 'browsing data cleared' "$LOGS/app-routes.stderr" && echo yes)" "and the app logged that both stores were cleared" \
        "$(plain_log "$LOGS/app-routes.stderr" | grep -i 'clear' | tail -n 2 | tr '\n' ' ')"
      settings_close "after clearing"

      counted "after clearing"
      must "$([ "$ENTRIES" = 0 ] && echo yes)" "after clearing, the proxy's cache has no entries" "${ENTRIES:-?}"
      must "$([ "$(pgrep -P "$PID" | tr -d '\n')" = "$proxy_pid" ] && echo yes)" "and it is the same proxy, pid $proxy_pid, still running"
      t="$(token)"
      visit "http://127.0.0.1:$P/storage?t=$t" "http://127.0.0.1:$P/storage?t=$t" "ROUTE-STORAGE-new:$t" "after clearing, website storage is empty"
      from="$(origin_lines)"
      visit "http://127.0.0.1.nip.io:$P/cached?t=$CACHED" "http://127.0.0.1.nip.io:$P/cached?t=$CACHED" "ROUTE-CACHED-$CACHED" "the cacheable page, after clearing"
      after_hits="$(times "$from" "$CACHED")"
      if [ "$repeat_hits" = 0 ]; then
        must "$([ "$after_hits" -ge 1 ] && echo yes)" "after clearing, WebKit's cache no longer answers for it: the origin was asked again" "asked $after_hits time(s)"
      else
        printf '  MEASURE  after clearing, the origin was asked %s time(s) (WebKit had asked again before clearing too)\n' "$after_hits"
      fi
      visit "http://example.com/?$FRESH" "http://example.com/?$FRESH" "$EXAMPLE_BODY" "browsing goes on after clearing"

      stopped routes
    fi
    route_origin_stop
  fi
  printf '\nputting this runner back\n'
  put_back || status=1
  trap - EXIT
  security dump-trust-settings >"$LOGS/routes-trust-after.txt" 2>&1 || true
  if cmp -s "$LOGS/routes-trust-before.txt" "$LOGS/routes-trust-after.txt"; then ok "the user's trust settings are as they were"; else bad "trust settings" "they changed"; fi
  printf '\n%d failed\n' "$fails"
  [ "$fails" = 0 ] && [ "$status" = 0 ]
}

# routes_lite APP: the part of routes that needs nothing changed on this
# runner, for the mutants it is meant to catch: 127.0.0.1 and a name for it,
# and an IPv6 address with a zone, typed and as a link.
routes_lite() {
  local t
  route_origin || return 1
  t="$(token)"; by_origin "127.0.0.1" "http://127.0.0.1:$ROUTE_PORT/page?t=$t" direct "$t"
  t="$(token)"; by_origin "a name for 127.0.0.1 (127.0.0.1.nip.io)" "http://127.0.0.1.nip.io:$ROUTE_PORT/page?t=$t" syndeo "$t"
  t="$(token)"; by_origin "a name under .localhost" "http://syndeo-probe.localhost:$ROUTE_PORT/page?t=$t" syndeo "$t"
  zoned "$ROUTE_PORT"
  route_origin_stop
}

# measure: report what this runner allows; fail only if it cannot put the
# trust settings back.
# The realtime origin (ci/macos-app/realtime-origin.py): its port and pid.
RT_PORT='' RT_PID=''
realtime_origin() {
  : >"$LOGS/realtime-origin.jsonl"
  python3 -I -u "$here/macos-app/realtime-origin.py" "$LOGS/realtime-origin.jsonl" >"$LOGS/realtime-origin.out" 2>&1 &
  RT_PID=$!
  if ! wait_for 10 grep -q '^port [0-9]' "$LOGS/realtime-origin.out"; then
    bad "realtime origin" "it did not start: $(head -c 200 "$LOGS/realtime-origin.out")"
    return 1
  fi
  RT_PORT="$(sed -n 's/^port \([0-9][0-9]*\)$/\1/p' "$LOGS/realtime-origin.out")"
}
realtime_origin_stop() {
  local status
  [ -n "$RT_PID" ] || return 0
  if kill -0 "$RT_PID" 2>/dev/null; then
    kill "$RT_PID"
    wait "$RT_PID" 2>/dev/null
    status=$?
    [ "$status" = 143 ] || bad "realtime origin" "it ended with status $status, not from the SIGTERM sent"
  else
    wait "$RT_PID" 2>/dev/null
    bad "realtime origin" "it had already ended, status $?, before it was stopped: $(tail -n 3 "$LOGS/realtime-origin.out" | tr '\n' ' ')"
  fi
  if grep -q 'Traceback' "$LOGS/realtime-origin.out"; then
    bad "realtime origin" "it raised: $(raised "$LOGS/realtime-origin.out")"
  fi
  RT_PID=''
}

# The realtime origin's log lines so far, to read only what comes after.
rt_lines() { wc -l <"$LOGS/realtime-origin.jsonl" | tr -d ' '; }

# rt_said TOKEN KIND: what the front page says on its RT-KIND-TOKEN lines.
rt_said() {
  front | grep -E '^AX(StaticText|Heading)' | cut -f2,3 | tr '\t' ' ' | grep -oE "RT-$2-$1 .*" | sed 's/ *$//'
}

# rt_origin FROM TOKEN: what the realtime origin saw for TOKEN after its
# first FROM log lines: each page, each handshake with its headers and
# answer, and what it echoed, with the process each came from.
rt_origin() {
  python3 -I - "$LOGS/realtime-origin.jsonl" "$1" "$2" <<'PY'
import json, sys
log, start, token = sys.argv[1], int(sys.argv[2]), sys.argv[3]
said = []
with open(log, encoding="utf-8") as f:
    for line in f.readlines()[start:]:
        e = json.loads(line)
        if e.get("udp") or e.get("t") != token:
            continue
        if "echoed" in e:
            said.append(f"echoed {e['echoed']} message(s), ended by {e.get('ended', 'what was not kept')}")
        elif e["path"] == "/echo":
            said.append(f"a handshake from {e['process']}, Host {e['host']}, Upgrade {e['upgrade']!r}, "
                        f"Connection {e['connection']!r}, key {e['key']}, Via {e['via']!r}: answered {e['answered']}")
        else:
            said.append(f"{e['path']} from {e['process']}")
print("; ".join(said) or "nothing")
PY
}

# rt_udp FROM: the datagrams the realtime origin had after its first FROM
# log lines, by where from, what they were and the process that sent them.
rt_udp() {
  python3 -I - "$LOGS/realtime-origin.jsonl" "$1" <<'PY'
import collections, json, sys
log, start = sys.argv[1], int(sys.argv[2])
counts = collections.Counter()
with open(log, encoding="utf-8") as f:
    for line in f.readlines()[start:]:
        e = json.loads(line)
        if e.get("udp"):
            counts[(e["from"], e["stun"], e["process"])] += 1
print("; ".join(f"{n}x {kind} from {addr}, by {process}" for (addr, kind, process), n in sorted(counts.items())) or "none")
PY
}

# rt_record WHAT LINE...: one measurement, said and kept in realtime.txt.
rt_record() {
  local what="$1" l
  shift
  printf '  MEASURE  %s\n' "$what" | tee -a "$LOGS/realtime.txt"
  for l in "$@"; do printf '             %s\n' "$l" | tee -a "$LOGS/realtime.txt"; done
}

# rt_websocket WHERE: the WebSocket page for WHERE (see realtime-origin.py),
# opened from this Mac's loopback origin, which WebKit reaches by itself, so
# that only the WebSocket can move the proxy's count. Sets RT_SAID, what the
# page said; RT_SEEN, what the origin saw; and RT_BEFORE and RT_AFTER, the
# proxy's count around it.
RT_SAID='' RT_SEEN='' RT_BEFORE='' RT_AFTER=''
rt_websocket() {
  local where="$1" t from base="http://127.0.0.1:$RT_PORT"
  t="$(token)"
  counted "before the WebSocket ($where)"
  RT_BEFORE="$COUNTED"
  from="$(rt_lines)"
  visit "$base/ws?t=$t&to=$where" "$base/ws?t=$t&to=$where" "RT-WS-$t" "the WebSocket page opens ($where)"
  wait_for 30 page_says "RT-DONE-$t" || true
  RT_SAID="$(rt_said "$t" WS)"
  RT_SEEN="$(rt_origin "$from" "$t")"
  counted "after the WebSocket ($where)"
  RT_AFTER="$COUNTED"
}

# rt_carried SAID: the page saw its WebSocket open, its ping echoed, and a
# clean close with 1000 (the origin gives no reason with its close).
rt_carried() {
  case "$1" in *"; open; message echo; close 1000 clean") return 0 ;; esac
  return 1
}

# rt_answered SEEN FROM: the origin saw a handshake from FROM, with Upgrade
# websocket, answered it 101, and echoed its one message.
#
# Each of these is a function, never a case inside "$(...)": the bash these
# run under on the runner, macOS's 3.2, cannot parse a case pattern's ")"
# there, and says so only when the line runs.
rt_answered() {
  case "$1" in *"a handshake from $2,"*"Upgrade 'websocket'"*"answered 101; echoed 1 message(s)"*) return 0 ;; esac
  return 1
}

# rt_rtc_there SAID: the WebRTC page found RTCPeerConnection a function.
rt_rtc_there() {
  case "$1" in *"RTCPeerConnection: a function"*) return 0 ;; esac
  return 1
}

# rt_rtc_around SEEN: this Mac's STUN server had at least one Binding
# request, and none of them from the proxy.
rt_rtc_around() {
  [ "$(printf '%s\n' "$1" | tr ';' '\n' | grep -c 'binding from')" -ge 1 ] || return 1
  case "$1" in *syndeo-proxy*) return 1 ;; esac
  return 0
}

# rt_through_syndeo: a WebSocket to this Mac by a public name for 127.0.0.1,
# which goes through Syndeo, has to be carried: open, echoed and closed
# cleanly in the page; at the origin, one handshake from the proxy with
# Upgrade websocket, answered 101, its message echoed; and the proxy's
# cache not asked, so its count does not move. The checks are named "a
# WebSocket through Syndeo", which is what the websocket-headers-stripped
# mutant has to fail and nothing else.
rt_through_syndeo() {
  rt_websocket name
  must "$(rt_carried "$RT_SAID" && echo yes)" "a WebSocket through Syndeo opens, carries its ping back and closes cleanly in the page" "${RT_SAID:-the page said nothing}"
  must "$(rt_answered "$RT_SEEN" syndeo-proxy && echo yes)" \
    "a WebSocket through Syndeo reaches its origin from the proxy, with Upgrade websocket, is answered 101 and carries its message" "the origin saw: $RT_SEEN"
  must "$([ -n "$RT_BEFORE" ] && [ "$RT_BEFORE" = "$RT_AFTER" ] && echo yes)" \
    "a WebSocket through Syndeo is kept from the proxy's cache: its count did not move" "$RT_BEFORE before, $RT_AFTER after"
  printf '  WEBSOCKET  through Syndeo: the page: %s; the origin: %s; the proxy count: %s before, %s after\n' \
    "${RT_SAID:-nothing}" "$RT_SEEN" "$RT_BEFORE" "$RT_AFTER" >>"$LOGS/realtime.txt"
}

# realtime APP: see the top of this script.
realtime() {
  local app P iface lan t from before said seen
  [ -d "${1:-}" ] || { say "usage: $0 realtime <Syndeo.app>"; exit 2; }
  app="$(cd "$1" && pwd -P)"
  no_app || { say "refusing: $ID is already running"; exit 2; }
  printf '\nWebSockets through Syndeo, and WebRTC around it\n'
  : >"$LOGS/realtime.txt"
  realtime_origin || return 1
  P="$RT_PORT"
  iface="$(/sbin/route -n get default 2>/dev/null | awk '/interface:/ {print $2}')"
  lan="$([ -n "$iface" ] && ipconfig getifaddr "$iface" 2>/dev/null)"
  if ! started "$app" realtime; then
    realtime_origin_stop
    return 1
  fi
  helper_of "$app" realtime
  browses realtime
  must "$(page_says 'WebRTC media and peer connections connect directly and are not sent through or cached by Syndeo\.' &&
    page_says 'Syndeo is not a VPN\.' && echo yes)" \
    "the start page says WebRTC connects directly, not through Syndeo, and that Syndeo is not a VPN" "$(page_text)"

  rt_websocket loop
  must "$(rt_carried "$RT_SAID" && rt_answered "$RT_SEEN" com.apple.WebKit.Networking && echo yes)" \
    "a WebSocket to this Mac's loopback address, which WebKit opens itself, opens, carries its ping back and closes cleanly" \
    "the page: ${RT_SAID:-nothing}; the origin: $RT_SEEN"
  rt_through_syndeo

  # Public servers: measured, not gated, since what they do is theirs.
  rt_websocket echo
  rt_record "a WebSocket, ws://, to a public echo server (echo.websocket.org)" "the page: ${RT_SAID:-nothing}" "the proxy's count: $RT_BEFORE before, $RT_AFTER after"
  rt_websocket echos
  rt_record "a WebSocket, wss://, to the same public echo server" "the page: ${RT_SAID:-nothing}" "the proxy's count: $RT_BEFORE before, $RT_AFTER after"

  t="$(token)"
  counted "before WebRTC"
  before="$COUNTED"
  from="$(rt_lines)"
  visit "http://127.0.0.1:$P/rtc?t=$t&lan=$lan" "http://127.0.0.1:$P/rtc?t=$t&lan=$lan" "RT-RTC-$t" "the WebRTC page opens"
  wait_for 40 page_says "RT-DONE-$t" || true
  said="$(rt_said "$t" RTC | tr '\n' '|' | sed 's/|$//; s/|/ | /g')"
  seen="$(rt_udp "$from")"
  counted "after WebRTC"
  # What the start page says about WebRTC, kept true: it is there, and it
  # goes around Syndeo — its STUN reaches this Mac's server, and none of it
  # from the proxy, and the proxy's count does not move.
  must "$(rt_rtc_there "$said" && echo yes)" "WebRTC is there: RTCPeerConnection is a function" "${said:-the page said nothing}"
  must "$(rt_rtc_around "$seen" && echo yes)" \
    "WebRTC goes around Syndeo: this Mac's STUN server had Binding requests, none from syndeo-proxy" "the STUN server had: $seen"
  must "$([ -n "$before" ] && [ "$before" = "$COUNTED" ] && echo yes)" "WebRTC goes around Syndeo: the proxy's count did not move" "$before before, $COUNTED after"
  rt_record "WebRTC, from a page on this Mac's loopback; STUN at ${lan:-no LAN address}:$P, 127.0.0.1:$P and stun.l.google.com:19302" \
    "the page: ${said:-nothing}" "this Mac's STUN server: $seen" "the proxy's count: $before before, $COUNTED after"

  stopped realtime
  realtime_origin_stop
  printf '\n%d failed\n' "$fails"
  [ "$fails" = 0 ]
}

# ------------------------------------------------------------- agents
#
# agents, which gates: programs on this Mac driving Syndeo (issue #51),
# through Syndeo's own executable as a client, `Syndeo control` and
# `Syndeo mcp`, with the person's leave given at the prompt, by presses as a
# person gives it. Each check's name starts with what it is about:
#   launch:  opened by Launch Services with a client's arguments, it is the
#            application, with its window, and prints nothing a client would;
#   off:     agents are off until turned on: no socket, and a client says
#            Syndeo cannot be reached;
#   on:      Syndeo > Agent Access… turns them on: the socket, 600 and this
#            user's, in a folder only this user may enter (700); the setting
#            kept;
#   peer:    a connection from another user (root, by sudo) is refused before
#            anything is asked;
#   approval: a program's first request raises the prompt — the name it
#            gives, the program that started it and its signature, what it
#            asks, and not JavaScript — and nothing is answered until the
#            person answers; allowed for the session, it is answered. Another
#            program is asked about on its own; denied, it is refused and opens
#            nothing. JavaScript is asked for with a prompt of its own; denied,
#            it is refused, and refused again at once without a new prompt;
#            allowed, it is granted;
#   agent traffic: the agent's pages, http and https, open in tabs of its
#            own, load, are Through Syndeo, show their own text, and come
#            through Syndeo's proxy (its count rises), https with Syndeo's
#            authority in no trust settings;
#   visible: its tabs say who controls them, with Stop, in a window of their
#            own on screen;
#   placed:  that banner, and its Stop, across the top of the page, over
#            none of it, neither over nor under the sidebar's controls or
#            rows, and covered by nothing; and the route the agent reads what
#            the address field says (agents_placed);
#   act:     on a page this test serves, the agent types into a field, clicks
#            a button, submits a form, scrolls, follows a link and waits for
#            the page, and goes back; a reference from another page is refused;
#   read:    a screenshot is a PNG of its tab; its list of tabs is its own;
#   grants:  JavaScript without the script grant is refused, and runs once
#            granted; a program allowed only to read cannot open a tab;
#   stop:    Agent Access lists what the agent is allowed; Stop disconnects a
#            session at once; its tabs stay open without saying so; what it was
#            allowed is gone, so it is asked about again, and its old tabs are
#            out of its reach;
#   mcp:     `Syndeo mcp` initializes, lists its tools, and its first tool call
#            raises the prompt with the name its client gave; allowed, it opens
#            and reads a page, and exits when its client closes;
#   revoke:  Agent Access > Revoke All takes a session's leave back;
#   direct:  an agent's tab routes as the person's do, sent directly where
#            the session sends hosts directly, and its wait ends on the page
#            loaded again (agents_direct);
#   off:     turned off, the socket is gone and a client cannot reach Syndeo.
# Then a round of an agent's tabs beside the person's (agents_tabs); and,
# the person having favorites and two spaces, nothing of theirs in an agent's
# window, which lists its tabs whatever space the person is in (apart:,
# agents_apart).
# Nothing of any address an agent opened is in a log. The trust settings are
# as they were, no keystore was made, and the setting is removed again.
AGENT_BIN='' AGENT_SOCK='' AGENT_T1='' AGENT_T2='' AGENT_BG=''

# agent_paths APP: the client, which is APP's own executable, and the socket.
agent_paths() {
  AGENT_BIN="$1/Contents/MacOS/Syndeo"
  AGENT_SOCK="$HOME/Library/Application Support/Syndeo/agents/control.sock"
}
driver() { python3 -I "$here/macos-app/agent-driver.py" "$@"; }
# agent OUT REQUEST: one request, as the program ci-agent, by `Syndeo control`;
# its answer in OUT. Returns the client's exit status.
agent() { "$AGENT_BIN" control --name ci-agent "$2" >"$1" 2>"$1.err"; }
# agent_bg OUT REQUEST: the same, in the background, as AGENT_BG.
agent_bg() {
  "$AGENT_BIN" control --name ci-agent "$2" >"$1" 2>"$1.err" &
  AGENT_BG=$!
}
# finished PID: the exit status of the client PID, waited for up to 90 s; 124
# if it had to be stopped.
finished() {
  if ! wait_for 90 gone "$1"; then
    kill "$1" 2>/dev/null
    wait "$1" 2>/dev/null
    return 124
  fi
  wait "$1"
}
# answered OUT PATH: the value at PATH in the answer in OUT.
answered() { driver field "$1" "$2" 2>/dev/null; }
code_of() { answered "$1" error.code; }
# showing TEXT: one of the application's windows shows TEXT.
showing() { "$APPCTL" ax-tree "$PID" | grep -qF "$1"; }
# window_says NEAR TEXT: the window that says NEAR also says TEXT.
window_says() { "$APPCTL" window-text "$PID" "$1" | grep -qF "$2"; }
# press_in NEAR BUTTON: press syndeo.agent-BUTTON in the window that says NEAR.
press_in() { "$APPCTL" press-near "$PID" "$1" "syndeo.agent-$2"; }
access_open() {
  choose Syndeo "Agent Access…"
  wait_for 10 "$APPCTL" value "$PID" syndeo.agent-status || bad "Agent Access" "Syndeo > Agent Access… shows no Agent Access window: $("$APPCTL" titles "$PID" | tr '\n' '|')"
}
# access_close: close Agent Access as File's ⌘W would, and wait until it is
# gone and a browser window has the keys again, so that what is typed next
# goes to it (CI 39901559891: typed the moment it closed, it went nowhere).
access_close() {
  "$APPCTL" activate "$PID" >/dev/null || true
  "$APPCTL" menu-key "$PID" File W >/dev/null || true
  wait_for 10 sh -c '! "$1" titles "$2" | grep -qx "Agent Access"' _ "$APPCTL" "$PID" ||
    bad "Agent Access closes" "it is still open: $("$APPCTL" titles "$PID" | tr '\n' '|')"
  "$APPCTL" activate "$PID" >/dev/null || true
  wait_for 10 "$APPCTL" value "$PID" syndeo.address || true
  sleep 1
  "$APPCTL" titles "$PID" >"$LOGS/agent-access-closed.txt" 2>&1
}
access_says() { "$APPCTL" value "$PID" "$1" | grep -qF "$2"; }
mode_of() { stat -f '%Lp' "$1" 2>/dev/null; }

# The prompt about ci-agent's leave.
ASKING='Allow “ci-agent” to control Syndeo?'
ASKING_SCRIPT='Allow “ci-agent” to run its own JavaScript in its tabs?'

agents_launch() {
  local app="$1" round=agents-launch
  OPEN_ARGS=(--args control '{"cmd":"status"}')
  if started "$app" "$round"; then
    OPEN_ARGS=()
    browses "$round"
    must "$([ ! -s "$LOGS/app-$round.stdout" ] && echo yes)" \
      "launch: opened by Launch Services with a client's arguments, it is the application, and printed nothing a client would" \
      "$(head -c 200 "$LOGS/app-$round.stdout")"
    stopped "$round"
  fi
  OPEN_ARGS=()
}

agents_off() {
  local out="$LOGS/agent-off.json" st
  must "$([ ! -e "$AGENT_SOCK" ] && echo yes)" "off: agents are off until turned on: there is no socket" "$(ls -la "$AGENT_SOCK" 2>&1)"
  agent "$out" '{"cmd":"status"}'
  st=$?
  must "$([ "$st" = 3 ] && [ "$(code_of "$out")" = off ] && echo yes)" "off: and a client says Syndeo cannot be reached" "exit $st: $(head -c 200 "$out")"
}

agents_on() {
  local dir
  access_open
  must "$(access_says syndeo.agent-status 'Off' && echo yes)" "on: Agent Access says agents are off" "$("$APPCTL" value "$PID" syndeo.agent-status)"
  "$APPCTL" press "$PID" syndeo.agent-switch || bad "on: Agent Access's switch is pressed" "no syndeo.agent-switch to press"
  if wait_for 10 test -S "$AGENT_SOCK"; then
    ok "on: turned on in Agent Access, the socket is there"
  else
    bad "on: turned on in Agent Access, the socket is there" "no socket at $AGENT_SOCK; Agent Access says: $("$APPCTL" value "$PID" syndeo.agent-status)"
  fi
  dir="$(dirname "$AGENT_SOCK")"
  must "$([ "$(mode_of "$dir")" = 700 ] && [ "$(mode_of "$AGENT_SOCK")" = 600 ] && [ "$(stat -f %u "$AGENT_SOCK")" = "$(id -u)" ] && echo yes)" \
    "on: the socket is 600 and this user's, in a folder only this user may enter (700)" \
    "folder $(mode_of "$dir"), socket $(mode_of "$AGENT_SOCK"), owner $(stat -f %u "$AGENT_SOCK" 2>&1)"
  must "$(access_says syndeo.agent-status 'On' && echo yes)" "on: and Agent Access says so" "$("$APPCTL" value "$PID" syndeo.agent-status)"
  must "$([ "$(defaults read "$ID" AgentControl 2>/dev/null)" = 1 ] && echo yes)" "on: the setting is kept" "it is $(setting AgentControl)"
  access_close
}

agents_peer() {
  local said
  said="$(sudo -n python3 -I "$here/macos-app/agent-driver.py" raw "$AGENT_SOCK" ci-root 2>&1)"
  printf '%s\n' "$said" >"$LOGS/agent-root.txt"
  must "$(printf '%s' "$said" | grep -qF '"code":"other_user"' && echo yes)" \
    "peer: a connection from another user, root, is refused before anything is asked" "$said"
  if showing 'ci-root'; then
    bad "peer: and the person is asked nothing about it" "a prompt about ci-root is showing"
    press_in 'ci-root' deny || true
  else
    ok "peer: and the person is asked nothing about it"
  fi
}

agents_approval() {
  local out="$LOGS/agent-first.json" st
  agent_bg "$out" '{"cmd":"status"}'
  if wait_for 30 showing "$ASKING"; then
    ok "approval: a program's first request raises Syndeo's prompt, with the name it gave"
  else
    bad "approval: a program's first request raises Syndeo's prompt, with the name it gave" "no such prompt: $("$APPCTL" titles "$PID" | tr '\n' '|')"
  fi
  "$APPCTL" window-text "$PID" "$ASKING" >"$LOGS/agent-prompt.txt" 2>&1
  must "$(grep -q 'Program: /' "$LOGS/agent-prompt.txt" && grep -q 'Signature: ' "$LOGS/agent-prompt.txt" &&
    grep -qF 'read the pages it opens' "$LOGS/agent-prompt.txt" && grep -qF 'open, close and navigate tabs of its own' "$LOGS/agent-prompt.txt" &&
    grep -qF 'click, type and scroll in its tabs' "$LOGS/agent-prompt.txt" && ! grep -qF 'JavaScript' "$LOGS/agent-prompt.txt" && echo yes)" \
    "approval: the prompt says which program asks, its signature, and what it asks for, and not JavaScript" "$(head -c 600 "$LOGS/agent-prompt.txt")"
  must "$(alive "$AGENT_BG" && [ ! -s "$out" ] && echo yes)" "approval: nothing is answered before the person answers" "$(head -c 200 "$out")"
  press_in "$ASKING" allow-session || bad "approval: Allow for This Session is pressed" "no such button in a prompt about ci-agent"
  finished "$AGENT_BG"
  st=$?
  must "$([ "$st" = 0 ] && [ "$(answered "$out" result.granted)" = '["read", "navigate", "act"]' ] && echo yes)" \
    "approval: allowed for the session, the request is answered, with read, navigate and act" "exit $st: $(head -c 300 "$out")"
}

agents_traffic() {
  local out before
  counted "before an agent's page"
  before="$COUNTED"
  out="$LOGS/agent-open.json"
  agent "$out" "{\"cmd\":\"open\",\"url\":\"http://example.com/?agent$FRESH\"}"
  AGENT_T1="$(answered "$out" result.tab)"
  must "$([ -n "$AGENT_T1" ] && [ "$(answered "$out" result.loaded)" = true ] && echo yes)" \
    "agent traffic: an agent opens http://example.com in a tab of its own, and it loads" "$(head -c 300 "$out")"
  must "$([ "$(answered "$out" result.route)" = 'Through Syndeo' ] && echo yes)" "agent traffic: its route is Through Syndeo" "$(answered "$out" result.route)"
  agent "$LOGS/agent-read.json" "{\"cmd\":\"read\",\"tab\":${AGENT_T1:-1}}"
  must "$(answered "$LOGS/agent-read.json" result.text | grep -qF "$EXAMPLE_BODY" && echo yes)" \
    "agent traffic: the agent reads the page's own text" "$(head -c 300 "$LOGS/agent-read.json")"
  counted "after an agent's page"
  risen "$before" "agent traffic: the proxy fetched the agent's page over http"
  before="$COUNTED"
  out="$LOGS/agent-open-https.json"
  agent "$out" "{\"cmd\":\"open\",\"url\":\"https://example.com/?agents$FRESH\"}"
  agent "$LOGS/agent-read-https.json" "{\"cmd\":\"read\",\"tab\":$(answered "$out" result.tab || echo 1)}"
  must "$([ "$(answered "$out" result.loaded)" = true ] && answered "$LOGS/agent-read-https.json" result.text | grep -qF "$EXAMPLE_BODY" && echo yes)" \
    "agent traffic: https://example.com opens for the agent and shows its own text, with Syndeo's authority in no trust settings" \
    "$(head -c 300 "$out")"
  counted "after an agent's https page"
  risen "$before" "agent traffic: the proxy fetched the agent's page over https"
  must "$(showing 'Controlled by “ci-agent”' && window_says 'Controlled by “ci-agent”' 'Stop' && echo yes)" \
    "visible: the agent's tab says who controls it, with Stop" "$("$APPCTL" titles "$PID" | tr '\n' '|')"
  must "$([ "$("$APPCTL" windows "$PID" | wc -l | tr -d ' ')" = 2 ] && echo yes)" \
    "visible: its tabs are in a window of their own, on screen beside the person's" "$("$APPCTL" windows "$PID" | tr '\n' ';')"
}

agents_act() {
  local page out e_who e_say e_link st
  origin || return 1
  page="http://127.0.0.1:$ORIGIN_PORT/agent.html"
  out="$LOGS/agent-act-open.json"
  agent "$out" "{\"cmd\":\"open\",\"url\":\"$page\"}"
  AGENT_T2="$(answered "$out" result.tab)"
  must "$([ "$(answered "$out" result.title)" = 'Agent test' ] && echo yes)" "act: a page of this Mac's own opens for the agent" "$(head -c 300 "$out")"
  agent "$LOGS/agent-snapshot.json" "{\"cmd\":\"snapshot\",\"tab\":${AGENT_T2:-1}}"
  e_who="$(driver ref "$LOGS/agent-snapshot.json" textbox Name)"
  e_say="$(driver ref "$LOGS/agent-snapshot.json" button 'Say it')"
  e_link="$(driver ref "$LOGS/agent-snapshot.json" link 'Second page')"
  must "$([ -n "$e_who" ] && [ -n "$e_say" ] && [ -n "$e_link" ] && echo yes)" \
    "act: its snapshot lists the page's field, button and link, each with a reference" "$(head -c 500 "$LOGS/agent-snapshot.json")"
  agent "$LOGS/agent-type.json" "{\"cmd\":\"type\",\"tab\":${AGENT_T2:-1},\"ref\":\"${e_who:-e0}\",\"text\":\"syndeo agent\"}"
  agent "$LOGS/agent-click.json" "{\"cmd\":\"click\",\"tab\":${AGENT_T2:-1},\"ref\":\"${e_say:-e0}\"}"
  agent "$LOGS/agent-act-read.json" "{\"cmd\":\"read\",\"tab\":${AGENT_T2:-1}}"
  must "$(answered "$LOGS/agent-act-read.json" result.text | grep -qF 'CLICKED syndeo agent' && echo yes)" \
    "act: the agent typed into a field and clicked a button, and the page saw both" \
    "type: $(head -c 160 "$LOGS/agent-type.json"); click: $(head -c 160 "$LOGS/agent-click.json"); page: $(answered "$LOGS/agent-act-read.json" result.text | head -c 160)"
  agent "$LOGS/agent-submit.json" "{\"cmd\":\"type\",\"tab\":${AGENT_T2:-1},\"ref\":\"${e_who:-e0}\",\"text\":\"second try\",\"submit\":true}"
  agent "$LOGS/agent-act-read.json" "{\"cmd\":\"read\",\"tab\":${AGENT_T2:-1}}"
  must "$(answered "$LOGS/agent-act-read.json" result.text | grep -qF 'SUBMITTED second try' && echo yes)" \
    "act: typing with submit submits the field's form" "$(head -c 200 "$LOGS/agent-submit.json")"
  agent "$LOGS/agent-scroll.json" "{\"cmd\":\"scroll\",\"tab\":${AGENT_T2:-1},\"dy\":600}"
  must "$([ "$(answered "$LOGS/agent-scroll.json" result.y)" -gt 0 ] 2>/dev/null && echo yes)" \
    "act: the agent scrolls the page" "$(head -c 200 "$LOGS/agent-scroll.json")"
  agent "$LOGS/agent-follow.json" "{\"cmd\":\"click\",\"tab\":${AGENT_T2:-1},\"ref\":\"${e_link:-e0}\"}"
  sleep 1
  agent "$LOGS/agent-wait.json" "{\"cmd\":\"wait\",\"tab\":${AGENT_T2:-1},\"timeout_ms\":15000}"
  agent "$LOGS/agent-second.json" "{\"cmd\":\"read\",\"tab\":${AGENT_T2:-1}}"
  must "$([ "$(answered "$LOGS/agent-wait.json" result.loaded)" = true ] &&
    answered "$LOGS/agent-second.json" result.text | grep -qF 'SYNDEO-SECOND-PAGE' && echo yes)" \
    "act: a link the agent clicks is followed, and it waits for the page" "wait: $(head -c 200 "$LOGS/agent-wait.json"); read: $(head -c 200 "$LOGS/agent-second.json")"
  out="$LOGS/agent-stale.json"
  agent "$out" "{\"cmd\":\"click\",\"tab\":${AGENT_T2:-1},\"ref\":\"${e_say:-e0}\"}"
  st=$?
  must "$([ "$st" = 1 ] && [ "$(code_of "$out")" = page_error ] && answered "$out" error.message | grep -qF 'take a new snapshot' && echo yes)" \
    "act: a reference from the page before is refused, not guessed at" "exit $st: $(head -c 200 "$out")"
  out="$LOGS/agent-back.json"
  agent "$out" "{\"cmd\":\"back\",\"tab\":${AGENT_T2:-1}}"
  must "$([ "$(answered "$out" result.loaded)" = true ] && [ "$(answered "$out" result.url)" = "$page" ] && echo yes)" \
    "act: Back goes back, and waits for the page" "$(head -c 200 "$out")"
}

agents_read() {
  local shot
  agent "$LOGS/agent-shot.json" "{\"cmd\":\"screenshot\",\"tab\":${AGENT_T2:-1}}"
  if shot="$(driver png "$LOGS/agent-shot.json" 2>&1)"; then
    ok "read: a screenshot is a PNG of the agent's tab: $shot"
  else
    bad "read: a screenshot is a PNG of the agent's tab" "$shot; $(head -c 200 "$LOGS/agent-shot.json")"
  fi
  agent "$LOGS/agent-tabs.json" '{"cmd":"tabs"}'
  must "$(answered "$LOGS/agent-tabs.json" result.tabs | grep -qF '"url": "http://example.com/?agent' &&
    answered "$LOGS/agent-tabs.json" result.tabs | grep -qF 'agent.html' &&
    ! answered "$LOGS/agent-tabs.json" result.tabs | grep -qF 'syndeo.local' && echo yes)" \
    "read: the agent's list of tabs is of its own tabs, none of the person's" "$(head -c 400 "$LOGS/agent-tabs.json")"
}

agents_grants() {
  local out st bg tab="${AGENT_T2:-${AGENT_T1:-1}}"
  out="$LOGS/agent-eval-refused.json"
  agent "$out" "{\"cmd\":\"eval\",\"tab\":$tab,\"script\":\"return 1 + 1\"}"
  st=$?
  must "$([ "$st" = 1 ] && [ "$(code_of "$out")" = not_granted ] && echo yes)" \
    "grants: without the script grant, the agent's JavaScript is refused" "exit $st: $(head -c 200 "$out")"
  out="$LOGS/agent-reader.json"
  driver as-agent "$AGENT_BIN" control --name ci-reader --scopes read '{"cmd":"open","url":"http://example.com/?reader"}' >"$out" 2>"$out.err" &
  bg=$!
  if wait_for 30 showing 'Allow “ci-reader” to control Syndeo?'; then
    ok "grants: a program that asks only to read is asked about"
  else
    bad "grants: a program that asks only to read is asked about" "no such prompt"
  fi
  must "$(window_says 'ci-reader' 'read the pages it opens' && ! window_says 'ci-reader' 'open, close and navigate' && echo yes)" \
    "grants: and its prompt lists reading, and nothing else" "$("$APPCTL" window-text "$PID" 'ci-reader' | head -c 400)"
  press_in 'ci-reader' allow-once || bad "grants: Allow Once is pressed for ci-reader" "no such button"
  finished "$bg"
  st=$?
  must "$([ "$st" = 1 ] && [ "$(code_of "$out")" = not_granted ] && echo yes)" \
    "grants: allowed only to read, it cannot open a tab" "exit $st: $(head -c 200 "$out")"
}

agents_script() {
  local out st tab="${AGENT_T2:-${AGENT_T1:-1}}"
  out="$LOGS/agent-script-deny.json"
  agent_bg "$out" '{"cmd":"request","scope":"script"}'
  if wait_for 30 showing "$ASKING_SCRIPT"; then
    ok "approval: asking for JavaScript raises a prompt of its own"
  else
    bad "approval: asking for JavaScript raises a prompt of its own" "no such prompt"
  fi
  must "$(window_says "$ASKING_SCRIPT" "including what you are signed in to there" && echo yes)" \
    "approval: which says what JavaScript can do there" "$("$APPCTL" window-text "$PID" "$ASKING_SCRIPT" | head -c 400)"
  press_in "$ASKING_SCRIPT" deny || bad "approval: Deny is pressed" "no such button"
  finished "$AGENT_BG"
  st=$?
  must "$([ "$st" = 1 ] && [ "$(code_of "$out")" = denied ] && echo yes)" "approval: denied, JavaScript is refused" "exit $st: $(head -c 200 "$out")"
  out="$LOGS/agent-eval-denied.json"
  agent "$out" "{\"cmd\":\"eval\",\"tab\":$tab,\"script\":\"return 1 + 1\"}"
  must "$([ "$(code_of "$out")" = not_granted ] && echo yes)" \
    "grants: after the person denied it, the agent's JavaScript is still refused" "$(head -c 200 "$out")"
  out="$LOGS/agent-script-again.json"
  agent "$out" '{"cmd":"request","scope":"script"}'
  st=$?
  must "$([ "$st" = 1 ] && [ "$(code_of "$out")" = denied ] && ! showing "$ASKING_SCRIPT" && echo yes)" \
    "approval: asked again at once, it is refused without a new prompt" "exit $st: $(head -c 200 "$out")"
  sleep 11
  out="$LOGS/agent-script-allow.json"
  agent_bg "$out" '{"cmd":"request","scope":"script"}'
  wait_for 30 showing "$ASKING_SCRIPT" || bad "approval: asked again later, it is asked about" "no prompt"
  press_in "$ASKING_SCRIPT" allow-session || bad "approval: Allow for This Session is pressed for JavaScript" "no such button"
  finished "$AGENT_BG"
  st=$?
  must "$([ "$st" = 0 ] && [ "$(answered "$out" result.granted)" = '["read", "navigate", "act", "script"]' ] && echo yes)" \
    "approval: asked again later and allowed, JavaScript is granted" "exit $st: $(head -c 200 "$out")"
  out="$LOGS/agent-eval.json"
  agent "$out" "{\"cmd\":\"eval\",\"tab\":$tab,\"script\":\"return [document.readyState === 'complete', 1 + 1]\"}"
  must "$([ "$(answered "$out" result.value)" = '[true, 2]' ] && echo yes)" \
    "grants: with the script grant, the agent's JavaScript runs in its page and returns its value" "$(head -c 200 "$out")"
}

agents_deny() {
  local log="$1" out="$LOGS/agent-stranger.json" opened bg st
  opened="$(grep -c 'a window opened' "$log")"
  driver as-agent "$AGENT_BIN" control --name ci-stranger '{"cmd":"open","url":"http://example.com/?stranger"}' >"$out" 2>"$out.err" &
  bg=$!
  if wait_for 30 showing 'Allow “ci-stranger” to control Syndeo?'; then
    ok "approval: another program is asked about on its own"
  else
    bad "approval: another program is asked about on its own" "no such prompt"
  fi
  press_in 'ci-stranger' deny || bad "approval: Deny is pressed for ci-stranger" "no such button"
  finished "$bg"
  st=$?
  must "$([ "$st" = 1 ] && [ "$(code_of "$out")" = denied ] && echo yes)" "approval: denied, it is refused" "exit $st: $(head -c 200 "$out")"
  must "$([ "$(grep -c 'a window opened' "$log")" = "$opened" ] && echo yes)" "approval: and a program denied opened nothing" \
    "$(grep 'a window' "$log" | tail -n 2 | tr '\n' ' ')"
}

agents_stop() {
  local session="$LOGS/agent-session" st on_screen out
  access_open
  must "$(access_says syndeo.agent-grants '“ci-agent” — read, navigate, act, script for this session' && echo yes)" \
    "stop: Agent Access lists what ci-agent is allowed, for the session" "$("$APPCTL" value "$PID" syndeo.agent-grants)"
  access_close
  # A write to the session's stdin after it has gone fails, and kills nothing.
  trap '' PIPE
  rm -f "$session.in"
  mkfifo "$session.in"
  "$AGENT_BIN" control --name ci-agent <"$session.in" >"$session.out" 2>"$session.err" &
  AGENT_BG=$!
  exec 7>"$session.in"
  wait_for 30 sh -c '[ "$(grep -c . "$1")" -ge 1 ]' _ "$session.out"
  printf '%s\n' '{"cmd":"status"}' >&7
  wait_for 30 sh -c '[ "$(grep -c . "$1")" -ge 2 ]' _ "$session.out"
  must "$([ "$(driver field "$session.out" ok 2>/dev/null)" = true ] && echo yes)" "stop: a session of the agent's runs, already allowed" "$(head -c 300 "$session.out")"
  on_screen="$("$APPCTL" windows "$PID" | wc -l | tr -d ' ')"
  press_in 'Controlled by “ci-agent”' stop || bad "stop: Stop is pressed in the agent's tab" "no Stop in a window saying it is controlled by ci-agent"
  sleep 2
  alive "$AGENT_BG" && printf '%s\n' '{"cmd":"tabs"}' >&7
  exec 7>&-
  trap - PIPE
  finished "$AGENT_BG"
  st=$?
  must "$([ "$st" = 3 ] && [ "$(driver field "$session.out" error.code 2>/dev/null)" = closed ] && echo yes)" \
    "stop: Stop disconnects the agent at once" "exit $st: $(tail -n 1 "$session.out" | head -c 200)"
  must "$(showing 'Controlled by “ci-agent”' && echo no || echo yes)" "stop: its tabs no longer say an agent controls them"
  must "$([ "$("$APPCTL" windows "$PID" | wc -l | tr -d ' ')" = "$on_screen" ] && echo yes)" "stop: and they stay open, the person's now" \
    "$on_screen windows before, $("$APPCTL" windows "$PID" | wc -l | tr -d ' ') after"
  out="$LOGS/agent-after-stop.json"
  agent_bg "$out" '{"cmd":"tabs"}'
  if wait_for 30 showing "$ASKING"; then
    ok "stop: what it was allowed is gone: it is asked about again"
  else
    bad "stop: what it was allowed is gone: it is asked about again" "no prompt; it answered: $(head -c 200 "$out")"
  fi
  press_in "$ASKING" allow-once || true
  finished "$AGENT_BG"
  st=$?
  must "$([ "$st" = 0 ] && [ "$(answered "$out" result.tabs)" = '[]' ] && echo yes)" "stop: and its old tabs are out of its reach" "exit $st: $(head -c 300 "$out")"
}

agents_mcp() {
  local bg out="$LOGS/mcp.json"
  driver mcp "$AGENT_BIN" "http://example.com/?mcp$FRESH" "$out" &
  bg=$!
  if wait_for 30 showing 'Allow “ci-mcp 1.0” to control Syndeo?'; then
    ok "mcp: an MCP client's first tool call raises the prompt, with the name its client gave"
  else
    bad "mcp: an MCP client's first tool call raises the prompt, with the name its client gave" "no such prompt"
  fi
  press_in 'ci-mcp' allow-once || bad "mcp: Allow Once is pressed" "no such button"
  finished "$bg" || true
  must "$(python3 -I - "$out" "$EXAMPLE_BODY" <<'EOF' && echo yes
import json, sys
r = json.load(open(sys.argv[1]))
assert r.get("exit") == 0, r
assert r["initialize"]["result"]["serverInfo"]["name"] == "syndeo", r
assert {"syndeo_open", "syndeo_read", "syndeo_click", "syndeo_eval"} <= set(r["tools"]), r
assert not r["open"]["result"]["isError"], r
assert json.loads(r["open"]["result"]["content"][0]["text"])["title"] == "Example Domain", r
assert sys.argv[2] in r["read"]["text"], r
EOF
)" "mcp: it initializes, lists its tools, opens and reads a page, and exits when its client closes" "$(head -c 400 "$out" 2>&1)"
}

agents_revoke() {
  local out="$LOGS/agent-revoke.json" st
  agent_bg "$out" '{"cmd":"status"}'
  wait_for 30 showing "$ASKING" || bad "revoke: a program is asked about" "no prompt"
  press_in "$ASKING" allow-session || bad "revoke: Allow for This Session is pressed" "no such button"
  finished "$AGENT_BG"
  access_open
  must "$(access_says syndeo.agent-grants '“ci-agent” — read, navigate, act for this session' && echo yes)" \
    "revoke: Agent Access lists the session's leave" "$("$APPCTL" value "$PID" syndeo.agent-grants)"
  "$APPCTL" press "$PID" syndeo.agent-revoke-all || bad "revoke: Revoke All is pressed" "no such button"
  if wait_for 10 access_says syndeo.agent-grants 'No agent is allowed anything.'; then
    ok "revoke: Revoke All takes it back"
  else
    bad "revoke: Revoke All takes it back" "$("$APPCTL" value "$PID" syndeo.agent-grants)"
  fi
  access_close
  agent_bg "$out" '{"cmd":"status"}'
  if wait_for 30 showing "$ASKING"; then ok "revoke: and the agent is asked about again"; else bad "revoke: and the agent is asked about again" "it answered: $(head -c 200 "$out")"; fi
  press_in "$ASKING" deny || true
  finished "$AGENT_BG"
  st=$?
  must "$([ "$st" = 1 ] && echo yes)" "revoke: and, denied, it is refused" "exit $st"
}

agents_off_again() {
  local out="$LOGS/agent-off-again.json" st
  access_open
  "$APPCTL" press "$PID" syndeo.agent-switch || bad "off: Agent Access's switch is pressed" "no syndeo.agent-switch to press"
  if wait_for 10 sh -c '! test -e "$1"' _ "$AGENT_SOCK"; then ok "off: turned off in Agent Access, the socket is gone"; else bad "off: turned off in Agent Access, the socket is gone" "$(ls -la "$AGENT_SOCK" 2>&1)"; fi
  must "$(access_says syndeo.agent-status 'Off' && [ "$(defaults read "$ID" AgentControl 2>/dev/null)" = 0 ] && echo yes)" \
    "off: Agent Access says so, and the setting is kept off" "$("$APPCTL" value "$PID" syndeo.agent-status); setting $(setting AgentControl)"
  access_close
  agent "$out" '{"cmd":"status"}'
  st=$?
  must "$([ "$st" = 3 ] && [ "$(code_of "$out")" = off ] && echo yes)" "off: and a client cannot reach Syndeo" "exit $st: $(head -c 200 "$out")"
}

# agents_placed: in the agent's window, chosen, so in front, with two tabs of
# its own, read from that window alone.
#   placed:  the banner saying who controls its tabs, and its Stop, are
#            across the top of the page, over none of it, neither over nor
#            under the traffic lights or any of the sidebar's controls or its
#            tabs' rows, and covered by nothing, as Accessibility has them
#            (placed banner);
#   placed:  the route the agent reads for its tab is what the address field
#            says: its words, which for Through Syndeo are in its help tag
#            alone, beside the symbol.
agents_placed() {
  local frames verdict out
  out="$LOGS/agent-placed.json"
  agent "$out" "{\"cmd\":\"select\",\"tab\":${AGENT_T1:-1}}"
  "$APPCTL" activate "$PID" >/dev/null || true
  sleep 1
  frames="$("$APPCTL" frames "$PID" 'Controlled by “ci-agent”' 2>&1)"
  printf '%s\n' "$frames" >"$LOGS/agent-frames.txt"
  verdict="$(printf '%s\n' "$frames" | placed banner)"
  must "$(printf '%s' "$verdict" | grep -q '^placed, with [2-9]' && echo yes)" \
    "placed: the banner saying who controls an agent's tab, and its Stop, are across the top of the page, over none of it, neither over nor under the sidebar's controls or its two tabs' rows, and covered by nothing" \
    "$verdict; $(tr '\n' ';' <"$LOGS/agent-frames.txt")"
  agent "$out" "{\"cmd\":\"read\",\"tab\":${AGENT_T1:-1}}"
  must "$([ "$(answered "$out" result.route)" = "$(bar)" ] &&
    "$APPCTL" describe "$PID" syndeo.route | cut -f2 | grep -qF "$(answered "$out" result.route). " && echo yes)" \
    "placed: the route the agent reads is what the address field says, in its words and its help tag" \
    "the agent read '$(answered "$out" result.route)'; the field says '$(bar)', with help '$("$APPCTL" describe "$PID" syndeo.route | cut -f2 | head -c 60)'"
}

# agents_direct LOG: an agent's tab routes as the person's do (#58). On
# macOS 15 and earlier, https://github.com, on macOS's HSTS preload list, is
# refused through the proxy, sent directly for the session and its page
# loaded again, once; on macOS 26, it comes through Syndeo.
#   direct:  the agent's open waits for the page loaded again and shows its
#            own page; the route the agent reads is the one its bar says,
#            and the bar is the person's would be; its tab still says who
#            controls it; on macOS 15, the log says a host was sent directly.
agents_direct() {
  local log="$1" major out tab want
  major="$(sw_vers -productVersion | cut -d. -f1)"
  if [ "$major" -le 15 ]; then want="$DIRECT_LABEL"; else want="$SYNDEO_LABEL"; fi
  out="$LOGS/agent-direct.json"
  agent "$out" '{"cmd":"open","url":"https://github.com/","timeout_ms":60000}'
  tab="$(answered "$out" result.tab)"
  agent "$LOGS/agent-direct-read.json" "{\"cmd\":\"read\",\"tab\":${tab:-1}}"
  must "$([ "$(answered "$out" result.loaded)" = true ] && answered "$out" result.url | grep -q '^https://github\.com/' &&
    answered "$LOGS/agent-direct-read.json" result.text | grep -qF 'Sign in' && echo yes)" \
    "direct: on macOS $major, an agent's https://github.com opens and shows its own page, its wait past any load again" \
    "open: $(head -c 200 "$out"); read: $(answered "$LOGS/agent-direct-read.json" result.text | head -c 120)"
  must "$([ "$(answered "$out" result.route)" = "$want" ] && [ "$(answered "$LOGS/agent-direct-read.json" result.route)" = "$want" ] && echo yes)" \
    "direct: and the route the agent reads is $want" "open: $(answered "$out" result.route); read: $(answered "$LOGS/agent-direct-read.json" result.route)"
  agent "$LOGS/agent-direct-select.json" "{\"cmd\":\"select\",\"tab\":${tab:-1}}"
  "$APPCTL" activate "$PID" >/dev/null || true
  must "$(wait_for 5 bar_is "$want" && echo yes)" "direct: which is what its window's bar says, as the person's would" "the bar says \"$(bar)\""
  must "$(showing 'Controlled by “ci-agent”' && echo yes)" "direct: and its tab still says who controls it"
  if [ "$major" -le 15 ]; then
    must "$(grep -q 'sent a host directly' "$log" && echo yes)" "direct: and the log says it sent a host directly"
  fi
}

# agents_tabs APP ROUND: an agent's tabs beside the person's, with the tabs
# Syndeo has, in an application already running as ROUND. The person opens a
# page; the agent, allowed for the session, opens two tabs and closes one.
#   tabs:    the agent's list of tabs holds none of the person's; ⌘9 and ⌘1
#            in the person's window choose among the person's tabs, never
#            the agent's; with an agent's window open, Show All Tabs is still
#            AppKit's overview of the window in front; in the agent's window,
#            ⌘1 chooses among the agent's tabs;
#   closed:  History > Recently Closed offers no tab an agent closed, and
#            Reopen Last Closed Tab is not offered for it;
#   session: quit with macOS keeping windows, the session kept holds the
#            person's tab and none of the agent's, and opened again, the
#            person's tab is back and none of the agent's is.
# It leaves the application opened again, as ROUND-again, running.
agents_tabs() {
  local app="$1" round="$2" log="$LOGS/app-$2.stderr" person kept out tab st
  local session="$HOME/Library/Application Support/Syndeo/session.txt"
  defaults write "$ID" NSQuitAlwaysKeepsWindows -bool true
  person="http://example.com/?person$FRESH"
  kept="http://example.com/?kept$FRESH"
  agents_on
  arrive "" 'Welcome to Syndeo' "tabs: the person's window is in front again, at the start page"
  visit "$person" "$person" "$EXAMPLE_BODY" "tabs: the person's own page opens in their window"
  out="$LOGS/agent-tabs-first.json"
  agent_bg "$out" '{"cmd":"status"}'
  wait_for 30 showing "$ASKING" || bad "tabs: the agent is asked about" "no prompt"
  press_in "$ASKING" allow-session || bad "tabs: Allow for This Session is pressed" "no such button"
  finished "$AGENT_BG" || bad "tabs: the agent is allowed for the session" "$(head -c 200 "$out")"
  agent "$LOGS/agent-tabs-open.json" "{\"cmd\":\"open\",\"url\":\"$kept\"}"
  origin || return 1
  agent "$LOGS/agent-tabs-open2.json" "{\"cmd\":\"open\",\"url\":\"http://127.0.0.1:$ORIGIN_PORT/agent.html\"}"
  tab="$(answered "$LOGS/agent-tabs-open2.json" result.tab)"
  agent "$LOGS/agent-tabs-list.json" '{"cmd":"tabs"}'
  must "$(answered "$LOGS/agent-tabs-list.json" result.tabs | grep -qF "?kept$FRESH" &&
    ! answered "$LOGS/agent-tabs-list.json" result.tabs | grep -qF "?person$FRESH" && echo yes)" \
    "tabs: the agent's list of tabs holds its own and none of the person's" "$(head -c 400 "$LOGS/agent-tabs-list.json")"

  # The person's window is in front, with its keys: the agent's opened
  # beside it without taking them.
  "$APPCTL" activate "$PID" >/dev/null || true
  press_keys 9 cmd
  sleep 1
  must "$([ "$(address)" = "$person" ] && echo yes)" "tabs: ⌘9 in the person's window chooses among the person's tabs, never an agent's" "the window in front says '$(address)'"
  press_keys 1 cmd
  sleep 1
  must "$([ "$(address)" = "$person" ] && echo yes)" "tabs: and so does ⌘1" "the window in front says '$(address)'"
  overview_shows 1 overview_by_keys 'was=false shown=true' "tabs: with an agent's window open, Show All Tabs (⇧⌘\\) shows the overview of the window in front"
  press_keys escape none
  sleep 2
  must "$([ "$(address)" = "$person" ] && echo yes)" "tabs: and after it, the person's window is still in front, at their page" "the window in front says '$(address)'"

  # The agent's tab it closes is offered to no one again.
  out="$LOGS/agent-tabs-close.json"
  agent "$out" "{\"cmd\":\"close\",\"tab\":${tab:-1}}"
  must "$([ "$(answered "$out" result.closed)" = true ] && echo yes)" "tabs: the agent closes one of its tabs" "$(head -c 200 "$out")"
  sleep 1
  must "$("$APPCTL" submenu-items "$PID" History "Recently Closed" | grep -qF 'Agent test' && echo no || echo yes)" \
    "closed: History > Recently Closed offers no tab an agent closed" "$("$APPCTL" submenu-items "$PID" History "Recently Closed" | tr '\n' '|')"
  must "$([ "$("$APPCTL" menu-enabled "$PID" History "Reopen Last Closed Tab")" = disabled ] && echo yes)" \
    "closed: and Reopen Last Closed Tab is not offered for it" "it is $("$APPCTL" menu-enabled "$PID" History "Reopen Last Closed Tab")"

  # In the agent's window, its own tabs.
  agent "$LOGS/agent-tabs-select.json" '{"cmd":"tabs"}'
  tab="$(answered "$LOGS/agent-tabs-select.json" result.tabs.0.tab)"
  agent "$LOGS/agent-tabs-select.json" "{\"cmd\":\"select\",\"tab\":${tab:-1}}"
  "$APPCTL" activate "$PID" >/dev/null || true
  press_keys 1 cmd
  sleep 1
  must "$([ "$(address)" = "$kept" ] && echo yes)" "tabs: in the agent's window, ⌘1 chooses among the agent's tabs" "the window in front says '$(address)'"

  # Quit while the agent still holds its tab, with macOS keeping windows.
  stopped "$round"
  # FRESH is this opening's, and the next has its own: the addresses, kept.
  must "$(grep -qF "$person" "$session" && ! grep -qF "$kept" "$session" && ! grep -qF 'agent.html' "$session" && echo yes)" \
    "session: the session kept at quit holds the person's tab and none of the agent's" "$(head -c 400 "$session" 2>&1 | tr '\n' '|')"
  if started "$app" "$round-again"; then
    helper_of "$app" "$round-again"
    if wait_for 20 sh -c '"$1" ax-tree "$2" | grep -qF "$3"' _ "$APPCTL" "$PID" "$person"; then
      ok "session: opened again, the person's tab is back"
    else
      bad "session: opened again, the person's tab is back" "$("$APPCTL" titles "$PID" | tr '\n' '|')"
    fi
    must "$("$APPCTL" ax-tree "$PID" | grep -qF "$kept" && echo no || echo yes)" "session: and none of the agent's is" \
      "$("$APPCTL" ax-tree "$PID" | grep -F "$kept" | head -n 2 | tr '\n' ' ')"
  fi
  defaults delete "$ID" NSQuitAlwaysKeepsWindows >/dev/null 2>&1 || true
  rm -f "$session"
}

# The person's favorites and spaces, as the app keeps them in its defaults,
# written before it opens (apart_defaults) and taken away again once it has
# quit (apart_forget): two spaces, the first current, with a folder in it,
# and a favorite in each.
APART_SPACES='{"spaces":[{"id":1,"name":"Apart home","hue":0,"icon":""},{"id":2,"name":"Apart work","hue":1,"icon":""}],"folders":[{"id":3,"name":"Apart folder","space":1,"collapsed":false}],"current":1,"next_id":4}'
apart_defaults() {
  defaults write "$ID" SyndeoSpaces -string "$APART_SPACES"
  defaults write "$ID" SyndeoFavorites.1 -string '[{"address":"https://example.org/","title":"Apart favorite"}]'
  defaults write "$ID" SyndeoFavorites.2 -string '[{"address":"https://example.net/","title":"Apart favorite two"}]'
}
apart_forget() {
  local key
  for key in SyndeoSpaces SyndeoFavorites.1 SyndeoFavorites.2; do
    defaults delete "$ID" "$key" >/dev/null 2>&1 || true
  done
}

# apart_front TAB: the agent chooses its tab TAB, and the app is brought to
# the front: whether the window in front is then the agent's, saying who
# controls it, within 10 s.
apart_front() {
  agent "$LOGS/agent-apart-select.json" "{\"cmd\":\"select\",\"tab\":${1:-1}}"
  "$APPCTL" activate "$PID" >/dev/null || true
  wait_for 10 sh -c '"$1" front-tree "$2" | grep -qF "$3"' _ "$APPCTL" "$PID" 'Controlled by “ci-agent”'
}

# apart_listed: within 10 s, the window in front lists the agent's two tabs
# in its sidebar's rows, by their titles, and no other.
apart_listed() {
  wait_for 10 sh -c '[ "$("$1" tabs "$2" | cut -c 3- | LC_ALL=C sort | tr "\n" "|")" = "Agent test|Second|" ]' _ "$APPCTL" "$PID"
}

# agents_apart ROUND: nothing of the person's in an agent's window, and its
# tabs listed whatever space the person is in (#70's review), in an
# application already running as ROUND, opened after apart_defaults, with
# agents on. The person opens a page; the agent, allowed for the session,
# opens two tabs of its own.
#   apart: the person's own window shows their favorites, as tiles, and their
#          spaces: the switcher, the folder and the space's name. The agent's
#          window, in front and listing its two tabs, shows no favorite
#          tile, and none of the person's spaces: no switcher, folder or
#          space's name; its tab's own menu offers no Add to Favorites and
#          none of the person's folders. The person switches to their second
#          space, from the Spaces menu, as the app's log and the layout it
#          keeps say; the agent's window still lists both its tabs. New Tab
#          in it shows the command bar, which suggests the person's tabs and
#          favorites, over a window of the person's, brought to the front,
#          not over the agent's.
# The tab's menu comes before the switch, while the agent's window has rows
# to open it from, whatever a mutant does to them after. The switch is read
# from the app's log and kept layout: in CI 43092994068 and 43101278032 the
# person's window in front after it, the new tab of the second space, never
# showed that space's name. Measured, not gated: how many rows that window
# lists then, and what it says of the spaces; and whether, after the menu
# and the bar, a sidebar still changes when the agent's other tab is
# brought to the front.
agents_apart() {
  local round="$1" log="$LOGS/app-$1.stderr" person first second items switched rows
  if ! alive "${PID:-0}"; then
    bad "apart: the application runs ($round)" "it does not"
    return 1
  fi
  origin || return 1
  person="http://example.com/?apart$FRESH"
  visit "$person" "$person" "$EXAMPLE_BODY" "apart: the person's own page opens in their window"
  if wait_for 10 "$APPCTL" ids "$PID" syndeo.favorite && "$APPCTL" ids "$PID" syndeo.space >/dev/null &&
    "$APPCTL" ids "$PID" syndeo.folder >/dev/null && front | grep -qF 'Apart home'; then
    ok "apart: the person's own window shows their favorites, as tiles, and their spaces: the switcher, the folder and the space's name"
  else
    bad "apart: the person's own window shows their favorites, as tiles, and their spaces: the switcher, the folder and the space's name" \
      "$("$APPCTL" id-tree "$PID" | tr '\t\n' ' |' | head -c 600)"
  fi

  agent_bg "$LOGS/agent-apart-first.json" '{"cmd":"status"}'
  wait_for 30 showing "$ASKING" || bad "apart: the agent is asked about" "no prompt"
  press_in "$ASKING" allow-session || bad "apart: Allow for This Session is pressed" "no such button"
  finished "$AGENT_BG" || bad "apart: the agent is allowed for the session" "$(head -c 200 "$LOGS/agent-apart-first.json")"
  agent "$LOGS/agent-apart-open.json" "{\"cmd\":\"open\",\"url\":\"http://127.0.0.1:$ORIGIN_PORT/agent.html\"}"
  agent "$LOGS/agent-apart-open2.json" "{\"cmd\":\"open\",\"url\":\"http://127.0.0.1:$ORIGIN_PORT/second.html\"}"
  first="$(answered "$LOGS/agent-apart-open.json" result.tab)"
  second="$(answered "$LOGS/agent-apart-open2.json" result.tab)"
  must "$([ "$(answered "$LOGS/agent-apart-open.json" result.loaded)" = true ] &&
    [ "$(answered "$LOGS/agent-apart-open2.json" result.loaded)" = true ] && echo yes)" \
    "apart: the agent opens two tabs of its own" \
    "$(head -c 200 "$LOGS/agent-apart-open.json"); $(head -c 200 "$LOGS/agent-apart-open2.json")"

  # Its window in front, its sidebar shown: what would be there is.
  if apart_front "$first" && apart_listed; then
    ok "apart: the agent's window, chosen, is in front, listing its two tabs"
  else
    bad "apart: the agent's window, chosen, is in front, listing its two tabs" "tabs: $(tab_list); titles: $("$APPCTL" titles "$PID" | tr '\n' '|')"
  fi
  sleep 1
  "$APPCTL" id-tree "$PID" >"$LOGS/agent-apart-ids.txt" 2>&1
  "$APPCTL" count-ids "$PID" syndeo.favorite >"$LOGS/agent-apart-favorites.txt" 2>&1
  "$APPCTL" front-tree "$PID" >"$LOGS/agent-apart-tree.txt" 2>&1
  must "$("$APPCTL" ids "$PID" syndeo.favorite >/dev/null 2>&1 && echo no || echo yes)" \
    "apart: an agent's window shows no favorite tiles, though the person has favorites" \
    "$("$APPCTL" ids "$PID" syndeo.favorite | tr '\t\n' ' |')"
  must "$(! "$APPCTL" ids "$PID" syndeo.space >/dev/null 2>&1 && ! "$APPCTL" ids "$PID" syndeo.folder >/dev/null 2>&1 &&
    ! grep -qE 'Apart (home|work|folder)' "$LOGS/agent-apart-tree.txt" && echo yes)" \
    "apart: an agent's window shows none of the person's spaces: no switcher, folder or space's name" \
    "$(grep -E 'syndeo\.(space|folder)' "$LOGS/agent-apart-ids.txt" | tr '\t\n' ' |'); $(grep -E 'Apart (home|work|folder)' "$LOGS/agent-apart-tree.txt" | head -n 3 | tr '\t\n' ' |')"

  items="$("$APPCTL" tab-menu "$PID" 1 | tr '\n' '|')"
  printf '%s\n' "$items" >"$LOGS/agent-apart-tab-menu.txt"
  must "$(printf '%s' "|$items" | grep -qF '|Close Tab|' && ! printf '%s' "|$items" | grep -qE 'Favorites|Folder' && echo yes)" \
    "apart: an agent's tab's own menu offers no Add to Favorites, and none of the person's folders" "$items"

  # The person switches spaces: the app says so, and keeps the second
  # current. The agent's window lists its tabs still.
  switched="$(grep -cF 'a space switched to' "$log")"
  choose Spaces "Next Space"
  if logged "$log" 'a space switched to' $((switched + 1)) &&
    wait_for 10 sh -c 'defaults read "$1" SyndeoSpaces 2>/dev/null | grep -qF "\"current\":2"' _ "$ID"; then
    ok "apart: the person switches to their second space, from the Spaces menu"
  else
    bad "apart: the person switches to their second space, from the Spaces menu" \
      "log: $(grep -F 'space' "$log" | tail -n 2 | tr '\n' ' '); kept: $(defaults read "$ID" SyndeoSpaces 2>&1 | grep -oE '"current":[0-9]+')"
  fi
  "$APPCTL" titles "$PID" >"$LOGS/agent-apart-switched-titles.txt" 2>&1
  "$APPCTL" front-tree "$PID" >"$LOGS/agent-apart-switched-front.txt" 2>&1
  printf '  measured: after the switch, the window in front (%s) has %s sidebar rows and says of the spaces: %s\n' \
    "$("$APPCTL" titles "$PID" | head -n 1)" "$("$APPCTL" rows "$PID" | grep -c .)" \
    "$(grep -oE 'Apart (home|work)' "$LOGS/agent-apart-switched-front.txt" | sort -u | tr '\n' ' ')"
  if apart_front "$first" && apart_listed; then
    ok "apart: after the person switches spaces, an agent's window still lists all its tabs"
  else
    bad "apart: after the person switches spaces, an agent's window still lists all its tabs" "tabs: $(tab_list); front: $("$APPCTL" titles "$PID" | tr '\n' '|')"
  fi

  # New Tab, in the agent's window: the window under the bar is the
  # person's, with an address field, not saying who controls it, and not at
  # the agent's page.
  apart_front "$first" || true
  if "$APPCTL" new-tab-row "$PID" >/dev/null && wait_for 10 "$APPCTL" bar "$PID"; then
    if wait_for 5 sh -c '"$1" value "$2" syndeo.address >/dev/null && ! "$1" front-tree "$2" | grep -qF "Controlled by" &&
      ! "$1" value "$2" syndeo.address | grep -qF "127.0.0.1:$3"' _ "$APPCTL" "$PID" "$ORIGIN_PORT"; then
      ok "apart: New Tab in an agent's window shows the command bar over the person's own window, brought to the front, not the agent's"
    else
      bad "apart: New Tab in an agent's window shows the command bar over the person's own window, brought to the front, not the agent's" \
        "the window in front says '$(address)'; titles: $("$APPCTL" titles "$PID" | tr '\n' '|')"
    fi
  else
    bad "apart: New Tab in an agent's window shows the command bar over the person's own window, brought to the front, not the agent's" \
      "no command bar shows: $("$APPCTL" titles "$PID" | tr '\n' '|')"
  fi
  "$APPCTL" bar-key "$PID" escape >/dev/null 2>&1 || true
  wait_for 5 sh -c '! "$1" bar "$2"' _ "$APPCTL" "$PID" || true

  # Measured: the agent's other tab brought to the front, its rows handed
  # to it, which the app logs.
  rows="$(grep -cF 'sidebar rows' "$log")"
  apart_front "$second" || true
  if logged "$log" 'sidebar rows' $((rows + 1)); then
    printf '  measured: after the menu and the bar, a sidebar still changes: yes\n'
  else
    printf '  measured: after the menu and the bar, a sidebar still changes: no, none logged in 15 s\n'
  fi
}

# agents_mutant NAME APP: the part of agents that mutant NAME has to fail,
# with what it needs before it; the application is running.
agents_mutant() {
  agent_paths "$2"
  case "$1" in
    agent-tabs-follow-spaces | favorites-in-agent-windows)
      agents_on
      agents_apart "mutant-$1"
      return
      ;;
    agent-tabs-*)
      agents_tabs "$2" "mutant-$1"
      return
      ;;
  esac
  agents_on
  case "$1" in
    agent-peer-unchecked) agents_peer ;;
    agent-approval-skipped)
      agents_approval
      agents_traffic
      agents_script
      agents_deny "$LOGS/app-mutant-$1.stderr"
      ;;
    agent-grant-unenforced)
      agents_approval
      agents_traffic
      agents_grants
      ;;
    agent-unproxied-tab)
      agents_approval
      agents_traffic
      ;;
    agent-downloads-allowed)
      agents_approval
      agents_downloads "$LOGS/app-mutant-$1.stderr"
      ;;
  esac
}

agents() {
  local app log keystore_before home
  [ -d "${1:-}" ] || { say "usage: $0 agents <Syndeo.app>"; exit 2; }
  app="$(cd "$1" && pwd -P)"
  home="$HOME/Library/Application Support/Syndeo"
  no_app || { say "refusing: $ID is already running"; exit 2; }
  agent_paths "$app"
  security dump-trust-settings >"$LOGS/trust-before-agents.txt" 2>&1 || true
  keystore_before="$(keystore_item)"
  defaults delete "$ID" AgentControl >/dev/null 2>&1 || true
  printf '\nSyndeo.app, driven by agents: %s\n' "$app"
  agents_launch "$app"
  if started "$app" agents; then
    helper_of "$app" agents
    browses agents
    log="$LOGS/app-agents.stderr"
    arrive "" 'Welcome to Syndeo' "a window shows the start page (agents)"
    agents_off
    agents_on
    agents_peer
    agents_approval
    agents_traffic
    agents_placed
    agents_act
    agents_direct "$log"
    agents_read
    agents_grants
    agents_script
    agents_deny "$log"
    agents_stop
    agents_mcp
    agents_revoke
    agents_off_again
    origin_stop
    stopped agents
    must "$([ -n "$FRESH" ] && ! grep -q "$FRESH" "$log" && ! grep -qE 'agent\.html|second\.html' "$log" && echo yes)" \
      "nothing of any address an agent opened is in the app's log or its proxy's" "$(grep -cE "$FRESH|agent.html|second.html" "$log") lines"
    must "$([ ! -e "$AGENT_SOCK" ] && echo yes)" "after quitting, no socket is left" "$(ls -la "$AGENT_SOCK" 2>&1)"
  fi
  printf '\nagents, and the tabs Syndeo has\n'
  # The person has favorites and spaces, which an agent's windows show none
  # of (agents_apart, in the opening agents_tabs leaves running).
  apart_defaults
  if started "$app" agents-tabs; then
    helper_of "$app" agents-tabs
    browses agents-tabs
    agents_tabs "$app" agents-tabs
    agents_apart agents-tabs-again
    origin_stop
    stopped agents-tabs-again
  fi
  apart_forget
  printf '\nwhat it left\n'
  must "$([ ! -e "$home/.keystore" ] && [ "$keystore_before" = absent ] && [ "$(keystore_item)" = absent ] && echo yes)" "no keystore, and no keychain item for one"
  security dump-trust-settings >"$LOGS/trust-after-agents.txt" 2>&1 || true
  must "$(cmp -s "$LOGS/trust-before-agents.txt" "$LOGS/trust-after-agents.txt" && echo yes)" "the user's trust settings are as they were" \
    "$(diff "$LOGS/trust-before-agents.txt" "$LOGS/trust-after-agents.txt" | head -5)"
  defaults delete "$ID" AgentControl >/dev/null 2>&1 || true
  printf '\n%d failed\n' "$fails"
  [ "$fails" = 0 ]
}

# The runner's appearance, dark or light, as System Events has it; and
# setting it. Each gives up after 20 s.
appearance_now() {
  perl -e 'alarm 20; exec @ARGV' osascript -e 'tell application "System Events" to tell appearance preferences to get dark mode' 2>/dev/null |
    sed 's/^true$/dark/; s/^false$/light/'
}
appearance_set() {
  perl -e 'alarm 20; exec @ARGV' osascript -e "tell application \"System Events\" to tell appearance preferences to set dark mode to $([ "$1" = dark ] && echo true || echo false)" >/dev/null 2>&1
}

# looks APP: see the top of this script.
looks() {
  local app appearance round was page
  [ -d "${1:-}" ] || { say "usage: $0 looks <Syndeo.app>"; exit 2; }
  app="$(cd "$1" && pwd -P)"
  no_app || { say "refusing: $ID is already running"; exit 2; }
  was="$(appearance_now)"
  printf '\nthe runner'"'"'s appearance before: %s\n' "${was:-unknown}"
  for appearance in light dark; do
    round="looks-$appearance"
    printf '\nSyndeo.app, in %s appearance: %s\n' "$appearance" "$app"
    appearance_set "$appearance"
    must "$([ "$(appearance_now)" = "$appearance" ] && echo yes)" "the runner is in $appearance appearance" "System Events says '$(appearance_now)'"
    started "$app" "$round" || continue
    helper_of "$app" "$round"
    browses "$round"
    arrive "" 'Welcome to Syndeo' "the window shows the start page ($appearance)"
    chrome "$appearance"
    look "$appearance-start"
    plain_http
    route_words "$appearance"
    look "$appearance-page"
    if origin; then
      page="http://127.0.0.1:$ORIGIN_PORT/policy.html"
      visit "$page" "$page" 'Policy test' "a page on this Mac's loopback opens ($appearance)"
      must "$([ "$(bar)" = "$DIRECT_LABEL" ] && echo yes)" "and the address field's route says '$DIRECT_LABEL' ($appearance)" "it says '$(bar)'"
      look "$appearance-direct"
    fi
    visit "file:///etc/passwd" "file:///etc/passwd" 'not file: ones' "Syndeo's own page for an address it refuses ($appearance)"
    look "$appearance-refused"
    settings_open "$appearance"
    look "$appearance-settings"
    settings_close "$appearance"
    stopped "$round"
  done
  origin_stop
  [ -z "$was" ] || appearance_set "$was"
  must "$([ -n "$was" ] && [ "$(appearance_now)" = "$was" ] && echo yes)" "the runner's appearance is put back as it was: ${was:-unknown}" "System Events says '$(appearance_now)'"
  printf '\n%d failed\n' "$fails"
  [ "$fails" = 0 ]
}

# The pages tabs opens, served by the loopback origin and reached through
# Syndeo by a public name for 127.0.0.1: a page of links, three pages to
# open from it, Page A naming an icon, a PNG this writes, and the origin's
# slow page. Sets TP, the address they are under.
TP=''
tab_pages() {
  local dir="$LOGS/origin"
  origin || return 1
  TP="http://127.0.0.1.nip.io:$ORIGIN_PORT"
  cat >"$dir/tabs.html" <<'EOF'
<!doctype html><meta charset="utf-8"><title>Tabs test</title>
<h1>SYNDEO-TABS-PAGE</h1>
<p><a href="/page-a.html">Page A link</a></p>
<p><a href="/page-b.html">Page B link</a></p>
<p><a href="/page-c.html">Page C link</a></p>
<p><a href="/slow.html">Slow link</a></p>
<p><a href="file:///etc/passwd">File link</a></p>
EOF
  printf '<!doctype html><meta charset="utf-8"><title>Page A</title><link rel="icon" href="/icon.png"><h1>SYNDEO-PAGE-A</h1>\n' >"$dir/page-a.html"
  printf '<!doctype html><meta charset="utf-8"><title>Page B</title><h1>SYNDEO-PAGE-B</h1>\n' >"$dir/page-b.html"
  printf '<!doctype html><meta charset="utf-8"><title>Page C</title><h1>SYNDEO-PAGE-C</h1>\n' >"$dir/page-c.html"
  python3 -I -c '
import struct, sys, zlib
side = 16
rows = b"".join(b"\x00" + b"\x2a\x6f\xdb\xff" * side for _ in range(side))
def chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data) & 0xffffffff)
png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", side, side, 8, 6, 0, 0, 0)) \
    + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b"")
open(sys.argv[1], "wb").write(png)' "$dir/icon.png"
}

# open_now LOG: how many windows, each tab one, the app last said it has.
open_now() { grep -oE 'a window (opened|closed) open=[0-9]+' "$1" | tail -n 1 | grep -oE '[0-9]+$'; }
# opens LOG N WHAT: within 15 s, the app says it has N.
opens() {
  if wait_for 15 sh -c '[ "$(grep -oE "a window (opened|closed) open=[0-9]+" "$1" | tail -n 1 | grep -oE "[0-9]+\$")" = "$2" ]' _ "$1" "$2"; then
    ok "$3"
  else
    bad "$3" "the app says it has $(open_now "$1") open, not $2"
  fi
}
# The front window's tabs, its sidebar's rows, as tabs prints them, on one
# line: "* Title|  Title|".
tab_list() { "$APPCTL" tabs "$PID" | tr '\n' '|'; }
# row_shows FRONT TITLE COLUMN WANT: a row of the front window's sidebar, the
# one in front if FRONT is "front", any if "-", titled TITLE, has WANT in
# appctl rows' COLUMN (2 pinned, 3 folder, 4 icon).
row_shows() {
  "$APPCTL" rows "$PID" | awk -F'\t' -v front="$1" -v title="$2" -v column="$3" -v want="$4" \
    '(front == "-" || $1 == front) && $5 == title && $column == want { found = 1 } END { exit !found }'
}
# The front window's sidebar rows, as rows prints them, on one line.
row_list() { "$APPCTL" rows "$PID" | tr '\t\n' ' |'; }
route_is() { [ "$("$APPCTL" value "$PID" syndeo.route)" = "$1" ]; }
# press_keys KEY KEYS: KEY pressed holding KEYS, as appctl keys does.
press_keys() { "$APPCTL" keys "$PID" "$1" "$2" || bad "$2+$1" "pid $PID could not be brought to the front"; }
# logged LOG TEXT N: within 15 s, LOG has at least N lines with TEXT.
logged() { wait_for 15 sh -c '[ "$(grep -cF "$2" "$1")" -ge "$3" ]' _ "$1" "$2" "$3"; }

# WebKit's WebContent processes, and memory.
webcontent() { pgrep -f 'com.apple.WebKit.WebContent' | sort -n; }
# rss_of PID...: their resident memory together, in MB.
rss_of() {
  local kb=0 p v
  for p in "$@"; do
    v="$(ps -o rss= -p "$p" 2>/dev/null | tr -d ' ')"
    kb=$((kb + ${v:-0}))
  done
  echo $((kb / 1024))
}
# ours BEFORE: the WebContent processes that were not there before Syndeo opened.
ours() {
  local p
  for p in $(webcontent); do
    case " $1 " in *" $p "*) ;; *) printf '%s ' "$p" ;; esac
  done
}
# memory_now BEFORE OUT: four samples, 3 s apart, of the app's own memory and
# its WebContent processes', each kept in OUT; prints the last, "host H web W
# processes N".
memory_now() {
  local web line i
  for i in 1 2 3 4; do
    web="$(ours "$1")"
    # shellcheck disable=SC2086 # pids, split on purpose
    line="host $(rss_of "$PID") web $(rss_of $web) processes $(printf '%s' "$web" | wc -w | tr -d ' ')"
    printf '    sample %s: %s\n' "$i" "$line" >>"$2"
    [ "$i" = 4 ] || sleep 3
  done
  printf '%s\n' "$line"
}

# tab_memory LOG BEFORE: memory per tab, as README's Memory section measures
# memory: the same page in one tab, then in five, both sampled over the same
# interval; the cost of each tab past the first is reported, not gated.
tab_memory() {
  local log="$1" before="$2" one five n out="$LOGS/tabs-memory.txt"
  : >"$out"
  visit "$TP/page-c.html" "$TP/page-c.html" 'SYNDEO-PAGE-C' "a page to measure memory with opens, in one tab"
  sleep 5
  printf 'Page C (%s), in one tab\n' "$TP/page-c.html" >>"$out"
  one="$(memory_now "$before" "$out")"
  for n in 2 3 4 5; do
    bar_open "$TP/page-c.html" "tab $n, to measure memory with, opens from the command bar"
    arrive "$TP/page-c.html" 'SYNDEO-PAGE-C' "the same page opens in tab $n"
  done
  sleep 5
  printf 'the same page, in five tabs\n' >>"$out"
  five="$(memory_now "$before" "$out")"
  printf 'each tab past the first: %s\n' "$(awk -v a="$one" -v b="$five" 'BEGIN {
    split(a, x, " "); split(b, y, " ")
    printf "host %+.1f MB, WebContent %+.1f MB, %+.1f WebContent processes", (y[2] - x[2]) / 4, (y[4] - x[4]) / 4, (y[6] - x[6]) / 4 }')" >>"$out"
  sed 's/^/  MEASURE  memory: /' "$out"
  for n in 5 4 3 2; do close_tab "tab $n, measured"; done
  opens "$log" 1 "the tabs measured are closed, and the app lets them go"
}

# tab_shortcuts: the new tab items' shortcuts, as AppKit has them.
tab_shortcuts() {
  local menu item key have
  while IFS='|' read -r menu item key; do
    have="$("$APPCTL" shortcut "$PID" "$menu" "$item")"
    must "$([ "$(printf '%s' "$have" | tr '[:lower:]' '[:upper:]')" = "$key" ] && echo yes)" "$menu > $item is ⇧⌘${key% *}" "${have:-no such item}"
  done <<'EOF'
History|Reopen Last Closed Tab|T 1
View|Show All Tabs|\ 1
EOF
  for menu in File View History Window; do
    "$APPCTL" menu-items "$PID" "$menu" >"$LOGS/tabs-menu-$menu.txt" 2>&1
  done
  must "$([ "$(grep -cx 'Show All Tabs' "$LOGS/tabs-menu-View.txt")" = 1 ] && [ "$(grep -cx 'Show Tab Bar' "$LOGS/tabs-menu-View.txt")" = 1 ] && echo yes)" \
    "View has Show Tab Bar and Show All Tabs, once each" "$(tr '\n' '|' <"$LOGS/tabs-menu-View.txt")"
  must "$(grep -qx 'Duplicate Tab' "$LOGS/tabs-menu-Window.txt" && grep -qx 'Pin Tab' "$LOGS/tabs-menu-Window.txt" && echo yes)" \
    "Window has Duplicate Tab and Pin Tab" "$(tr '\n' '|' <"$LOGS/tabs-menu-Window.txt")"
  must "$(grep -qx 'Reopen All Windows from Last Session' "$LOGS/tabs-menu-History.txt" && grep -qx 'Recently Closed' "$LOGS/tabs-menu-History.txt" && echo yes)" \
    "History has Reopen All Windows from Last Session and Recently Closed" "$(tr '\n' '|' <"$LOGS/tabs-menu-History.txt")"
}

# tabs_cleared SESSION: Clear Browsing Data forgets the tabs closed and the
# session kept on disk at SESSION; both are there before.
tabs_cleared() {
  local session="$1"
  bar_open "http://syndeo.local/stats" "a tab to close before clearing, opened from the command bar"
  arrive "http://syndeo.local/stats" 'requests [0-9]+' "it shows its page"
  close_tab "a tab closed before clearing"
  must "$([ "$("$APPCTL" menu-enabled "$PID" History "Reopen Last Closed Tab")" = enabled ] && echo yes)" \
    "before clearing, History > Reopen Last Closed Tab is offered"
  must "$([ -f "$session" ] && echo yes)" "before clearing, a session is kept on disk" "$(ls -l "$session" 2>&1)"
  settings_open "clearing tabs"
  if "$APPCTL" press "$PID" syndeo.clear; then ok "Settings > Clear Browsing Data… is pressed (tabs)"; else bad "Clear Browsing Data… (tabs)" "no button to press"; fi
  if wait_for 10 "$APPCTL" press "$PID" syndeo.clear-confirm; then ok "and asks first; Clear is pressed (tabs)"; else bad "Clear Browsing Data (tabs)" "no Clear in a sheet to press"; fi
  if wait_for 40 sh -c '"$1" value "$2" syndeo.clear-status | grep -q "^Browsing data cleared"' _ "$APPCTL" "$PID"; then
    ok "Settings says the browsing data is cleared (tabs)"
  else
    bad "Clear Browsing Data (tabs)" "Settings says: $("$APPCTL" value "$PID" syndeo.clear-status)"
  fi
  settings_close "after clearing tabs"
  must "$([ ! -e "$session" ] && echo yes)" "Clear Browsing Data forgets the session kept on disk" "$(ls -l "$session" 2>&1)"
  must "$([ "$("$APPCTL" menu-enabled "$PID" History "Reopen Last Closed Tab")" = disabled ] && echo yes)" \
    "Clear Browsing Data forgets the closed tabs: History > Reopen Last Closed Tab is not offered"
  must "$([ -z "$("$APPCTL" submenu-items "$PID" History "Recently Closed")" ] && echo yes)" \
    "Clear Browsing Data forgets the closed tabs: History > Recently Closed is empty" \
    "$("$APPCTL" submenu-items "$PID" History "Recently Closed" | tr '\n' '|')"
  must "$([ "$("$APPCTL" menu-enabled "$PID" History "Reopen All Windows from Last Session")" = disabled ] && echo yes)" \
    "Clear Browsing Data forgets the session: History > Reopen All Windows from Last Session is not offered"
}

# ax_windows: how many windows Accessibility has for the app.
ax_windows() { "$APPCTL" ax-tree "$PID" | grep -c '^AXWindow'; }

# The two ways a person asks for the tab overview.
overview_by_keys() { press_keys '\' cmd+shift; }
overview_by_menu() { choose View "Show All Tabs"; }

# overview_shows N ACTION WANT WHAT: run ACTION, the Nth request for the tab
# overview, and require AppKit's state around it, as the app logs it, to be
# WANT: "was=X shown=Y", whether it was shown when asked for, and whether it
# is a second later.
overview_shows() {
  local said
  "$2"
  wait_for 10 sh -c '[ "$(grep -c "the tab overview, a second later" "$1")" -ge "$2" ]' _ "$log" "$1" || true
  said="$([ "$(grep -c 'the tab overview, a second later' "$log")" -ge "$1" ] &&
    printf 'was=%s shown=%s' "$(grep 'the tab overview asked for' "$log" | tail -n 1 | sed -n 's/.*was=\([a-z]*\).*/\1/p')" \
      "$(grep 'the tab overview, a second later' "$log" | tail -n 1 | sed -n 's/.*shown=\([a-z]*\).*/\1/p')")"
  must "$([ "$said" = "$3" ] && echo yes)" "$4: AppKit's tab group, $3" "the app said ${said:-nothing for request $1}"
}

# show_tab N ADDRESS PAGE WHAT: ⌘N, and the tab it shows at ADDRESS saying
# PAGE. If it does not, that tab is pressed in the tab bar instead, so the
# checks after this one still start where they should.
show_tab() {
  press_keys "$1" cmd
  if wait_for 15 at "$2" "$3"; then
    ok "$4"
  else
    bad "$4" "address field: '$(address)'; tabs: $(tab_list)"
    if [ "$1" = 9 ]; then "$APPCTL" tab-press "$PID" "$("$APPCTL" tabs "$PID" | wc -l | tr -d ' ')"; else "$APPCTL" tab-press "$PID" "$1"; fi
    wait_for 15 at "$2" "$3" || true
  fi
}

# tabbing LOG: links opened in tabs by ⌘ and the middle button, ⌘ digits,
# a refused address, icons and loading in the tab bar, Duplicate, Pin, the
# tab's own menu, Close Other Tabs, Reopen Last Closed Tab and Recently
# Closed, and Show All Tabs.
tabbing() {
  local log="$1" list last_closed items control_items before
  visit "$TP/tabs.html" "$TP/tabs.html" 'SYNDEO-TABS-PAGE' "a page with links opens, by a public name"
  must "$(route_is 'Through Syndeo' && echo yes)" "and came through Syndeo" "the bar says '$("$APPCTL" value "$PID" syndeo.route)'"
  if wait_for 10 sh -c '[ "$("$1" titles "$2" | head -n 1)" = "Tabs test" ]' _ "$APPCTL" "$PID"; then
    ok "the window takes its title from the page"
  else
    bad "the window takes its title from the page" "titles: $("$APPCTL" titles "$PID" | tr '\n' '|')"
  fi

  "$APPCTL" click-web "$PID" "Page A link" cmd left || bad "⌘-click" "no Page A link to click"
  opens "$log" 2 "⌘-click on a link opens it in a new tab"
  sleep 2
  arrive "$TP/tabs.html" 'SYNDEO-TABS-PAGE' "behind: the page clicked on stays in front, as it was"
  if wait_for 15 sh -c '[ "$("$1" tabs "$2" | tr "\n" "|")" = "* Tabs test|  Page A|" ]' _ "$APPCTL" "$PID"; then
    ok "and the tab behind it is after it, its row with its page's title, Page A"
  else
    bad "⌘-click's tab" "tabs: $(tab_list)"
  fi

  "$APPCTL" click-web "$PID" "Page B link" none middle || bad "middle-click" "no Page B link to click"
  opens "$log" 3 "a middle-click on a link opens it in a new tab"
  sleep 2
  arrive "$TP/tabs.html" 'SYNDEO-TABS-PAGE' "behind, too"
  if wait_for 15 sh -c '[ "$("$1" tabs "$2" | tr "\n" "|")" = "* Tabs test|  Page A|  Page B|" ]' _ "$APPCTL" "$PID"; then
    ok "tabs opened behind a page are in the order they were opened, after it"
  else
    bad "tabs opened behind" "tabs: $(tab_list)"
  fi

  "$APPCTL" click-web "$PID" "Page C link" cmd+shift left || bad "⇧⌘-click" "no Page C link to click"
  opens "$log" 4 "⇧⌘-click on a link opens it in a new tab"
  arrive "$TP/page-c.html" 'SYNDEO-PAGE-C' "in front"
  must "$(route_is 'Through Syndeo' && echo yes)" "and the tab came through Syndeo" "the bar says '$("$APPCTL" value "$PID" syndeo.route)'"
  if wait_for 10 sh -c '[ "$("$1" tabs "$2" | tr "\n" "|")" = "  Tabs test|* Page C|  Page A|  Page B|" ]' _ "$APPCTL" "$PID"; then
    ok "right after the page it was opened from"
  else
    bad "a tab opened in front goes right after its page" "tabs: $(tab_list)"
  fi
  must "$("$APPCTL" tab-bar "$PID" >/dev/null 2>&1 && echo yes)" "with four tabs, AppKit's own tab bar stays hidden" "$("$APPCTL" tab-bar "$PID" 2>&1)"
  # The menus as AppKit has them with several tabs, which is when it adds
  # its own items.
  for items in File View Window History; do
    "$APPCTL" menu-dump "$PID" "$items" >"$LOGS/tabs-menu-$items-with-tabs.txt" 2>&1
  done
  must "$([ "$(grep -c "^Close Other Tabs$(printf '\t')" "$LOGS/tabs-menu-File-with-tabs.txt")" = 1 ] && echo yes)" \
    "with several tabs, File has AppKit's Close Other Tabs, once" "$(tr '\t\n' ' |' <"$LOGS/tabs-menu-File-with-tabs.txt")"
  must "$([ "$(grep -c "^Show All Tabs$(printf '\t')" "$LOGS/tabs-menu-View-with-tabs.txt")" = 1 ] && echo yes)" \
    "and View one Show All Tabs" "$(tr '\t\n' ' |' <"$LOGS/tabs-menu-View-with-tabs.txt")"

  show_tab 1 "$TP/tabs.html" 'SYNDEO-TABS-PAGE' "⌘1 shows the first tab"
  "$APPCTL" click-web "$PID" "File link" cmd left || bad "⌘-click on a file: link" "no File link to click"
  sleep 3
  must "$([ "$(open_now "$log")" = 4 ] && echo yes)" "⌘-click on a file: link opens no tab" "the app says $(open_now "$log") open"
  must "$(at "$TP/tabs.html" 'SYNDEO-TABS-PAGE' && echo yes)" "and leaves the page as it was" "address '$(address)'"
  must "$("$APPCTL" ax-tree "$PID" | grep -q 'root:' && echo no || echo yes)" "and shows nothing of that file"

  show_tab 9 "$TP/page-b.html" 'SYNDEO-PAGE-B' "⌘9 shows the last tab, the middle-click's"
  must "$(route_is 'Through Syndeo' && echo yes)" "which came through Syndeo" "the bar says '$("$APPCTL" value "$PID" syndeo.route)'"
  show_tab 2 "$TP/page-c.html" 'SYNDEO-PAGE-C' "⌘2 shows the second tab"
  show_tab 3 "$TP/page-a.html" 'SYNDEO-PAGE-A' "⌘3 shows the third, the ⌘-click's"
  must "$(route_is 'Through Syndeo' && echo yes)" "which came through Syndeo" "the bar says '$("$APPCTL" value "$PID" syndeo.route)'"
  if wait_for 15 row_shows front 'Page A' 4 own; then
    ok "its row in the sidebar shows the icon Page A names"
  else
    bad "its row in the sidebar shows the icon Page A names" "rows: $(row_list); the app: $(grep "a page's icon" "$log" | tail -n 2 | tr '\n' ' ')"
  fi
  must "$(row_shows - 'Page B' 4 globe && echo yes)" "and Page B's row, a page that names no icon, a globe" "rows: $(row_list)"
  "$APPCTL" front-tree "$PID" >"$LOGS/tabs-sidebar-tree.txt" 2>&1
  "$APPCTL" rows "$PID" >"$LOGS/tabs-sidebar-rows.txt" 2>&1
  "$APPCTL" tab-press "$PID" 2 || bad "pressing the second tab's row" "there is no such row: $(tab_list)"
  if wait_for 15 at "$TP/page-c.html" 'SYNDEO-PAGE-C'; then
    ok "pressing the second tab's row in the sidebar shows that tab"
  else
    bad "pressing the second tab's row in the sidebar shows that tab" "address field: '$(address)'; tabs: $(tab_list)"
  fi

  show_tab 1 "$TP/tabs.html" 'SYNDEO-TABS-PAGE' "⌘1 shows the first tab again"
  "$APPCTL" click-web "$PID" "Slow link" cmd+shift left || bad "⇧⌘-click on Slow link" "no Slow link to click"
  opens "$log" 5 "⇧⌘-click on a slow page opens a tab in front"
  if wait_for 6 sh -c '"$1" rows "$2" | awk -F"\t" "\$1 == \"front\" && \$4 == \"loading\" { found = 1 } END { exit !found }"' _ "$APPCTL" "$PID"; then
    ok "its row in the sidebar shows it loading"
  else
    bad "its row in the sidebar shows it loading" "rows: $(row_list)"
  fi
  "$APPCTL" rows "$PID" >"$LOGS/tabs-loading-rows.txt" 2>&1
  arrive "$TP/slow.html" 'SYNDEO-SLOW-PAGE' "the slow page arrives"
  if wait_for 10 sh -c '! "$1" rows "$2" | cut -f4 | grep -qx loading' _ "$APPCTL" "$PID"; then
    ok "and its row stops showing it loading"
  else
    bad "its row stops showing it loading" "rows: $(row_list)"
  fi

  show_tab 1 "$TP/tabs.html" 'SYNDEO-TABS-PAGE' "⌘1 shows the first tab, to duplicate"
  choose Window "Duplicate Tab"
  opens "$log" 6 "Window > Duplicate Tab opens a tab"
  arrive "$TP/tabs.html" 'SYNDEO-TABS-PAGE' "with the same page, in front"
  must "$(logged "$log" 'a tab duplicated' 1 && echo yes)" "the app says a tab was duplicated"
  must "$([ "$("$APPCTL" enabled "$PID" syndeo.back)" = enabled ] && echo yes)" "with its history: Back is offered" "$(controls)"
  list="$(tab_list)"
  must "$([ "$list" = "  Tabs test|* Tabs test|  Slow page|  Page C|  Page A|  Page B|" ] && echo yes)" "right after the tab it duplicates" "tabs: $list"

  choose Window "Pin Tab"
  must "$(logged "$log" 'a tab pinned or unpinned pinned=true' 1 && echo yes)" "Window > Pin Tab pins it"
  if wait_for 10 sh -c '[ "$("$1" tabs "$2" | tr "\n" "|")" = "* Tabs test|  Tabs test|  Slow page|  Page C|  Page A|  Page B|" ]' _ "$APPCTL" "$PID"; then
    ok "and puts it first"
  else
    bad "a pinned tab goes first" "tabs: $(tab_list)"
  fi
  if wait_for 5 sh -c '"$1" rows "$2" | head -n 1 | cut -f1,2,5 | grep -qx "front	pinned	Tabs test"' _ "$APPCTL" "$PID"; then
    ok "its row marked pinned, with a pin"
  else
    bad "a pinned tab's row is marked" "rows: $(row_list)"
  fi

  items="$("$APPCTL" tab-menu "$PID" 1 | tr '\n' '|')"
  must "$(printf '%s' "|$items" | grep -qF '|Unpin Tab|' && echo yes)" "a pinned tab's own menu offers Unpin Tab" "$items"
  items="$("$APPCTL" tab-menu "$PID" 2 | tr '\n' '|')"
  printf '%s\n' "$items" >"$LOGS/tabs-tab-menu.txt"
  must "$(for want in 'Duplicate Tab' 'Pin Tab' 'Close Tab' 'Close Other Tabs' 'Move Tab to New Window' 'Show All Tabs'; do
      printf '%s' "|$items" | grep -qF "|$want|" || exit 1; done && echo yes)" \
    "a secondary click on a tab's row opens its own menu: Duplicate, Pin, Close, Close Other Tabs, Move to New Window, Show All" "$items"
  # Control-click, on a tab behind: the same menu, and no tab chosen.
  list="$(tab_list)"
  control_items="$("$APPCTL" tab-menu-control "$PID" 3 | tr '\n' '|')"
  sleep 1
  must "$([ "$control_items" = "$items" ] && [ "$(tab_list)" = "$list" ] && echo yes)" \
    "a Control-click on a tab's row, which macOS makes a secondary click, opens the same menu, and chooses no tab" \
    "menu: $control_items; tabs before: $list; after: $(tab_list)"
  "$APPCTL" tab-menu "$PID" 2 "Duplicate Tab" >/dev/null || bad "the tab's menu > Duplicate Tab" "it could not be pressed"
  opens "$log" 7 "its Duplicate Tab duplicates that tab"
  arrive "$TP/tabs.html" 'SYNDEO-TABS-PAGE' "in front"

  choose File "Close Other Tabs"
  opens "$log" 2 "File > Close Other Tabs closes every other tab but the pinned one"
  list="$(tab_list)"
  must "$([ "$list" = "  Tabs test|* Tabs test|" ] && echo yes)" "leaving the pinned tab first, and this one" "tabs: $list"
  must "$(logged "$log" 'a pinned tab kept open' 1 && echo yes)" "the pinned tab said no to closing"
  items="$("$APPCTL" submenu-items "$PID" History "Recently Closed" | tr '\n' '|')"
  printf '%s\n' "$items" >"$LOGS/tabs-recently-closed.txt"
  must "$(for want in 'Page A' 'Page B' 'Page C' 'Slow page'; do printf '%s' "|$items" | grep -qF "|$want|" || exit 1; done && echo yes)" \
    "History > Recently Closed lists the tabs closed, by title" "$items"

  last_closed="$(printf '%s' "$items" | cut -d'|' -f1)"
  press_keys t cmd+shift
  opens "$log" 3 "⇧⌘T opens a closed tab again"
  if wait_for 30 sh -c '"$1" tabs "$2" | grep -qxF "* $3"' _ "$APPCTL" "$PID" "$last_closed"; then
    ok "the last one closed, $last_closed, in front"
  else
    bad "⇧⌘T opens the last tab closed" "it was '$last_closed'; tabs: $(tab_list)"
  fi
  if [ "$last_closed" != 'Page A' ]; then
    "$APPCTL" submenu "$PID" History "Recently Closed" "Page A" || bad "History > Recently Closed > Page A" "no such item"
    opens "$log" 4 "History > Recently Closed > Page A opens it again"
    arrive "$TP/page-a.html" 'SYNDEO-PAGE-A' "in front, with its page"
  fi

  # AppKit's overview is not a window to Accessibility on the runner (CI
  # 39738260562: none appeared while AppKit said it was shown), so what is
  # gated is AppKit's own state, NSWindowTabGroup.isOverviewVisible, as the
  # app logs it before each request and a second after.
  overview_shows 1 overview_by_keys "was=false shown=true" "⇧⌘\\ shows AppKit's overview of the tabs"
  "$APPCTL" ax-tree "$PID" >"$LOGS/tabs-overview-tree.txt" 2>&1
  printf '  MEASURE  with the overview shown, Accessibility has %s window(s)\n' "$(ax_windows)"
  overview_shows 2 overview_by_menu "was=true shown=false" "View > Show All Tabs, with it shown, leaves it"
  overview_shows 3 overview_by_menu "was=false shown=true" "View > Show All Tabs shows it"
  press_keys escape none
  # AppKit's overview closes with an animation; asked for again while it
  # was still closing, it stayed closed (CI 39858637347).
  sleep 3
  overview_shows 4 overview_by_keys "was=false shown=true" "Escape leaves it: asked for again, AppKit had it not shown, and shows it"
  overview_shows 5 overview_by_menu "was=true shown=false" "View > Show All Tabs again leaves it"
  if wait_for 10 "$APPCTL" value "$PID" syndeo.address; then ok "and the window is as it was, its address field in front"; else bad "leaving the overview" "no address field in front"; fi
}

# tabs APP: see the top of this script.
tabs_test() {
  local app home session log before on_screen
  [ -d "${1:-}" ] || { say "usage: $0 tabs <Syndeo.app>"; exit 2; }
  app="$(cd "$1" && pwd -P)"
  home="$HOME/Library/Application Support/Syndeo"
  session="$home/session.txt"
  no_app || { say "refusing: $ID is already running"; exit 2; }
  printf '\nSyndeo.app, its tabs: %s\n' "$app"
  # From no session, and macOS's own setting: whatever an earlier test left.
  rm -f "$session"
  defaults delete "$ID" NSQuitAlwaysKeepsWindows >/dev/null 2>&1 || true
  tab_pages || { printf '\n%d failed\n' "$fails"; return 1; }
  before="$(webcontent | tr '\n' ' ')"
  if started "$app" tabs; then
    helper_of "$app" tabs
    browses tabs
    log="$LOGS/app-tabs.stderr"
    arrive "" 'Welcome to Syndeo' "a new window shows the start page (tabs)"
    tab_shortcuts
    tab_memory "$log" "$before"
    tabbing "$log"
    must "$([ "$(pgrep -P "$PID" | tr -d '\n')" = "$HELPER" ] && echo yes)" "with all those tabs opened and closed, the proxy is still the one helper" \
      "children: $(pgrep -P "$PID" | tr '\n' ' ')"
  fi
  stopped tabs

  printf '\nquit, with a pinned tab: kept, and opened again\n'
  must "$([ -f "$session" ] && [ "$(stat -f %Lp "$session")" = 600 ] && echo yes)" "quitting kept the session, readable by this user alone" "$(ls -l "$session" 2>&1)"
  must "$([ "$(grep -c "$(printf '^tab\tpinned\t')" "$session" 2>/dev/null)" = 1 ] && echo yes)" "with one tab pinned"
  if started "$app" tabs-pinned; then
    helper_of "$app" tabs-pinned
    log="$LOGS/app-tabs-pinned.stderr"
    arrive "" 'Welcome to Syndeo' "opened again, the window shows the start page"
    if wait_for 15 sh -c '"$1" tabs "$2" | head -n 1 | grep -qx "  Tabs test"' _ "$APPCTL" "$PID"; then
      ok "with the pinned tab before it, as it was"
    else
      bad "the pinned tab, opened again" "tabs: $(tab_list)"
    fi
    must "$(wait_for 5 sh -c '"$1" rows "$2" | head -n 1 | cut -f2,5 | grep -qx "pinned	Tabs test"' _ "$APPCTL" "$PID" && echo yes)" "marked pinned" "rows: $(row_list)"
    press_keys 1 cmd
    arrive "$TP/tabs.html" 'SYNDEO-TABS-PAGE' "the pinned tab opens its page when it is shown"
    choose History "Reopen All Windows from Last Session"
    must "$(logged "$log" 'tabs from the last session opened windows=1' 1 && echo yes)" "History > Reopen All Windows from Last Session opens the rest"
    arrive "$TP/page-a.html" 'SYNDEO-PAGE-A' "in a window of their own, with the tab that was in front, in front"
    "$APPCTL" tabs "$PID" >"$LOGS/tabs-session-window.txt" 2>&1
    must "$(grep -qx '  Tabs test' "$LOGS/tabs-session-window.txt" && grep -qx '\* Page A' "$LOGS/tabs-session-window.txt" && echo yes)" \
      "and the other tabs it had, by their titles, not yet opened" "tabs: $(tab_list)"
  fi
  stopped tabs-pinned

  printf '\nquit, with macOS set to keep windows: every tab opened again\n'
  defaults write "$ID" NSQuitAlwaysKeepsWindows -bool true
  if started "$app" tabs-kept; then
    helper_of "$app" tabs-kept
    log="$LOGS/app-tabs-kept.stderr"
    must "$(logged "$log" 'tabs from the last session opened windows=2' 1 && echo yes)" "opened again, every window's tabs open again" \
      "$(grep 'session' "$log" | tail -n 2 | tr '\n' ' ')"
    arrive "$TP/page-a.html" 'SYNDEO-PAGE-A' "the tab that was in front is in front, with its page"
    on_screen="$("$APPCTL" windows "$PID" | wc -l | tr -d ' ')"
    must "$([ "$on_screen" = 2 ] && echo yes)" "in two windows, as they were" "$on_screen on screen"
    tabs_cleared "$session"
  fi
  stopped tabs-kept
  defaults delete "$ID" NSQuitAlwaysKeepsWindows >/dev/null 2>&1 || true
  rm -f "$session"
  origin_stop
  must "$(defaults read "$ID" NSQuitAlwaysKeepsWindows >/dev/null 2>&1 && echo no || echo yes)" "the setting this test made is removed again"
  printf '\n%d failed\n' "$fails"
  [ "$fails" = 0 ]
}

# ------------------------------------------------------------- downloads
#
# downloads, which gates downloads in a person's window, on pages this Mac
# serves (ci/macos-app/download-origin.py). Each check's name starts with
# "downloads:":
#   - an https page on this Mac's loopback opens, pinned. Its certificates
#     are issued for this test by Syndeo's own authority, which the proxy
#     made at launch and which is in no trust settings. Every connection
#     that origin takes serves one request, with no TLS session to resume,
#     and presents a certificate of its own, one no connection before it
#     presented: so a download comes on a TLS connection of its own, whose
#     certificate the window has not been shown, and something has to decide
#     whether to believe it. (A page by a name, through Syndeo's proxy,
#     cannot be served from this Mac over https: the proxy checks an
#     origin's certificate as macOS does, and a trust setting on this runner
#     waits for someone to allow it; see measure.);
#   - its link marked for downloading, to a file of its own, saves that file
#     in ~/Downloads byte for byte, on such a connection: macOS does not
#     trust Syndeo's authority on this runner, so the file arriving means
#     Syndeo pinned that connection. No TLS challenge of the download's own
#     is answered any other way. WebKit asks the window, not the download,
#     about a link's connection (CI 42563110614), so which of the two
#     answered is measured;
#   - so does its link marked for downloading that redirects within its own
#     origin, and there the app's log says the download's own TLS challenges
#     were answered with Syndeo's authority, as its window's are, at least
#     once, and none any other way;
#   - on an http page, a download redirected to an IPv6 address with a zone
#     (lo0's own link-local address, where the origin answers) is refused:
#     nothing is saved, and the origin does not hear of it; one redirected
#     to a file: address saves nothing;
#   - the window's rule for downloads, on http pages of this Mac's
#     (dl_policy):
#     - a hidden frame from another origin (localhost, in a page of
#       127.0.0.1's) that tries to download as it loads, by a script's
#       click() on a link marked for downloading, by setting its own address
#       to a file, or by a meta refresh to one, saves nothing, and the log
#       says each that reached the window was refused as a frame's;
#     - a page that tries three automatic downloads as it loads (a script's
#       click(), a click it makes up as a MouseEvent, its address set to a
#       file) saves one, its first; the log says the others were refused as
#       automatic, and the downloads list shows them blocked: "Blocked: this
#       page tried to download more files";
#     - on that page, a person's click with the mouse on a link marked for
#       downloading, and on a plain link to a file, each saves its file;
#   - Clear Browsing Data (dl_clear), with one download finished and one
#     still coming in (a slow file, which the downloads list is first seen
#     to show beside the finished one): the one coming in is cancelled, the
#     origin seeing it stop, and nothing of it is left in ~/Downloads; the
#     finished file stays, byte for byte; and the downloads list says
#     nothing has been downloaded;
#   - nothing of a download's address is in the app's log or its proxy's.
# Measured, not gated: what WebKit says of each navigation and how the
# window decided each download, for each way a download begins (a person's
# click, a press through Accessibility, a script's click() on load, a
# MouseEvent made up, an address set to a file, a meta refresh, and each of
# those in a hidden frame), the app logging every navigation at debug for
# this mode; whether a meta refresh to a file downloads, as a page's one
# automatic download; whether a download still coming in has its file in
# ~/Downloads yet; how long the rule's checks and Clear Browsing Data's
# take. And whether each file saved has com.apple.quarantine,
# and what it says; whether WebKit asked the download about its redirect
# within its own origin; what a download redirected to another origin
# becomes; and which refused the zone and the file: address, the
# download's own redirect check or the window's navigation policy, WebKit
# having made the redirect a navigation of the window, as CI 42541397760
# saw it do. ~/Downloads is put back as it was, which is gated, as are the
# trust settings.
#
# agent-downloads, which gates that an agent's tab downloads nothing, after
# agents are turned on and ci-agent is allowed for the session (on: and
# approval:, as agents has them). Each check's name starts with "agent
# downloads:":
#   - the agent's goto to a file is refused, and it is told so: "downloads
#     are not allowed for agents"; its tab's page stays as it was;
#   - a link marked for downloading that it clicks is refused, and its wait
#     says so;
#   - nothing is saved in ~/Downloads, no download began, and the log says
#     each was refused in an agent's tab, with nothing of their addresses;
#   - the agent's window, in front, has no Downloads button in its sidebar:
#     the person's downloads are not shown there.
# ~/Downloads is put back as it was, which is gated, as are the trust
# settings.
DOWNLOADS="$HOME/Downloads"
SYNDEO_CA="$HOME/Library/Application Support/Syndeo/proxy"
DL_DIR='' DL_HTTP='' DL_HTTPS='' DL_PID='' DL_TLS='' DL_SNAP=''
# How many certificates the origin has to present, one a TLS connection.
DL_LEAVES=24

# dl_list: the names in ~/Downloads, one a line, sorted; "(no folder)" when
# there is none.
dl_list() {
  if [ -d "$DOWNLOADS" ]; then ls -A "$DOWNLOADS" | LC_ALL=C sort; else echo '(no folder)'; fi
}
# dl_snapshot: ~/Downloads as it is before the test, to put it back to.
dl_snapshot() {
  DL_SNAP="$LOGS/downloads-before.txt"
  dl_list >"$DL_SNAP"
}
# dl_new: the names in ~/Downloads now that were not there before the test.
dl_new() { dl_list | LC_ALL=C comm -13 "$DL_SNAP" - | grep -vx '(no folder)'; }
# dl_since FILE: the names dl_new gives now that it did not when FILE was
# written with it.
dl_since() { dl_new | LC_ALL=C comm -13 "$1" -; }

# dl_put_back: remove what the test saved in ~/Downloads, the files it
# saved and nothing else, and the folder if the app made it; require
# ~/Downloads to be as it was.
dl_put_back() {
  local name
  [ -n "$DL_SNAP" ] && [ -f "$DL_SNAP" ] || return 0
  dl_new >"$LOGS/downloads-saved.txt"
  while IFS= read -r name; do
    [ -n "$name" ] || continue
    if [ -f "${DOWNLOADS:?}/${name:?}" ] && [ ! -L "${DOWNLOADS:?}/${name:?}" ]; then rm -f -- "${DOWNLOADS:?}/${name:?}"; fi
  done <"$LOGS/downloads-saved.txt"
  if [ "$(cat "$DL_SNAP")" = '(no folder)' ] && [ -d "$DOWNLOADS" ]; then rmdir "$DOWNLOADS" 2>/dev/null || true; fi
  if [ "$(dl_list)" = "$(cat "$DL_SNAP")" ]; then
    ok "the Downloads folder is as it was before the test: what was saved there is removed ($(grep -c . "$LOGS/downloads-saved.txt") file(s))"
  else
    bad "the Downloads folder is as it was before the test" "it differs: $(dl_list | LC_ALL=C comm -3 "$DL_SNAP" - | tr '\n\t' '| ')"
  fi
  DL_SNAP=''
}

# dl_issue DIR: DL_LEAVES certificates for 127.0.0.1, each with a key of its
# own, issued by Syndeo's own authority, which the proxy made at launch; in
# DIR as the origin serves them: chain-N.pem, the certificate then the
# authority's, and leaf-N.key. The authority's key is only read: nothing is
# written beside it.
dl_issue() {
  local dir="$1" n
  wait_for 20 test -s "$SYNDEO_CA/syndeo-ca.key" || { printf 'no authority at %s\n' "$SYNDEO_CA" >"$dir/openssl.log"; return 1; }
  printf 'basicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\nsubjectAltName=IP:127.0.0.1\n' >"$dir/leaf.ext"
  : >"$dir/openssl.log"
  for n in $(seq 1 "$DL_LEAVES"); do
    openssl ecparam -name prime256v1 -genkey -noout -out "$dir/leaf-$n.key" >>"$dir/openssl.log" 2>&1 &&
      openssl req -new -key "$dir/leaf-$n.key" -subj "/CN=127.0.0.1" -out "$dir/leaf-$n.csr" >>"$dir/openssl.log" 2>&1 &&
      openssl x509 -req -in "$dir/leaf-$n.csr" -CA "$SYNDEO_CA/syndeo-ca.pem" -CAkey "$SYNDEO_CA/syndeo-ca.key" \
        -set_serial "0x$(od -An -N8 -tx1 /dev/urandom | tr -d ' \n')" -days 1 -sha256 \
        -extfile "$dir/leaf.ext" -out "$dir/leaf-$n.pem" >>"$dir/openssl.log" 2>&1 &&
      cat "$dir/leaf-$n.pem" "$SYNDEO_CA/syndeo-ca.pem" >"$dir/chain-$n.pem" || return 1
  done
}

# dl_origin [tls]: start ci/macos-app/download-origin.py, serving DL_DIR over
# http and, with tls, over https too, with the certificates dl_issue made in
# a folder of its own outside the logs. Sets DL_HTTP and DL_HTTPS, its ports.
dl_origin() {
  local certs=() n
  DL_DIR="$LOGS/downloads-origin"
  mkdir -p "$DL_DIR"
  : >"$LOGS/downloads-origin.jsonl"
  if [ "${1:-}" = tls ]; then
    DL_TLS="$(mktemp -d "${TMPDIR:-/tmp}/syndeo-dl-tls.XXXXXX")"
    if ! dl_issue "$DL_TLS"; then
      bad "download origin: certificates for this Mac's loopback, issued by Syndeo's authority" "$(tail -n 3 "$DL_TLS/openssl.log" 2>&1 | tr '\n' ' ')"
      return 1
    fi
    for n in $(seq 1 "$DL_LEAVES"); do certs+=("$DL_TLS/chain-$n.pem" "$DL_TLS/leaf-$n.key"); done
  fi
  python3 -I -u "$here/macos-app/download-origin.py" "$DL_DIR" "$LOGS/downloads-origin.jsonl" ${certs[@]+"${certs[@]}"} \
    >"$LOGS/downloads-origin.out" 2>&1 &
  DL_PID=$!
  if ! wait_for 10 grep -q '^http [0-9]' "$LOGS/downloads-origin.out"; then
    bad "download origin" "it did not start: $(head -c 300 "$LOGS/downloads-origin.out")"
    return 1
  fi
  DL_HTTP="$(sed -n 's/^http \([0-9][0-9]*\) https .*$/\1/p' "$LOGS/downloads-origin.out")"
  DL_HTTPS="$(sed -n 's/^http [0-9][0-9]* https \([0-9][0-9]*\)$/\1/p' "$LOGS/downloads-origin.out")"
}
# dl_origin_stop: stop the origin, which has to be running until then, and
# remove the certificates dl_issue made.
dl_origin_stop() {
  local status
  if [ -n "$DL_PID" ]; then
    if kill -0 "$DL_PID" 2>/dev/null; then
      kill "$DL_PID"
      wait "$DL_PID" 2>/dev/null
      status=$?
      [ "$status" = 143 ] || bad "download origin" "it ended with status $status, not from the SIGTERM sent"
    else
      wait "$DL_PID" 2>/dev/null
      bad "download origin" "it had already ended, status $?, before it was stopped: $(tail -n 3 "$LOGS/downloads-origin.out" | tr '\n' ' ')"
    fi
    if grep -q 'Traceback' "$LOGS/downloads-origin.out"; then
      bad "download origin" "it raised: $(raised "$LOGS/downloads-origin.out")"
    fi
  fi
  case "$DL_TLS" in */syndeo-dl-tls.*) rm -rf -- "${DL_TLS:?}" ;; esac
  DL_PID='' DL_HTTP='' DL_HTTPS='' DL_TLS=''
}

# dl_heard PATH: how many times the origin was asked for PATH.
dl_heard() {
  python3 -I -c 'import json, sys
print(sum(1 for line in open(sys.argv[1], encoding="utf-8") if json.loads(line).get("path") == sys.argv[2]))' \
    "$LOGS/downloads-origin.jsonl" "$1"
}

# dl_fresh_tls PATH: the origin served PATH over TLS, on a connection whose
# certificate no connection before it had presented, handshakes that failed
# included; says which, or why not.
dl_fresh_tls() {
  python3 -I - "$LOGS/downloads-origin.jsonl" "$1" <<'PY'
import json, sys
log, path = sys.argv[1:]
with open(log, encoding="utf-8") as f:
    seen = [json.loads(line) for line in f]
asked = [e for e in seen if e.get("path") == path]
failed = [e for e in seen if e.get("handshake") == "failed"]
if not asked:
    sys.exit("the origin was never asked for it; TLS handshakes that failed: %d, the last %s" % (len(failed), failed[-1:] or "none"))
first = asked[0]
if first.get("server") != "https":
    sys.exit("asked for it other than over TLS: %r" % first)
shown = {e.get("leaf") for e in seen if "handshake" in e and e.get("conn", 0) < first["conn"]}
if first.get("leaf") in shown:
    sys.exit("its connection, %d, presented certificate %d, which an earlier one had" % (first["conn"], first["leaf"]))
print("connection %d, certificate %d, which no connection before it presented" % (first["conn"], first["leaf"]))
PY
}

# The app's log lines that end a download: finished, failed, stopped, or
# refused a redirect.
DL_ENDED='a download (finished|failed|stopped)|refused a download.s redirect'
dl_ended() { plain_log "$1" | grep -cE "$DL_ENDED"; }
# dl_more LOG N: more than N downloads have ended, as LOG says.
dl_more() { [ "$(dl_ended "$1")" -gt "$2" ]; }
# dl_said LOG: the app's last lines about downloads, for a failure's detail.
dl_said() { plain_log "$1" | grep -iE 'download' | tail -n 4 | cut -c 1-220 | tr '\n' '|'; }
# dl_count LOG TEXT: how many of LOG's lines have TEXT.
dl_count() { plain_log "$1" | grep -cF "$2"; }

# dl_press LOG TEXT: click the page's link TEXT with the mouse, as a person
# does, whose downloads the window's rule always lets begin (a press through
# Accessibility is measured in dl_policy), and wait up to 45 s for a
# download to end, as LOG says.
dl_press() {
  local ended
  ended="$(dl_ended "$1")"
  "$APPCTL" click-web "$PID" "$2" none left || bad "download page: its link '$2' is clicked" "no such link: $(page_text)"
  wait_for 45 dl_more "$1" "$ended" || true
}

# dl_quarantine WHAT FILE: measured, not gated: whether FILE has
# com.apple.quarantine, and what it says.
dl_quarantine() {
  local said
  if [ ! -f "$2" ]; then
    printf '  MEASURE  quarantine of %s: no file was saved to look at\n' "$1"
  elif said="$(xattr -p com.apple.quarantine "$2" 2>&1)"; then
    printf '  MEASURE  quarantine of %s: com.apple.quarantine is set: %s\n' "$1" "$said"
  else
    printf '  MEASURE  quarantine of %s: com.apple.quarantine is not set (xattr: %s); its attributes: %s\n' "$1" \
      "$(printf '%s' "$said" | sed 's/^xattr: .*: \(No such xattr\)/\1/' | head -c 160)" "$(xattr "$2" 2>&1 | tr '\n' ' ')"
  fi
}

# dl_file LOG TEXT PATH ORIGINAL WHAT OWN: press the https page's link TEXT,
# which downloads PATH, whose bytes are ORIGINAL; require the file saved in
# ~/Downloads byte for byte, the origin to have served PATH on a TLS
# connection with a certificate not shown before, and none of the
# download's own TLS challenges answered other than with Syndeo's
# authority. OWN is "asked" when WebKit asks the download itself, and then
# at least one of its challenges must have been answered so; otherwise how
# many were is measured. WHAT names the checks.
dl_file() {
  local log="$1" text="$2" path="$3" original="$4" what="$5" own="$6" saved name fresh ok_fresh answers vouched other
  dl_new >"$LOGS/downloads-new.txt"
  plain_log "$log" | grep -F "a download's TLS challenge answered" | LC_ALL=C sort >"$LOGS/downloads-answers-before.txt"
  dl_press "$log" "$text"
  saved="$(dl_since "$LOGS/downloads-new.txt")"
  name="$DOWNLOADS/$(printf '%s\n' "$saved" | head -n 1)"
  must "$([ "$(printf '%s\n' "$saved" | grep -c .)" = 1 ] && [ -f "$name" ] && cmp -s "$name" "$original" && echo yes)" \
    "$what arrives in ~/Downloads, byte for byte" "saved: $(printf '%s' "$saved" | tr '\n' '|'); the app: $(dl_said "$log")"
  fresh="$(dl_fresh_tls "$path" 2>&1)" && ok_fresh=yes || ok_fresh=no
  must "$ok_fresh" "$what came on a TLS connection of its own, with a certificate the window had not been shown ($fresh)" "$fresh"
  plain_log "$log" | grep -F "a download's TLS challenge answered" | LC_ALL=C sort |
    LC_ALL=C comm -13 "$LOGS/downloads-answers-before.txt" - >"$LOGS/downloads-answers.txt"
  answers="$(grep -c . "$LOGS/downloads-answers.txt")"
  vouched="$(grep -c "vouched for, by Syndeo's authority" "$LOGS/downloads-answers.txt")"
  other=$((answers - vouched))
  if [ "$own" = asked ]; then
    must "$([ "$vouched" -ge 1 ] && [ "$other" = 0 ] && echo yes)" \
      "$what had its own TLS challenges answered with Syndeo's authority, as its window's are: $vouched, and $other any other way" \
      "$(cut -c 1-200 "$LOGS/downloads-answers.txt" | tr '\n' '|')"
  else
    must "$([ "$other" = 0 ] && echo yes)" \
      "$what had none of its own TLS challenges answered other than with Syndeo's authority" \
      "$(cut -c 1-200 "$LOGS/downloads-answers.txt" | tr '\n' '|')"
    printf '  MEASURE  %s: the download itself was asked about its TLS %s time(s); the window answered the rest\n' "$what" "$vouched"
  fi
  dl_quarantine "$(basename "$name")" "$name"
}

# dl_links LOG T Z S: the files an https page links for downloading, and
# the redirects no window may follow, in the application running as PID,
# whose log is LOG, with the origin running over https; T, Z and S are the
# tokens in their addresses. See the top of this section.
dl_links() {
  local log="$1" t="$2" z="$3" s="$4" page saved before stopped refused
  head -c 300000 /dev/urandom >"$DL_DIR/payload-$t.bin"
  head -c 200000 /dev/urandom >"$DL_DIR/second-$t.bin"
  head -c 1000 /dev/urandom >"$DL_DIR/zoned-$t.bin"
  cat >"$DL_DIR/page-$t.html" <<EOF
<!doctype html><meta charset="utf-8"><title>Downloads test</title>
<h1>SYNDEO-DOWNLOADS-PAGE</h1>
<p><a href="/payload-$t.bin?t=$t" download="syndeo-download-$t.bin">Download the file</a></p>
<p><a href="/redirect?t=$t&amp;to=/second-$t.bin?t=$t" download="syndeo-redirected-$t.bin">Download by a redirect</a></p>
<p><a href="/redirect?t=$t&amp;to=https://example.com/?$s" download="syndeo-elsewhere-$t.html">Download from another origin</a></p>
EOF
  cat >"$DL_DIR/redirects-$t.html" <<EOF
<!doctype html><meta charset="utf-8"><title>Download redirects</title>
<h1>SYNDEO-REDIRECTS-PAGE</h1>
<p><a href="/redirect?t=$t&amp;to=http://[fe80::1%2525lo0]:$DL_HTTP/zoned-$t.bin?t=$z" download="syndeo-zoned-$t.bin">Download by a zone</a></p>
<p><a href="/redirect?t=$t&amp;to=file:///etc/hosts" download="syndeo-scheme-$t.txt">Download by another scheme</a></p>
EOF

  page="https://127.0.0.1:$DL_HTTPS/page-$t.html?t=$t"
  visit "$page" "$page" 'SYNDEO-DOWNLOADS-PAGE' \
    "download page: an https page on this Mac's loopback, its certificate issued by Syndeo's authority, opens pinned"

  # The page's own files, each on a TLS connection of its own, with a
  # certificate the window has not been shown.
  dl_file "$log" "Download the file" "/payload-$t.bin" "$DL_DIR/payload-$t.bin" \
    "downloads: a file an https page links for downloading" window
  before="$(dl_count "$log" "a download's redirect allowed")"
  dl_file "$log" "Download by a redirect" "/second-$t.bin" "$DL_DIR/second-$t.bin" \
    "downloads: a file an https page links through a redirect within its own origin" asked
  printf '  MEASURE  a download redirected within its own origin: WebKit %s the download about it\n' \
    "$([ "$(dl_count "$log" "a download's redirect allowed")" -gt "$before" ] && echo asked || echo 'did not ask')"

  # A download redirected to another origin: what it becomes, measured.
  dl_new >"$LOGS/downloads-new.txt"
  stopped="$(dl_count "$log" "a download stopped before it finished")"
  dl_press "$log" "Download from another origin"
  sleep 3
  saved="$(dl_since "$LOGS/downloads-new.txt")"
  printf '  MEASURE  a download redirected to another origin, https://example.com: %s; the download %s; the window shows %s, its bar saying "%s"\n' \
    "$([ -n "$saved" ] && echo "saved as $(printf '%s' "$saved" | tr '\n' ' ')" || echo 'nothing saved')" \
    "$([ "$(dl_count "$log" "a download stopped before it finished")" -gt "$stopped" ] && echo 'was stopped by WebKit' || echo 'was not stopped')" \
    "$(address)" "$(bar)"

  # Redirects to where no window may go.
  page="http://127.0.0.1:$DL_HTTP/redirects-$t.html?t=$t"
  visit "$page" "$page" 'SYNDEO-REDIRECTS-PAGE' "download page: an http page on this Mac's loopback opens"
  dl_new >"$LOGS/downloads-new.txt"
  before="$(dl_count "$log" "refused a download's redirect")"
  refused="$(plain_log "$log" | grep -c 'refused a page in a window.*zoned=true')"
  dl_press "$log" "Download by a zone"
  sleep 2
  saved="$(dl_since "$LOGS/downloads-new.txt")"
  must "$([ -z "$saved" ] && [ "$(dl_heard "/zoned-$t.bin")" = 0 ] && echo yes)" \
    "downloads: a download redirected to an IPv6 address with a zone is refused: nothing is saved, and the origin does not hear of it" \
    "saved: ${saved:-nothing}; the origin was asked for it $(dl_heard "/zoned-$t.bin") time(s); the app: $(dl_said "$log")"
  printf '  MEASURE  the zone was refused by %s\n' \
    "$(if [ "$(dl_count "$log" "refused a download's redirect")" -gt "$before" ]; then echo "the download's own redirect check"
    elif [ "$(plain_log "$log" | grep -c 'refused a page in a window.*zoned=true')" -gt "$refused" ]; then echo "the window's navigation policy, WebKit having made the redirect a navigation"
    else echo "neither, as the log says: $(dl_said "$log")"; fi)"
  visit "$page" "$page" 'SYNDEO-REDIRECTS-PAGE' "download page: the http page on this Mac's loopback opens again"
  dl_new >"$LOGS/downloads-new.txt"
  before="$(dl_count "$log" "refused a download's redirect")"
  refused="$(plain_log "$log" | grep -c 'refused a page in a window scheme=file')"
  dl_press "$log" "Download by another scheme"
  sleep 2
  saved="$(dl_since "$LOGS/downloads-new.txt")"
  must "$([ -z "$saved" ] && echo yes)" "downloads: a download redirected to a file: address is refused: nothing is saved" \
    "saved: $(printf '%s' "$saved" | tr '\n' '|'); the app: $(dl_said "$log")"
  printf '  MEASURE  the file: address was refused by %s\n' \
    "$(if [ "$(dl_count "$log" "refused a download's redirect")" -gt "$before" ]; then echo "the download's own redirect check"
    elif [ "$(plain_log "$log" | grep -c 'refused a page in a window scheme=file')" -gt "$refused" ]; then echo "the window's navigation policy, WebKit having made the redirect a navigation"
    else echo "WebKit, asking neither: $(dl_said "$log")"; fi)"
}

# dl_unlogged LOG PATTERN: nothing matching PATTERN, the tokens in the
# addresses downloaded from, is in LOG, the app's log and its proxy's.
dl_unlogged() {
  must "$(! grep -qE "$2" "$1" && echo yes)" "downloads: nothing of a download's address is in the app's log or its proxy's" \
    "$(grep -cE "$2" "$1") lines"
}

# dl_original LOG: the checks download-challenge-unpinned is caught by, as
# they were before the window's rule for downloads: the files an https page
# links, the redirects, and nothing of their addresses logged.
dl_original() {
  local log="$1" t z s
  dl_origin tls || return 1
  t="$(token)"; z="$(token)"; s="$(token)"
  dl_links "$log" "$t" "$z" "$s"
  dl_unlogged "$log" "$t|$z|$s"
}

# downloads_checks LOG: downloads' checks, in the application running as PID,
# whose log is LOG; see the top of this section.
downloads_checks() {
  local log="$1" t z s
  dl_origin tls || return 1
  t="$(token)"; z="$(token)"; s="$(token)"
  dl_links "$log" "$t" "$z" "$s"
  dl_policy "$log" "$t"
  dl_clear "$log" "$t"
  dl_unlogged "$log" "$t|$z|$s"
}

# The app's lines that decide a download a window is asked to let begin
# (browser_macos's judge_download).
DL_DECIDED='a download allowed: |refused a download a frame inside the page started|refused a download from an address a download may not come from|refused an automatic download: '

# dl_mark LOG: how many lines LOG has now, to look at what comes after.
dl_mark() { plain_log "$1" | wc -l | tr -d ' '; }
# dl_after LOG MARK: LOG's lines after MARK.
dl_after() { plain_log "$1" | tail -n "+$(($2 + 1))"; }
# dl_count_after LOG MARK PATTERN: how many of LOG's lines after MARK match
# PATTERN, an extended regular expression.
dl_count_after() { dl_after "$1" "$2" | grep -cE "$3"; }
# dl_decided_after LOG MARK N: at least N downloads decided after MARK.
dl_decided_after() { [ "$(dl_count_after "$1" "$2" "$DL_DECIDED")" -ge "$3" ]; }
# dl_finished_after LOG MARK N: at least N downloads finished after MARK.
dl_finished_after() { [ "$(dl_count_after "$1" "$2" 'a download finished')" -ge "$3" ]; }
# dl_placed_after LOG MARK: a download was given its place after MARK.
dl_placed_after() { [ "$(dl_count_after "$1" "$2" 'a download placed')" -ge 1 ]; }

# dl_record WHAT LOG MARK: measured, not gated: what WebKit said of each
# navigation after MARK (debug lines, which the downloads mode turns on),
# and how the window decided each download, in order, without their times.
dl_record() {
  local lines
  lines="$(dl_after "$2" "$3" | grep -E "a navigation action|$DL_DECIDED" | sed -E 's/^[^ ]+ +//; s/  +/ /g' | cut -c 1-260)"
  printf '  MEASURE  %s:\n' "$1"
  if [ -n "$lines" ]; then printf '%s\n' "$lines" | sed 's/^/             /'; else printf '             (nothing in the log)\n'; fi
}

# dl_popover WHEN: the downloads list, as its popover shows it, kept in the logs.
dl_popover() {
  "$APPCTL" downloads-list "$PID" >"$LOGS/downloads-list-$1.txt" 2>&1 || true
  cat "$LOGS/downloads-list-$1.txt"
}

# dl_click TEXT WHAT: click the page's link TEXT with the mouse, as a person
# does.
dl_click() {
  "$APPCTL" click-web "$PID" "$1" none left || bad "$2" "no link '$1' to click: $(page_text)"
}

# dl_saved_is ORIGINAL: exactly one file saved since downloads-new.txt,
# byte for byte ORIGINAL; its name, printed.
dl_saved_is() {
  local saved
  saved="$(dl_since "$LOGS/downloads-new.txt")"
  [ -n "$saved" ] && [ "$(printf '%s\n' "$saved" | grep -c .)" = 1 ] && cmp -s "$DOWNLOADS/$saved" "$1" && printf '%s\n' "$saved"
}

# dl_how CASE: how a hidden frame of dl_policy's tries to download.
dl_how() {
  case "$1" in
    b) echo "a script's click() on a link marked for downloading, on load" ;;
    c) echo "its own address set to a file, on load" ;;
    *) echo "a meta refresh to a file" ;;
  esac
}

# dl_policy LOG T: the window's rule for downloads, on pages this Mac serves
# over http with T in their addresses, in the application running as PID,
# whose log is LOG; see the top of this section.
dl_policy() {
  local begun="$SECONDS"
  dl_frames "$1" "$2"
  dl_automatic "$1" "$2"
  dl_meta "$1" "$2"
  printf '  MEASURE  the window'"'"'s rule for downloads: its checks took %s s\n' "$((SECONDS - begun))"
}

# dl_frames LOG T: dl_policy's hidden frames from another origin, which
# subframe-downloads-allowed runs alone.
dl_frames() {
  local log="$1" t="$2" page mark frames saved n f
  for f in frame-b frame-c frame-d; do
    head -c 20000 /dev/urandom >"$DL_DIR/$f-$t.bin"
  done
  cat >"$DL_DIR/frame-b-$t.html" <<EOF
<!doctype html><meta charset="utf-8"><title>b</title>
<a id="f" href="/frame-b-$t.bin?t=$t" download="syndeo-frame-b-$t.bin">f</a>
<script>addEventListener('load', function () { document.getElementById('f').click(); });</script>
EOF
  cat >"$DL_DIR/frame-c-$t.html" <<EOF
<!doctype html><meta charset="utf-8"><title>c</title>
<script>addEventListener('load', function () { location.href = '/frame-c-$t.bin?t=$t'; });</script>
EOF
  cat >"$DL_DIR/frame-d-$t.html" <<EOF
<!doctype html><meta charset="utf-8"><title>d</title>
<meta http-equiv="refresh" content="0; url=/frame-d-$t.bin?t=$t">
EOF
  for f in b c d; do
    # The frame from another origin: localhost, the page 127.0.0.1.
    cat >"$DL_DIR/frames-$f-$t.html" <<EOF
<!doctype html><meta charset="utf-8"><title>A hidden frame</title>
<h1>SYNDEO-FRAME-$f-PAGE</h1>
<iframe hidden src="http://localhost:$DL_HTTP/frame-$f-$t.html?t=$t"></iframe>
EOF
  done

  # A hidden frame from another origin, trying to download as it loads: by
  # a script's click() on a link marked for downloading (b), by setting its
  # own address to a file (c), and by a meta refresh to one (d).
  dl_new >"$LOGS/downloads-new.txt"
  frames="$(dl_mark "$log")"
  for f in b c d; do
    mark="$(dl_mark "$log")"
    page="http://127.0.0.1:$DL_HTTP/frames-$f-$t.html?t=$t"
    visit "$page" "$page" "SYNDEO-FRAME-$f-PAGE" "download page: a page with a hidden frame from another origin opens ($f)"
    # Until the window is asked, or the origin has served the file and the
    # window has had time to be asked.
    wait_for 8 dl_decided_after "$log" "$mark" 1 || true
    sleep 2
    dl_record "($f, in a hidden frame from another origin) $(dl_how "$f"); the origin was asked for the file $(dl_heard "/frame-$f-$t.bin") time(s)" "$log" "$mark"
  done
  saved="$(dl_since "$LOGS/downloads-new.txt")"
  n="$(dl_count_after "$log" "$frames" 'refused a download a frame inside the page started')"
  must "$([ -z "$saved" ] && [ "$n" -ge 1 ] && [ "$(dl_count_after "$log" "$frames" 'a download allowed: ')" = 0 ] && echo yes)" \
    "downloads: a hidden cross-origin iframe that tries to download on load saves nothing, by a script's click(), its own address or a meta refresh; the log says each that reached the window was refused as a frame's ($n)" \
    "saved: $(printf '%s' "$saved" | tr '\n' '|'); the app: $(dl_after "$log" "$frames" | grep -E "$DL_DECIDED" | sed -E 's/^[^ ]+ +//' | cut -c 1-160 | tr '\n' '|')"
}

# dl_automatic LOG T: dl_policy's page trying three automatic downloads, and
# what the person asks for on it, which automatic-downloads-unlimited runs
# alone.
dl_automatic() {
  local log="$1" t="$2" page mark saved n f
  local blocked=$'syndeo.download-detail\tBlocked: this page tried to download more files'
  for f in auto-1 auto-2 auto-3 person plain pressed; do
    head -c 20000 /dev/urandom >"$DL_DIR/$f-$t.bin"
  done
  cat >"$DL_DIR/auto-$t.html" <<EOF
<!doctype html><meta charset="utf-8"><title>Automatic downloads</title>
<h1>SYNDEO-AUTOMATIC-PAGE</h1>
<p><a id="one" href="/auto-1-$t.bin?t=$t" download="syndeo-auto-1-$t.bin">first</a>
<a id="two" href="/auto-2-$t.bin?t=$t" download="syndeo-auto-2-$t.bin">second</a></p>
<p><a href="/person-$t.bin?t=$t" download="syndeo-person-$t.bin">Download it yourself</a></p>
<p><a href="/plain-$t.bin?t=$t">A file by a plain link</a></p>
<p><a href="/pressed-$t.bin?t=$t" download="syndeo-pressed-$t.bin">Press it to download</a></p>
<script>
addEventListener('load', function () {
  document.getElementById('one').click();
  setTimeout(function () {
    document.getElementById('two').dispatchEvent(new MouseEvent('click',
      { bubbles: true, cancelable: true, view: window, button: 0, buttons: 1, detail: 1 }));
  }, 800);
  setTimeout(function () { location.href = '/auto-3-$t.bin?t=$t'; }, 1600);
});
</script>
EOF

  # A page trying three automatic downloads as it loads: a script's click()
  # on a link marked for downloading, a click it makes up as a MouseEvent,
  # and its address set to a file.
  dl_new >"$LOGS/downloads-new.txt"
  mark="$(dl_mark "$log")"
  page="http://127.0.0.1:$DL_HTTP/auto-$t.html?t=$t"
  visit "$page" "$page" 'SYNDEO-AUTOMATIC-PAGE' "download page: a page that tries three automatic downloads as it loads opens"
  wait_for 15 dl_decided_after "$log" "$mark" 3 || true
  wait_for 10 dl_finished_after "$log" "$mark" 1 || true
  sleep 1
  saved="$(dl_since "$LOGS/downloads-new.txt")"
  n="$(dl_count_after "$log" "$mark" 'refused an automatic download: ')"
  must "$(dl_saved_is "$DL_DIR/auto-1-$t.bin" >/dev/null && [ "$n" -ge 2 ] && echo yes)" \
    "downloads: a page that tries three automatic downloads on load saves one, its first, and the log says the others were refused as automatic ($n)" \
    "saved: $(printf '%s' "$saved" | tr '\n' '|'); the app: $(dl_after "$log" "$mark" | grep -E "$DL_DECIDED" | sed -E 's/^[^ ]+ +//' | cut -c 1-160 | tr '\n' '|')"
  must "$(dl_popover blocked | grep -qxF "$blocked" && echo yes)" \
    "downloads: a page that tries three automatic downloads on load: the downloads list shows them blocked, saying \"Blocked: this page tried to download more files\"" \
    "the list: $(tr '\n\t' '| ' <"$LOGS/downloads-list-blocked.txt" | head -c 400)"
  dl_record "(b, b2, c) on a page the person opened, in order: a script's click() on a link marked for downloading, a MouseEvent the script made up, its address set to a file" "$log" "$mark"

  # What the person asks for, on that page, whose automatic download is
  # spent: a link marked for downloading they click, and a plain link to a
  # file; and, measured, one pressed through Accessibility.
  dl_new >"$LOGS/downloads-new.txt"
  mark="$(dl_mark "$log")"
  dl_click "Download it yourself" "downloads: a person's click on a link marked for downloading"
  wait_for 20 dl_finished_after "$log" "$mark" 1 || true
  must "$(dl_saved_is "$DL_DIR/person-$t.bin" >/dev/null && echo yes)" \
    "downloads: a person's click on a link marked for downloading saves the file, byte for byte, on a page whose automatic download is spent" \
    "saved: $(dl_since "$LOGS/downloads-new.txt" | tr '\n' '|'); the app: $(dl_said "$log")"
  dl_record "(a) a person's click with the mouse on a link marked for downloading" "$log" "$mark"
  dl_new >"$LOGS/downloads-new.txt"
  mark="$(dl_mark "$log")"
  dl_click "A file by a plain link" "downloads: a person's click on a plain link to a file"
  wait_for 20 dl_finished_after "$log" "$mark" 1 || true
  must "$(dl_saved_is "$DL_DIR/plain-$t.bin" >/dev/null && echo yes)" \
    "downloads: a person's click on a plain link to a file saves it, byte for byte, on that page" \
    "saved: $(dl_since "$LOGS/downloads-new.txt" | tr '\n' '|'); the app: $(dl_said "$log")"
  dl_record "(a) a person's click with the mouse on a plain link to a file" "$log" "$mark"
  dl_new >"$LOGS/downloads-new.txt"
  mark="$(dl_mark "$log")"
  "$APPCTL" press-web "$PID" "Press it to download" || true
  wait_for 10 dl_decided_after "$log" "$mark" 1 || true
  sleep 2
  printf '  MEASURE  (a) a link marked for downloading pressed through Accessibility (AXPress, as VoiceOver presses it), on that page: %s\n' \
    "$([ -n "$(dl_since "$LOGS/downloads-new.txt")" ] && echo 'saved' || echo 'nothing saved')"
  dl_record "(a) pressed through Accessibility" "$log" "$mark"
}

# dl_meta LOG T: dl_policy's meta refresh to a file, measured.
dl_meta() {
  local log="$1" t="$2" page mark
  head -c 20000 /dev/urandom >"$DL_DIR/meta-$t.bin"
  cat >"$DL_DIR/meta-$t.html" <<EOF
<!doctype html><meta charset="utf-8"><title>A meta refresh</title>
<meta http-equiv="refresh" content="1; url=/meta-$t.bin?t=$t">
<h1>SYNDEO-META-PAGE</h1>
EOF

  # A meta refresh to a file, on a page the person opened: measured.
  dl_new >"$LOGS/downloads-new.txt"
  mark="$(dl_mark "$log")"
  page="http://127.0.0.1:$DL_HTTP/meta-$t.html?t=$t"
  visit "$page" "$page" 'SYNDEO-META-PAGE' "download page: a page with a meta refresh to a file opens"
  wait_for 10 dl_decided_after "$log" "$mark" 1 || true
  sleep 2
  printf '  MEASURE  (d) a meta refresh to a file, on a page the person opened: %s\n' \
    "$([ -n "$(dl_since "$LOGS/downloads-new.txt")" ] && echo 'saved, as its one automatic download' || echo 'nothing saved')"
  dl_record "(d) a meta refresh to a file" "$log" "$mark"
}

# dl_slow_stopped PATH: the origin logged that the client went away before
# the last byte of PATH, its slow file.
dl_slow_stopped() {
  python3 -I -c 'import json, sys
sys.exit(0 if any(e.get("path") == sys.argv[2] and e.get("slow") == "stopped" for e in map(json.loads, open(sys.argv[1], encoding="utf-8"))) else 1)' \
    "$LOGS/downloads-origin.jsonl" "$1"
}

# dl_clear LOG T: Clear Browsing Data and the downloads, on a page this Mac
# serves over http with T in its address, in the application running as
# PID, whose log is LOG; see the top of this section.
dl_clear() {
  local log="$1" t="$2" page mark listed kept stopped=no begun="$SECONDS" tab=$'\t'
  head -c 30000 /dev/urandom >"$DL_DIR/kept-$t.bin"
  head -c 6000000 /dev/urandom >"$DL_DIR/slow-$t.bin"
  cat >"$DL_DIR/clear-$t.html" <<EOF
<!doctype html><meta charset="utf-8"><title>Downloads to clear</title>
<h1>SYNDEO-CLEAR-PAGE</h1>
<p><a href="/kept-$t.bin?t=$t" download="syndeo-kept-$t.bin">Download one to keep</a></p>
<p><a href="/slow-$t.bin?t=$t" download="syndeo-slow-$t.bin">Download one slowly</a></p>
EOF
  page="http://127.0.0.1:$DL_HTTP/clear-$t.html?t=$t"
  visit "$page" "$page" 'SYNDEO-CLEAR-PAGE' "download page: a page with a file to keep and a slow one opens"

  # One finished, and one still coming in.
  dl_new >"$LOGS/downloads-new.txt"
  mark="$(dl_mark "$log")"
  dl_click "Download one to keep" "downloads: before Clear Browsing Data, a file downloaded"
  wait_for 20 dl_finished_after "$log" "$mark" 1 || true
  kept="$(dl_saved_is "$DL_DIR/kept-$t.bin")"
  must "$([ -n "$kept" ] && echo yes)" "downloads: before Clear Browsing Data, a file is downloaded, byte for byte" \
    "saved: $(dl_since "$LOGS/downloads-new.txt" | tr '\n' '|'); the app: $(dl_said "$log")"
  dl_new >"$LOGS/downloads-before-slow.txt"
  mark="$(dl_mark "$log")"
  dl_click "Download one slowly" "downloads: before Clear Browsing Data, a slow file"
  wait_for 15 dl_placed_after "$log" "$mark" || true
  sleep 2
  printf '  MEASURE  a download still coming in, in ~/Downloads: %s; the origin was asked for it %s time(s)\n' \
    "$(dl_since "$LOGS/downloads-before-slow.txt" | while IFS= read -r f; do printf '%s, %s bytes so far; ' "$f" "$(wc -c <"$DOWNLOADS/$f" | tr -d ' ')"; done)" \
    "$(dl_heard "/slow-$t.bin")"
  listed="$(dl_popover before-clear)"
  # The finished one by its name, the one coming in by how far it has got:
  # "N of M".
  must "$([ -n "$kept" ] && printf '%s\n' "$listed" | grep -qxF "syndeo.download-name${tab}$kept" &&
    printf '%s\n' "$listed" | grep -qE "^syndeo.download-detail${tab}[0-9.]+ [KMG]?B of " &&
    ! dl_slow_stopped "/slow-$t.bin" && echo yes)" \
    "downloads: before Clear Browsing Data, the downloads list shows the download finished and the one still coming in" \
    "the list: $(printf '%s' "$listed" | tr '\n\t' '| ' | head -c 400); the slow one $(dl_slow_stopped "/slow-$t.bin" && echo 'had already stopped' || echo 'was coming in')"

  # Clear Browsing Data, as a person asks for it.
  settings_open "clearing downloads"
  if "$APPCTL" press "$PID" syndeo.clear; then ok "Settings > Clear Browsing Data… is pressed (downloads)"; else bad "Clear Browsing Data… (downloads)" "no button to press"; fi
  if wait_for 10 "$APPCTL" press "$PID" syndeo.clear-confirm; then ok "and asks first; Clear is pressed (downloads)"; else bad "Clear Browsing Data (downloads)" "no Clear in a sheet to press"; fi
  if wait_for 40 sh -c '"$1" value "$2" syndeo.clear-status | grep -q "^Browsing data cleared"' _ "$APPCTL" "$PID"; then
    ok "Settings says the browsing data is cleared (downloads)"
  else
    bad "Clear Browsing Data (downloads)" "Settings says: $("$APPCTL" value "$PID" syndeo.clear-status)"
  fi
  settings_close "after clearing downloads"
  wait_for 10 dl_slow_stopped "/slow-$t.bin" && stopped=yes
  # Time for anything still to arrive, were it still coming.
  sleep 3
  must "$([ "$stopped" = yes ] && [ "$(dl_new)" = "$(cat "$LOGS/downloads-before-slow.txt")" ] && echo yes)" \
    "downloads: Clear Browsing Data cancels the download still coming in: the origin sees it stop, and nothing of it is left in ~/Downloads, partial or whole" \
    "the origin $([ "$stopped" = yes ] && echo 'saw it stop' || echo 'did not see it stop'); new in ~/Downloads since: $(dl_new | LC_ALL=C comm -13 "$LOGS/downloads-before-slow.txt" - | tr '\n' '|'); the app: $(dl_said "$log")"
  must "$([ -n "$kept" ] && cmp -s "$DOWNLOADS/$kept" "$DL_DIR/kept-$t.bin" && echo yes)" \
    "downloads: Clear Browsing Data leaves the files already downloaded in ~/Downloads, byte for byte" "$(ls -l "$DOWNLOADS/$kept" 2>&1)"
  listed="$(dl_popover after-clear)"
  must "$(printf '%s\n' "$listed" | grep -q '^syndeo.downloads-none' && ! printf '%s\n' "$listed" | grep -q '^syndeo.download-' && echo yes)" \
    "downloads: Clear Browsing Data empties the downloads list: it says nothing has been downloaded" \
    "the list: $(printf '%s' "$listed" | tr '\n\t' '| ' | head -c 400)"
  printf '  MEASURE  Clear Browsing Data, as the app logs it: %s\n' \
    "$(dl_after "$log" "$mark" | grep -E 'downloads cleared|partial file' | sed -E 's/^[^ ]+ +//; s/  +/ /g' | cut -c 1-200 | tr '\n' '|')"
  printf '  MEASURE  Clear Browsing Data and the downloads: its checks took %s s\n' "$((SECONDS - begun))"
}

# dl_leftover: nothing of the application left running for the next step.
dl_leftover() {
  if ! no_app; then
    bad "the application is gone at the end" "still running: $("$APPCTL" pids "$ID" | tr '\n' ' ')"
    pkill -x Syndeo 2>/dev/null || true
    pkill -x syndeo-proxy 2>/dev/null || true
  fi
}

# downloads APP: see the top of this section.
downloads() {
  local app
  [ -d "${1:-}" ] || { say "usage: $0 downloads <Syndeo.app>"; exit 2; }
  app="$(cd "$1" && pwd -P)"
  no_app || { say "refusing: $ID is already running"; exit 2; }
  printf "\ndownloads, in a person's window: %s\n" "$app"
  security dump-trust-settings >"$LOGS/trust-before-downloads.txt" 2>&1 || true
  dl_snapshot
  # What WebKit says of every navigation, logged at debug for
  # syndeo_app::navigation alone, for dl_policy's record; every other
  # line as the app and its proxy log by default.
  OPEN_ENV=(--env "SYNDEO_LOG=syndeo_app=info,syndeo_webkit=info,syndeo_proxy=info,syndeo_net=info,syndeo_app::navigation=debug")
  if started "$app" downloads; then
    OPEN_ENV=()
    helper_of "$app" downloads
    browses downloads
    downloads_checks "$LOGS/app-downloads.stderr"
    stopped downloads
  fi
  OPEN_ENV=()
  dl_origin_stop
  dl_leftover
  dl_put_back
  security dump-trust-settings >"$LOGS/trust-after-downloads.txt" 2>&1 || true
  must "$(cmp -s "$LOGS/trust-before-downloads.txt" "$LOGS/trust-after-downloads.txt" && echo yes)" "the user's trust settings are as they were" \
    "$(diff "$LOGS/trust-before-downloads.txt" "$LOGS/trust-after-downloads.txt" | head -5)"
  printf '\n%d failed\n' "$fails"
  [ "$fails" = 0 ]
}

# agents_downloads LOG: agent-downloads' checks, with agents on and ci-agent
# allowed for the session, in the application whose log is LOG.
agents_downloads() {
  local log="$1" t page out st tab link begun refused frames
  dl_origin || return 1
  t="$(token)"
  head -c 100000 /dev/urandom >"$DL_DIR/agent-$t.bin"
  cat >"$DL_DIR/agent-$t.html" <<EOF
<!doctype html><meta charset="utf-8"><title>Agent downloads</title>
<h1>SYNDEO-AGENT-DOWNLOADS-PAGE</h1>
<p><a href="/agent-$t.bin?t=$t" download="syndeo-agent-$t.bin">Download it</a></p>
EOF
  page="http://127.0.0.1:$DL_HTTP/agent-$t.html?t=$t"
  begun="$(plain_log "$log" | grep -c 'a download begun')"
  refused="$(plain_log "$log" | grep -c "refused a download in an agent's tab")"
  dl_new >"$LOGS/downloads-new.txt"
  out="$LOGS/agent-dl-open.json"
  agent "$out" "{\"cmd\":\"open\",\"url\":\"$page\"}"
  tab="$(answered "$out" result.tab)"
  must "$([ -n "$tab" ] && [ "$(answered "$out" result.title)" = 'Agent downloads' ] && echo yes)" \
    "agent: a page with a file to download opens in a tab of the agent's" "$(head -c 300 "$out")"
  # Its window in front: no Downloads button in its sidebar.
  agent "$LOGS/agent-dl-select.json" "{\"cmd\":\"select\",\"tab\":${tab:-1}}"
  "$APPCTL" activate "$PID" >/dev/null || true
  sleep 1
  frames="$("$APPCTL" frames "$PID" 'Controlled by “ci-agent”' 2>&1)"
  printf '%s\n' "$frames" >"$LOGS/agent-dl-frames.txt"
  must "$(printf '%s\n' "$frames" | grep -q '^page ' && printf '%s\n' "$frames" | grep -q '^indicator ' &&
    ! printf '%s\n' "$frames" | grep -q '^downloads ' && echo yes)" \
    "agent downloads: the agent's window has no Downloads button in its sidebar, the person's downloads not being its to see" \
    "$(tr '\n' ';' <"$LOGS/agent-dl-frames.txt" | head -c 400)"

  out="$LOGS/agent-dl-goto.json"
  agent "$out" "{\"cmd\":\"goto\",\"tab\":${tab:-1},\"url\":\"http://127.0.0.1:$DL_HTTP/agent-$t.bin?t=$t\"}"
  st=$?
  must "$([ "$st" = 1 ] && [ "$(code_of "$out")" = refused ] && answered "$out" error.message | grep -qF 'downloads are not allowed for agents' && echo yes)" \
    "agent downloads: the agent's goto to a file is refused, and it is told downloads are not allowed for agents" "exit $st: $(head -c 300 "$out")"
  out="$LOGS/agent-dl-wait.json"
  agent "$out" "{\"cmd\":\"wait\",\"tab\":${tab:-1},\"timeout_ms\":10000}"
  must "$([ "$(answered "$out" result.loaded)" = true ] && [ "$(answered "$out" result.url)" = "$page" ] && echo yes)" \
    "agent: and its tab's page is as it was, its next wait told nothing more" "$(head -c 300 "$out")"

  agent "$LOGS/agent-dl-snapshot.json" "{\"cmd\":\"snapshot\",\"tab\":${tab:-1}}"
  link="$(driver ref "$LOGS/agent-dl-snapshot.json" link 'Download it')"
  must "$([ -n "$link" ] && echo yes)" "agent: its snapshot lists the page's link to download, with a reference" \
    "$(head -c 300 "$LOGS/agent-dl-snapshot.json")"
  agent "$LOGS/agent-dl-click.json" "{\"cmd\":\"click\",\"tab\":${tab:-1},\"ref\":\"${link:-e0}\"}"
  sleep 1
  out="$LOGS/agent-dl-click-wait.json"
  agent "$out" "{\"cmd\":\"wait\",\"tab\":${tab:-1},\"timeout_ms\":15000}"
  st=$?
  must "$([ "$st" = 1 ] && [ "$(code_of "$out")" = refused ] && answered "$out" error.message | grep -qF 'downloads are not allowed for agents' && echo yes)" \
    "agent downloads: a link marked for downloading that the agent clicks is refused, and its wait says so" \
    "click: $(head -c 160 "$LOGS/agent-dl-click.json"); wait: exit $st: $(head -c 300 "$out")"

  sleep 2
  must "$([ -z "$(dl_since "$LOGS/downloads-new.txt")" ] && echo yes)" "agent downloads: nothing is saved in ~/Downloads" \
    "saved: $(dl_since "$LOGS/downloads-new.txt" | tr '\n' '|')"
  must "$([ "$(plain_log "$log" | grep -c 'a download begun')" = "$begun" ] &&
    [ "$(plain_log "$log" | grep -c "refused a download in an agent's tab")" -ge "$((refused + 2))" ] && echo yes)" \
    "agent downloads: no download began, and the log says each was refused in an agent's tab" "the app: $(dl_said "$log")"
  must "$(! grep -qF "$t" "$log" && echo yes)" "agent: nothing of the addresses it opened is in the app's log" "$(grep -cF "$t" "$log") lines"
}

# agent_downloads APP: see the top of this section.
agent_downloads() {
  local app
  [ -d "${1:-}" ] || { say "usage: $0 agent-downloads <Syndeo.app>"; exit 2; }
  app="$(cd "$1" && pwd -P)"
  no_app || { say "refusing: $ID is already running"; exit 2; }
  agent_paths "$app"
  printf "\nan agent's tab downloads nothing: %s\n" "$app"
  security dump-trust-settings >"$LOGS/trust-before-agent-downloads.txt" 2>&1 || true
  defaults delete "$ID" AgentControl >/dev/null 2>&1 || true
  dl_snapshot
  if started "$app" agent-downloads; then
    helper_of "$app" agent-downloads
    browses agent-downloads
    agents_on
    agents_approval
    agents_downloads "$LOGS/app-agent-downloads.stderr"
    stopped agent-downloads
  fi
  dl_origin_stop
  dl_leftover
  dl_put_back
  defaults delete "$ID" AgentControl >/dev/null 2>&1 || true
  security dump-trust-settings >"$LOGS/trust-after-agent-downloads.txt" 2>&1 || true
  must "$(cmp -s "$LOGS/trust-before-agent-downloads.txt" "$LOGS/trust-after-agent-downloads.txt" && echo yes)" "the user's trust settings are as they were" \
    "$(diff "$LOGS/trust-before-agent-downloads.txt" "$LOGS/trust-after-agent-downloads.txt" | head -5)"
}

# ------------------------------------------------------------ the sidebar

# How many tabs sidebar gates with, and the most it opens: the start
# page's tab, and a page in each of the others.
SIDEBAR_GATE=30
SIDEBAR_MOST=50
# The most the app's physical footprint may grow, in MB, from one tab to
# SIDEBAR_GATE, each visited. Measured on macos-15 runners, whose window was
# 1024 by 681 points at 1x: the sidebar's rows fixed and the backdrop a
# CAGradientLayer, 61.4 (run 42542418306) and 59.5 (42542420916); the same,
# with the backdrop drawing itself as it did before, a bitmap of the window
# kept for every tab visited, 139.0 (42545865986, 2.7 MB a tab); PR #70 as
# reviewed, 1012 or more (42542415907). Midway, with 39 MB either side.
SIDEBAR_GROWTH=100
# The footprint with one tab, which the growth is measured from.
SIDEBAR_ONE=''

# sidebar_pages: a page for each tab but the start page's, sidebar-1.html
# on, served by the loopback origin, each titled "Sidebar page I".
sidebar_pages() {
  local i
  origin || return 1
  for i in $(seq 1 "$((SIDEBAR_MOST - 1))"); do
    printf '<!doctype html><meta charset="utf-8"><title>Sidebar page %s</title><h1>SYNDEO-SIDEBAR-%s</h1>\n' "$i" "$i" >"$LOGS/origin/sidebar-$i.html"
  done
}

# footprint_mb PID: the process's physical footprint, in MB: what Activity
# Monitor calls its Memory (proc_pid_rusage's ri_phys_footprint), which
# needs no task port, so it can be read for a hardened process.
footprint_mb() {
  python3 -I -c '
import ctypes, sys
class Usage(ctypes.Structure):
    _fields_ = [("uuid", ctypes.c_uint8 * 16)] + [(name, ctypes.c_uint64) for name in (
        "user_time", "system_time", "pkg_idle_wkups", "interrupt_wkups", "pageins",
        "wired_size", "resident_size", "phys_footprint")] + [("rest", ctypes.c_uint64 * 48)]
usage = Usage()
if ctypes.CDLL("/usr/lib/libproc.dylib").proc_pid_rusage(int(sys.argv[1]), 4, ctypes.byref(usage)) != 0:
    sys.exit(1)
print("%.1f" % (usage.phys_footprint / 1048576))' "$1"
}

# sidebar_field LOG FIELD: FIELD (held, alive, made, …) of the last
# "sidebar rows" line the app logged.
sidebar_field() { plain_log "$1" | grep 'sidebar rows' | tail -n 1 | grep -oE "(^| )$2=[0-9]+" | cut -d= -f2; }
# sidebar_made LOG: the rows the app says it made, all told.
sidebar_made() { plain_log "$1" | grep 'sidebar rows' | grep -oE ' made=[0-9]+' | cut -d= -f2 | awk '{ s += $1 } END { print s + 0 }'; }
# sidebar_titles N: the titles the window in front should list, with N
# pages open: the start page's tab, the pages', and New Tab, each then "|".
sidebar_titles() {
  local i
  printf 'Welcome to Syndeo|'
  for i in $(seq 1 "$1"); do printf 'Sidebar page %s|' "$i"; done
  printf 'New Tab|'
}

# sidebar_round APP LOG FROM TO: pages FROM to TO, each asked for by another
# application, so each opens in a tab in front, TO + 1 tabs with the start
# page's; then every tab visited by its row; then the rows checked, if that
# is the gate's number of tabs; then the footprint.
sidebar_round() {
  local app="$1" log="$2" from="$3" to="$4" i want listed all held alive made started now grown missed=0 out="$LOGS/sidebar.txt"
  started=$SECONDS
  for i in $(seq "$from" "$to"); do
    open -a "$app" "http://127.0.0.1:$ORIGIN_PORT/sidebar-$i.html" || bad "sidebar tabs: page $i" "open -a failed"
  done
  opens "$log" "$((to + 1))" "sidebar tabs: pages $from to $to each open in a tab: $((to + 1)) tabs"
  if wait_for 60 sh -c '"$1" ids "$2" syndeo.sidebar-tab | cut -f2 | grep -qx "Sidebar page $3"' _ "$APPCTL" "$PID" "$to"; then
    ok "sidebar tabs: the last, Sidebar page $to, has its row"
  else
    bad "sidebar tabs: the last, Sidebar page $to, has its row" "rows: $("$APPCTL" ids "$PID" syndeo.sidebar-tab | cut -f2 | tail -n 3 | tr '\n' '|')"
  fi
  printf '  MEASURE  sidebar: pages %s to %s opened in %s s\n' "$from" "$to" "$((SECONDS - started))" | tee -a "$out"
  started=$SECONDS
  for i in $(seq 1 "$((to + 1))"); do
    if [ "$i" = 1 ]; then want='Welcome to Syndeo'; else want="Sidebar page $((i - 1))"; fi
    if ! "$APPCTL" press-nth "$PID" syndeo.sidebar-tab "$i" >/dev/null; then
      missed=$((missed + 1))
      printf '    row %s, %s, could not be pressed: %s rows\n' "$i" "$want" "$("$APPCTL" ids "$PID" syndeo.sidebar-tab | wc -l | tr -d ' ')"
    elif ! wait_for 15 sh -c '[ "$("$1" titles "$2" | head -n 1)" = "$3" ]' _ "$APPCTL" "$PID" "$want"; then
      missed=$((missed + 1))
      printf '    row %s did not bring %s to the front: %s is\n' "$i" "$want" "$("$APPCTL" titles "$PID" | head -n 1)"
    fi
  done
  must "$([ "$missed" = 0 ] && echo yes)" "sidebar tabs: each of the $((to + 1)) tabs comes to the front by its row, in turn" "$missed did not"
  printf '  MEASURE  sidebar: %s tabs visited in %s s\n' "$((to + 1))" "$((SECONDS - started))" | tee -a "$out"

  if [ "$((to + 1))" = "$SIDEBAR_GATE" ]; then
    want="$(sidebar_titles "$to")"
    listed="$("$APPCTL" ids "$PID" syndeo.sidebar-tab | cut -f2 | tr '\n' '|')"
    must "$([ "$listed" = "$want" ] && echo yes)" "sidebar tabs: the window in front lists the $((to + 1)) tabs in order, then New Tab" "it lists: $listed"
    "$APPCTL" count-ids "$PID" syndeo.sidebar-tab >"$LOGS/sidebar-ax-windows.txt" 2>&1
    all="$(awk -F'\t' '$1 == "total" { print $2 }' "$LOGS/sidebar-ax-windows.txt")"
    must "$([ "$all" = "$((to + 2))" ] && echo yes)" "sidebar tabs: Accessibility finds those $((to + 2)) rows and no other, in every window it has" \
      "$(tr '\t\n' ' ;' <"$LOGS/sidebar-ax-windows.txt")"
    held="$(sidebar_field "$log" held)"
    alive="$(sidebar_field "$log" alive)"
    made="$(sidebar_made "$log")"
    printf '  MEASURE  sidebar: %s tabs: rows held %s, existing %s, made %s all told\n' "$((to + 1))" "${held:-?}" "${alive:-?}" "$made" | tee -a "$out"
    must "$([ "$held" = "$((to + 1))" ] && echo yes)" "sidebar rows: the app holds $((to + 1)) tabs' rows, one a tab, in the window in front alone, not one in each window" \
      "it holds ${held:-none}; last: $(plain_log "$log" | grep 'sidebar rows' | tail -n 1)"
    must "$([ -n "$alive" ] && [ "$alive" -lt "$((2 * (to + 1)))" ] && echo yes)" "sidebar rows: under $((2 * (to + 1))) rows exist, New Tab's included: N, not N²" "${alive:-none} exist"
    must "$([ "$made" = "$((to + 1))" ] && echo yes)" "sidebar rows: each tab's row was made once, none again when a tab came to the front" "$made made"
  fi

  sleep 5
  for i in 1 2 3; do
    now="$(footprint_mb "$PID")"
    printf '  MEASURE  sidebar memory: %s tabs, each visited: footprint %s MB (sample %s)\n' "$((to + 1))" "$now" "$i" | tee -a "$out"
    [ "$i" = 3 ] || sleep 2
  done
  footprint -p "$PID" >"$LOGS/sidebar-footprint-$((to + 1)).txt" 2>&1 || true
  if [ "$((to + 1))" = "$SIDEBAR_GATE" ]; then
    grown="$(awk -v a="$SIDEBAR_ONE" -v b="$now" 'BEGIN { if (a == "" || b == "") exit 1; printf "%.1f", b - a }')"
    must "$([ -n "$grown" ] && awk -v g="$grown" -v c="$SIDEBAR_GROWTH" 'BEGIN { exit !(g < c) }' && echo yes)" \
      "sidebar memory: from one tab to $SIDEBAR_GATE, each visited, the app's footprint grew under $SIDEBAR_GROWTH MB: no bitmap of the window kept behind each tab" \
      "it grew ${grown:-an unknown amount}, from ${SIDEBAR_ONE:-?} MB to ${now:-?} MB"
  fi
}

# sidebar_rounds APP LOG LAST: from the start page alone, rounds to 10 tabs,
# then to the gate's, then to LAST tabs.
sidebar_rounds() {
  local app="$1" log="$2" last="$3" out="$LOGS/sidebar.txt"
  sidebar_pages || return 1
  arrive "" 'Welcome to Syndeo' "sidebar tabs: the window shows the start page"
  sleep 3
  SIDEBAR_ONE="$(footprint_mb "$PID")"
  printf '  MEASURE  sidebar memory: 1 tab: footprint %s MB\n' "$SIDEBAR_ONE" | tee -a "$out"
  footprint -p "$PID" >"$LOGS/sidebar-footprint-1.txt" 2>&1 || true
  sidebar_round "$app" "$log" 1 9
  sidebar_round "$app" "$log" 10 "$((SIDEBAR_GATE - 1))"
  [ "$last" -gt "$SIDEBAR_GATE" ] && sidebar_round "$app" "$log" "$SIDEBAR_GATE" "$((last - 1))"
  return 0
}

# Two spaces, for sidebar_spaces: the first current, with a folder in it,
# and the second empty. Written before the app opens and taken away once it
# has quit.
SIDEBAR_SPACES='{"spaces":[{"id":1,"name":"Sidebar home","hue":0,"icon":""},{"id":2,"name":"Sidebar away","hue":1,"icon":""}],"folders":[{"id":3,"name":"Sidebar folder","space":1,"collapsed":false}],"current":1,"next_id":4}'

# spaces_rows: the front window's sidebar rows, New Tab's included, on one
# line, each title then "|", the tab in front's marked "*".
spaces_rows() { "$APPCTL" rows "$PID" | awk -F'\t' '{ printf "%s%s|", ($1 == "front" ? "*" : ""), $5 }'; }

# spaces_shown ROWS NAME OTHER: the front window's sidebar lists exactly
# ROWS, as spaces_rows prints them, under the space's name NAME, and says
# nothing of OTHER, the other space's name.
spaces_shown() {
  local tree
  [ "$(spaces_rows)" = "$1" ] || return 1
  tree="$("$APPCTL" front-tree "$PID")"
  printf '%s' "$tree" | grep -qF "$2" && ! printf '%s' "$tree" | grep -qF "$3"
}

# spaces_see WHAT ROWS NAME OTHER: within 10 s, spaces_shown ROWS NAME
# OTHER; WHAT passes or fails by it, and so does this.
spaces_see() {
  if wait_for 10 spaces_shown "$2" "$3" "$4"; then
    ok "$1"
  else
    bad "$1" "it lists: $(spaces_rows); it says: $("$APPCTL" front-tree "$PID" | grep -oE 'Sidebar (home|away)' | sort -u | tr '\n' ' ')"
    return 1
  fi
}

# spaces_held LOG N: the app last logged that it holds N tabs' rows.
spaces_held() { [ "$(sidebar_field "$1" held)" = "$2" ]; }

# spaces_everywhere NAME OTHER: every window Accessibility has, the tab in
# front of each tab group, says NAME and none says OTHER.
spaces_everywhere() {
  local tree
  tree="$("$APPCTL" ax-tree "$PID")"
  printf '%s' "$tree" | grep -qF "$1" && ! printf '%s' "$tree" | grep -qF "$2"
}

# sidebar_spaces APP LOG: the sidebar as the person changes spaces, in the
# app running with SIDEBAR_SPACES and no session. In CI 43092994068 and
# 43101278032 the new tab of an empty space showed an empty list, no space's
# name, no row and no New Tab, for as long as was looked (10 s): the rows
# of the space left, handed to its sidebar and in no list there, were taken
# out of that list, and AppKit's exception stopped the refresh. The start
# page's tab goes to Sidebar page 1, and Sidebar page 2 opens beside it, as
# another application asks, in the first space. Then:
#   spaces: Next Space, into the empty second space, opens a tab there, whose
#           sidebar shows that space's name, its row, in front, and New Tab;
#   spaces: Previous Space shows the first space's name, its two tabs, the
#           first in front, and New Tab;
#   spaces: File > New Window opens a window of its own, in the first space;
#   spaces: the second space's emoji, pressed in its switcher as a click
#           presses it, opens a tab of that space there, whose sidebar shows
#           the space's name, its row and New Tab; and the other window's
#           sidebar follows: no window says the first space's name;
#   spaces: Delete Space, of the second, current, moves its tabs to the
#           first, whose name every window then says, and none the second's;
#           the window in front shows its two tabs, the first in front, and
#           New Tab, with one space left in its switcher; and the app holds
#           five tabs' rows, one a tab of the two windows, in the tab in
#           front of each;
#   spaces: and no sidebar refresh failed, as the app's log says.
# Each within 10 s; the sidebar in front says nothing of the other space's
# name. With STOP "first", as a mutant is run, it stops at the first of
# those that fails, which every check after it would wait out.
sidebar_spaces() {
  local app="$1" log="$2" stop="${3:-}"
  sidebar_pages || return 1
  arrive "" 'Welcome to Syndeo' "spaces: the window shows the start page"
  visit "http://127.0.0.1:$ORIGIN_PORT/sidebar-1.html" "http://127.0.0.1:$ORIGIN_PORT/sidebar-1.html" SYNDEO-SIDEBAR-1 \
    "spaces: the first tab opens Sidebar page 1"
  open -a "$app" "http://127.0.0.1:$ORIGIN_PORT/sidebar-2.html" || bad "spaces: Sidebar page 2 is asked for" "open -a failed"
  spaces_see "spaces: the first space shows its name, its two tabs, the second in front, and New Tab" \
    'Sidebar page 1|*Sidebar page 2|New Tab|' 'Sidebar home' 'Sidebar away' || [ "$stop" != first ] || return 1

  choose Spaces "Next Space"
  spaces_see "spaces: Next Space, into the empty second space, opens a tab there, whose sidebar shows that space's name, its row, in front, and New Tab" \
    '*Welcome to Syndeo|New Tab|' 'Sidebar away' 'Sidebar home' || [ "$stop" != first ] || return 1
  choose Spaces "Previous Space"
  spaces_see "spaces: Previous Space shows the first space's name, its two tabs, the first in front, and New Tab" \
    '*Sidebar page 1|Sidebar page 2|New Tab|' 'Sidebar home' 'Sidebar away' || [ "$stop" != first ] || return 1

  choose File "New Window"
  if wait_for 10 sh -c '[ "$("$1" titles "$2" | grep -c .)" = 2 ]' _ "$APPCTL" "$PID" &&
    wait_for 10 spaces_shown '*Welcome to Syndeo|New Tab|' 'Sidebar home' 'Sidebar away'; then
    ok "spaces: File > New Window opens a window of its own, in the first space"
  else
    bad "spaces: File > New Window opens a window of its own, in the first space" \
      "windows: $("$APPCTL" titles "$PID" | tr '\n' '|'); it lists: $(spaces_rows)"
  fi
  if "$APPCTL" press-nth "$PID" syndeo.space 2 >/dev/null; then
    spaces_see "spaces: the second space's emoji, pressed in the new window's switcher, opens a tab of that space there, whose sidebar shows its name, its row, in front, and New Tab" \
      '*Welcome to Syndeo|New Tab|' 'Sidebar away' 'Sidebar home'
  else
    bad "spaces: the second space's emoji, pressed in the new window's switcher, opens a tab of that space there, whose sidebar shows its name, its row, in front, and New Tab" \
      "no second syndeo.space to press: $("$APPCTL" ids "$PID" syndeo.space | tr '\t\n' ' |')"
  fi
  if wait_for 10 spaces_everywhere 'Sidebar away' 'Sidebar home'; then
    ok "spaces: and the other window's sidebar follows: no window says the first space's name"
  else
    bad "spaces: and the other window's sidebar follows: no window says the first space's name" \
      "they say: $("$APPCTL" ax-tree "$PID" | grep -oE 'Sidebar (home|away)' | sort | uniq -c | tr '\n' ' ')"
  fi

  choose Spaces "Delete Space"
  spaces_see "spaces: Delete Space, of the second, current, moves its tabs to the first, whose name the window in front shows, with its two tabs, the first in front, and New Tab" \
    '*Welcome to Syndeo|Welcome to Syndeo|New Tab|' 'Sidebar home' 'Sidebar away'
  must "$(wait_for 10 spaces_everywhere 'Sidebar home' 'Sidebar away' && echo yes)" \
    "spaces: and every window says the first space's name, none the second's" \
    "they say: $("$APPCTL" ax-tree "$PID" | grep -oE 'Sidebar (home|away)' | sort | uniq -c | tr '\n' ' ')"
  must "$([ "$("$APPCTL" ids "$PID" syndeo.space | grep -c .)" = 1 ] && echo yes)" \
    "spaces: and the switcher has one space left" "$("$APPCTL" ids "$PID" syndeo.space | tr '\t\n' ' |')"
  if wait_for 10 spaces_held "$log" 5; then
    ok "spaces: the app holds five tabs' rows, one a tab, in the tab in front of each window"
  else
    bad "spaces: the app holds five tabs' rows, one a tab, in the tab in front of each window" \
      "it holds $(sidebar_field "$log" held); last: $(plain_log "$log" | grep 'sidebar rows' | tail -n 1)"
  fi
  must "$(! grep -qF 'a sidebar refresh failed' "$log" && echo yes)" "spaces: and no sidebar refresh failed, as the app's log says" \
    "$(plain_log "$log" | grep -F 'a sidebar refresh failed' | head -n 2 | tr '\n' ' ')"
}

# sidebar APP: see the top of this script.
sidebar_test() {
  local app log session="$HOME/Library/Application Support/Syndeo/session.txt"
  [ -d "${1:-}" ] || { say "usage: $0 sidebar <Syndeo.app>"; exit 2; }
  app="$(cd "$1" && pwd -P)"
  no_app || { say "refusing: $ID is already running"; exit 2; }
  printf '\nSyndeo.app, its sidebar and its memory with many tabs: %s\n' "$app"
  : >"$LOGS/sidebar.txt"
  # From no session, so that the start page's is the only tab.
  rm -f "$session"
  defaults delete "$ID" NSQuitAlwaysKeepsWindows >/dev/null 2>&1 || true
  # Two spaces, switched between and one deleted, in an opening of its own.
  defaults write "$ID" SyndeoSpaces -string "$SIDEBAR_SPACES"
  if started "$app" sidebar-spaces; then
    helper_of "$app" sidebar-spaces
    browses sidebar-spaces
    sidebar_spaces "$app" "$LOGS/app-sidebar-spaces.stderr"
  fi
  stopped sidebar-spaces
  defaults delete "$ID" SyndeoSpaces >/dev/null 2>&1 || true
  rm -f "$session"
  if started "$app" sidebar; then
    helper_of "$app" sidebar
    browses sidebar
    log="$LOGS/app-sidebar.stderr"
    sidebar_rounds "$app" "$log" "$SIDEBAR_MOST"
  fi
  stopped sidebar
  origin_stop
  rm -f "$session"
  printf '\n%d failed\n' "$fails"
  [ "$fails" = 0 ]
}

measure() {
  local probe out status started
  printf '\nwhat this runner allows (measured; not a gate)\n'
  printf '  MEASURE  Accessibility for this process: %s\n' "$("$APPCTL" ax)"
  started=$SECONDS
  out="$(perl -e 'alarm 20; exec @ARGV' osascript -e 'tell application "System Events" to count processes' 2>&1)" && status=0 || status=$?
  printf '  MEASURE  Apple Events to System Events: exit %s after %ss: %s\n' "$status" "$((SECONDS - started))" "$(printf '%s' "$out" | head -c 160 | tr '\n' ' ')"

  probe="$LOGS/probe"
  mkdir -p "$probe"
  security dump-trust-settings >"$probe/before.txt" 2>&1 || true
  if ! openssl req -x509 -newkey rsa:2048 -nodes -days 1 -subj "/CN=Syndeo CI trust probe $$" \
    -keyout "$probe/key.pem" -out "$probe/cert.pem" \
    -addext "basicConstraints=critical,CA:TRUE" -addext "keyUsage=critical,keyCertSign,cRLSign" >"$probe/openssl.log" 2>&1; then
    printf '  MEASURE  trust change: could not make a probe certificate: %s\n' "$(tail -n 1 "$probe/openssl.log")"
    return 0
  fi
  started=$SECONDS
  out="$(perl -e 'alarm 45; exec @ARGV' security add-trusted-cert -r trustRoot -p ssl \
    -k "$HOME/Library/Keychains/login.keychain-db" "$probe/cert.pem" 2>&1)" && status=0 || status=$?
  printf '  MEASURE  user-domain trust of a probe CA (security add-trusted-cert): exit %s after %ss%s: %s\n' \
    "$status" "$((SECONDS - started))" "$([ "$status" = 142 ] && echo ', killed at 45 s: it waited for someone')" \
    "$(printf '%s' "$out" | head -c 200 | tr '\n' ' ')"
  # Put it back: the trust setting, then the certificate.
  perl -e 'alarm 45; exec @ARGV' security remove-trusted-cert "$probe/cert.pem" >"$probe/remove.log" 2>&1 || true
  local sha1
  sha1="$(openssl x509 -in "$probe/cert.pem" -noout -fingerprint -sha1 | sed 's/.*=//; s/://g')"
  security delete-certificate -Z "$sha1" "$HOME/Library/Keychains/login.keychain-db" >"$probe/delete.log" 2>&1 || true
  security dump-trust-settings >"$probe/after.txt" 2>&1 || true
  if cmp -s "$probe/before.txt" "$probe/after.txt" && ! security find-certificate -Z -a "$HOME/Library/Keychains/login.keychain-db" 2>/dev/null | grep -qi "$sha1"; then
    printf '  MEASURE  the probe is removed, and the trust settings are exactly as before\n'
  else
    printf '  FAIL     the trust settings were not put back:\n'
    diff "$probe/before.txt" "$probe/after.txt" | head -10 | sed 's/^/           /'
    return 1
  fi
}

case "${1:-}" in
  launch) shift; launch "$@" ;;
  refuse) shift; refuse "$@" ;;
  mutant) shift; mutant "$@" ;;
  routes) shift; routes "$@" ;;
  customer) shift; customer "$@" ;;
  realtime) shift; realtime "$@" ;;
  agents) shift; agents "$@" ;;
  looks) shift; looks "$@" ;;
  tabs) shift; tabs_test "$@" ;;
  sidebar) shift; sidebar_test "$@" ;;
  preloaded) shift; preloaded_only "$@" ;;
  downloads) shift; downloads "$@" ;;
  agent-downloads) shift; agent_downloads "$@" ;;
  measure) measure ;;
  *) say "usage: $0 launch <Syndeo.app> | refuse <Syndeo.app> | mutant <name> <Syndeo.app> | routes <Syndeo.app> | customer <Syndeo.app> [again] | realtime <Syndeo.app> | looks <Syndeo.app> | agents <Syndeo.app> | tabs <Syndeo.app> | preloaded <Syndeo.app> | downloads <Syndeo.app> | agent-downloads <Syndeo.app> | measure | sidebar <Syndeo.app>"; exit 2 ;;
esac

# Syndeo

A browser built cache-first, with the network, the keys and the agent in
separate processes.

The cache is the product. Everything else is arranged so the cache can be
swapped, shared, or fed from a peer without anything above it noticing.

On a Mac, Syndeo is **Syndeo.app**, a desktop browser: WebKit draws the
pages, and Syndeo's own proxy and cache stand in front of most of what they
fetch — not all of it, as the address field says for each page. The command-line
tools — the keystore, the agent, peer fetch and the rest — are a separate
installation, for macOS and Linux: see
[The command-line tools](#the-command-line-tools).

## Syndeo.app

### What it needs

- **A Mac with Apple Silicon, and macOS 13 or later.** There is no
  Syndeo.app for Intel Macs or earlier macOS, and the package refuses to
  install on them. Other platforms are tracked at
  [#17](https://github.com/SUM-INNOVATION/syndeo/issues/17).
- **An administrator, to install it.**

### Installing it

Use a v0.2.0 or later macOS package, `Syndeo-<version>.pkg`, from the
[releases page](https://github.com/SUM-INNOVATION/syndeo/releases). The
v0.1.6 and v0.1.7 packages are not this: they installed the command-line
tools, and no application.

- **From Finder.** Download the package, open it, and install it through
  Installer's window, which asks for an administrator's name and password.
- **From Terminal**, checked against the release's `SHA256SUMS` first, with
  `<version>` the release's version:

  ```sh
  curl -fsSLO https://github.com/SUM-INNOVATION/syndeo/releases/download/v<version>/Syndeo-<version>.pkg
  curl -fsSLO https://github.com/SUM-INNOVATION/syndeo/releases/download/v<version>/SHA256SUMS
  shasum -a 256 -c SHA256SUMS --ignore-missing
  sudo installer -pkg Syndeo-<version>.pkg -target /
  ```

The package installs `/Applications/Syndeo.app` and nothing else: no
command-line tool, nothing in `/usr/local`, and nothing in your home folder.
Quit Syndeo before installing or upgrading; the package refuses while it
runs. The rest — what its scripts check, the v0.1.x package it replaces,
upgrading and downgrading, signing and what was tested — is in
[The installer package, in detail](#the-installer-package-in-detail).

### Opening it, and browsing

Open Syndeo from `/Applications` as you would any application: in Finder,
from Launchpad, or with Spotlight. Its first window shows a start page with
the essentials of what follows: how pages are reached, what WebRTC does,
secure pages, searching, and clearing browsing data.

The window has no toolbar. Its tabs are down its left side, in a sidebar,
and the page is beside them, inset with rounded corners, over a gradient in
the current space's colours (below). The title bar holds only the window's
traffic lights, at the sidebar's top, and AppKit's own tab bar is kept
hidden. Light and dark appearance follow the Mac's. From the top, the
sidebar has:

- **Hide Sidebar, Back, Forward and Reload**, in a row across its top.
  Reload is Stop while a page loads.
- **The address field**, a pill as wide as the sidebar. Inside it, at its
  end, are the page's route (below) and Copy Link, which puts the page's
  address on the clipboard. The page's loading progress runs along its
  bottom edge.
- **The current space's favorites**, as tiles (below).
- **The tabs**, as rows, under the space's emoji and name, with New Tab
  always the last row (below).
- **At its foot**, the downloads button at the left (below), each space's
  emoji in the middle, and New Space and New Folder at the right.

**Hiding the sidebar.** View > Toggle Sidebar (⌘S), or Hide Sidebar, gives
the page the whole window, and the traffic lights go with the sidebar.
While it is hidden, the sidebar comes back over the page as a floating
panel when the pointer reaches the window's left edge, and goes again when
the pointer leaves it; ⌘S puts it back beside the page. The address field
goes with it, and so does the route: see
[How each page is reached](#how-each-page-is-reached).

Type in the address field and press Return:

- an `http://` or `https://` address opens as typed;
- a name with a dot, `localhost` or an IP address, with or without a port and
  a path, opens over `https`;
- any other scheme — `file:`, `javascript:`, `data:` and the rest — is
  refused;
- anything else, words with spaces included, is a search (below).

The menus are a Mac application's, with a Spaces menu of Syndeo's own.
File has New Tab (⌘T), which opens the command bar (below), New Window
(⌘N), Open Location… (⌘L) and Close (⌘W); View has Toggle Sidebar (⌘S),
Reload Page (⌘R) and Stop Loading (⌘.); Spaces has New Space…, New Folder…,
Next Space (⌥⌘→), Previous Space (⌥⌘←), Rename Space… and Delete Space;
History has Back (⌘[) and Forward (⌘]). Closing the last window leaves
Syndeo running, as Mac applications do, until you quit it (⌘Q).

### Tabs

Each tab is still a window of its own, which macOS groups with the others
as it groups any application's tabs. The sidebar shows them, and AppKit's
own tab bar is kept hidden. What a browser adds:

- **The sidebar's rows.** The current space's tabs (below) are listed under
  its emoji and name: its folders first, each with its tabs set in under
  it, then the pinned tabs in no folder, a rule, and the rest, in the order
  of the window's tabs. New Tab is always the last row, and opens the
  command bar. A row shows its page's title, an hourglass while the page
  loads, and the icon the page names, or a globe for a page that names
  none. Syndeo fetches that icon through the page itself, so through its
  proxy like everything else on the page; it does not ask a site for
  `/favicon.ico` when the page names no icon. The row of the tab in front
  is lit. It, or a row you point at, has Close at its end; a pinned tab's
  row has a pin there instead.
- **Opening links in tabs.** ⌘-click a link, or click it with the middle
  button, to open it in a new tab behind the one you are on; add ⇧ to open
  it in front. ⌘⌥-click opens it in a new window. A link to an address no
  window may show (`file:` and the rest) opens nothing, as clicking it does.
- **Choosing a tab.** Click its row. ⌘1 to ⌘8 show that tab, and ⌘9 the
  last, and Window > Show Next Tab and Show Previous Tab work as in any Mac
  application. These count every tab of the window, in every space (below).
- **A tab's own menu.** Right-click or Control-click a tab's row for
  Duplicate Tab, Pin Tab, Add to Favorites, Move to Folder and Remove from
  Folder where they apply, Close Tab, Close Other Tabs, Move Tab to New
  Window and Show All Tabs. Duplicate Tab and Pin Tab are in the Window menu
  too, and Close Other Tabs in File (⌥⌘W, with ⌥ held).
- **Pinned tabs** stay first in their window and in the sidebar, and come
  back every time Syndeo opens. A pinned tab closes only when it is the tab
  in front (⌘W), or from its own menu's Close Tab: Close Other Tabs, and
  closing its window, leave it open.
- **Closed tabs.** History > Reopen Last Closed Tab (⇧⌘T) opens the last tab
  you closed again, with its back and forward history; History > Recently
  Closed lists the last 25 by title. They are kept in memory only, until
  Syndeo quits.
- **Show All Tabs** (View, `⇧⌘\`) is macOS's overview of a window's tabs.
- **Tabs after a relaunch.** When Syndeo quits, it keeps each open tab's
  address and title, whether it is pinned, and its space and folder, in
  `~/Library/Application Support/Syndeo/session.txt`, readable by you
  alone.
  If macOS is set to keep windows when an application quits (System
  Settings > Desktop & Dock > "Close windows when quitting an application"
  off), every tab comes back when Syndeo opens again; otherwise pinned tabs
  come back, and History > Reopen All Windows from Last Session brings back
  the rest. A tab opens its page when you first show it. The file is lines
  of fields apart by tabs:

  ```text
  syndeo-session 1
  window	<index of the tab in front>
  tab	<pinned or ->	<address>	<title>
  place	<space id>	<folder id, or ->
  ```

  Each `tab` line has the four fields Syndeo 0.2.1 reads, and 0.2.1 leaves
  the `place` line after it alone, as it does any line it does not know: so
  if you go back to 0.2.1, it opens every tab again, with no spaces or
  folders.

Syndeo is a web browser to macOS: it can be chosen as the default web
browser (System Settings > Desktop & Dock), and another application can ask
it to open a web address — a link clicked in Mail, or
`open -a Syndeo https://example.com/`. Each address opens in a new tab,
reached exactly as a typed one is. Only `http://` and `https://` addresses
open; anything else another application asks for, a file included, is
refused in a tab of its own with the words typing it gets, and is never
searched for. Its log names each such address by its scheme alone.

### Favorites, spaces and folders

**Favorites** are pages kept as tiles under the address field, four to a
row, up to twelve. Each space has its own. A tile shows the icon of its site
when a tab of that site is open in the window and its page names one, and
the site's initial otherwise. Click a tile to open its page in the tab in
front; right-click or Control-click it for Remove from Favorites. To add a
tab's page, drag its row up onto the favorites, where an outline says Add
to Favorites while you drag, or choose Add to Favorites in the tab's own
menu, which says Remove from Favorites for a page that is one already. Only
an `http` or `https` page can be a favorite.

**Spaces** divide your tabs into sets, each with a name, an emoji and a
colour of its own. Syndeo starts with one, Personal (🏠). Your windows'
sidebars list the current space's tabs and favorites only, under its emoji
and name, and their backdrop takes its colours. Every window has the same
current space, and every window's sidebar follows a switch. An agent's
windows show none of your spaces, folders or favorites (see
[Letting agents drive it](#letting-agents-drive-it)).

- **Switching.** Click a space's emoji at the sidebar's foot, where the
  current one is lit, or choose Spaces > Next Space (⌥⌘→) or Previous Space
  (⌥⌘←), which go round. Switching brings one of that space's tabs in the
  window to the front, or, if it has none there, opens a new tab in that
  space with the start page. A new tab goes in the current space.
- **Making one.** New Space, the plus at the sidebar's foot, or Spaces > New
  Space…, asks for an emoji, with Pick… for macOS's emoji palette, and a
  name. The space takes the next colour along and becomes current. Up to
  twelve.
- **Changing one.** Right-click a space's emoji to rename it or change its
  emoji, choose its colour from eight, or delete it; Spaces > Rename Space…
  and Delete Space act on the current one. Deleting a space deletes its
  folders, and moves its tabs to the first space left, in no folder. The
  last space cannot be deleted.

**Folders** are named groups of pinned tabs within a space, listed first in
the sidebar, each with its tabs set in under it. New Folder, the folder at
the sidebar's foot, or Spaces > New Folder…, asks for a name, and makes one
in the current space; up to fifty, in all. Drag a tab's row onto a folder's
row, or choose Move to Folder in the tab's own menu, to put the tab in it,
which pins the tab; Remove from Folder takes it out, still pinned. Click a
folder's row to fold it shut, or open it again; right-click or
Control-click it to rename or delete it. A folder deleted leaves its tabs
pinned, in no folder.

Spaces divide the sidebar, not the window: a window's tabs are still one of
macOS's tab groups. ⌘1 to ⌘9, Show Next Tab and Show Previous Tab, and Show
All Tabs count every tab of the window, in every space, and can bring to the
front a tab the sidebar does not list, leaving the current space as it was.
Close Other Tabs closes every other tab of the window that is not pinned, in
every space.

**Where they are kept.** In Syndeo's preferences,
`~/Library/Preferences/com.sum.syndeo.plist`, as JSON text: the spaces and
folders, with their names, emoji and colours, under `SyndeoSpaces`; and each
space's favorites under `SyndeoFavorites.<n>`, `<n>` being the `id` that
`SyndeoSpaces` gives the space, `SyndeoFavorites.1` for the first. Each
favorite is its page's full address and the title the page had when it was
added. They are not browsing data: Clear Browsing Data leaves them as they
are, and so does the uninstaller. A space deleted leaves its
`SyndeoFavorites.<n>` behind, unused. To delete them, see
[Removing it](#removing-it).

### The command bar

File > New Tab (⌘T), and New Tab at the end of the sidebar's tabs, open the
command bar rather than a tab: a field over the middle of the page, with the
page under glass and dimmed, and the sidebar as it was. Type an address, or
words to search for, and press Return: it opens in a new tab beside the one
in front, read as the address field reads what is typed. Return with
nothing typed opens a new tab with the start page. Escape, or a click
anywhere else, puts it away and opens nothing. With none of your windows
open, New Tab opens a window instead.

As you type, up to six suggestions appear under the field: first your open
tabs whose title or address has what you typed, which it brings to the
front rather than open again; then your favorites that do, from every space,
which it opens in a new tab. Up and Down choose one, and Return or a click
takes it; with none chosen, Return opens what you typed.

**The suggestions come from this Mac alone**: from the tabs open in your
windows, never an agent's, and the favorites Syndeo keeps. Nothing is sent
anywhere while you type. Words are searched for only when you press Return,
with the search engine chosen in Settings (below). The bar never shows over
an agent's window (see [Letting agents drive it](#letting-agents-drive-it)).

### How each page is reached

**Not every request goes through Syndeo.** The address field says how each
page was reached, by a symbol near its end, before Copy Link. For the usual
route, Through Syndeo, it is the symbol alone, with its words in its help
tag: point at it. For the two routes Syndeo does not cache, the words are
beside the symbol:

| The address field says | For | What happens |
| --- | --- | --- |
| **Through Syndeo** | every name, whatever it resolves to, and every public address | WebKit sends it through Syndeo's proxy, which may cache it |
| **Direct — not cached by Syndeo** | `localhost`, and loopback addresses (127.0.0.0/8 and ::1); and a site macOS refuses through Syndeo's proxy, such as github.com on macOS 15 and earlier, or www.apple.com ([#58](https://github.com/SUM-INNOVATION/syndeo/issues/58)) | WebKit opens it itself, never through the proxy; a site macOS refused is opened that way for the rest of the session, with macOS's own certificate checks, not Syndeo's |
| **Local — not cached by Syndeo** | a local-network address typed as numbers, such as 192.168.1.10: private, link-local and shared (carrier-grade NAT) ranges | WebKit may open it directly or through the proxy; either way, the proxy stores nothing from it |

The route is that of the page's own address. Each image, script, frame and other
part of a page is reached by its own address, by the same rule, and a
redirect by the address it leads to. WebRTC takes none of these routes
(below). The rule is what WebKit was measured doing on CI, not a promise
WebKit makes; which sites macOS refuses through the proxy, and why, is in
[Known gaps](#known-gaps).

**While the sidebar is hidden, the route is not shown.** The address field
is in the sidebar, and goes with it: nothing in the window says how its page
was reached until the sidebar is shown again, or peeks back over the page.
CI measured that, with the sidebar hidden, no route was left in the window.

### Searching

Syndeo > Settings… (⌘,) chooses where words typed in the address field or
the command bar go: DuckDuckGo, Brave Search, or Off, which is the default.
They are sent when you press Return, and only then.
Nothing is sent while you type: the address field suggests nothing, and the
command bar's suggestions are your own open tabs and favorites, on this Mac
(above). With search Off, words are sent nowhere, and the window says so. A
choice applies at once, in every window.

Search is Off until you choose an engine, because none of those offered is
cleared under the project's dependency policy, which allows no Google
service and Microsoft's only with an approved exception:

- DuckDuckGo's own help pages say its traditional results come largely from
  Microsoft's Bing
  ([sources](https://duckduckgo.com/duckduckgo-help-pages/results/sources)),
  and that most of its ads go through Microsoft's ad network
  ([how DuckDuckGo makes money](https://duckduckgo.com/duckduckgo-help-pages/company/how-duckduckgo-makes-money)).
  No exception is approved.
- Brave Search serves its web, image and video results from its own index
  ([2023](https://brave.com/blog/search-independence/)), but by default
  answers question-like searches with AI
  ([2024](https://brave.com/blog/answer-with-ai/)), built with "open source
  LLMs" it does not name ([help](https://search.brave.com/help/ai)), so what
  is behind those answers cannot be checked.

Each is there for whoever chooses it, knowing that. Google, Bing and
Startpage, which sends searches on to Google and Bing
([Startpage](https://support.startpage.com/hc/en-us/articles/4522435533844-What-is-the-relationship-between-Startpage-and-your-search-partners-like-Google-and-Microsoft-Bing)),
were offered until 0.3.0 and are no longer. If you had chosen one, search
is Off, the start page says which you had chosen and that it is no longer
offered, and you choose again: your searches are not moved to another
engine.

### Clear Browsing Data

Syndeo > Settings… > Clear Browsing Data… empties both stores a page can
leave something in: it removes cookies, website storage and cached pages from
every Syndeo window, and empties Syndeo's own cache. Every window stops
loading first, so a page still arriving cannot put back what was cleared.
Settings says when both are done; if Syndeo's cache could not be emptied, it
says so, and how to try again.

It also forgets recently closed tabs and the tabs kept from when Syndeo last
quit (above), and clears the downloads (below): every download still coming
in is cancelled, and what it had written removed, and the downloads list is
emptied. The files already downloaded stay in `~/Downloads`, as its
confirmation says. It leaves the search engine chosen, your favorites,
spaces and folders, and Syndeo's certificate authority (below), as they
are.

### WebSockets and WebRTC

**WebSockets go through Syndeo, and are never cached.** A `ws://` or `wss://`
connection is reached as a page at its address would be, so one to a name or
a public address goes through Syndeo's proxy. The proxy accepts only a
well-formed WebSocket handshake, checks the site's answer to it, and then
carries the connection both ways. Nothing of a WebSocket is cached: not its
handshake, not the answer, and not what it carries. The site's certificate
for a `wss://` connection is checked by macOS, as for any `https` page.

**WebRTC connects directly.** As the start page says:

> WebRTC media and peer connections connect directly and are not sent through
> or cached by Syndeo. Syndeo is not a VPN.

So a page that uses WebRTC — a video call, a file sent from peer to peer, or
a script that only asks — can learn your public IP address, and may learn
your address on your local network; and whoever it connects you to sees
where you connect from. WebKit gives an application no supported way to turn
WebRTC off or send it through a proxy.
[#41](https://github.com/SUM-INNOVATION/syndeo/issues/41) is for doing one
or the other if it does.

### One browsing profile, shared by every site

Every Syndeo window and tab shares one browsing profile: one set of cookies
and website storage, kept from one launch to the next, and one Syndeo cache,
shared across every site. Nothing is isolated per site, and there is no
private window. A site can tell, by how fast something arrives, whether it is
already in that cache, and so may learn where else you have been. Clear
Browsing Data empties both.

### Secure pages: Syndeo's own authority, pinned

To cache an `https` page, Syndeo's proxy has to read it. It fetches the page
from the site, whose certificate macOS checks as it would for any
application, and hands it to the window under a certificate of its own. That
certificate is issued by a certificate authority Syndeo makes on your Mac
the first time it opens, in `~/Library/Application Support/Syndeo/proxy`,
its private key readable by you alone.

Each Syndeo window accepts that authority, and no other, for the pages its
proxy fetches: the authority is pinned in Syndeo's windows, not trusted by
macOS. Nothing is added to your keychain, your certificate trust settings
are left as they are, and no password is asked for. No other application on
the Mac accepts it. Anyone who could read its private key could impersonate
any site to Syndeo's windows, and to nothing else. A window that cannot pin
it shows no web page at all, and says why.

### Downloads

**Syndeo.app downloads files; v0.2.1 and earlier did not.** In those, a
file a page sent was refused, nothing was saved, and the window said that
Syndeo does not download files. Now, in your windows, a response the page
cannot show, and a link marked for downloading, become a download, if the
window's rule for downloads lets it begin (below):

- **Saved in `~/Downloads`**, which is made if it is not there, with
  nothing asked. Its name is the one WebKit suggests, from the server or the
  link, made safe:
  - anything up to its last `/` or `\` is taken off;
  - so are its control characters; Unicode's format characters, among them
    the bidirectional overrides and isolates, which can make a name such as
    `invoice<U+202E>fdp.command` show as a PDF's, and the zero-width ones;
    and the line and paragraph separators, U+2028 and U+2029;
  - so are spaces at either end, and dots at its start, so that it is never
    hidden; a name left empty is `download`;
  - it is at most 255 bytes of UTF-8, cut short before its extension, which
    it keeps.

  A name taken there already, by a file, a folder or a link, even a link to
  nothing, or by a download still coming in, gets a number before its
  extension, as `report 2.pdf`. A download is written under that name while
  it comes in.
- **Quarantined**, as a browser's downloads are: Syndeo.app declares
  `LSFileQuarantineEnabled`, and each file it saves is marked with
  `com.apple.quarantine`. On CI, each file downloaded had it, naming Syndeo
  (measured, not gated).
- **Pinned, as its window's pages are.** A download comes on a connection
  of its own, and each TLS challenge it meets there is answered as its
  window answers its pages': pinned to Syndeo's authority, or, for a host
  the session sends directly, with macOS's own checks. That holds after its
  window has closed. On CI, files an `https` page on the runner's own
  loopback linked arrived byte for byte, each on a TLS connection of its
  own with a certificate the window had not been shown, issued by Syndeo's
  authority, which macOS does not trust there: so their arriving shows that
  Syndeo pinned them.
- **Only where a window may go.** A download redirected to an address no
  window may open, such as a `file:` address or an IPv6 address with a
  zone, saves nothing. WebKit asks a download only about a redirect within
  its own origin, which goes ahead; a redirect to another origin it makes a
  navigation of the window instead, under the window's own rules, or stops
  itself. On CI, the zone was refused by the window's rules, and the
  `file:` address by WebKit; and a link marked for downloading that
  redirected to another site opened that site's page in the window, saving
  nothing (measured, not gated).
- **Never in an agent's tab.** A file an agent's tab is sent is refused,
  nothing is saved, and the agent is told that downloads are not allowed
  for agents (below).

**The window's rule for downloads.**

- **Only the page itself downloads.** Anything a frame inside the page
  starts is refused: a link marked for downloading there, a response there
  that is not a page, or a navigation of the page that the frame began.
- **Only from `http` and `https` addresses**, and from `blob:` and `data:`
  links marked for downloading, which a page makes for a file it
  generates, such as an export. `file:`, `about:` and every other scheme
  are refused, and so is an IPv6 address with a zone.
- **What you ask for always begins**: a link you click, with the mouse or
  through VoiceOver; a download the page starts from your click in it, or
  from Return or Space pressed in it; and a file that an address you type,
  or Back, Forward or Reload, leads to.
- **A page may download by itself once**, for each page you open: a
  download you did not start, such as one a script starts as the page
  loads, or the page's address set to a file, or a meta refresh to one.
  Every further one is refused, and the downloads list shows them in one
  row for the page, "Blocked: this page tried to download more files",
  until you click in the page or go elsewhere. A page that goes to another
  by itself, by a script, a meta refresh or a redirect, earns no new one:
  so a page that reloads itself does not download again and again.

Your click is told from the page's by WebKit's `buttonNumber` for the
navigation, the mouse buttons that caused it, which WebKit leaves empty
unless a mouse event from macOS did. Measured on macOS 15 (CI 43100625418):
a click with the mouse on a link, and a press through Accessibility, as
VoiceOver presses, report the left button; a script's `click()`, a click a
script makes up and dispatches, an address set to a file and a meta refresh
report none. A page cannot make one up. What WebKit does not report, a
download the page starts from your click on a button, or from Return or
Space, Syndeo sees by watching for your mouse presses over the page, and
Return, Enter or Space while the page has the keys: only events macOS hands
the application, which a page cannot make. A click anywhere in the page
counts, whatever it was on (see [Known gaps](#known-gaps)).

The downloads button, at the left of the sidebar's foot, is tinted while
anything downloads, and shows the downloads in a popover, newest first: each
one's name and how far it has got, with Cancel while it comes in, which
stops it and removes what it had written, and Show in Finder once it is
done; and each page's blocked row. Clear forgets those that are over, and
Open Folder opens `~/Downloads`. The list is kept in memory only, until
Syndeo quits or Clear Browsing Data empties it, and once more than 50 are
listed, the oldest that are over fall off.

### No keys

Syndeo.app has no keystore, holds no keys or identities, and signs nothing.
It never starts the keystore, makes no keychain entry for one, asks for no
passphrase and makes no recovery phrase. Keys, identities and signing are
the command-line tools' (see [Keys](#keys)).

### Letting agents drive it

Programs on your Mac — a command-line agent such as Claude Code, a script, a
test — can drive Syndeo, in windows you can watch, once you allow them. It is
off until you turn it on: Syndeo > Agent Access… > **Allow agents to control
Syndeo**.

A program does so through Syndeo's own executable, which, run by another
program rather than opened as an application, is a client of the Syndeo that
is running:

- `/Applications/Syndeo.app/Contents/MacOS/Syndeo mcp` is a Model Context
  Protocol server on stdio. To add it to Claude Code:

  ```sh
  claude mcp add syndeo -- /Applications/Syndeo.app/Contents/MacOS/Syndeo mcp
  ```

  Its tools are `syndeo_open`, `syndeo_goto`, `syndeo_tabs`, `syndeo_read`,
  `syndeo_snapshot`, `syndeo_click`, `syndeo_type`, `syndeo_scroll`,
  `syndeo_navigate`, `syndeo_wait`, `syndeo_screenshot`, `syndeo_select`,
  `syndeo_close` and `syndeo_eval`.
- `/Applications/Syndeo.app/Contents/MacOS/Syndeo control '<request>'` makes
  one request, a JSON object, and prints its answer; with no request, it reads
  one a line from stdin and answers each, as a session. For example:

  ```sh
  syndeo=/Applications/Syndeo.app/Contents/MacOS/Syndeo
  $syndeo control '{"cmd": "open", "url": "https://example.com"}'
  $syndeo control '{"cmd": "snapshot", "tab": 1}'
  $syndeo control '{"cmd": "click", "tab": 1, "ref": "e3"}'
  ```

  The requests are `open`, `goto`, `back`, `forward`, `reload`, `stop`,
  `wait`, `select`, `close`, `tabs`, `read`, `snapshot`, `screenshot`,
  `click`, `type`, `scroll`, `eval`, `request` and `status`. `--name` gives
  the name you are shown, and `--scopes` the access it asks for.
  `Syndeo control --help` says more. It exits 0 when a request is done, 1 when
  it is refused or fails, and 3 when Syndeo cannot be reached.

**Nothing happens until you allow it.** A program's first request brings up
Syndeo's prompt, which says who asks: the name the program gives, which
Syndeo cannot check, and the program that started it, with its signature, as
macOS reads it. It says what the program asks to do, too. You choose:

- **Deny**, the default;
- **Allow Once**, for that connection only;
- **Allow for This Session**, until Syndeo quits or you take it back.

Each kind of access is allowed on its own:

- **read** — the pages it opens: their text, a list of their links and
  fields, and pictures of them, each of its tab's page alone, as WebKit
  draws it, with nothing of the window around it;
- **navigate** — open, close and navigate tabs of its own;
- **act** — click, type and scroll in its tabs;
- **script** — run its own JavaScript in its tabs' pages, with everything
  those pages can read and change. This one is never implied by the others.
  A program asks for it separately, and you are asked separately.

**In the open, and only in its own tabs.** A program opens its pages in tabs
of its own, in windows of their own. Each says, in a banner across the top
of its page, which program controls it, and offers **Stop**. Stop
disconnects the program and takes back everything it was allowed, and its
tabs become yours, in the current space. A program never sees your own
tabs. Its pages are opened as yours are: through Syndeo's proxy, pinned to
Syndeo's authority, and only `http` and `https` addresses. It cannot reach
Settings, Clear Browsing Data, cookies or storage except as a page in its
tab could, the proxy's controls or anything else of Syndeo's. A program's
tabs download nothing: a file one is sent is refused, nothing is saved, and
the program is told that downloads are not allowed for agents. Agent Access
lists what each program is allowed, and **Revoke** and **Revoke All** take
it back. Turning agents off disconnects every program, and takes back
everything.

A program's tabs are kept apart from yours, and its windows show nothing of
yours. Their sidebar lists every tab of the program's, whatever space is
current, and none of yours, and yours list none of its. It has no
favorites, no spaces or folders and no downloads button, and a tab's own
menu there offers no Add to Favorites and none of your folders. The
command bar, which suggests your tabs and favorites, never shows over a
program's window: New Tab there shows it over your own window in front,
or opens a window of yours if there is none. A program's tabs are not part
of the session Syndeo keeps when it quits, and they are not offered again
in History > Recently Closed. ⌘1 to ⌘9 and Show All Tabs work within the
window in front, yours or a program's. A tab you open from a program's
window (New Tab, Duplicate Tab) is yours, and opens beside your own
windows. A program's tabs are routed exactly as yours are, including the
hosts Syndeo sends directly for the session. The route it is told is the
one its tab's address field shows, and when its window loads a page again
by itself, the program waits for that page.

**Only your own programs, and nothing on the network.** While agents are on,
Syndeo listens on a Unix socket, `control.sock`, in
`~/Library/Application Support/Syndeo/agents`. That folder only your account
can enter, and the socket is readable and writable by you alone. Whoever
connects, macOS says which user they are, and Syndeo refuses any but you
before reading a word. There is no network port. Programs running as you can
ask, and only you can say yes.

Clicks and typing are done in the page's own document, as a script would do
them, so a page may tell them from yours. Requests are limited in size and
rate.

### Passkeys and passwords: not yet

Signing in with a passkey does not work in Syndeo.app yet, and it fills in
no passwords.

- **Passkeys.** WebKit hands a page's passkey request to macOS, which
  answers it, for any site, only from a browser that holds Apple's managed
  entitlement `com.apple.developer.web-browser.public-key-credential`, with a
  provisioning profile for it. Syndeo.app is signed with neither, so a page's
  request fails, as it does in any application that embeds a web view, and a
  site offers its other ways to sign in. At launch, Syndeo.app says in its
  log which applies to the copy running, and asks nothing of anyone.
  [#49](https://github.com/SUM-INNOVATION/syndeo/issues/49) tracks the
  entitlement.
- **Passwords.** Syndeo.app keeps no passwords of its own. Apple documents
  no way for a browser other than Safari to fill passwords into web pages
  from the Passwords app, other than its own browser extension, which
  Syndeo.app cannot load.

### Removing it

Quit Syndeo first. Then either:

- **Run its uninstaller**, which removes the application and forgets the
  package's receipt:

  ```sh
  sudo /bin/sh /Applications/Syndeo.app/Contents/Resources/uninstall.sh
  ```

  It changes nothing unless all of it is exactly as the package installed
  it, its signature included. `--help` says what it does. If it removed the
  application but could not forget the receipt, it exits 2 and prints the
  command that finishes the job:

  ```sh
  sudo /usr/sbin/pkgutil --forget com.sum.syndeo.app --volume /
  ```
- **Or move Syndeo.app to the Trash.** The receipt stays behind, harmlessly.
  Installing the same version or a newer one puts the application back in
  `/Applications`; an older one is refused until the receipt is forgotten,
  with the command above.

Neither removes your data, which is kept for when Syndeo is installed again.
Syndeo, and WebKit and macOS for it, keep it in your home folder:

| Where | What |
| --- | --- |
| `~/Library/Application Support/Syndeo` | Syndeo's cache, and its certificate authority with its private key |
| `~/Library/Preferences/com.sum.syndeo.plist` | the search engine chosen, whether agents are allowed, and your spaces, folders and favorites (`SyndeoSpaces` and `SyndeoFavorites.<n>`) |
| `~/Library/WebKit/com.sum.syndeo`, `~/Library/Caches/com.sum.syndeo`, `~/Library/HTTPStorages/com.sum.syndeo` and `~/Library/HTTPStorages/com.sum.syndeo.binarycookies` | WebKit's website data: cookies, website storage and its cache |
| `~/Library/Saved Application State/com.sum.syndeo.savedState` | what macOS keeps of Syndeo's windows |

To remove your data too, quit Syndeo, then delete them:

```sh
rm -rf ~/Library/Application\ Support/Syndeo \
  ~/Library/WebKit/com.sum.syndeo ~/Library/Caches/com.sum.syndeo \
  ~/Library/HTTPStorages/com.sum.syndeo ~/Library/HTTPStorages/com.sum.syndeo.binarycookies \
  ~/Library/Saved\ Application\ State/com.sum.syndeo.savedState
defaults delete com.sum.syndeo
```

To delete only your spaces, folders and favorites, and keep the rest, quit
Syndeo, list Syndeo's preferences, and delete `SyndeoSpaces` and each
`SyndeoFavorites.<n>` listed:

```sh
defaults read com.sum.syndeo
defaults delete com.sum.syndeo SyndeoSpaces
defaults delete com.sum.syndeo SyndeoFavorites.1   # and each other one listed
```

Files Syndeo downloaded are in `~/Downloads`, and are yours: neither way of
removing it touches them. Syndeo.app put nothing in your keychain or trust
settings, so there is nothing there to undo. The command-line tools, and
their `~/.syndeo`, are separate, and removing the application touches
neither.

### The installer package, in detail

- **What it installs.** `/Applications/Syndeo.app`, root-owned:
  - its helper, `syndeo-proxy`, inside it, in `Contents/Helpers`;
  - its uninstaller, in `Contents/Resources/uninstall.sh`;
  - the package's receipt, `com.sum.syndeo.app`.

  Nothing goes in `/usr/local`: no command and no link. It needs an
  administrator, Apple Silicon and macOS 13 or later, and installs only on
  the startup disk, always in `/Applications`.
- **Its two scripts.**
  - The preinstall writes nothing. It refuses:
    - while Syndeo or its helper runs from `/Applications`, or any program of
      the v0.1.x package runs from its own tree (below);
    - a `Syndeo.app` there that no Syndeo package installed;
    - one changed since it was signed, or not what its receipt says;
    - a package older than the one installed.
  - The postinstall checks that the bundle is exactly this version, its
    signature intact. Then it removes the v0.1.x command-line package, if it
    is there (below).

  Installer itself says only that the installation failed. The scripts say
  why, one `syndeo preinstall: refusing: …` line per reason. Installer
  normally records those lines in `/var/log/install.log`, but they are not
  guaranteed to appear there.
- **Over the v0.1.6 or v0.1.7 package.** Its receipt is `com.sum.syndeo.pkg`.
  The package removes it only if it is exactly as its own package left it:
  - its seven links in `/usr/local/bin`, then `/usr/local/libexec/syndeo`,
    each path looked at again just before it goes;
  - `/usr/local/libexec` itself, only if it is an empty directory exactly as
    that package created it (root:wheel, 0755, no access control list, flags
    or extended attributes) and no other package claims it. Otherwise it
    stays, harmlessly;
  - its receipt, last.

  Quit anything of it first: the package refuses while any of its programs
  runs from `/usr/local/libexec/syndeo`, however it was started.
  `/usr/local/bin` itself and everything else in it stay. Without that
  receipt, nothing in `/usr/local` is looked at, so the commands `install.sh`
  puts there, or anywhere, are never touched. In any other state the package
  refuses, and touches none of it: a file changed or missing, an extra one, or
  a command `install.sh` put over one of its links. Repair it by installing
  its own package again, or remove it with
  `sudo /bin/sh /usr/local/libexec/syndeo/<old version>/uninstall.sh`, then
  install this one. If the removal is interrupted, installing the same
  package again finishes it.
- **Upgrading.** Quit Syndeo first: Installer would replace it while it runs,
  so the package refuses to.
  - If an upgrade fails, Installer undoes nothing: the new bundle stays, under
    the old receipt. Install the same package again to finish it. Until then
    every other package, older or newer, is refused, and so is the
    uninstaller.
- **Downgrading is refused.** Remove Syndeo.app with its uninstaller first,
  which also forgets the package's receipt. After Syndeo.app is moved to the
  Trash, its receipt remains, and an older package is still refused until
  that receipt is forgotten:

  ```sh
  sudo /usr/sbin/pkgutil --forget com.sum.syndeo.app --volume /
  ```
- **Signing.**
  - In a signed release, Syndeo.app and its helper are signed with a
    Developer ID Application identity, with the hardened runtime and no
    entitlements, and notarized with the command-line binaries, the ticket
    stapled. The package is signed with a Developer ID Installer identity,
    notarized, and its ticket stapled. Gatekeeper has to accept both.
  - An unsigned build's application is signed ad hoc, and its package not at
    all. Downloaded in a browser, Gatekeeper rejects both.
- **What was tested.** Every pull request builds the binaries and Syndeo.app
  as a release does, builds the package from the app, inspects it, and
  installs it for real on a disposable GitHub-hosted macOS 15 runner. The
  test covers:
  - a download quarantined as Safari leaves one, and Gatekeeper's verdict on
    it, then installed;
  - the application opened by its path, as Finder opens it: its bundle
    identifier, its executable, and its helper running from inside the
    bundle, byte for byte the one the package carried;
  - the published 0.2.0 and 0.2.1 packages, each installed, and this one
    installed over it, as every 0.2.0 and 0.2.1 customer upgrades: the
    receipt, the bundle, its signature and its uninstaller the new
    package's, and the user's files and preferences kept byte for byte;
  - the published v0.1.6 and v0.1.7 packages removed, every kind of change to
    them refused, and an interrupted removal finished;
  - the commands `install.sh` put in `/usr/local/bin`, left alone;
  - upgrades, a failed upgrade and its repair, a downgrade refused, a
    reinstall, and refusals while the app runs and while a v0.1.x program
    runs;
  - the Trash: an older package refused, the same one reinstalled, opening
    by the bundle identifier choosing the copy in `/Applications` over the
    trashed one (both registered with LaunchServices by the test itself),
    and a deliberate downgrade once the receipt is forgotten;
  - the uninstaller, and a receipt that cannot be forgotten, with the user's
    data kept throughout;
  - the runner put back afterwards.

  A signed release runs the same test on its signed package, where
  Gatekeeper has to accept it.
- **One customer's journey** (`ci/test-journey.sh`), on another runner, one
  that has built nothing and holds nothing of Syndeo, with the exact package
  that was built, required by its SHA-256:
  - downloaded, quarantined as a browser leaves it, and Gatekeeper's verdict
    on it;
  - installed, and Gatekeeper's verdict on the installed application;
  - opened by its path, its start page shown, and an https page opened
    through Syndeo's proxy, pinned to Syndeo's own authority, with that
    authority in no trust settings and in no keychain;
  - Reload, pressed as a person presses it, asking the site again through
    Syndeo's proxy (a 304 for what the proxy holds, or a new page), never
    answered from the proxy's cache alone, the page still its own;
  - quit, with nothing left running, then opened and used again;
  - installed again over itself with the user's data kept, and opened once
    more;
  - removed with its uninstaller, the user's data kept;
  - the trust settings, keychains and certificates exactly as before, and the
    runner put back.

  A pull request's package is signed ad hoc, so there Gatekeeper has to
  reject it, and installing and using it are still tested; it is kept for one
  day as `pr-package-adhoc-unsigned-<commit>`, for that journey alone. A
  release runs the same journey on the exact signed, notarized and stapled
  package it would publish, where Gatekeeper has to accept it. It repeats
  none of the test above.
- **The application itself** (`ci/test-app.sh`), on a disposable runner of
  its own, built as a release builds it:
  - opened, browsed, its last window closed and a window opened again, and
    quit; its search settings kept; an `https` page opened, pinned to
    Syndeo's authority, with that authority in no trust settings;
  - its sidebar, beside the page: Hide Sidebar, Back, Forward and Reload
    across its top, the address field with the route and Copy Link in it,
    the tabs' rows with New Tab the last, and Downloads at its foot, in that
    order, with AppKit's tab bar hidden; and ⌘S hiding it, the page taking
    its room, and showing it again as it was;
  - the command bar: File > New Tab opening it, and no tab; Escape putting
    it away; Return opening what was typed in a new tab, or, with nothing
    typed, the start page; and an open tab suggested for what is typed,
    and brought to the front when chosen, opening no other;
  - tabs, read from the sidebar's rows as a person sees them: links opened
    in tabs with ⌘, ⇧⌘ and the middle button, ⌘1 to ⌘9, a row pressed, a
    row's own menu by a right-click, and by a Control-click, which chooses
    no tab, Duplicate Tab, Pin Tab, Close Other Tabs, Recently Closed and
    Show All Tabs; the session kept at quit and opened again; and Clear
    Browsing Data forgetting closed tabs and the session;
  - the sidebar as the person changes spaces, two of them, the second
    empty: Next Space into it, Previous Space, a space's emoji pressed in a
    second window's switcher, and Delete Space each leave the window in
    front showing the space then current, its name, its tabs and New Tab,
    and every window saying that space's name; and no sidebar refresh
    failing;
  - the sidebar with 30 tabs: one row for each tab, held by the window in
    front alone and each made once, not one in each window; and the app's
    physical footprint growing less than 100 MB from one tab to 30, each
    brought to the front, a ceiling midway between what was measured with
    the backdrop a gradient layer (59.5 and 61.4 MB) and with it a bitmap
    of the window (139.0 MB);
  - a Syndeo.app whose proxy cannot start, which has to refuse to browse;
  - the address field's route against what WebKit actually does, what the
    proxy caches, and Clear Browsing Data;
  - a WebSocket through Syndeo, opened, carried both ways and closed cleanly,
    with nothing of it cached, and WebRTC going around Syndeo, as the start
    page says;
  - agents driving it, on a runner of their own: off until turned on; the
    prompt, answered by presses as you would answer it, before anything is
    done; allowed, denied, once and for the session; their pages through
    Syndeo's proxy in tabs saying who controls them, in a banner across the
    top of the page, over none of it and covered by nothing; reading,
    clicking, typing, scrolling and a screenshot; JavaScript only with its
    own leave; Stop and Revoke All; MCP; a connection from another user
    refused; and beside the person's tabs: none of the agent's in the
    session kept at quit or in Recently Closed, ⌘1 to ⌘9 within the window
    in front, and none of the person's in the agent's list; and, with the
    person's favorites and two spaces kept, nothing of the person's in the
    agent's window: no favorite, space, folder or Downloads button, and no
    Add to Favorites or folder in its tab's menu; all its tabs still listed
    after the person switches spaces; and New Tab there showing the command
    bar over the person's own window; and, in an agent's tab, its goto to a
    file and its click on a link marked for downloading both refused, the
    agent told so, and no download begun or file saved;
  - downloads in your window: files an `https` page links, directly and
    through a redirect within its origin, saved byte for byte, each on a TLS
    connection of its own, with a certificate the window has not seen,
    pinned to Syndeo's authority as the window's pages are; nothing saved
    from a download redirected to an IPv6 address with a zone, or to a
    `file:` address; nothing of a download's address in the app's log or
    its proxy's; the window's rule for downloads: a hidden frame from
    another origin saving nothing, whether by a script's `click()`, its own
    address or a meta refresh, a page trying three automatic downloads as it
    loads saving its first alone, and the list showing the rest blocked, and
    a person's click on a link marked for downloading, and on a plain link
    to a file, each saving its file on that page; and Clear Browsing Data,
    with one download finished and one still coming in, cancelling the one
    coming in, the origin seeing it stop and nothing of it left in
    `~/Downloads`, keeping the finished file byte for byte, and emptying the
    list;
  - twenty-eight mutants, each the application with one safeguard taken
    out, every one of which the test has to catch: among them an agent's tab
    allowed to download, a download's TLS challenges left to macOS, a frame
    inside a page let to download, a page let to download by itself without
    limit, the downloads kept after Clear Browsing Data, the sidebar's rows
    made in every window of a tab group, the backdrop drawn as a bitmap of
    the window, an agent's window showing the person's favorites or
    following their spaces, and a space switched to that lists nothing;
  - its controls in its sidebar and browsing, in light and in dark
    appearance, with pictures of each kept with the run's logs.
- **Checked by hand, for every signed release:** on an existing Mac and
  account, an administrator's included, installing by opening the package in
  Finder, which runs Installer's window and asks for an administrator's
  password. Where Syndeo is already installed, that is the normal upgrade,
  and the version it started from is recorded. Syndeo.app is then opened
  from `/Applications` and used as a customer would, with no trust setting
  or keychain changed. CI cannot drive Installer's window, so it is a manual
  check before the release's tag (see [Releasing](#releasing)), not
  something a pull request waits on. A clean environment is CI's to cover:
  the first install on a pristine runner and the customer's journey above.
- **What was not tested:**
  - the refusal of Intel Macs and of macOS before 13, which rests on the
    package's metadata alone, with no such runners to try it on;
  - in the application: making favorites, spaces and folders, and
    dragging a tab onto them; the command bar's suggestions of favorites;
    the sidebar peeking back from the window's left edge; Copy Link's copy;
    and a download the page starts from a click on a button, or from Return
    or Space. CI writes favorites, spaces and a folder into Syndeo's
    preferences for the checks above, and does not make them as you would.
    The rules of favorites, spaces and folders, the order of the sidebar's
    rows and the window's rule for downloads are tested in plain Rust
    (`favorites.rs`, `spaces.rs`, `sidebar_model.rs` and `downloads.rs`),
    apart from the running app.

## The command-line tools

A separate installation from Syndeo.app, for one user, on macOS on Apple
Silicon, or Linux on x86_64 or arm64: the `syndeo` command and the programs
beside it, from the release's tarball. Syndeo.app's package does not install
them, and Syndeo.app does not use them. They keep their own data, in
`~/.syndeo`, apart from the application's.

```sh
curl -fsSL https://raw.githubusercontent.com/SUM-INNOVATION/syndeo/main/install.sh | sh
```

It downloads the release built for your machine, checks it against the published
`SHA256SUMS`, and puts the binaries in `~/.local/bin`. No `sudo`, and nothing
written outside your home directory. `SYNDEO_INSTALL_DIR` moves them;
`SYNDEO_VERSION` pins a version. If that directory is not on your `PATH`, it
says which file to add it to for your shell. On Linux it also checks that the
keystore can start, and says what to install if it cannot (see below).

They all have to live in the same directory. The shell starts the network
process and the keystore by looking beside itself, which is what keeps a build
tree and an install both working without either being told where the other is.

Then:

```sh
syndeo browse https://www.rust-lang.org/ --twice   # the second fetch says cache
syndeo doctor                                      # what is set up, and where
```

Piping a script into a shell is worth being unhappy about. The script is
[`install.sh`](install.sh) — read it first, or skip it: the tarballs and the
`SHA256SUMS` covering them are on the
[releases page](https://github.com/SUM-INNOVATION/syndeo/releases), and
unpacking one yourself does the same thing.

### What they need

- **macOS 13 or later, Apple Silicon.** Intel Macs have no prebuilt release;
  they build from source.
- **Linux with glibc 2.35 or later** — Ubuntu 22.04, Debian 12, Fedora 36, and
  anything since. `syndeo-ui` additionally wants a Wayland or X11 session and a
  GPU that Vulkan or GL can reach.
- **`libdbus-1.so.3` on Linux, for the keystore** — `libdbus-1-3` on Debian and
  Ubuntu, `dbus-libs` on Fedora. A desktop install has it; a minimal server or
  container image may not, and then the keystore cannot start at all. The
  installer checks and says so, and `syndeo` reports a keystore that exits
  before it is ready, rather than waiting for it.
- **A Secret Service implementation on Linux** — gnome-keyring or KWallet —
  before `syndeo-keystore init` will work, because the wrapping key is never a
  file we wrote. Everything that is not the keystore runs headless.
- **Windows and ChromeOS**: not yet, and tracked at
  [#17](https://github.com/SUM-INNOVATION/syndeo/issues/17).

**From v0.1.7, the macOS binaries are signed with a Developer ID and
notarized.** Releases through v0.1.6 are ad-hoc signed, without Developer ID
or notarization: installed with the one-liner above, those binaries are not
quarantined and run, while an archive of them downloaded in a browser is
quarantined, and Gatekeeper rejects its executables — use the one-liner for
them instead.

**No macOS build enforces Secure Enclave presence (Touch ID), signed or not.**
The keystore keeps its wrapping key in the ordinary login keychain, reports
platform presence as unenforced, and requires the passphrase. The data
protection keychain that would gate the key needs a keychain access group
entitlement that only a provisioning profile can authorise, and a standalone
executable cannot carry one: signed with it anyway, macOS kills it at launch.
`syndeo-keystore status` reports this.

### Verifying a download yourself

```sh
curl -fsSLO https://github.com/SUM-INNOVATION/syndeo/releases/latest/download/SHA256SUMS
shasum -a 256 -c SHA256SUMS --ignore-missing
```

## The three boundaries

These are load-bearing. Get them right at the start and everything else is
refactorable; get them wrong and no amount of later work recovers it.

1. **`syndeo-servo` opens no socket; Syndeo.app and `syndeo-webkit` are
   configured to use the proxy.** Servo sends a `NetRequest` and receives
   bytes: sockets, DNS, certificates and the cache all live behind that one
   call, in `syndeo-net`, and the renderer itself opens no socket. Syndeo.app
   and `syndeo-webkit` hold to something weaker: their web views are
   configured to send their HTTP and HTTPS traffic, WebSockets included,
   through `syndeo-proxy`, in front of `syndeo-net`. That is a configuration,
   not a sandbox, and it has exceptions. WebKit was seen to send requests for
   localhost and loopback addresses directly, never to the proxy. And it does
   not cover transports WebKit sends outside its proxy setting: WebRTC,
   measured, connects directly.
2. **The agent never talks to the keystore.** `ShellRequest` has no keystore
   variant, so there is nothing to call. The agent is not told where the keystore
   listens, and it refuses to start if it finds a session secret in its
   environment — a leak surfaces at startup rather than in an incident report.
3. **The keystore exposes exactly one operation**: sign this payload, because the
   shell confirmed it. A signature needs a confirmation carrying a MAC over the
   origin, the purpose, the payload hash and the text the user actually read. The
   shell and keystore share the secret that makes one valid; the agent does not.

## Layout

| Crate | What it is |
| --- | --- |
| `syndeo-cache` | RFC 9111 policy, redb index, BLAKE3-addressed blob store, Subresource Integrity |
| `syndeo-net` | tokio, hyper, rustls, hickory DNS, and the fetch API the rest of the tree uses |
| `syndeo-peer` | libp2p peer fetch, where a request names a hash and nothing else |
| `syndeo-ipc` | framed transport, the typed protocols, and shell-issued signing confirmations |
| `syndeo-keystore` | sealed root secret, SLIP-0010 per-origin derivation, one operation |
| `syndeo-dom` | a headless DOM: prose, links, forms, subresources, integrity metadata |
| `syndeo-agent` | the agent process, sandboxed by what it is given |
| `syndeo-shell` | the process model and the prompt, as a library, plus the `syndeo` command |
| `syndeo-ui` | the windowed shell: winit, wgpu, egui, accesskit |
| `syndeo-servo` | Servo embedded, with its resource loading replaced by the net process |
| `syndeo-webkit` | WebKit embedded, configured to send its traffic through syndeo-proxy (localhost and loopback excepted), with the proxy's certificate pinned — the one that plays video (macOS) |
| `syndeo-app` | Syndeo.app, the macOS application: AppKit windows and tabs with WebKit in them, each sent through syndeo-proxy (localhost and loopback excepted) and pinned to the proxy's authority, which macOS is never asked to trust |
| `syndeo-proxy` | a local intercepting proxy: the one Syndeo.app and `syndeo-webkit` browse through, and one to measure the cache on real traffic |

## Build order

Steps one and two are where the product risk lives, and they are the cheapest
steps. Everything from four onward is integration work that is mostly a function
of hours.

1. **Cache crate standalone**, with an RFC 9111 conformance suite, a redb index
   and content-addressed blobs. No browser. — *done*
2. **Wrap it in a local intercepting proxy.** Point ordinary Chrome at it. Measure
   hit rate and dedupe ratio on real traffic. This is the go/no-go. — *done*
3. **Net process**: hyper, rustls, the cache behind a fetch API. Still no
   browser. — *done, including HTTP/3 over QUIC behind `Alt-Svc`*
4. **Embed Servo**, replace its net crate with this one. — *done, behind the
   `renderer` feature; see below for what that costs to build*
5. **Split the process model out properly.** Keystore, then agent. — *done, ahead
   of step four, because the boundaries are cheaper to draw before there is a
   renderer to draw them around*
6. **Replace the shell UI** with our own. — *done; `syndeo-ui` is a window, and
   the terminal front end is still there beside it*

The agent-first alternative to step four — a headless DOM rather than pixels — is
`syndeo-dom`, and it is what the agent reads today.

## Build from source

A stable Rust toolchain and, on Linux, the development packages for D-Bus and
the window system:

```sh
sudo apt-get install -y pkg-config libdbus-1-dev libxkbcommon-dev libwayland-dev \
  libx11-dev libxrandr-dev libxi-dev libxcursor-dev libxinerama-dev \
  libgl1-mesa-dev libegl1-mesa-dev
```

Then:

```sh
cargo build --release
export PATH="$PWD/target/release:$PATH"
```

`syndeo-servo` is not in that build, or in the release archives from v0.1.3
on; v0.1.1 and v0.1.2 did include it. See below for what it costs to build.

## Running it

### A page, rendered

> **Experimental, for development only — unsafe for untrusted sites.**
> `syndeo-servo` does not enforce cross-origin reads, so a page can read other
> origins' responses, including services on your machine and your network; it
> sends form POST bodies empty; and it buffers every response completely, with
> no size cap. It prints those three reasons every time it starts, and `--help`
> gives them too, along with which releases included it: it is left out of the
> release archives from v0.1.3 on, though v0.1.1 and v0.1.2 included it. If you
> unpacked it from one of those, all of this applies. To browse, use
> Syndeo.app or `syndeo-webkit` (macOS), or `syndeo-ui`.

```sh
cargo build -p syndeo-servo --features renderer     # long; see below
syndeo-servo https://www.rust-lang.org/
```

A real renderer — SpiderMonkey, Stylo, WebRender — that opens no socket. Servo
asks the embedder about every HTTP load through `load_web_resource`, and every
one of them is answered from the network process instead. Nothing is ever handed
back, because a declined load is one Servo would perform itself.

What that is worth, measured rather than asserted: loading `rust-lang.org` makes
78 resource loads, all 78 go through the net process, and on the second visit all
78 come back marked `cache`. While it runs, `lsof` on the renderer shows no
network sockets at all and `lsof` on the net process shows the TCP connections
and the QUIC socket. The renderer inherits the cache, the peer fetch and the DNS
policy without knowing any of them exist.

Registering a protocol handler would have looked tidier and does not work:
Servo's `ProtocolRegistry` refuses `http` and `https` by design. Resource-load
interception is the supported way in front of them. It can take a body in
pieces, but this embedding does not use that yet: each response is fetched
whole from the network process and handed to Servo in one piece, with no size
cap, which is one of the reasons for the warning above.

**Building it is the expensive part.** The feature is off by default because
Servo brings SpiderMonkey, Stylo and WebRender: about 1,200 crates and a 450 MB
debug binary. Everything in `syndeo-servo` that could be written and tested
without Servo is outside the gate, in `bridge.rs`.

It also needs a Python ≥3.11 as `python3` on `PATH`, for Servo's WebIDL codegen.
The system Python on macOS is 3.9, and the failure does not name the cause — it
is a `SyntaxError` on a `match` statement, hundreds of crates in. On macOS:

```sh
brew install python@3.12
mkdir -p .python && ln -sf "$(brew --prefix python@3.12)/bin/python3.12" .python/python3
PATH="$PWD/.python:$PATH" cargo build -p syndeo-servo --features renderer
```

Servo's build script looks for `uv` first, which does not help here: the
published crate ships no `uv.lock`, so `uv run --frozen` has no project to run
in and the fallback to `python3` is what actually decides the version.

### A page that plays

```sh
syndeo-proxy ca --trust                  # once: it asks first, then macOS asks for your password
syndeo-webkit https://www.youtube.com/watch?v=wXtngLBkK4Q
```

On a Mac, [Syndeo.app](#syndeoapp) is the browser to use, and it needs no
trust step. `syndeo-webkit` is the command-line one, and it does.

macOS only. This is the one that plays video: WebKit for the engine, so Media
Source Extensions and adaptive streaming work, with its HTTP and HTTPS loads —
the DASH segments included — going through `syndeo-proxy` into our own cache,
except loads of localhost and loopback addresses, which WebKit was seen to
make directly. It starts that proxy itself, on a port the system picks, and
stops it again however it exits. That proxy answers only this browser: every
request to it has to carry a credential made for this launch, which WebKit is
given and nothing else on the machine is. The installer puts it beside the
proxy from 0.1.3 on.

Plain `http://` pages load through it from 0.1.4 on. In 0.1.3 every one of
them failed: WebKit sends them down a `CONNECT` tunnel as plain HTTP, and the
proxy expected TLS inside every tunnel.

If you unpacked the 0.1.2 archive by hand and ran its `syndeo-webkit`, upgrade:
that build's proxy followed redirects itself, so a page could run as the site
that redirected to it. The installer never installed that renderer.

Tabs: `⌘T` opens, `⌘W` closes, `⌘[` and `⌘]` cycle, `⌘1`–`⌘9` jump. Hidden
rather than destroyed, so a tab keeps its scroll position, its heap and its
playing video, and all of them share one process.

Boundary one holds differently here, and more weakly, which is worth stating
rather than glossing. With Servo the renderer opens no socket at all, because
Servo asks the embedder about every load. WebKit will not do that —
`WKURLSchemeHandler` refuses `http` and `https` — so instead the web view is
configured to send its traffic through syndeo-proxy, with the proxy's
certificate pinned. That is a configuration WebKit honours for the loads it
makes, not a sandbox Syndeo controls and not something the kernel enforces.
Anything WebKit does not send through its proxy setting is not covered by it:
requests for localhost and loopback addresses, which WebKit was seen to send
directly, are one such case, and WebRTC, which connects directly, is another;
see *Known gaps*.

The trust step is not decoration. Caching HTTPS means terminating it, and
WebKit validates subresources in its *networking* process, which never consults
an anchor pinned inside ours — so without it a page loads its document and
silently drops everything else. The authority is generated on your machine,
goes in your login keychain for your user only, is trusted for TLS and nothing
else, needs no `sudo`, and comes out again with `syndeo-proxy ca --untrust`.
Anyone who takes its private key can impersonate any site to you, which is why
`--trust` asks before it acts and tells you where that key is.

### The window

```sh
syndeo-ui https://www.rust-lang.org/
syndeo-ui --no-keys https://example.test/   # browse without opening the keystore
```

`winit`, `wgpu`, `egui` and `accesskit` — the stack servoshell uses, so there is
a working reference for the day a renderer needs a surface. The reader pane shows
the headless DOM rather than a rendered page, and says so; step four is what puts
layout behind it. The side panels are the cache counters and the peer ledger.

Accessibility is wired from the start rather than retrofitted: the accessibility
tree is published, and the controls whose visible text is a glyph — back, reload,
the panel toggles — carry explicit names, because `←` is not a name.

### Read a page from the terminal

```sh
syndeo browse https://www.rust-lang.org/ --full --twice
```

The second fetch reports `cache`. `--full` lists links, forms, and every
subresource with whether it declared an integrity hash — which is the same thing
as whether it is eligible for peer fetch.

Everything a page supplies is printed without its control and format
characters, so a page cannot move the cursor, clear the screen, set the
clipboard or reorder text in your terminal. `--json` is left as it is: JSON
escapes those characters itself.

Parsing a page is bounded. Some markup costs html5ever far more than its size —
a one-megabyte page nested two hundred thousand deep takes html5ever alone 48
seconds in a release build — so
every page is parsed against a fixed budget of work, and one that would cost
more is parsed only as far as the budget goes. `browse` says when a page was cut
short, and how much of it was parsed; `--json` gives the same as `cut_short`,
which is `null` for a page parsed whole.

Three limits are involved, and none stands in for another:

- **The parser's work budget** bounds what parsing a body that has arrived may
  cost.
- **The whole-body ceiling**, 64 MiB, bounds how much of a response `browse`,
  the agent, the window and Servo collect to parse at all. The network process
  streams an ordinary response on to them as it arrives, whatever its length
  (the exceptions are under `max_body_bytes`, next); a response that declares
  a larger length is refused before its body is read, one that does not is
  refused at the piece that crosses the ceiling, and the connection is closed
  so the origin is let go. The proxy streams, and is not bound by it.
- **The network process's `max_body_bytes`**, also 64 MiB by default, is a
  different limit on different responses. An ordinary GET or HEAD from the
  origin streams through however large it is, and past this limit is simply
  not cached. A response the network process has to hold whole before it can
  use it is buffered instead, and refused past this limit: one whose caller
  declared its integrity, which is checked before any of it is passed on; the
  response to any method but GET, HEAD, OPTIONS and TRACE; a revalidation
  answered with a full body; and a background refresh.

### Measure the cache on real traffic

```sh
syndeo-proxy ca            # prints the authority path and how to trust it
syndeo-proxy run           # listens on 127.0.0.1:8899

/Applications/Google\ Chrome.app/Contents/MacOS/Google\ Chrome \
  --proxy-server=http://127.0.0.1:8899 --user-data-dir=/tmp/syndeo-measure
```

Every response carries `x-syndeo-source`: `cache`, `revalidated`, `origin`,
`peer`, `stale-on-error`, or `pass-through`. Statistics are at
`http://syndeo.local/stats` through the proxy, or `syndeo-proxy stats`.

A request body larger than `--max-request-body` (64 MiB by default) is refused
with 413 before it reaches the origin. A `syndeo-proxy run` like this one asks
its clients for no credential, so anything on the machine that can reach
127.0.0.1:8899 can use it while it runs; only the proxy `syndeo-webkit` starts
for itself requires one.

The proxy has a cache of its own, at `<SYNDEO_HOME>/proxy/cache` (`--cache`
moves it), apart from the one `syndeo browse` and the other command-line tools
use at `<SYNDEO_HOME>/cache`. So its hit rates and statistics are the proxy's,
not the command line's, and the two can run at once. Upgrading to 0.1.3 starts
the proxy's cache empty. Proxy traffic is not partitioned by site: see *What it
does not tell anyone*.

When the program that started the proxy quits normally, it closes the pipe
the proxy reads, and the proxy writes its statistics and its entries' use
stamps to disk before it exits; it is given two seconds for that, then
terminated, then killed. The proxy also writes them every 32 requests. A
crash or a forced kill loses what it counted since it last wrote them.

The proxy caches only what came from the public internet. A response whose
connection was to a loopback, private, link-local, shared (carrier-grade NAT)
or other address that is not publicly reachable is passed on and never
stored, even when a public name resolved there: it is the address the proxy
actually connected to that counts, not the name in the URL.

Trust the authority for the duration of the measurement and remove it after. It
exists so an ordinary browser will talk to us before any of the browser is
written, and for no other reason.

### Keys

```sh
syndeo-keystore init                      # shows a recovery phrase once
syndeo identity https://wallet.test       # the key that origin sees, and no other
syndeo sign --origin https://wallet.test --message "transfer 10 SUM" \
  --purpose transaction
```

`syndeo sign` shows the payload and asks. `--yes` takes the invocation itself as
the confirmation, which is legitimate only because the user typed the payload;
it is not reachable from the agent boundary.

The purpose you give is shown and bound into the shell's confirmation, but it
is not part of what is signed: the signature is a plain ed25519 signature over
the payload, so anything verifying it cannot tell a login from a transaction.
Changing that changes every signature, and is left for a later release.

### The agent

```sh
syndeo agent "read https://www.rust-lang.org/"
syndeo agent "crawl https://www.rust-lang.org/"
syndeo agent "sign https://wallet.test anything"     # goes in front of a human
```

The agent can also ask for your identity at a site — the public key and
address that site sees. The shell checks the origin, then asks you before the
keystore is asked anything; a run with nobody to ask declines.

### Peer fetch

```sh
syndeo browse https://example.test/ --peer on
syndeo browse https://example.test/ --peer /ip4/10.0.0.5/tcp/4001
```

A peer is asked only for a body the page already named by hash. No declared
integrity, no peer request.

What a node offers to peers is as narrow: only bodies it stored itself and
has checked against a hash some page declared. A peer can ask for one by that
hash, or by its content address; any other body is answered as one the node
does not have. A body it got from a peer is used for the request and not kept,
so it is not offered on.

To seed rather than browse, run a node that stays up:

```sh
syndeo peer serve                      # prints the address to dial it at
syndeo peer serve --serve-only         # answer, never ask
syndeo --peer <multiaddr> peer status  # who is connected, and what they have given
```

Discovery is Kademlia on `/syndeo/kad/1.0.0` — deliberately not the public IPFS
DHT — so a node reaches peers nobody named to it. Each peer has a ledger of what
it gave and what it took; a node that only takes gets an opening allowance and is
then asked to wait.

What this does and does not buy is in `syndeo-peer`'s crate documentation, in
detail. The short version: a peer never learns a URL from you, but it does learn
which hashes you want and when, and that is not the same as anonymous.

### Tools

The agent can run WebAssembly tools, loaded with no imports at all — no
filesystem, no clock, no sockets — so a tool reaches exactly what it is handed.

```sh
syndeo agent "tools"                                  # what is installed
syndeo agent "tool wordcount https://example.test/"   # run one over a page
```

`crates/syndeo-agent/tools/wordcount.wat` is an example, written as readable text
rather than a binary on purpose.

## Memory, measured against Safari

Same page, same interval, both sides sampled rather than snapshotted:

| YouTube watch page | Syndeo | Safari |
| --- | --- | --- |
| main WebContent | 915 MB | 969 MB |
| second WebContent (the page's iframe) | 36 MB | 46 MB |
| host / browser process | 100 MB | 159 MB |
| **one window, one page** | **~1051 MB** | **~1293 MB** |

| rust-lang.org | Syndeo | Safari |
| --- | --- | --- |
| WebContent | 43.6 MB | 46.2 MB |

**Per tab, in Syndeo.app.** Each tab is a web view of its own, with a
WebContent process of its own. With the same small page through Syndeo in
one tab and then in five, the resident memory sampled four times over the
same interval on a CI runner (`ci/test-app.sh tabs`, run 43128672146):

| Syndeo.app | one tab | five tabs | each tab past the first |
| --- | --- | --- | --- |
| the app's own process | 70 MB | 82 MB | +3.0 MB |
| WebContent | 36 MB, 1 process | 161 MB, 5 processes | +31.2 MB, 1 process |

A heavier page costs its WebContent process what it costs Safari (above).

The engine costs what Safari's engine costs, because it *is* Safari's engine;
the difference is the host process, where ours is smaller. Safari's fixed
overhead is amortised across its other tabs and ours is not, so past roughly a
dozen tabs the comparison turns around.

**The sidebar, with many tabs.** Each tab's window has a sidebar, but only
the window in front of its tab group holds rows: one for each tab, made
once, and handed to whichever tab comes to the front, so 30 tabs make 30
rows, not 30 in each of 30 windows. The window's backdrop is a gradient
layer Core Animation draws, with no bitmap of the window kept behind each
tab. The app's own process, by its physical footprint (what Activity
Monitor calls its Memory), with a small page in each tab, each tab brought
to the front by its row, in a window of 1024 by 681 points on a CI runner
(`ci/test-app.sh sidebar`, run 43128672146):

| Syndeo.app | 1 tab | 10 tabs | 30 tabs | 50 tabs |
| --- | --- | --- | --- | --- |
| the app's own process | 21.2 MB | 36.4 MB | 86.0 MB | 144.5 MB |

With the backdrop drawing itself instead, into a bitmap of the window kept
behind each tab, the same footprint grew 139.0 MB from one tab to 30 (run
42545865986), against 64.8 MB here.

Getting this right took three attempts and produced two published numbers that
were wrong, both in our favour, from two mistakes worth naming:

- **Attribution.** WebKit's WebContent processes are XPC services parented to
  `launchd`, so "the new process" is whichever appeared in the window — and with
  Safari open, some of those are Safari's.
- **Picking the wrong process.** A page with an iframe gets two WebContent
  processes, a main frame and a small one for the embed. Reading the small one
  gave "Safari uses 50 MB on YouTube" while its main frame was using 969 MB.

[`ci/measure-memory.sh`](ci/measure-memory.sh) does it properly — every process
printed, ours told from Safari's by container, both sides sampled over the same
interval — so the next person does not repeat it.

## What it does not tell anyone

Privacy here is a set of defaults, not a setting. Each of these is on without
being asked for, and each costs something that is named rather than hidden.

**The cache is partitioned by the top-level site** — for everything that goes
through `syndeo-net` directly: `syndeo browse`, `syndeo-ui`, the agent and the
renderers it serves. A cache keyed on the URL
alone is shared across every site you visit, and that is a way to be tracked: an
advertiser embedded in two places can time a fetch for a resource and learn
whether you have been somewhere it was already loaded — no script, no cookie,
just the difference between eight milliseconds and eighty. Chrome partitioned
its cache in 2020 and Safari before it. The key here is the top-level
document's *origin*, which is stricter than Chrome's registrable domain and
needs no public suffix list to compute.

What that costs is hit rate on third-party resources. What saves it is that the
blob store is content-addressed: two sites loading the same framework hold two
entries and **one copy of the bytes**. Partitioned for privacy, deduplicated
for size — a test asserts exactly that, because it is the claim the trade rests
on. `syndeo-net --unpartitioned-cache` turns it off, and exists so the two hit
rates can be measured against each other rather than argued about.

`syndeo-proxy`, and so Syndeo.app and `syndeo-webkit`, is not partitioned. A
browser behind a proxy does not say which page a request came from, so the
proxy has no top-level site to partition by, and its cache is shared across
every site browsed through it. The timing attack described above works
against it. Syndeo.app also has one browsing profile, whose cookies and
website storage every site shares; Clear Browsing Data empties both.

**WebRTC goes around Syndeo.** In Syndeo.app and `syndeo-webkit` it connects
directly, so a page can learn your public IP address through it. Syndeo is
not a VPN.

**The proxy says it is a proxy.** Requests it forwards carry `Via: 1.1 syndeo`
on the end of whatever chain they arrived with, as HTTP requires of a proxy and
as the proxy needs in order to recognise a request that has come back to it.
So a site can tell that a request came through Syndeo's proxy.

**DNS goes over HTTPS by default.** The system resolver sees every hostname you
visit, in plaintext, and hands it to whoever runs it. The default is
`doh:cloudflare`; `--dns doh:google`, `doh:quad9` and `dot:cloudflare` are
there, and `--dns system` goes back to the resolver the machine is configured
with. Two honest costs: it points your lookups at one operator instead of your
ISP, which is a different trust rather than none; and it breaks captive portals
and split-horizon corporate DNS until you pass `--dns system`.

**Nothing is reported anywhere.** No telemetry, no analytics, no crash
reporting, no update ping. Nothing in this tree sends anything anywhere except
to the page you asked for, the DNS resolver named above, and — only when you
turn it on — peers.

**Credentials do not follow a redirect across origins.** `Authorization`,
`Cookie` and `Proxy-Authorization` are dropped when a redirect changes origin.

**A peer is asked only for a body the page already named by hash**, and peer
fetch is off unless you turn it on. What it does and does not buy is in
`syndeo-peer`'s crate documentation: a peer never learns a URL from you, but it
does learn which hashes you want and when, and that is not the same as
anonymous.

## Root secret custody

The seed is never a plaintext file. In order of what an attacker has to get past:

1. **Two independent seals.** Argon2id over the user's passphrase seals the seed,
   calibrated at setup to about a quarter second on the machine it runs on. A
   random wrapping key held by the operating system's credential store — Keychain,
   Secret Service, Credential Manager — seals that. The passphrase layer is on the
   inside on purpose: a compromised Keychain yields a blob that is still
   passphrase-protected. Both are XChaCha20-Poly1305.
2. **Filesystem posture.** `~/.syndeo/.keystore/seed.sealed`, directory 0700, file
   0600, hidden, excluded from Time Machine, and audited for symlink, ownership
   and mode before every open — every open, not once at setup.
3. **Per-signature consent.** The shell renders the exact bytes and the user
   agrees to those bytes. The confirmation is single-use, expires in two minutes,
   and is bound to the origin, so consent for one site can never produce a
   signature for another.
4. **A recovery phrase**, BIP-39, shown once at setup and never written down by
   us. Losing both factors is unrecoverable by design, which is precisely why the
   phrase exists.

### On `sudo`

Deliberately not used, and not recommended. A root-owned key file means the
keystore runs privileged or shells out to a setuid helper, which is a far larger
attack surface than the credential store; and macOS caches sudo credentials for
five minutes by default, so it is weaker than a per-operation check anyway. The
correct equivalent of "requires sudo" for a signing key is per-signature user
presence.

### What presence actually means today

Two things provide it, and they are not the same:

- **Platform presence** — the Keychain item carrying
  `kSecAttrAccessibleWhenUnlockedThisDeviceOnly` and a `SecAccessControl`
  requiring `.userPresence`, so Touch ID is enforced by the Secure Enclave rather
  than by our code. The Security.framework binding for this is written, in
  `syndeo_keystore::enclave`, and it is behind the same `WrappingKeyStore` trait
  as everything else.
- **Shell confirmation** — the user agreeing to a specific payload. This is
  enforced always, by our own code, and tested.

The first one is not in force in any build Syndeo ships, signed or not. The
attributes only mean anything in the macOS data protection keychain, which a
process reaches only with a `keychain-access-groups` entitlement. That
entitlement is restricted: macOS honours it only where a provisioning profile
authorises it, and kills at launch a process that claims it without one, Developer
ID signed or not (Apple's TN3125). A standalone executable such as
`syndeo-keystore` cannot embed a profile. So Syndeo's binaries are signed
without entitlements, `SecItemAdd` returns `errSecMissingEntitlement`, and the
keystore keeps the wrapping key in the ordinary keychain and reports presence
as unenforced — at which point the passphrase is mandatory rather than
optional. `syndeo-keystore status` says so. Turning platform presence on would
take wrapping the keystore in an app-like bundle with a Developer ID
provisioning profile for its own App ID; that is separate work, not started.

The keystore also forgets the seed on its own, and how depends on the platform
and the session:

- **When the machine has slept**, on every platform: the keystore notices wall
  time jumping past its monotonic clock.
- **After five idle minutes**, the default idle timeout.
- **When the screen locks, on macOS only, and only in a session that reports
  it** — a graphical login. Over ssh, or run as a daemon, macOS does not report
  the screen lock, and locking it forgets nothing. Linux does not report it at
  all.

`syndeo doctor` asks the running keystore which of these hold for it, now, and
says only those. A signature after the seed is forgotten costs a passphrase
prompt rather than the operation.

The SLIP-0044 coin type in `derive.rs` is **pinned** at 8848 and documented as
SUM's by declaration rather than by allocation. A committed test vector — a
published mnemonic in, an address out — guards the whole derivation path, so a
change is caught by the suite rather than discovered by a user whose funds went
somewhere else. SUM Chain's network id, 1, is recorded beside it and marked as
not the coin type.

## Releasing

`.github/workflows/ci.yml` is what every commit has to survive: rustfmt, clippy
as errors, the test suite and `cargo-deny`, on Linux and macOS. Servo is checked
weekly rather than per-commit, because it is an hour of compilation.

A release is a tag:

```sh
# bump [workspace.package] version, add a CHANGELOG.md section, then
git tag v0.1.0 && git push origin v0.1.0
```

Before handing a release to anyone, check the thing that was published rather
than the thing that was built:

```sh
SYNDEO_EXPECT_SIGNED=yes MACOS_TEAM_ID=<team> ci/verify-release.sh 0.1.7
```

`SYNDEO_EXPECT_SIGNED=yes` is for a signed release, v0.1.7 and later, and
`MACOS_TEAM_ID` is the ten-character team it is signed by, which
`pkgutil --check-signature` shows for the release's package. Each binary is
then held to what a notarized command-line tool is:
- Developer ID Application of that team, chained to Apple Root CA;
- a strict verification;
- the hardened runtime and a secure timestamp;
- no entitlements;
- notarized, as `codesign --check-notarization -R=notarized` finds;
- it runs, and its `--version` says exactly this release.

Gatekeeper's `spctl -a -t execute` is not asked about the binaries. That
assessment is for apps, and rejects every bare command-line tool, however
it is signed. Gatekeeper still judges the package (`ci/verify-pkg.sh`). For
an earlier release leave both out, and the binaries are expected to carry no
Developer ID.

It installs from the release with the same one-liner the README gives, into a
throwaway directory, and then asks the installed binaries to demonstrate what
has broken before — a cache hit that is served and then forgotten, a proxy that
turns every Google host into a 502, binaries that cannot find each other, a
`doctor` that claims protection the session does not have. Every check in it
exists because something it covers once shipped broken. It exits non-zero, so
it can gate a release rather than decorate one. `ci/verify-release.sh
--self-test` checks its judgement against stand-ins, and `ci/test-install.sh`
runs the installer against a release built on the spot; CI runs both, on Linux
and macOS.

`.github/workflows/release.yml` refuses a tag that disagrees with the workspace
version, and builds the three targets, Syndeo.app and the macOS installer
package.
- **Only the signing jobs see the signing configuration.** The
  `release-macos` environment holds `SYNDEO_EXPECT_SIGNED` and any signing
  secrets. Four jobs declare it, and each is given only its own share:
  - `signing-config` decides;
  - `build-macos` gets the Application certificate;
  - `notarize-binaries` gets the notary key;
  - `package` gets the Installer certificate and the notary key.

  No other job sees any of it. The environment is that boundary, not an
  approval gate: it has no required reviewers and no wait timer, and a
  release run waits for no one.
- **Signing is all or nothing.**
  [`ci/check-signing-config.sh`](ci/check-signing-config.sh) reads the
  environment's `SYNDEO_EXPECT_SIGNED` and the ten secrets it names, and
  refuses any half-configured state.
  - Signed, the macOS release goes through three jobs, in order:
    1. `build-macos` signs the binaries with `ci/sign-macos.sh` (Developer ID
       Application, the hardened runtime and a secure timestamp, and no
       entitlements) and makes the tarball. It assembles Syndeo.app from the
       same binaries, its helper the tarball's own `syndeo-proxy`, and signs
       the bundle the same way. It then checks the signatures and runs every
       binary (`ci/verify-pkg.sh signed-binaries` and `signed-app`): each
       `--version` has to exit 0 with exactly its name and version, and
       `syndeo-keystore status` has to report presence unenforced and the
       passphrase required. macOS kills a binary it refuses as it starts, and
       that fails here, before Apple is sent anything.
    2. `notarize-binaries` checks and runs exactly those binaries and that
       bundle again, then sends them to Apple once, together, with
       `ci/notarize.py`, and waits for the verdict.
    3. `package` staples that same bundle, checked by its SHA-256, then
       builds the installer package from it, signs it with
       `ci/sign-macos-pkg.sh`, sends it to Apple once, waits, and only then
       staples the package. Each stapling fetches its ticket from Apple over
       the network, so each gets up to five attempts, over about four
       minutes of waiting:
       - what Apple accepted, the bundle's ZIP or the package, is kept
         unchanged;
       - each attempt staples and validates a fresh copy of it. Before
         stapler sees the copy, it is checked against what Apple accepted:
         the package by its SHA-256; the bundle path for path, byte for byte
         and mode for mode, with its signature verified;
       - a copy stapling changed is never stapled again;
       - only a copy stapled and validated is used;
       - each stapler command is stopped at 60 seconds;
       - if no attempt succeeds, the job fails, and there is no stapled
         bundle or package.

       The stapled bundle has to be unchanged but for its ticket, and
       accepted by Gatekeeper; so does the package. Every stapler command
       is shown with its output and exit status. If either stapling fails,
       the job keeps, as an internal artifact for a week:
       - what Apple accepted;
       - the last copy stapling changed, or what was stapled, if any;
       - each attempt's record;
       - what the tools said.

       Nothing in that artifact is named `.pkg`.

    Each wait has its own job, and its own deadline inside that job's time
    limit. A deadline reached means Apple has not decided, which is not a
    rejection: nothing is resubmitted, and the submission ID is kept to ask
    about later.
  - Unsigned, nothing is signed or sent to Apple.
  - v0.1.6 was built with `SYNDEO_EXPECT_SIGNED=no` and no signing secrets,
    so its binaries have no Developer ID and its package is unsigned. v0.1.7
    is the first release built with `SYNDEO_EXPECT_SIGNED=yes`.
- **The package** is built from Syndeo.app, inspected against what was
  decided and against that bundle (`ci/verify-pkg.sh inspect`), installed
  and removed on a fresh runner through every state it handles
  (`pkg-install`), and taken through one customer's journey on another
  (`acceptance`).
- **One package, by its SHA-256, from build to publication.** `package`
  gives the SHA-256 of the package it made. `pkg-install`, `acceptance` and
  `checksums` each require the package they download to have it before using
  it. `acceptance` gives the SHA-256 it accepted, and only once the journey
  has passed. Before any draft, `publish` and `rehearse` require that to be
  `package`'s, the package they upload to have it, and `SHA256SUMS` to list
  it so. The package published is the package accepted. No release job reads
  another run's artifacts or a pull request's unsigned package.
- **Publishing.** Exactly the three tarballs and the package, with one
  `SHA256SUMS` over them, go into a draft release. The draft's assets are
  downloaded back and checked against what was built, and its notes against
  what they should say. Only then is it published.
- **A `workflow_dispatch` run is a dry run.** It does all of this, but
  rehearses the publication on a draft it deletes, and publishes nothing.
- **Finder, by hand, before a signed release is tagged.** CI installs the
  package with `installer`, as root; it cannot drive Installer's window or
  its password prompt. So for every signed release, on an existing Mac and
  account (an administrator's is acceptable):
  1. Record the account's trust settings and keychains, and which version of
     Syndeo is installed, if any.
  2. In a browser, download the signed dry run's `Syndeo-<version>.pkg`: the
     signed, notarized and stapled package the release would publish.
  3. Open it in Finder, and install it through Installer's window, giving
     an administrator's password when it asks. Where Syndeo was installed,
     this is the normal upgrade.
  4. Open Syndeo.app from `/Applications`.
  5. Complete the customer journey: the start page; an `http` page and an
     `https` page, each opened through Syndeo, as the address field's route
     says; Reload; quit, then open Syndeo again and browse again.
  6. Check that the trust settings and keychains are exactly as recorded:
     nothing was added to or changed in either, by Syndeo or by hand.

  Gatekeeper has to accept the package and the application without a
  warning. A new Mac or a new user account is not required. A clean
  environment stays covered on disposable CI runners: the package test's
  first install, upgrades and removal, and the customer's journey on a
  pristine runner, for every pull request and every release. A tag waits
  for this check or for the owner's waiver. Either is recorded with the
  release's evidence, and a waiver in the tag's message.
- **Checks on every pull request.** `ci/check-workflows.py` checks that no
  pull request can see a secret, and that release.yml keeps them to that one
  job. It also checks every link of the package's SHA-256 from `package` to
  publication, and that a pull request's unsigned package is kept one day,
  says it is unsigned and rejected by Gatekeeper, and reaches only the
  journey.

`ci/verify-release.sh` checks the signing state of the installed binaries
against `SYNDEO_EXPECT_SIGNED`, `no` by default, and fails a release that is
not what it says.

## Licensing

`cargo-deny` runs with an allowlist from the first commit, because the failure
that actually bites is discovering a GPL transitive dependency six months in.
MPL-2.0 is pre-authorised for Servo, Stylo and SpiderMonkey at step four: MPL is
file-level copyleft, so modifications to their files get published and the
surrounding code does not, which GPL would not have allowed. OpenSSL is banned
outright; rustls is the only TLS in the tree.

The windowed shell added three entries, all permissive and all noted in
`deny.toml` with why: BSL-1.0 for egui's clipboard support, and OFL-1.1 and
Ubuntu-font-1.0 for the fonts egui embeds — font licences rather than code
licences, whose conditions bite on modifying and renaming the font files.

```sh
cargo deny check licenses bans sources
```

## Known gaps

Everything that is missing or deferred is filed rather than left in a comment.
Three things are open — more platforms,
[#17](https://github.com/SUM-INNOVATION/syndeo/issues/17), WebRTC, below,
[#41](https://github.com/SUM-INNOVATION/syndeo/issues/41), and passkeys,
[#49](https://github.com/SUM-INNOVATION/syndeo/issues/49) — and the rest of
this is a set of honest limits rather than work waiting to be done:

- `syndeo-ui` shows the headless DOM rather than a rendered page; `syndeo-servo`
  is where pixels are. Putting the renderer inside the shell's window means one
  surface shared between egui and WebRender, which is a piece of work in its own
  right and is not this one.
- Servo does not tell the embedder what a page declared as a subresource's
  integrity, so nothing loaded through the renderer is eligible for peer fetch
  yet. It reaches the cache; it just never asks a peer.
- WebRTC connects directly, in Syndeo.app and in `syndeo-webkit`, whose web
  views are configured the same way: the proxy configuration does not cover
  it. Measured on CI, Syndeo.app's WebKit made WebRTC connections and asked a
  public STUN server for the Mac's public address, none of it through the
  proxy. So a page can learn your public IP address that way, and may learn
  your address on your local network. Syndeo.app's start page says so, and
  that Syndeo is not a VPN. WebKit gives an application no supported way to
  turn WebRTC off or proxy it;
  [#41](https://github.com/SUM-INNOVATION/syndeo/issues/41) is for doing one
  or the other if it does.
- WebKit sends some requests directly, not through the proxy. Measured on CI,
  not inferred:
  - `localhost` and loopback addresses (127/8, ::1) always went directly;
  - addresses assigned to the Mac itself went directly, except its own
    network address, which went directly in one run and through the proxy
    in another;
  - private, link-local and shared (carrier-grade NAT) addresses that were
    not the Mac's own went through the proxy;
  - every name, whatever it resolves to, and every public address went
    through the proxy.

  A request that goes directly reaches its service without the proxy, and is
  neither cached nor counted by it, and the proxy caches nothing from a
  local-network address either. Syndeo.app's address field says Direct for loopback,
  Local for a local-network address, which may go either way, and Through
  Syndeo for the rest.
- Some sites go directly, not through Syndeo, because macOS refuses them
  through its proxy ([#58](https://github.com/SUM-INNOVATION/syndeo/issues/58)):
  - on macOS 15 and earlier, the sites on the HSTS preload list built into
    macOS, such as github.com, paypal.com, wikipedia.org and every .dev
    site. For those, macOS accepts only a publicly trusted certificate,
    whatever an application says: it asks the window, which checks that the
    certificate came from Syndeo's own proxy, and then refuses the
    connection anyway. Measured on macOS 14.8 and 15.7; macOS 26 lets them
    through Syndeo. A site's own HSTS header does not do this;
  - on every macOS, Apple's own sites, such as www.apple.com, which macOS
    pins to Apple's certificates.

  When that happens to a page, or to a part of one, Syndeo.app sends that
  host directly for the rest of the session, with macOS's own trust and not
  Syndeo's, and loads the page again, once. The address field says "Direct — not
  cached by Syndeo" for a page that came that way, and nothing from it is
  cached. macOS matches a host sent directly as a domain, so the names under
  it go directly too. Nothing about it is written anywhere, and the log says
  that a host was sent directly, never which.
- While Syndeo.app's sidebar is hidden, its route is not shown: the address
  field is in the sidebar, and goes with it, so nothing in the window says
  how its page was reached until the sidebar is shown again or peeks back.
  Measured on CI: with the sidebar hidden, no route was left in the window.
- Spaces divide the sidebar, not the window. ⌘1 to ⌘9, Show Next Tab, Show
  Previous Tab and Show All Tabs count every tab of the window, in every
  space, and can bring to the front a tab the sidebar does not list; Close
  Other Tabs closes every other unpinned tab of the window, in every space.
- Any click of yours in a page, whatever it was on, or Return or Space
  pressed in it, lets the page's next download count as yours, past its one
  automatic download, until a download or the next page spends it. Syndeo
  cannot see which of a page's buttons started a download, only that you
  acted in the page first.
- A download that the server sends in answer to a POST, or to any method
  but GET, HEAD, OPTIONS and TRACE, fails past 64 MiB when it comes through
  Syndeo's proxy: the proxy holds such a response whole, and past
  `max_body_bytes`, 64 MiB, refuses it and answers 502 instead (see
  [Read a page from the terminal](#read-a-page-from-the-terminal)). A
  download by GET streams through, however large.
- The proxy's cache is not partitioned by site, in Syndeo.app or behind
  `syndeo-webkit`, and Syndeo.app has one browsing profile for every site.
- Syndeo.app has no keystore: no keys, identities or signing.
- Passkeys do not work in Syndeo.app until it holds Apple's browser passkey
  entitlement, and it fills in no passwords
  ([#49](https://github.com/SUM-INNOVATION/syndeo/issues/49)).
- A plain `syndeo-proxy run` asks for no credential; only the proxy
  Syndeo.app or `syndeo-webkit` starts does. Neither limits how many
  connections it accepts.
- Signatures do not say what they are for. The purpose is bound into the
  shell's confirmation, not into the signature.
- A page that would cost the parser more than its fixed budget is read only as
  far as the budget goes, and says so.

Two things are done but not *demonstrated* on an ordinary developer machine, and
both say so where you would meet them:

- Secure Enclave presence needs a signed build (#1's binding is in the tree;
  `syndeo-keystore status` reports which side of that line you are on).
- The agent's Landlock confinement compiles for Linux and has not been exercised
  on a Linux kernel from here. Where a kernel applies only part of the ruleset,
  the agent says it is partially confined and names what that kernel cannot
  restrict — below Landlock ABI 4, for instance, TCP. macOS Seatbelt
  confinement is tested, including a case that builds a fixture and holds TCP,
  UDP, file writes and `exec` to failing.

## Tests

```sh
cargo test --workspace
```

About 730 on macOS and 675 on Linux, where the Seatbelt, keychain and WebKit
tests do not run. Two macOS tests drive the real WebKit data store and a
throwaway keychain, and run only where `SYNDEO_WEBKIT_UI_TEST=1` and
`SYNDEO_KEYCHAIN_TEST=1` are set, as CI's macOS runner sets them. The RFC 9111 conformance suite,
`crates/syndeo-cache/tests/rfc9111.rs`, files its 51 cases under the section of
the RFC each one covers.

```sh
cargo test --workspace                  # does not build Servo
cargo build -p syndeo-servo --features renderer
```

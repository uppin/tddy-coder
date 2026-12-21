# Screen Sharing Sessions — Product Requirements

**Product area:** Session inspector / remote desktop  
**Feature slug:** `screen-sharing-sessions`  
**Supersedes:** `vnc-sessions` (VNC-specific; this doc generalises to VNC + RDP)

## Problem

When a tddy session is running code inside a VM or remote machine that has a graphical
interface, there is no way to see or interact with that desktop from the tddy web UI. Users
must context-switch to a separate VNC viewer or RDP client, breaking their flow.

## Solution

Attach one or more **screen-sharing targets** to a tddy session. Each target has a label,
host, port, protocol (VNC or RDP), and optional password. From the session inspector's
**Screen Sharing tab**, the user can add/remove targets, start streaming a target's desktop
into the browser, close the overlay, and control the desktop from it — the browser forwards mouse
and keyboard events back to the remote machine, specified in
[AC-SS-6](#ac-ss-6-overlay-remote-control).

A single generalized `ScreenSharingService` RPC surface covers both protocols. The protocol
choice (VNC or RDP) is set when adding a target and stored alongside the credentials. The
daemon dispatches to the appropriate bridge binary (`tddy-vnc` or `tddy-rdp`) at stream
start time.

A desktop can belong to a **host** instead of to a session. A machine outlives any piece of work
done on it, so a host's desktop is attached to the host itself and opened straight from the Hosts
screen without creating a session first. Both scopes share the same bridges, the same LiveKit track
and the same overlay — see [Two scopes](#two-scopes-a-sessions-desktop-and-a-hosts).

On a Mac, a host's desktops include every **booted iOS Simulator**: its device screen is streamed
and controlled the same way, and an agent on that Mac deploys builds to it with `xcrun simctl` — see
[iOS Simulator](#ios-simulator).

## User stories

- As a user I can add a screen-sharing target (label, host:port, protocol, password) to a
  tddy session so it is remembered for the session's lifetime.
- As a user I am prompted for a passphrase the first time I add a target with a password or
  start a stream, so my passwords are stored encrypted.
- As a user I can see all configured targets in the inspector's Screen Sharing tab, with
  per-target streaming status.
- As a user I can start a stream for a target; the desktop appears as a full-screen overlay
  inside the tddy browser window.
- As a user I can move the mouse and type keys inside the overlay and those events control
  the remote desktop in real time ([AC-SS-6](#ac-ss-6-overlay-remote-control)).
- As a user I can close the overlay, which stops the stream and releases resources.
- As a user I can remove a target and its credentials are deleted from the session dir.
- As a user adding a VNC target, the port field defaults to 5900.
- As a user adding an RDP target, the port field defaults to 3389.
- As an operator I can open a host's desktop from its row on the Hosts screen, without creating a
  session for it first.
- As an operator I am asked only for what that desktop's sign-in method needs — nothing for a
  desktop that needs no sign-in, a password for VNC Authentication, a username and password for
  VeNCrypt, Apple Remote Desktop and RDP over TLS, and a username, optional domain and password for
  RDP with NLA.
- As an operator I can tick **Remember** so the next open of that desktop asks me nothing; unticked,
  what I type is kept nowhere.
- As an operator I do not see a connect action on a host tddy could not stream from, so I am never
  offered a control that cannot work.

## Acceptance criteria

### AC-SS-1: Screen Sharing tab in session inspector

The session inspector drawer shows a **Screen Sharing** tab alongside Details and Tools, on a host
reached over a wire that carries video. The tab is accessible regardless of whether the session is
connected — a dormant session's targets are still worth reading — but not on a host whose
connection carries no media (see [Availability](#availability)).

### AC-SS-2: Add screen-sharing target

The Screen Sharing tab shows an Add form (label, host, port, protocol selector, password).
The protocol selector offers **VNC** and **RDP**; selecting one updates the default port
placeholder (VNC → 5900, RDP → 3389). Submitting the form sends the target, password included, straight to `AddTarget`; the target
is added and appears in the target list. No dialog stands in between.

### AC-SS-3: Protocol selector in the Add form

The Add form includes a protocol selector. Selecting VNC shows port placeholder 5900;
selecting RDP shows port placeholder 3389. The selected protocol is sent as the `protocol`
field in `AddTargetRequest` (`Protocol.VNC` or `Protocol.RDP`). The target list row
displays the protocol label for each target.

### AC-SS-4: No second secret

Adding a target and starting a stream ask the operator for nothing beyond the desktop's own
details. The daemon seals the password under the credential store the signed-in session already
opens, so no passphrase exists in the screen-sharing surface and no RPC in it carries one.

A credential store that exists but is sealed under a different login than this session's is shown
as **locked** — a notice in the tab saying saved desktops cannot be shown until the operator signs
in with the login that created it. It is never shown as an empty target list, which would tell the
operator to add machines already saved.

### AC-SS-5: Start stream

Clicking Start on a target:
1. Calls `StartStream` on `ScreenSharingService`.
2. The daemon spawns the appropriate bridge binary (`tddy-vnc` for VNC targets, `tddy-rdp`
   for RDP targets), which connects to the remote desktop server and publishes a video track
   to the session's LiveKit room. The bridge identity uses the prefix `screenshare-` and the
   track name uses the prefix `screenshare:`.
3. The start returns once the bridge has signed in to the desktop and published its track, and the
   reply carries the desktop's **real** framebuffer size. Pointer input is scaled into that size.
4. The browser subscribes to the bridge's video track and renders it as a full-screen overlay.

A start that does not come up fails, and no bridge process is left running after it:

- **A refused sign-in** fails `Unauthenticated` carrying the desktop's own reason. The target's row
  says "The desktop refused the sign-in: <reason>" and clears it on the next Start.
- **Any other bridge failure** (the desktop cannot be reached, the protocol exchange fails, the
  bridge cannot join LiveKit) fails `Unavailable` with the bridge's reason, shown on the row.
- **A bridge that exits before reporting** fails `Unavailable`; **one that reports nothing within
  30 seconds** fails `DeadlineExceeded` and is stopped.

See [The bridge's start report](#the-bridges-start-report) for how the daemon learns the outcome.

### RDP sign-in

The `tddy-rdp` bridge signs in to Windows desktops that require **Network Level Authentication**
(CredSSP, the Windows default) as well as to servers that offer only TLS. The security protocol
follows the server's negotiation: the bridge does not need to be told which one a desktop uses.

- **Credential.** A bridge signs in with a username, an optional Windows **domain** and a password.
  The bridge's stdin configuration carries them as `username`, `domain` and `password`; `domain` is
  optional, so a configuration without it parses and signs in with a local account. An empty field
  is treated as absent, for the bridge's VNC and RDP variants alike.
- **NLA authenticates with NTLM.** The bridge never contacts a domain controller: a server that
  negotiates Kerberos is refused with an error rather than answered with an empty reply.
- **A refused sign-in is an error from the bridge's connect step.** A wrong password on an NLA desktop
  fails with an authentication error naming NLA; it never hangs. The bridge reports it as a refused
  sign-in, so the start fails `Unauthenticated`.
- **Certificates are not verified.** The server certificate is accepted as presented, so the bridge
  trusts the network path to the desktop. Pinning a thumbprint is out of band.

### VNC sign-in

The `tddy-vnc` bridge performs the RFB version and security negotiation itself and hands the
authenticated connection to the VNC client library from ServerInit onward. It signs in with:

- **None** (no authentication).
- **VNC Authentication** (password only).
- **VeNCrypt Plain** (username and password) and **VeNCrypt TLSPlain** (the same exchange inside TLS).
  A server that offers both gets TLSPlain.
- **Apple Remote Desktop** (security type 30, username and password, Diffie-Hellman), which is what
  macOS Screen Sharing offers.

- **The method follows the credentials.** The bridge picks the strongest method the server advertises
  that it holds credentials for; a method that needs a username is not chosen when none was given. A
  server advertising `[30, 2]` signs in with VNC Authentication when only a password is given and with
  Apple Remote Desktop when a username is given.
- **Unknown security types are tolerated.** A server that advertises types the bridge does not know is
  still signed in to when it also advertises a known one; a server advertising only unknown types is
  refused with an error naming their numbers. RFB 3.3, 3.7 and 3.8 servers are handled.
- **A refused sign-in is the bridge's own refusal error** carrying the server's reason, for VNC
  Authentication, VeNCrypt and Apple Remote Desktop alike. The bridge answers the VNC Authentication
  challenge (DES) and reads the SecurityResult itself, on RFB 3.3, 3.7 and 3.8. The bridge reports a
  refusal as a refused sign-in, so the start fails `Unauthenticated` with that reason.
- **Sign-in has a 30 second timeout.** A server that stops answering ends the connect step with a
  timeout error instead of stalling it. The Apple Remote Desktop exchange rejects a degenerate
  generator or server public key.
- **TLSPlain does not verify the server certificate.** It is accepted as presented (the TLS handshake
  signature is still checked against the presented key), so the bridge trusts the network path to the
  desktop, as it does for RDP. It works with servers that present a certificate, verified or not. It
  does **not** work with servers that offer only anonymous Diffie-Hellman TLS suites (TigerVNC's
  GnuTLS default): the TLS library in use does not implement them.
- **VeNCrypt Plain sends the password unencrypted** when it is the only subtype the server offers. The
  bridge signs in anyway and logs a warning.
- **A server whose VeNCrypt subtypes include neither Plain nor TLSPlain is refused**, naming VeNCrypt
  (type 19); the bridge does not fall back to another method once VeNCrypt is chosen.
- **Open limit: the VeNCrypt accept byte.** After the subtype choice the bridge expects an accept byte
  for TLSPlain and none for Plain. That matches the test server and has not been confirmed against a
  real TigerVNC server, so Plain against one may behave differently.

### AC-SS-6: Overlay remote control

**Specified:** while the overlay is open, mouse pointer events (move, click, scroll) and keyboard
events are forwarded over a LiveKit bidi stream (`ScreenSharingInputService.StreamInput`) to the
bridge, which translates and injects them into the remote desktop session using the
protocol-appropriate input mechanism (RFB for VNC, fast-path input for RDP).

**Delivered on both scopes**, by the one overlay both of them mount. The browser opens the stream
when the overlay mounts and closes it when the overlay goes away; pointer positions are scaled from
the rendered picture into framebuffer pixels on every event, so a click lands where the operator
aimed at any window size, and keys are forwarded as neutral X11 keysyms.

**Escape goes to the desktop**, and `Ctrl+Alt+Esc` is the only chord the overlay keeps for itself —
named on screen, because every other key leaves the browser. Swallowing Escape would put every
full-screen application on the far side out of reach; forwarding everything with no keyboard exit
would trap the operator. Browser-reserved combinations (`Cmd+W`, `F5`, `Cmd+Tab`) cannot be captured
by a page at all and never reach the desktop.

**Whatever the operator is still holding is released when the overlay closes.** Otherwise the chord
itself would leave Ctrl and Alt down on the remote machine, and every later keystroke there would
arrive as a Ctrl+Alt chord.

A desktop whose input stream cannot be opened keeps its picture and says input is unavailable, so it
can still be watched. Note what that notice does *not* cover: a bridge that cannot inject drops
commands silently rather than refusing the stream, so a genuinely view-only server is ignored, not
reported.

**Full screen.** The overlay has a **Full screen** control (**Exit full screen** while it is full
screen) that hands the viewer element — not the page — to the browser's Fullscreen API. Where the
browser offers the Keyboard Lock API, entering full screen locks every key, so Esc, Alt+Tab and
similar keys reach the desktop; leaving full screen by any route (the control, the browser's own
Esc, closing the desktop) unlocks. Where it does not, the overlay says "Esc leaves full screen",
because Escape then goes to the browser. `Ctrl+Alt+Esc` still closes the desktop and leaves full
screen with it. Picture-in-picture and scaling modes are not offered.

**Scrolling and touch.** A mouse wheel or trackpad scroll over the picture is forwarded at the
pointer, as the desktop's own wheel: VNC wheel buttons, RDP wheel rotation, a swipe on an iOS
Simulator. The page under the overlay does not scroll. On a touch-screen viewer, a finger on the
picture is the left button — tap to click, drag to drag — and the page's own touch scrolling and
zooming are held off while it is there.

Not forwarded: audio, clipboard, file transfer and multi-touch gestures such as pinch. See
[`packages/tddy-web/docs/remote-desktop-input.md`](../../../packages/tddy-web/docs/remote-desktop-input.md)
for how the client is built.

### AC-SS-7: Close overlay / stop stream

Closing the overlay calls `StopStream`. The daemon terminates the bridge process and the
video track is unpublished.

### AC-SS-8: Credentials at rest

A target is a `screen-sharing` record in the signed-in user's credential store, the same store a
GitHub token lives in. The password is the record's secret; the label, host, port, protocol and
username travel in its metadata. Both are sealed together, so reading the store file reveals neither
which machines the operator reaches nor their passwords. Targets belong to the user, so a target
added in one session is listed in the next, and it propagates between the user's daemons like every
other record. A daemon with no credential storage configured refuses the target calls rather than
reporting "no targets".

### AC-SS-9: On-demand streaming

The bridge process runs only while the overlay is open. Starting two targets spawns two
bridge processes. Stopping removes the child process.

### AC-SS-10: Connect action on a host row

A host whose desktop is reachable, whose daemon has the bridge binary for that protocol, and whose
connection carries media offers a **connect** action in its Hosts row's remote-desktop section.

### AC-SS-11: Opening a host's desktop

Connecting opens the same full-screen overlay on that host's desktop, streaming the bridge's video
track. The overlay opens on the click rather than on the reply, so the interval a remote spawn takes
is visible and a failure has somewhere to be reported. A failed start replaces "Connecting…" with
its reason: "The desktop refused the sign-in: <reason>" for a refused password, otherwise the
daemon's reason. Pointer input is scaled into the size the host reported for that desktop.

### AC-SS-12: Closing a host desktop

Closing the overlay stops the host-scoped stream and releases the bridge process. Reopening a
desktop terminates any bridge the previous open left running rather than orphaning it.

### AC-SS-13: No media, no action

A host reached over a connection that does not carry media offers **no connect action at all** — the
control is absent, not disabled.

### AC-SS-14: Nothing to connect to, no action

A host whose desktop the probe found unreachable, or whose daemon has no bridge binary, offers no
connect action either.

### AC-SS-15: The desktop credential is asked for, and stored only on Remember

Opening a host's desktop asks the operator for that desktop's credential on the host's encrypted
prompt channel. Unless the operator ticks **Remember**, it is used once and kept nowhere — not on
disk, not in daemon state past the call, and never in a process argument. With Remember ticked, it
is kept in the operator's own credential vault once the desktop has accepted it, and the next open
uses it without asking. A desktop that refuses a remembered credential marks it refused, and a
refused credential is not used again until the operator replaces it. A question nobody answers
before it expires fails the start and spawns no bridge.

### AC-SS-19: The sign-in form asks for what the desktop advertises

Opening a host's desktop first inspects it (`InspectHostDesktop`): the bridge reads the RFB
security-type list, or the RDP X.224 negotiation response, and disconnects without signing in. The
form then asks for the chosen method's fields only:

| Advertised | Asked for |
|---|---|
| VNC None | nothing — the desktop opens with no form |
| VNC Authentication | password |
| VeNCrypt Plain / TLSPlain, Apple Remote Desktop, RDP over TLS | username, password |
| RDP with NLA | username, domain (optional), password |

With several methods advertised, the strongest is preselected and the operator can switch. A
desktop that refuses the sign-in re-opens the form with the desktop's own reason. A desktop that
advertises nothing tddy can sign in with says so, naming the VNC security types it did advertise,
and starts no bridge. An X11 display needs no sign-in.

### AC-SS-17: One connect per desktop channel

A host row offers one connect action per connectable channel: its endpoint desktops (VNC `:5900`,
RDP `:3389`), each X11 display its daemon can open, and on a Mac each booted iOS Simulator. Each
opens its own channel.

### AC-SS-18: An X11 display is served through x11vnc

Opening an X11 channel ("Display :N") starts `x11vnc` for display `:N` as the daemon's user, on
loopback only, password-less, on a free port. The bridge is started only once that `x11vnc` accepts
a connection, and is pointed at it. Closing the desktop, the bridge exiting, and a reopen each stop
that `x11vnc`. A reopen leaves exactly one running, and an `x11vnc` that never accepts fails the
start with `DeadlineExceeded`, is stopped, and no bridge is started.

### AC-IOS-1: A Mac lists its booted simulators

A macOS host lists exactly its booted iOS Simulators as desktops, each named by device and runtime
("iPhone 16 Pro · iOS 18.2"). Shut-down devices and devices whose runtime is unavailable are not
listed. A Mac without Xcode, or a host that is not a Mac, lists none and reports no error.

### AC-IOS-2: The stream is the device screen

Starting a simulator desktop streams the device screen only, without window chrome, at the device
area's size in pixels rather than the window's.

### AC-IOS-3: Pointer is touch

A press, drag and release in the viewer arrives at the device as touch-down, move and touch-up at
the matching device points. A scroll arrives as a short swipe.

### AC-IOS-4: Keys type

Printable keys type their character. Return, Backspace, Escape, Tab and the arrow keys act as those
keys.

### AC-IOS-5: A device that cannot stream says which and why

Starting a device that is shut down or unknown fails with a message naming the device (its udid,
and its state when it has one). There is no silent black stream.

### AC-IOS-6: A missing permission is named

Without the Screen Recording or the Accessibility permission, the start fails and names the missing
permission.

### AC-IOS-7: Only on the Mac that runs it

A simulator desktop is bridged only on the Mac that runs it. A target naming another host is
refused when it is added.

### AC-SS-16: The two scopes are separate stores

A host-scoped target is not visible to the session-scoped store and a session-scoped target is not
visible to the host-scoped one. Deleting a session leaves the host's desktops intact.

## Availability

The picture is a published video track, so this feature exists only where the host is reached over a
wire that carries tracks. On a host whose connection does not, the **Screen Sharing** tab is
**absent from the inspector's tab strip** rather than present and disabled, and a
`?inspector=screen-sharing` deep link degrades to Details — honoured again the moment the wire can
serve it.

The gate is the **host's** connection, not the session's: a dormant session has no session
connection to ask, and whether a session is carried over a room is decided by how its host is
reached in the first place. A join that is merely still in flight, or one that failed, keeps the tab
— the reason a join failed is what an operator opens the screen to find.

Only the **picture** needs a media wire; the input half (`ScreenSharingInputService.StreamInput`) is
ordinary RPC that any transport could carry. The whole tab is gated regardless, because a remote
desktop with input and no picture is not a feature.

See [capability gating](../../../packages/tddy-web/docs/capability-gating.md) for the rule all the
media and presence surfaces share.

## Two scopes: a session's desktop, and a host's

A screen-sharing target belongs either to a **session** or to a **host**. Which one it is decides
where it is added from, where it is stored, and what happens to its credential — and nothing else.

| | Session-scoped | Host-scoped |
|---|---|---|
| Belongs to | the signed-in user, and is offered from any of their sessions | one machine in the host registry |
| Opened from | the session inspector's Screen Sharing tab | the remote-desktop section of that host's row on the Hosts screen |
| Stored in | a `screen-sharing` record in the signed-in user's credential store | `host-desktop-targets.json` in the daemon's host-registry directory |
| Credential | sealed in the record, opened by the signed-in session | asked for on open, shaped by the desktop's sign-in method; kept nowhere unless the operator ticks Remember, then a record in the operator's vault |
| Outlives | every session of that user; deleting a session removes nothing | every session; nothing a session does removes it |

Below the addressing the two are the same feature: the same `tddy-vnc` / `tddy-rdp` bridge binaries,
the same JSON-on-stdin configuration so no credential reaches a command line, the same LiveKit video
track, and the same full-screen overlay. A desktop belongs to a machine, so entangling the two
scopes would make deleting a piece of work delete a machine's desktop.

**Rendering is always a daemon-produced LiveKit video track.** There is no browser-side VNC or RDP
protocol client on either scope, and there must never be one: the picture an operator sees is
published by a bridge process the daemon spawned. This is a permanent architectural boundary, not a
stage of the work.

### Connecting from a host row

The connect action appears on a host row when three facts hold at once: the probe found something
serving a desktop, that host's daemon has the bridge binary for the protocol serving it, and the
host is reached over a connection that **carries media**. The first two are the row's own reading
(see [`hosts-screen-tooling.md`](./hosts-screen-tooling.md)); the third is the ordinary media gate
every track surface answers to.

**Without media the action is absent, not disabled.** A frame pipe carries no video, so on a host
reached that way a LiveKit track cannot arrive however reachable its desktop is, and a control that
provably cannot work is worse than no control. See
[capability gating](../../../packages/tddy-web/docs/capability-gating.md).

A host's bridge publishes into the daemon's configured common room — a session has a room in its
metadata and a host has none, and the common room is the one the Hosts screen already holds a token
for. Each bridge is identified by the host and the target together, because every host's bridge
lands in that same room. A daemon with no LiveKit configuration to reach refuses the start rather
than returning coordinates nothing can join.

**An X11 display is a channel of its own.** Its host target names the display (`x11_display`)
instead of a listening host and port, and the overlay finds an existing one by `(protocol,
display)`, so opening it again reuses the target. An endpoint channel's target is the loopback
address and port the probe found it on. Starting an X11 target runs
`x11vnc -display :N -localhost -rfbport <free> -nopw -forever` before the bridge and waits, by
default up to 10 seconds, for that port to accept. The bridge then connects to `127.0.0.1:<port>`
and signs in with no password, because nothing but the daemon's own bridge can reach a
loopback-only server. If `x11vnc` exits before accepting, the start fails with `Unavailable`. If it
never accepts, the start fails with `DeadlineExceeded`. If it cannot be spawned, `Internal`. These
are the codes the bridge's own report maps to for the matching failures. `x11vnc` is a system
package, never shipped with tddy, and is resolved from `screen_sharing.x11vnc_binary_path` or else
from `PATH`. The displays are listed from `screen_sharing.x11_socket_dir` (default
`/tmp/.X11-unix`).

Every host-scoped call carries the operator's own session token, and the daemon rejects one that
does not — so a host's desktops are reachable only by an authenticated operator, on every wire.

### iOS Simulator

On a Mac that runs a tddy daemon (or Tddy Desktop), each booted iOS Simulator is a desktop on that
host's row, named by device and runtime, with "Simulator booted" beside it. Its **Connect** attaches
it as a host target naming the device's udid on the Mac itself and starts it — with no sign-in
question, because a simulator has none. The daemon runs the `tddy-ios-emulator` bridge, which
streams the device screen cropped from its window, and turns the viewer's clicks and drags into
touches, scrolls into swipes and key presses into typing. Tddy Desktop's own host offers Connect
when the common room is joined and reaches that daemon, since the picture travels through the room.

**Deploying to it.** An agent session on the same Mac installs and launches builds with plain
`xcrun simctl`, and the result appears in the shared screen:

```
xcrun simctl install <udid> path/to/App.app
xcrun simctl launch <udid> com.example.app
xcrun simctl openurl <udid> https://example.com
```

`xcrun simctl list devices booted` gives the udid. Whether a sandboxed agent may run `simctl` is not
decided here: deploys assume an agent shell that can.

**Requirements.**

- macOS, with Xcode selected by `xcode-select`.
- **Screen Recording** and **Accessibility** granted to the process that runs the bridge (the daemon
  or Tddy Desktop): Screen Recording to capture the window, Accessibility to find the device screen
  inside Xcode 27's Device Hub window. A missing one fails the start, named.
- The device booted, with its window **visible and not minimised** on the logged-in console — in
  Simulator.app up to Xcode 26, or Device Hub from Xcode 27.
- The `tddy-ios-emulator` binary beside the daemon; `./install` and `./install --desktop` ship it.
  Without it the simulator is listed with "No bridge" and no Connect.

### The desktop credential is asked for, and kept only on Remember

**Inspection first.** Opening a host desktop starts with `InspectHostDesktop`. The daemon runs the
target's bridge binary with `--inspect`, hands it `{host, port}` on stdin and reads one report line
back: the sign-in methods the desktop advertises, in its own order. The VNC bridge reads the RFB
security-type list, and for VeNCrypt its subtype list. The RDP bridge sends an X.224 Connection
Request offering TLS and CredSSP and reads what the Connection Confirm selects or demands. Either
way it disconnects before any sign-in begins, and no credential crosses to an inspecting bridge.
This runs only when an operator opens a desktop. The periodic probe stays a bare TCP connect. An
X11 display is served by a loopback `x11vnc` the daemon starts with no password, so it is reported
as needing no sign-in without running a bridge. An inspection that times out fails with
`DeadlineExceeded`, and a bridge that fails to inspect fails it with `Unavailable` and the bridge's
own reason.

**The form is shaped by the method** ([AC-SS-19](#ac-ss-19-the-sign-in-form-asks-for-what-the-desktop-advertises)).
A desktop that advertises no authentication gets no form at all. The host still asks its question
on every start, because it cannot know in advance which desktops want one, and the browser answers
it itself with a credential that names no method's secret. An operator is never asked to type, or
leave blank, a password a desktop does not have.

**The answer is a credential, not a password.** A `DESKTOP_CREDENTIALS` question is answered with a
protobuf-encoded `DesktopCredentialAnswer` — method, username, domain, password and `remember` —
encrypted the same way every host-prompt answer is:

1. The daemon raises the question on that host's encrypted prompt channel, stamped with the GitHub
   user whose call is blocked on it. Nobody else is shown the question and nobody else can spend its
   one answer.
2. The operator answers in plaintext to their serving daemon's prompt store, over the local link;
   for a peer's desktop the serving daemon encrypts the answer under the public key the host
   published with the question, having first checked that key against the one it pinned for that
   peer.
3. The daemon decrypts it and hands the username, domain and password to the bridge on the bridge's
   **stdin**. Nothing else of the answer reaches the bridge, and none of it appears in a process
   argument.

A question nobody answers before it expires fails the start. The call returns `DeadlineExceeded`
and no bridge is spawned, rather than a process left authenticating to nothing. A desktop that
refuses the sign-in fails the start with `Unauthenticated` and its own reason, and the viewer starts
the desktop again so the host asks again. The form is back in front of the operator, saying why.

**Remember.** Unticked, the credential is dropped when the start returns. It is never written to
disk and never held in daemon state past the call. Ticked, it becomes a `screen-sharing` record in
the **operator's own** credential vault, under the account `host:<daemon_instance_id>:<target_id>`.
It is written only once the desktop has accepted it, so a mistyped password is never kept. The
vault is checked to be open before the bridge starts, so an operator whose vault is locked, or who
has none, is told Remember cannot be done before anything is spawned. The next open uses the
remembered credential without asking, and the inspection reports `remembered: true`. A desktop that
refuses a remembered credential marks the record refused. It is kept, but never used again until a
new one replaces it, so the next open asks. A locked vault means nothing remembered is usable right
now: the operator is asked, and opening a host desktop never depends on the vault being open.
Remembered host credentials do not appear among a session's screen-sharing targets.

Why the operator's vault and not the host. The Hosts screen keeps no secret of its own — loading an
ssh key, for one, prompts and drops — and a host has no session directory to keep an encrypted file
in. The operator's vault is the one store already sealed to that operator. So a remembered desktop
credential is theirs, not the machine's, and it is kept only when they ask.

### What the Hosts screen reports, and what it does

Whether a host has a desktop to reach at all is answered per host and per channel (the default
ports, plus each X11 display), as two distinct facts: whether that host's daemon can spawn a bridge, and whether anything is
serving a desktop there. That **reporting** starts no stream, spawns no bridge and touches no
session target or credential — it is a bare TCP connect plus a check that a binary exists. **Connecting**
is the separate action described above, offered on the same row where those facts are reported, and
it is the only thing on that screen that creates a host-scoped target or starts a bridge. See
[`hosts-screen-tooling.md`](./hosts-screen-tooling.md).

## The bridge's start report

A bridge writes **one JSON line to its stdout** once its start has settled, and nothing else there:

- `{"ready":{"width":W,"height":H}}`, after it has signed in, published its track and asked for the
  first frame. `W×H` is the desktop's framebuffer size as the server reported it.
- `{"failed":{"kind":"authentication"|"connect"|"live_kit","message":…}}`, when the start failed.
  `authentication` is a refused sign-in, `connect` is any other failure to reach or talk to the
  desktop, and `live_kit` is a failure to join the room or publish the track.

The daemon waits for that line (30 seconds by default) and maps it: `ready` → the reply's size,
`authentication` → `Unauthenticated`, the other kinds → `Unavailable`, an exit before the line →
`Unavailable`, no line in time → `DeadlineExceeded`. It stops the bridge on every failure. A bridge's
own logs go to stderr. The configuration still travels to the bridge as JSON on its stdin.

## Current limits

- **A scroll is one notch per event.** VNC and RDP receive one wheel click per axis per animation
  frame, however far the operator scrolled, and an iOS Simulator receives one short swipe with no
  momentum.
- A bridge process runs per open desktop. That is the same resource profile on both scopes, and on
  the host scope it is reachable from a screen that lists every host at once.
- **A desktop's size is read once, at the start.** A desktop that changes resolution afterwards stops
  updating: the streamer refuses a frame of another size.
- **A session desktop with nothing to start still answers.** A daemon with no bridge configuration,
  or a target that is not in the session's store, returns the stream's coordinates with a `0×0` size
  and spawns no bridge, so its viewer waits on a track that never arrives.
- Only the default ports are probed for an already-running server, so a VNC server on another port
  is not offered a connect action. A display `:N` (N ≥ 1) already served on `5900 + N` is dropped
  as an X11 channel and is not an endpoint reading either, so nothing offers it.
- An X11 socket directory the daemon cannot read (for any reason but its absence) lists no X11
  channels and is logged, rather than reported as a failed reading.
- **An iOS Simulator needs its window on screen.** A headless or locked-screen Mac cannot stream
  one, and a window moved or resized after Connect is not followed until the desktop is opened
  again. Rotating the device changes its size mid-stream, which stops the picture updating.
- **An iOS Simulator's colours are slightly desaturated**: the window is captured in the display's
  colour space (Display P3 on Apple displays) and streamed as sRGB without conversion, at the
  window's displayed size rather than the device's native resolution.
- **No multi-touch on an iOS Simulator**: pinch and two-finger gestures cannot be made from the
  viewer.
- X11 displays are found only for the daemon's own OS user, only on Unix, and only through their
  socket directory: no Wayland, no other users' displays, and no X server is ever started.

## Out of scope (MVP)

- Audio forwarding
- Multi-monitor (always the primary display)
- Migrating desktops saved before targets became credential records: they are not read, and are
  added again once
- Connection health / reconnect UX beyond initial error display
- Kerberos (KDC) authentication, smart cards and RD Gateway for RDP
- VeNCrypt X509 client certificates, RA2 / RA2ne, Tight security and SASL for VNC
- Discovering non-default desktop ports
- Android emulators
- iOS Simulators on a Mac other than the daemon's own (that Mac runs its own daemon)

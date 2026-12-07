Verification records
====================

Each milestone and significant follow-up records what was checked, newest
first within each milestone. Add an entry when you finish one. State plainly
what was *not* run, such as rendered browser sessions or a physical Android
device.

CLI server, GUI server hosting, and tactical RTS UI
---------------------------------------------------

**Translated status messages (2026-12-07).** A locale test shows a saved
replay message in English and Ukrainian from the same ``Notice`` and passes
untranslated server text through. A menu test shows a notice in English,
switches to Ukrainian, and sees it translated. The bundled-locale test checks that German,
Spanish, and Ukrainian define every new ``status.*``, ``dialog.crash_*``, and
``host.*`` key with the English placeholders. A session test saves a solo
match, then sends **Save game** twice more in one frame; the library keeps
one save and the status reads "Already saved as Save 01." Session tests
check the English save, replay, and room messages; a library test checks
that an outdated file reports ``status.outdated_file``. Not run on Android.

**Android restart after quitting (2026-12-07).** Prokhor's crash report
showed a second ``android_main`` in the same process failing with
``RecreationAttempt`` shortly after a language change. On the x86_64 emulator
a debug APK switched the language to Ukrainian without a crash, kept the
process across backgrounding, an appearance change, and an app locale change,
and after **Quit** its process died within half a second; the next launch
started a new process without a crash report. Android-target clippy passed.
The original trigger on Prokhor's phone was not reproduced, and no physical
device was used.

**Android text fields (2026-12-07).** Client tests check that keyboard text
replaces the field, that field changes from filters or hardware keys go back
to the keyboard once, that stale keyboard text right after focus leaves the
field alone, and that clearing the text deletes the selection. A debug APK
on the x86_64 emulator (Android, Medium Phone) focused **Player name**, sent
typed text through the input method, and showed ``PlayerAnn`` in the field;
logcat showed the keyboard starting from the field's current text. Not run on
a physical device or with a non-Latin keyboard.

**Multi-tile buildings (2026-12-07).** ``Footprint`` unit tests cover
centering for one-, two-, and three-tile squares, edge neighbors in their
original order, and overlap. Simulation tests reject a unit placed inside a
headquarters, train a worker beside the 3×3 edge, route a worker around all
nine tiles, build a 2×2 barracks from its edge while it reserves all four
tiles, refuse sites over a deposit or a headquarters, and let a soldier fire
from a diagonal corner at a headquarters it sees only through one corner
tile. The player sees that volley, and a soldier ordered from out of range
walks up to the headquarters and fires, also under fog when its nearest
headquarters tile is unexplored and only another tile is known, and around
an enemy barracks that blocks the nearest edge, also when the barracks site
is laid out after the soldier set off. Replay tests refuse older recordings,
including an unknown older layout, and the library test shows the
older-version message. The bundled
maps, the random server layout, and AI barracks placement load and run in
the existing skirmish, AI, and replay suites. A rendered match was not
inspected.

**Animated rally flag (2026-12-07).** A client test selects the local
headquarters and an enemy one, both with rally points, and checks that only
the local flag appears: planted at the point with the pole-foot anchor, in
the player color, 64 world pixels square, and stepping through all 15
frames in a loop at 100 ms per frame. It also checks that nothing draws
before the strip loads or when the strip does not divide into 15 frames, and
that the flag disappears on deselection. A second test checks the bundled
strip's size, grayscale opaque pixels, and pole foot. The temporary
screenshot harness from the rifleman entry below drew a selected barracks's
flag in the running game at camera scales 1 and 0.45. All workspace tests,
strict clippy, and the docs build passed. Not run on Android.

**Rifleman pixel art (2026-12-07).** The artist's three rifleman strips
replace the generated placeholder skins. Graphics tests reject empty mask
paths and nonpositive or nonfinite heights. Client tests check the bundled
strips and masks: every frame has transparent and opaque pixels, each mask
matches its image's size and is opaque only where the art is, and every
frame's figure fits inside the squad cell and fills at least 98% of its
height. Rendering tests check the untinted body and the mask in the player
color over the same frame, the frame height, bottom-center anchoring at the
cell's bottom edge, and the golden-ratio phase spread. They also check
poses through playback, travel, and seeks, and the fallback to the tinted
rules sprite with a hidden mask for a malformed strip or a mismatched mask.
A team-color preview rendered offline from the masks showed blue, red,
yellow, and green teams with the face, shirt, trousers, rifle, and boots
unchanged. A temporary screenshot harness, not committed, started the
running game on Linux (Vulkan, GTX 1650) with blue and red squads. At camera
scales 1 and 0.45 they were crisp when enlarged, without dropped outline
pixels at scale 1. All workspace tests and strict clippy passed. Shimmer during long
camera pans at far zoom was not checked frame by frame. Not run on Android.

**Rifleman skin prototype.** Graphics tests validate the optional skin
configuration. Client rendering tests check the three variants, strip frame
geometry, frozen playback poses, frame zero during travel, and pose and
interpolation resets after replay seeks. They also verify fallback for a
malformed strip and skin retention after the last squad despawns. The
bundled art test checks both frames of the transparent idle PNG.

**Phone replay controls.** The phone menu test activates both skip buttons
and the fog control and checks that server-view replays cannot toggle fog.
Session tests seek forward and backward through both formats, clamp at both
ends, preserve the perspective, and resume the original recording. The
player-view test also covers a recording starting at a nonzero tick.
Closing the controls after a replay outcome keeps them closed and leaves
the final tick on screen.
The checkpoint test runs both formats past the cache limit, verifies that
rewind starts at the nearest retained tick, and checks the rebuilt state.
A large-map regression verifies that two consecutive rewinds both reuse a
checkpoint with the two-entry cache.

**Android upgrade packaging.** The release workflow and Bash blocks parsed.
The CI signing step signed two APK fixtures for ``cudzinec.rts`` with increasing
version codes and verified the same certificate on both. The early preflight
rejected missing configuration, malformed keystore data, incorrect passwords,
an unknown alias, and a different certificate. The signing step accepted a
fixture with the pinned certificate and rejected one with a different valid signer.
Signing removed the temporary keystore. An in-place device upgrade and
publishing with the repository's release key remain unverified.

**Android activity lifetime.** Two Android crash reports captured Winit's
``RecreationAttempt``. Gradle manifest and resource processing and release
Kotlin compilation passed. AAPT2 confirmed the dedicated process, single-task
launch mode, and configuration-change flags. T3 discovered no Android device
for running the reported language-change sequence.

**Playtest follow-up checks (2026-11-26).** All 391 workspace tests passed,
along with formatting, strict all-target workspace Clippy, ARM64 Android
Clippy, and the strict Sphinx build.

**Server fog setting (2026-11-26).** Tests cover the CLI default and
``--no-fog``, the embedded host control, and the terrain, units, and view flags
both players receive from the coordinator with each fog setting. Regressions
cover remote attack orders with fog disabled, complete initial terrain, and
replay serialization compatible with the original v9 view format.

**Tile formation packing (2026-11-26).** Client tests cover four workers or
two squads sharing a tile, mixed bounds at tile edges, and fixed slot spacing
across tile boundaries. Scene tests verify steady rendered travel for one or
four workers and show the group packing inside the destination tile after
reaching its exact simulation target on the final available tick. A mixed
tile keeps its packed layout while one occupant travels. A stalled session
keeps a moving group's position after interpolating the last available frame.

**Android crash report export (2026-11-26).** Android writes the report to
Downloads and keeps its pending copy when publication fails. Strict Clippy
passed for the ARM64 Android target. A test activity on an x86-64 Android
API 37 emulator called the game's JNI exporter on a native thread. ADB
confirmed that the shared Downloads file matched the input bytes and
MediaStore marked the row published (``is_pending=0``). The in-game export
dialog, startup crash reproduction, and physical hardware were untested.

**Rally points and minimap orders (2026-11-26).** Tests cover queued minimap
orders at the map boundary, owner-only rally state, recruit movement and
producer removal, and binary and replay round-trips. The menu regression
checks that a button disabled during a press comes back unpressed. Phone
layout tests cover wrapped economy buttons and the playable area beside the
short final row. Minimap tests cover drag clamping and touch gestures that
cross the bezel before release.

**Full replay fog control (2026-11-26).** Client tests exercise the right-side
switch, show and hide terrain and units, and verify that the view switch
preserves selection, replay timing, and the deterministic simulation hash.
Restoring fog hides undiscovered deposits. Narrow replay layouts put the
switch below the resource bar. The pause modal hides and disables the switch.

**Solo match restart (2026-11-26).** Client tests exercise canceling and
confirming the pause-menu action, reloading the opening simulation state,
preserving the difficulty and legacy replay rules, and clearing selection.
The tests also cover **Play again** after a result and verify that online
matches and replays offer neither restart action.

**Clap CLI, embedded GUI server hosting, and beveled RTS UI (2026-11-22).**
Replaced manual server argument parsing with ``clap`` derive types shared by
``rts-server`` and the new ``rts server`` subcommand on ``rts``. Added
``HostedServer`` in ``rts_client`` to start, serve QUIC clients, copy the
pinned shareable URL, connect locally, and cleanly release UDP ports directly
from the Multiplayer menu. Redesigned the menu shell, widgets, dialogs, pause
menu, resource bar, minimap bezel, and in-game command console with a top
armored command deck, 3D metallic bevels with press inversion, recessed wells,
and a dynamic green/amber/crimson health bar.

Checks passed: ``cargo fmt --all --check``,
``cargo clippy --workspace --all-targets -- -D warnings``,
``cargo test --workspace`` (including ``clap`` CLI parsing tests for
``rts-server`` and ``rts server``, real-QUIC embedded ``HostedServer``
start/connect/port-release test, GUI hosting workflow test, metallic bevel
inversion test, and all 146 client menu/HUD/session tests across desktop and
compact/phone viewports), and the strict Sphinx handbook build. A rendered
desktop window and a physical Android device session were not run.

QUIC, localization, and server asset sync
-----------------------------------------

**QUIC transport, compact binary protocol, localization, and asset sync (2026-11-22).**
Web (``wasm32``) support and WebSocket transport were removed and replaced with
pure-Rust QUIC + TLS 1.3 (``quinn``, ``rustls``, ``glomar``, ``glomar-rustls``),
verified via ``cargo tree`` to introduce zero ``ring``, ``aws-lc-rs``, or C
dependencies. Wire framing moved to compact binary protocol v10 (3-byte quiet
``ViewFrame``\ s, 1-byte ``Start``/``Leave``, delta-encoded IDs/tiles/positions,
automatic raw-deflate compression, omitted empty upstream inputs, RTT-adaptive
input lead up to 16 ticks, and jitter-tolerant frame pacing). Multi-language
localization loads bundled ``assets/locales/{en,de,es,uk}.lang.ron`` and
external ``<data_dir>/locales/*.lang.ron`` files with instant switching in
**Settings**. Server-to-client asset sync over ``STREAM_ASSETS`` delivers
custom ``textures/**/*.png`` and ``locales/*.lang.ron`` on connect with
SHA-256 verification and disk caching, and clears overlays on disconnect or
local play.

Checks passed: ``cargo fmt --all --check``,
``cargo clippy --workspace --all-targets -- -D warnings``,
``cargo test --workspace`` (including pure-Rust QUIC handshake/framing,
12 server QUIC integration tests, client-server modded asset sync and
disconnect cleanup, locale key/placeholder completeness, and live menu
language switching), and the strict Sphinx handbook build. A rendered desktop
window and a physical Android device session were not run.

Art direction
-------------

**Stylized pixel-art battlefield (2026-11-18).** Terrain, worker, and soldier
images were replaced. Headquarters and barracks sprites and wood and gold
deposit overlays were added. Image checks on the bundled files: each terrain
tile's wrap-boundary difference is in line with its interior art-pixel
boundaries. A 3×3 tiling of each terrain showed no visible seam. Terrain mean
colors are within 5 sRGB steps of the rules colors. Unit and building sprites
are pure grayscale with transparent and opaque pixels. An assembled 15×7-tile
battlefield preview at camera scale 1 placed both players' headquarters,
barracks, workers, and full and damaged squads with player-color tints. It
also placed both overlays over terrain. Blue and red teams and workers and
soldiers read apart. Client and asset tests passed (130), including the
terrain array and sprite transparency checks, against the committed code with
the new images. The integrated Frontier acceptance below covers the rendered terrain,
units, buildings, and deposit overlays.

Tooling
-------

**macOS support removed (2026-11-18).** The release workflow no longer builds,
signs, or publishes a macOS app. The asset loader dropped its app-bundle
``Contents/Resources`` lookup, so desktop always opens ``assets.pack`` beside
the executable. ``rts_assets`` tests, its strict all-target Clippy, a YAML
parse of the workflow, and the strict Sphinx build passed. The edited workflow
was not run, and ``actionlint`` is not installed locally.

**Release builds use the release profile again (2026-11-18).** The v0.1.3
Android APK aborted at startup on an Adreno device running Android 16. Logcat
showed ash panicking with ``Unable to load create_debug_utils_messenger_ext``
inside ``android_main``. The release workflow had shipped debug-profile
builds, so ``debug_assertions`` made wgpu enable ``InstanceFlags::DEBUG`` and
request ``VK_EXT_debug_utils``, which the driver listed but did not provide.
The workflow now builds desktop and web with ``--release`` and Android with
``assembleRelease``. Release builds have no ``debug_assertions``, so wgpu
creates no debug messenger. A local ``assembleRelease`` compiled the arm64
library in the release profile; the x86_64 ABI was not built because that
Rust target is not installed locally. The strict Sphinx build passed. Workflow
lint and a physical-device launch of the new APK were not run.

**Project audit (2026-10-23).** Reviewed all six crates, shared build
configuration, Android integration, and CI/release tooling. Fixes validate
directly deserialized rules at simulation construction, cache A* terrain costs,
reuse server setup frames and checksums, reject invalid queue capacities,
discard queued frames after disconnect, and stop text encoding at its byte
limit. Client fixes reuse unit-layout and minimap buffers, avoid duplicate
playback recordings and local command copies, clip preview-marker scans, and
release browser picker callbacks on completion or cancellation. Current
protocol examples now consistently use version 6.

Regressions cover invalid rule construction, the existing movement hash stream,
serialization cutoff and UTF-8 limits, shared setup bytes, outbound overflow,
stale frame discard, layout buffer reuse and separation, minimap lifecycle,
playback retention, import completion, and pixel-identical preview markers.
The menu action regression now reads messages in their producing frame instead
of depending on their retention across several scene updates.
All workspace tests, strict all-target Clippy, formatting, full-workspace
WebAssembly and Android arm64 checks, and the strict Sphinx build passed.
Browser file-picker interaction, rendered gameplay, and physical Android
sessions were not run. Map-sized A* search allocations remain M10 scaling
work; the server's shared inbound queue still has no per-client admission quota.

**macOS release signing.** Release run ``39764031811`` compiled every target,
but macOS packaging failed because ``assets.pack`` was placed in
``Contents/MacOS``, where code signing expects code. The pack now lives in
``Contents/Resources`` and the macOS loader resolves that location for app
bundles. Regressions cover moved and renamed apps, standalone Cargo builds,
and directories that are not app bundles. Workspace tests, strict all-target
Clippy, formatting, the full-workspace WebAssembly check, workflow lint with
ShellCheck, and the strict Sphinx build passed. The workflow now verifies
both macOS signatures before creating the archive. Actual macOS signing and
an end-to-end release were not rerun from this Linux workspace.

**CI and release workflows.** Added continuous integration and a manual
release pipeline. `actionlint` 1.7.12 with ShellCheck 0.11.0 accepted both
workflows, and the extracted run blocks passed `bash -n`. The changelog script
was exercised against an empty
tag history, a later release, and a re-run of the latest tag, and the release
asset checks and download table were generated locally. Gradle configuration
with `-PversionName` and `-PversionCode` succeeded. Formatting, all workspace
tests, strict all-target Clippy, the full-workspace ``wasm32`` check, and the
strict Sphinx build passed. The workflows have not yet run on GitHub-hosted
runners, and the Windows, macOS, Linux, Android, and Pages packaging and
deployment steps were not executed end to end here.

Frontier skirmish
-----------------

**Fogged Frontier session (2026-11-19).** A native rendered Linux Frontier
session at 1280×720 selected a difficulty, showed a fogged opening preview,
ordered workers to gather both stocks, built a barracks, trained a scout,
selected it, and issued a move into black terrain. The main view and minimap
revealed new ground, and the terrain dimmed upon return. No rendered browser or
physical mobile test was run.

**Integrated acceptance (2026-11-18).** At commit ``c92e4aa``, 322
workspace tests passed, along with workspace Clippy with all targets and
warnings denied, the workspace ``wasm32-unknown-unknown`` check, the Android
``arm64-v8a`` check for ``rts_android``, formatting, and ``git diff --check``.
A native Linux session at 1280×720 launched Frontier through the menu,
ordered workers to wood and gold, placed a barracks using the desktop command
grid, showed stockpile changes, and queued a rifle squad at the completed
barracks with visible activity and a countdown. An earlier integrated build
reached Defeat after the AI destroyed the player's headquarters, saved the
replay, and restarted the map. Bevy tests exercised the phone controls.
The acceptance run did not include a physical Android device or a rendered
browser session.

Base tests verify deliveries for both resources, mixed prices, production
from both building types, contested construction reservations, cancellation
refunds, and headquarters victory and draw outcomes. Network tests round-trip
the economy commands, verify sequential terminal turns through replay
playback, and resume a recording created by the original v7 sandbox encoder.
The live protocol rejects v7 handshakes and binary setup frames. Frontier
loads with mirrored headquarters and valid building sprite paths. Tests
on the bundled map verify that either AI slot gathers both local resources,
builds and deploys, and defeats a passive opponent. The fog-aware opponent
tests below replace the original full-knowledge checks.

Scout
-----

**Scout unit (2026-11-18).** Base tests cover the ``sight`` default and
bounds, barracks-only scout training with mixed costs and spawning, and
rejection of incomplete scout rules. They also verify that rules without
``economy.scout`` ignore ``TrainScout`` with an unchanged state hash. The
pinned v7 hash streams still match. Network tests round-trip
``TrainScout``. They train a scout from the bundled rules, move it eight
tiles, and verify the RON replay, and they replay scout orders as no-ops under
pre-scout rules. Bevy tests activate the desktop scout command in slot 6 and
the phone action and check that the action is hidden when rules omit it.
All 335 workspace tests, all-target Clippy with warnings denied, the
workspace ``wasm32`` check, and the strict Sphinx build passed. The
``real_client_sessions_use_server_mods_verify_turns_and_replays`` network test
fails intermittently, on the base commit as well. No native window was driven,
because this desktop had no input-automation tool, so the art was checked only
as a PNG.

Fog of war
----------

**Authoritative fog of war and private views (2026-11-18).** Covered by tests:

* ``rts_base`` visibility tests:

  * Discovery, then re-hiding of enemy units while explored terrain stays
    remembered.
  * Frames that stay byte-identical while the hidden player gathers and
    trains out of sight.
  * Commands bound to the sender's knowledge. Foreign or unknown IDs,
    attacks on hidden enemies, and gather or build targets out of current
    sight are refused, both at receipt and again at execution, for queued
    attacks whose target left sight.
  * Enemy economy and starts withheld.
  * Malformed frames rejected.

* ``rts_net`` tests:

  * The lobby setup frame carries no map content.
  * View message bounds.
  * Player-perspective replays round-trip and reject corruption.
  * Full version 8 and 9 replays still load.

* ``rts_server`` coordinator tests:

  * Each slot's ``Started`` intro and tick 0 frame.
  * 20 Hz per-player frames.
  * Forged ownership through another player's view IDs.

* ``rts_server`` WebSocket tests over real sockets:

  * Host and guest receive distinct private views of a random layout, and
    their view replays replay to the live views.
  * On a public corridor, an enemy is discovered and then hidden again,
    remembered terrain stays, and hidden movement produces only quiet frames.

* Random layouts:

  * Valid and varied.
  * Deterministic per seed.

* ``rts_client`` tests:

  * Fog tinting for unexplored and remembered terrain.
  * Online frame ordering, stalls, catch-up, and invalid frames.
  * Saves, resume, restart, and playback of fog-aware solo skirmishes.
  * A real-socket host and guest session: each sees only its own units and
    half of the map, and the host's saved private replay plays back from the
    library.

All 354 workspace tests, strict all-target Clippy, formatting, the WebAssembly
workspace check, and the strict Sphinx build passed. Not run: a rendered
desktop, browser, or Android session.

Fog-aware skirmish AI
---------------------

**Opponent and difficulty (2026-11-18).** ``rts_ai`` tests run Frontier with
``Sim::enforce_fog``, so fog-limited routing, sight-checked targets, and
gather visibility all apply to the opponent's translated commands. A
hidden-world test runs each difficulty on Frontier and on a variant that
differs only where the AI player has not looked: the enemy headquarters and
start, a deposit's stock, and far terrain. Its decisions are identical on
every tick until its frames differ, and it trains and dispatches a scout
before then. Every difficulty, from either slot, trains a scout, sends it into
unexplored ground, builds, attacks, and defeats a passive opponent. Each level
issues orders only on its cadence. Hard's first scout target is nearest the
enemy start and Easy's is farthest, and attacks start in Hard, Normal, Easy
order. Hard against Easy, Normal against Normal, and Easy against Hard all
reach a result within 30 minutes, and Hard wins from either slot. Client
tests check that the New game page defaults to Normal and sends the chosen
level. Session tests check that a Hard save loads at Hard even after the
session moves to another level, and that Restart keeps the level. Library
tests check that metadata round-trips the level and that metadata without it
still lists. Workspace tests (354), workspace Clippy with all targets, and
the ``wasm32-unknown-unknown`` check passed on the shared working tree. No
interactive desktop, browser, or Android session was run.

M4 — Combat
-----------

**Combat traces (2026-11-18).** A simulation regression verifies the shot
records for each shooter and hit and their lifetime of one tick. Client
regressions check the rendered-soldier endpoints, shot expiry, aging of
recent volleys during catch-up, tracer motion and impact, and pixel-grid
alignment at close and distant zoom.

**Veterancy ranks (2026-11-12).** Rules gained ``ranks`` (name, kills,
damage bonus) and units count the enemy soldiers they defeat. Reaching a new
rank restores every soldier of the squad, fallen ones included, and raises
the damage of each shot. The bundled rules define Veteran, Elite, and Hero.
The client shows rank chevrons above the health bar and the rank and kills in
the details line. The pinned hash stream was re-baselined. Regressions cover
rank parsing and validation, rank lookup, bonus damage rounding, kill
counting, promotion during a volley, and the single restore per rank. All
workspace tests, strict all-target Clippy, formatting, the ``wasm32`` check,
and the strict Sphinx build passed. A rendered session was not run.

**Weapons and attack orders (2026-11-12).** Unit types gained an optional
``weapon`` (range, damage, cooldown). Each tick, attack orders pursue their
target, then every ready, stationary armed unit fires a volley of one shot per
living soldier at its ordered target or the nearest enemy in range. Shots hit
the target's soldier nearest the shooter; units whose last soldier falls are
removed. ``Command::Attack`` joins the protocol, and Move and Stop end attack
orders. The client attacks enemies under a right-click or tap when the
selection is armed, shows an orange order marker, and draws health bars. The
pinned hash stream was re-baselined. Regressions cover weapon parsing, volley
order and target choice, cooldowns, range, allies, pursuit and stopping at
range, order cancellation, invalid attack orders, unreachable targets, fallen
soldier sprites, and attack input by mouse and touch. All workspace tests,
strict all-target Clippy, formatting, the ``wasm32`` check, and the strict
Sphinx build passed. A rendered session was not run.

**Squads (2026-11-12).** Unit types gained ``squad`` (soldiers per unit,
default 1) and ``max_health`` became per-soldier health; ``Unit::soldiers``
replaces the single ``health`` value. ``SquadGrid`` places soldiers in ranks
for both the simulation and the client, which draws one child sprite per
living soldier and a solid formation rectangle when zoomed out. Bundled
soldiers form squads of six with 30 health each. Protocol and replay version 7
covers the new unit state; the pinned hash stream was re-baselined as v7.
Regressions cover squad parsing and validation, grid geometry, spawn health,
soldier sprite placement, zoom switching, and cleanup with the unit. All
workspace tests, strict all-target Clippy, formatting, the ``wasm32`` check,
and the strict Sphinx build passed. A rendered session was not run.

Client scenes
-------------

**Non-square unit images.** Unit sprites, distant unit rectangles, and HUD
portraits now fit the loaded image inside their bounds or frame at its own
aspect ratio instead of stretching it. Regressions load a wide image into a
unit with offset bounds and a tall image into the selection portrait, checking
the fitted size and that the image stays centered on the bounds. Workspace
tests, strict all-target Clippy, the WebAssembly check, and the strict Sphinx
build passed. The game was not run with a non-square sprite on screen.

**Audit of local follow-ups.** Corrected dense-group anchor precision near the
map edge, export settlement in app storage, failed log rotation, exact log-tail
boundaries, and browser crash metadata and download lifetimes. Browser text
fields use native HTML inputs to open the platform keyboard directly from a
tap; filtering, Unicode character limits, composition, and form storage share
the menu model. A native launch without its asset pack now writes a report
with the startup panic and backtrace. Regression tests cover export failure
without losing the pending report, obstructed rotation, maximum-capacity group
anchors, arrival frames, character filtering, and validated player-name storage.
All 255 workspace tests, strict native and WebAssembly Clippy, formatting, the
Trunk debug build, Android arm64 check, release workflow lint, and strict Sphinx
build passed. Chromium with software WebGL exercised touch focus, Unicode
limits, composition, URL filtering, persistence, Tab navigation, and a 390-pixel
phone layout. A browser startup panic retained its Rust cause after the
secondary JavaScript trap. Physical-device keyboard display and gameplay,
and end-to-end release packaging, were not run.


**Crash reports and logs.** A local-only crash handler records panics with
recent log lines, a backtrace, and the version, platform, and UTC time, then
offers the report for export on the next launch. The panic hook is installed
after Bevy's own, so console output is unchanged. Native builds rotate
``game.log`` at 512 KiB and keep the last 48 KiB in the report; the web build
keeps a 500-line in-memory ring plus ``error`` and ``unhandledrejection``
listeners and stores the report in ``localStorage``. Only a panic writes a
report, so an ordinary quit never offers one, and a stored report is never
removed at startup. Export copies the file to ``~/Downloads`` on desktop and
downloads it in the browser; Android and iOS keep the app-private file and
show its path because there is no share sheet. Regressions cover the report header, the UTC formatter, log tails and
rotation, storing and exporting copies, and the menu dialog and its
dismissal. A native binary panicked on purpose, wrote a report with a
backtrace and log tail, offered it on the next launch, and kept it through a
SIGTERM. All 250 workspace tests, strict all-target Clippy, formatting, the
client WebAssembly check, and the strict Sphinx build passed. A rendered
browser session and an Android build were not run.

**Groups stop on the ordered point.** The tile-center clamp is gone from unit
packing. A stopped group is anchored at its members' mean bounds center — the
point it was sent to — so arriving no longer slides it up to 0.4 tile toward
the tile center over 0.1 s, and a lone unit stands exactly on its ordered point
instead of drifting off it near a tile edge. Moving and stopped groups now use
one layout function. Regressions cover lone units at and across tile edges,
groups ordered near a tile edge, a real simulation-to-visual arrival that stays
on the ordered point, slot stability across boundaries, and unchanged
simulation hashes. All 241 workspace tests, strict all-target Clippy,
formatting, the client WebAssembly check, and the strict Sphinx build passed.
A rendered browser session and an Android build were not rerun.

**Larger crowded unit groups.** Packed tile groups may now fill one and a half
tiles instead of the tile interior, so a tile of four workers keeps its
unshared size and two soldiers draw over 85 percent of theirs. Regressions
cover crowded and mixed-size groups at tile centers and edges, stable ID
ordering, independent tiles, oversized custom units, group-area containment
without overlap, travelling slot stability, and unchanged simulation hashes.
All 239 workspace tests, strict all-target Clippy, formatting, the client
WebAssembly check, and the strict Sphinx build passed. A rendered browser
session and an Android build were not rerun.

**Phone HUD with floating controls.** All 241 workspace tests, strict
all-target Clippy, formatting, the client WebAssembly check, a Trunk build,
and the strict Sphinx build passed. Shared-geometry regressions cover phone
portrait and landscape at 100 and 150 percent scale, visible-only pointer
exclusion, hidden docks with no selection, popup capture and focus cleanup,
full-window camera limits, corner-control clearance, small-map centering, and
whole-panel scrolling on short screens at 150 percent scale.
Headless Chromium with software WebGL rendered 320×640 portrait and 844×390
landscape, selected five units, and opened the map and unit-details panels.
At 568×320 and 150 percent UI scale, mouse-wheel and emulated touch drags
revealed complete portrait targets while the Close control stayed fixed.
Physical-device gameplay and an Android build were not run.


**Command image assets.** Bottom-HUD Move, Stop, and Clear icons load from
transparent PNG files through the existing asset server and pack. A regression
checks the actual HUD image paths and decodes each asset, including transparent
backgrounds and white glyph pixels. Labels retain their transparent backgrounds.
Workspace tests, strict all-target Clippy, formatting, the client WebAssembly
check, and the strict Sphinx build passed. A rendered session and Android
build were not rerun for this asset-only follow-up.


**RTS console and pause menu.** All 227 workspace tests, strict all-target
Clippy, formatting, the client WebAssembly check, and the strict Sphinx build
passed. Regressions cover retained selection across Escape, pause/resume of
solo and replay turns while online keeps advancing, modal capture for mouse
and touch, Move targeting, command availability, portrait selection, narrow
HUD targets, transparent button labels, portrait narrowing, focus cleanup
when closing the menu, and camera limits and downward edge pan above the HUD.
Headless Chromium with software WebGL rendered the console at desktop and
320-pixel widths, box-selected five units, and opened the pause menu using
Escape and its button. Android builds and physical device sessions were not
rerun.


**Shared map and unit zoom detail.** Unit sprites and terrain now consume one
zoom state using the map's existing 40/48 screen-pixels-per-tile thresholds.
The separate unit-size thresholds and configuration were removed. The scene
regression checks differently sized, crowded units at both boundaries and in
the hysteresis band, including unchanged bounds, anchors, and simulation hash.
All 211 workspace tests, strict Clippy with all targets, formatting, WebAssembly
and Android arm64 checks, and the strict Sphinx build passed. Browser and
Android device sessions were not rerun for this threshold change.


**Continuous travel through tile centers.** Render travel now interpolates
simulation positions separately from packing offsets and scale. Travelling groups
keep their slots without clamping to tile interiors. A regression drives the
actual simulation and unit synchronization at 30, 60, 120, and 144 FPS, checking
every frame's travel distance through multiple tile centers and boundaries.
Additional regressions cover constant group offsets across four tiles and
stalled/resumed simulation segments without rewinding. All 211 workspace tests, strict Clippy with all targets, formatting,
full-workspace WebAssembly and Android arm64 checks, and the strict Sphinx build
passed. Rendered browser and
Android device sessions were not rerun for this correction.


**Smooth unit movement and sprite detail.** 208 workspace tests, strict
workspace Clippy with all targets, formatting, full-workspace ``wasm32`` and
Android arm64 checks (through ``cargo ndk``), a Trunk debug build, and the
strict Sphinx build passed. Tests cover tile-boundary continuity, regrouping
position and scale, 30–144 FPS response, exact settling, required sprite paths,
transparent PNG decoding, shared image handles and player tinting, configurable
zoom hysteresis, matching sprite and rectangle bounds/anchors, and unchanged
simulation hashes. The obsolete previous-tick presentation snapshots were
removed; repeated stalled turns preserve input, simulation state, and replay
turns. A headless Chromium session with SwiftShader rendered team-tinted
sprites and distant bounding rectangles and exercised box and single-unit
selection, then issued a move order and checked travel and arrival. No Android
device session was run.


**Crisp map previews.** Generated catalog, save, and replay previews now use
nearest-neighbor sampling. Workspace tests, strict Clippy, formatting, the
full-workspace ``wasm32`` check, and the strict Sphinx build passed. Rendered
browser and device sessions were not rerun for this sampler-only change.

**Plotting-table interface redesign.** 199 workspace tests, strict workspace
Clippy, formatting, and full-workspace ``wasm32`` checks. A Trunk debug build
rendered in Chromium with SwiftShader WebGL at desktop and phone widths;
visual checks cover the home page, compact navigation, map previews,
scrolling to Start game, and the in-game bars at 320 pixels wide.
The existing scene smoke test still covers every page and dialog in both
layout modes. No Android device session was run.

**Scene-based main menu.** 199 workspace tests, strict workspace Clippy on
native and the client on ``wasm32``, formatting, full-workspace ``wasm32``
and Android arm64 checks, and the strict Sphinx build. Tests cover storage
round trips and the browser codec; library numbering, reload, and corrupt
records; settings repair; catalog loading with an invalid map skipped and
no valid map staying in ``Loading``; map previews; and character filtering
for all three text fields. A headless menu smoke test spawns every page and
dialog in wide and compact layouts and checks that no entities remain after
cleanup.
Menu tests cover action availability, Back, dialog closure, recent server,
leave confirmation, browse filters, and selection.

Session tests cover saved games continuing with matching hashes, replay
import, lobby readiness, room closure, and refusal while connecting. A
real-socket two-client match covers the room list, create/join with names,
explicit Ready, Start, 40 verified turns, leaving with connections kept,
and replay saving. Protocol and server tests cover v5. A rendered native
Wayland session captures every page and dialog in desktop and compact
layouts, using 150 percent interface scale for compact mode, against a live
server with a second client hosting a public room. A Trunk debug build in
headless Chromium (SwiftShader WebGL) rendered the menu without Quit, stored
settings and a saved solo game in compressed ``localStorage`` entries, and
listed the save with its preview after a page reload. Multiplayer, replay
import and export, and touch input were not run in a browser. No physical
Android device session was run.

**Graphics settings in RON.** 178 workspace tests, strict workspace Clippy,
formatting, full-workspace ``wasm32`` and Android arm64 checks, and the strict
Sphinx build. Tests cover the bundled palette, slot wrapping, invalid colors,
empty palettes, unknown and missing fields, nonfinite or invalid dimensions
and durations, and ordered terrain detail thresholds. Headless asset loading
checks graphics installation before the menu and startup rejection of missing
or malformed graphics. Scene tests verify custom colors in actual shared
unit materials and unchanged simulation hashes; zoom tests cover configurable
hysteresis boundaries. Rendered browser and physical device sessions were
not rerun for this follow-up.

**Configurable unit visual bounds.** 173 workspace tests, strict workspace
Clippy, formatting, full-workspace ``wasm32`` and Android arm64 checks, and
the strict Sphinx build. Rules tests cover
optional and explicit bounds, signed offsets, fixed-point conversion,
positive dimensions, malformed or missing fields, nonfinite and out-of-range
values, and unchanged movement and hashes over 80 ticks. Client tests cover
rectangular footprints with different offsets at tile edges, grid orientation,
root-to-bounds conversion, actual scene placement and scale, rectangular click
and box selection, and server-provided bounds through a real match and replay.
Rendered browser and physical device sessions were not rerun for this
follow-up.

**Tile-local unit groups.** 161 workspace tests, strict workspace Clippy,
formatting, the client ``wasm32`` check, and the strict Sphinx build. Tests
cover crowded and mixed radius groups at tile centers and edges, stable ID
ordering, independent tiles, oversized custom units, interpolation of unchanged groups, actual
scene offsets and scale, removal and scale restoration, scaled selection,
and unchanged simulation hashes. Smooth transitions may briefly overlap;
settled layouts keep unit bodies separate. A rendered
Chromium session using software WebGL box-selected four workers, moved them
to one tile, and selected one worker at its displayed offset. Android builds
and physical device sessions were not rerun.

**Unit visuals as Bevy scenes.** 153 workspace tests, strict workspace
Clippy, formatting, and full-workspace ``wasm32`` and Android arm64 checks.
The headless scene lifecycle test covers spawning, stable IDs and transforms,
shared mesh and material caches, unit removal, match-exit cleanup, and
preservation of the simulation hash. Rendered sessions were not rerun for
this change.

M3 — Multiplayer
----------------

**Binary setup (protocol v4).** 152 workspace tests, strict workspace Clippy,
formatting, and full-workspace ``wasm32`` and Android arm64 checks. Protocol
v4 sends raw zlib bytes with a fixed little-endian setup header and keeps RON
text for lobby and gameplay messages; the base64 setup codec and its
dependency were removed. Tests verify exact framing, both WebSocket message
types, every truncated prefix, invalid tags, versions, counts, and lengths,
corrupt and trailing streams, readiness, deterministic turns, and replay
export through real client and server sockets. Rendered browser and device
sessions were not rerun for this transport change.

**Setup compression (protocol v3).** 151 workspace tests, strict workspace
Clippy, formatting, and full-workspace ``wasm32`` and Android arm64 checks.
Protocol v3 delivered lexically minified, zlib- and base64-compressed map and
rules and compared checksums over minified text. Tests preserve decimals,
Unicode, characters, escaped, raw, and byte literals, identifiers, and RON
attributes; reject corrupt, truncated, trailing, or oversized compression
envelopes and invalid UTF-8; and verify compressed setup readiness,
deterministic turns, and plain-RON replay export through real sockets.
Rendered sessions were not rerun.

**Authoritative server.** 134 workspace tests, workspace Clippy with warnings
denied, formatting, and full-workspace ``wasm32`` and Android arm64 checks
(``cargo ndk -t arm64-v8a check --workspace``). Real-socket headless Bevy
clients loaded a server-only unit type with changed stats, checked matching
hashes through 40 turns, applied Move and Stop, and exported a replay
reproducing the final hash. Tests cover readiness, server-owned cadence
without input, ownership filtering, invalid, stale, duplicate, and future
input, command-work bounds, client backlog catch-up, large escaped setup
transfer, eight-player fan-in, and bounded scheduler stalls. Web and Android
compiled, but rendered browser and device sessions were not rerun.

**Initial M3 (relay design, before the authoritative server).** 90 workspace
tests, workspace Clippy with warnings denied, formatting, ``wasm32`` check,
Android arm64 Rust check, and Android activity and manifest compilation. Real
native and browser clients using the full client app exchanged commands
through the relay: both players queued Move at tick 4 (applied on tick 6) and
Stop at tick 12 (applied on tick 14). Both reached tick 40 with identical unit
positions and hash ``4f7f7cc668b22cbd``; the saved 40-turn replay loaded and
reproduced it. Native used NVIDIA Vulkan; the browser was headless Chromium
with software WebGPU through Playwright.

**Touch lobby and replays.** A native GPU run at 320 logical pixels wide
injected touch and window events through Bevy to type a room code, edit the
address field, start solo play, save, leave, replay the recording,
and load the saved file. Both playback paths verified their final hash. The
menu fields, lobby, and session bars were inspected visually. Android
permissions are configured, including Android 17 local network access, but
the milestone did not run on an Android device. Browser file picker and
download controls were reviewed and compiled but not exercised in the browser
match.

M2 — Commands, selection, movement
----------------------------------

**Selected crowds stay together.** Each accepted multi-unit Move now keeps a
deterministic group identity. Active members share their slowest base speed
and plan past their own crowd, while advancement enforces all live capacity.
Eleven regressions cover crowded open lanes and narrow corridors, mixed speeds,
static obstacles, unrelated blockers, mixed group/outsider occupancy, rejected
members, partial-segment waits without rewinding, independent selections,
membership changes, duplicate IDs, and hashed group identity. A replay regression
checks every reconstructed hash through grouping, Stop, and replacement orders.
Protocol/replay version 6 rejects older movement rules and hashes. Workspace
tests, strict all-target Clippy, formatting, the WebAssembly check, and the
strict Sphinx build passed. Rendered gameplay and an Android build were not run.

**Terrain speed modifiers.** 122 workspace tests, workspace Clippy with
warnings denied, formatting, and ``wasm32`` and Android arm64 checks. Tests
cover integer and decimal modifiers, zero-speed blocking, exact half, normal,
and double speeds, boundary crossings in both axes and directions, mixed
terrain within one tick, fractional progress, fastest-route choices, live
occupancy, and every-turn replay hash verification.

**Tile capacity.** 107 workspace tests, workspace Clippy with warnings
denied, formatting, and ``wasm32`` and Android arm64 checks. Tests cover exact
and excess mixed occupancy, fractional and high-speed contention, waiting at
and resuming into a blocked goal, moving and removing blockers, immediate
replacement of stale detours, and replay final-hash verification.

**Milestone.** 46 workspace tests, workspace Clippy, ``wasm32`` check, and
Android arm64 check. A native GPU check at 320 logical pixels wide injected
touch and window events through Bevy and verified selection, movement, HUD
Stop before arrival, Clear, the rendered selection rings, and the responsive
HUD. Touch drag, pinch cancellation, desktop selection, delayed orders, and
obstacle routing also have automated tests. It did not run on an Android
device.

M1 — Simulation core
--------------------

Done when the game opened on the sample map with pre-placed units on desktop
and web, and ``cargo test -p rts_base`` passed, including validation and hash
tests.

**Terrain textures.** The client loads terrain textures from the asset pack
and assembles one texture array in ``TerrainId`` order, keeping the single
draw call. Types without a texture use their color. A separate color palette
is kept for distant zoom and the future minimap, with a hysteresis switch
between 40 and 48 screen pixels per tile.

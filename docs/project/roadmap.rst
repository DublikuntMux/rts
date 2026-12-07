Roadmap
=======

The game is built in milestones. Each one ends with a playable, verified
increment. When you finish a milestone or change a decision, update this page,
the affected architecture page, and :doc:`verification`.

Status
------

.. list-table::
   :header-rows: 1
   :widths: 8 30 14 48

   * - ID
     - Milestone
     - Status
     - Scope
   * - M0
     - Skeleton
     - Done
     - App on three platforms, asset pack, camera.
   * - M1
     - Simulation core and map format
     - Done
     - ``rts_base``, data formats, terrain and unit rendering.
   * - M2
     - Commands, selection, movement
     - Done
     - Orders, pathfinding, tile capacity, touch selection.
   * - M3
     - Multiplayer
     - Done
     - Authoritative server, lobby, replays.
   * - M4
     - Combat
     - In progress
     - Squads, health, weapons, attack orders, death, veterancy.
   * - M5
     - Economy and production
     - Partial
     - Wood, gold, gathering, barracks, training, and skirmish controls.
   * - M6
     - Scripting
     - Not started
     - Lua missions, triggers, objectives.
   * - M7
     - Map editor
     - Not started
     - In-game editor for ``*.map.ron``.
   * - M8
     - Skirmish AI
     - Partial
     - Fog-aware solo opponent with Easy, Normal, and Hard levels.
   * - M9
     - Fog of war, minimap, UX polish
     - Partial
     - Fog of war, private views, and minimap done; control groups and
       further UX pending.
   * - M10
     - Scale
     - Not started
     - Flow fields, avoidance, performance targets.

Completed
---------

Project audit
   Simulation construction validates rules even when callers bypass the RON
   helper. A* reuses per-terrain travel costs within each search. Server setup
   frames and checksums are cached at startup, queue
   capacities are checked before creating channels, and disconnected sockets
   discard pending frames. Protocol and replay text encoding enforces its byte
   limit during serialization. Client unit layouts and minimap lookups reuse
   frame buffers; playback retains one recording, and preview markers scan only
   their clipped bounds. Browser replay import releases canceled pickers and
   allows a new selection. Protocol examples now consistently show version 6.

M0 — Skeleton
   Bevy app for desktop, web, and Android; asset packing; RTS camera with
   keyboard, edge, and drag pan, and wheel and pinch zoom.

M1 — Simulation core and map format
   ``rts_base`` with world units, validated rules and map RON formats, the
   terrain grid, units with stable IDs, the fixed tick, the deterministic state
   hash, and determinism lints. Client RON loaders, the loading → menu → game
   flow, terrain rendered from map data as one tilemap chunk with a texture
   array and a color palette for distant zoom, units rendered from simulation
   state, and a camera bounded by the map that starts at the local player's
   start. Sample content: ``core.rules.ron`` and ``proving_grounds.map.ron``.

M2 — Commands, selection, movement
   Move and Stop commands with a per-tick queue, input delay, ownership
   validation, and hashing. Deterministic travel-time A* with terrain speed
   modifiers and integer movement. Tile capacity with live replanning.
   Click, tap, and box selection, two-finger pan, selection rings, the touch
   command bar, and smooth rendered movement between ticks. Units sharing a tile
   use configurable rectangular visual bounds (or radius-derived defaults)
   and stable grid slots. Crowded groups fit within the tile while movement
   eases between layouts and simulation positions stay unchanged.

M3 — Multiplayer
   The authoritative WebSocket server with create/join by code, server-owned
   map and rules delivery as a compressed binary setup, readiness handshake,
   fixed-rate simulation, input delay, input validation, per-turn hashes, and
   disconnect handling. Replay recording, playback, native persistence, and
   browser import and export. Menu text fields use the platform keyboard. Unit
   visuals as Bevy scenes.

Local diagnostics
   Panic capture starts before asset loading and plugin construction. Reports
   remain local until exported or discarded; app-storage exports live separately
   from pending reports, and log rotation failures still keep the log bounded.

Unit movement and sprites
   Units ordered together now share the slowest active member's base pace and
   queue behind fellow movers instead of treating their crowd as a reason to
   detour. Capacity, terrain costs, and stable-ID contention remain enforced.
   Stop, replacement, removal, and arrival release group membership. Protocol
   and replay version 6 gates the changed movement rules and hashes.

   Linear simulation-position interpolation keeps travel speed steady through
   tile centers and boundaries. Moving groups keep their arrangement through
   a pause or delayed server frame. Stopped groups settle inside their tile
   while a lone unit stays exactly on its ordered point. Packing offsets and
   scale ease independently when groups change or units stop. Unit rules require
   sprite paths. Sprites of any aspect ratio fit their bounds and HUD portraits
   without stretching. Bundled worker and soldier sprites use transparent
   backgrounds and player-color tinting. Distant units switch to their solid bounding
   rectangles at the same zoom as terrain colors, sharing the map's configurable
   thresholds and hysteresis.

Client presentation data
   Player palettes, selection outlines, move feedback, and terrain detail
   thresholds are configured in a validated local ``client.graphics.ron``
   asset. Startup loads it before opening the main menu. Graphics stay outside
   simulation state, network setup, and replays.

Interface redesign
   Plotting-table visual direction with graphite and slate surfaces, ocher
   actions, terrain previews with corner marks, selection stripes, and square
   status lamps. Compact navigation moves above the page. The menu and
   in-game command bar share their control palette and interaction states.

In-game console and pause menu
   A top-left pause button and Escape open a modal with Resume, Save game,
   Save replay, and Leave. Solo and replay sessions pause; online matches
   continue syncing with world controls blocked. The bottom console has an
   interactive terrain minimap with unit markers and camera outline,
   selected-unit portraits and details, and a spatial Move/Stop/Clear command
   card. Command icons load from PNG assets in ``textures/ui/commands`` and
   follow the button-state tint. Phone layouts use a floating contextual dock
   with 48-pixel commands, a top-right map thumbnail, and on-demand map/details
   panels. Width and height thresholds cover both phone orientations. Shared
   geometry keeps unused space playable, and camera limits allow edge units
   to move out from under corner controls.

Main menu
   Scene-based menu with a sidebar, pages, dialogs, and a compact layout.
   Map selection includes crisp, nearest-neighbor previews and a second map,
   *Crossroads* (four players, 40×40 tiles). Solo saved games continue
   recorded matches.
   A replay library supports browsing, filtering, deletion, and browser
   import/export. Persistent settings cover player name, interface scale,
   edge scrolling, and desktop fullscreen. Protocol v5 adds a room list,
   player names, and explicit readiness separate from setup loading.

Squads
   A unit is a squad of ``squad`` soldiers, each with its own health and a
   slot in ranks shared by the simulation and the client. The client repeats
   the unit sprite for every living soldier. Protocol and replay version 7.

Weapons and attack orders
   Optional unit weapons with range, damage, and cooldown. Attack orders
   pursue and fire; idle armed units fire at the nearest enemy in range. Each
   soldier fires one shot, and shots kill the target's nearest soldiers first.
   Right-click or tap an enemy to attack; health bars above damaged and
   selected units.

Veterancy ranks
   Units earn kills for every enemy soldier they defeat. Each rank in the
   rules restores the whole squad once and adds damage per shot; chevrons and
   the details line show the rank.

Frontier skirmish
   A mirrored two-player map with wood and gold deposits, worker gathering,
   headquarters and barracks, training, and headquarters victory. The solo
   AI uses the same command and turn pipeline as the human player. Protocol
   v8 carries the new commands and setup. Version 7 sandbox replays still
   load. New pixel art covers terrain, units, buildings, and deposits.

Scout
   A fast, lightly armed recon unit trained at barracks for wood and gold,
   with its own pixel-art sprite and desktop and phone commands. Unit rules
   gain an integer ``sight`` radius in tiles (default 4, scout 8) for fog of
   war. The optional ``economy.scout`` entry keeps earlier rules, v8 replays,
   and state hashes valid.

Fog-aware skirmish AI
   The solo opponent decides only from its player's fog-of-war view. It
   trains scouts at the barracks, sends them to unexplored cells, remembers
   enemy buildings it has seen, and attacks what it knows. Easy, Normal, and
   Hard share sight and economy and differ in scout pattern, reaction cadence,
   and attack timing. The skirmish New game page chooses the level (Normal by
   default); restarts and saved games keep it. See :doc:`skirmish-ai`.

Fog of war
   Per-player visibility from each unit's ``sight``. Unexplored terrain is
   black, explored terrain dims out of sight, and enemy units vanish when they
   leave sight, on the terrain and the minimap. Protocol 9 replaces broadcast
   turns and state hashes with private per-player view frames. Lobbies send
   only the rules and map name. Commands use per-player view IDs; the server
   binds them to the sender's knowledge, requires targets in sight, and checks
   again when they execute. The server plays a fresh server-private random
   layout by default. Online clients record player-perspective replays; solo
   matches keep full replays with fog-aware combat. See
   :doc:`../architecture/visibility`.

QUIC transport, compact wire protocol, localization, and asset sync
   Removed browser (``wasm32``) support and WebSocket transport in favor of
   pure-Rust QUIC with TLS 1.3 (``quinn``, ``rustls``, ``glomar-rustls``) and
   optional certificate SHA-256 pinning. Replaced RON wire messages with
   protocol v10 compact binary framing (varints, bitmasks, delta-encoded IDs
   and coordinates, and automatic raw-deflate compression), skipped empty
   upstream input batches, added RTT-adaptive input lead (2–16 ticks), and
   smoothed online frame pacing on jittery links. Added multi-language
   localization loaded from bundled ``assets/locales/*.lang.ron`` (English,
   Deutsch, Español, Українська) and external ``<data_dir>/locales/*.lang.ron``
   files with instant live switching in **Settings**. Added server-to-client
   asset sync over a low-priority QUIC stream (``STREAM_ASSETS``) with
   SHA-256 verification and disk caching so servers launched with
   ``--assets DIR`` can supply custom textures and translations on connect.

CLI server subcommand, GUI server hosting, and tactical RTS UI redesign
   Added ``clap``-based CLI parsing shared by ``rts-server`` and a new
   ``rts server`` subcommand on the game binary. Added built-in multiplayer
   server hosting directly inside the game UI (**Multiplayer** → **Host server**)
   with bind address, map selection, optional custom assets folder,
   **Host & connect**, shareable TLS-pinned address readout, and clean
   shutdown. Redesigned the entire menu, dialog, pause menu, and in-game HUD
   from flat rounded panels into a beveled gunmetal-and-brass tactical RTS
   interface with a top command deck, horizontal navigation tabs, bottom
   telemetry strip, riveted headers, physical press bevel inversion, recessed
   display wells, and a dynamic color-coded health bar.

Solo match restart
   Active solo matches can restart from the pause menu after confirmation.
   Restarting reloads the original setup and keeps the difficulty.

Server fog setting
   Servers can disable fog of war for all rooms with ``--no-fog`` or the
   setting under **Multiplayer** → **Host server**. Protocol 11 carries
   the server's setting in the view intro.

Android crash report export
   **Export report** writes a text file to Android's Downloads collection.
   The live log and pending report use app-private storage.

Android activity lifetime
   Android handles known configuration changes in the live activity. A new
   activity after destruction gets a fresh process and Winit event loop.

Android upgrades
   Published APKs use a persistent signing key and increasing version codes
   so Android can update the package in place and retain app data.

Rally points and minimap orders
   Headquarters and barracks can send new units to an owner-set rally
   point. A tap that begins and ends inside the minimap image moves selected
   units or sets the selected building's rally point. Protocol 12 carries the
   new command and private rally state.

Fog controls for full replays
   Full replays can switch between the recorded player's perspective and
   an unobscured view of the same tick. Online replays retain the server's
   recorded perspective.

Phone replay controls
   The pause button opens a replay panel with elapsed time, ten-second skips
   in both directions, playback, and the fog switch for full replays.
   Recent playback checkpoints limit how much history a rewind must rebuild.

Rifleman pixel art
   Ordinary rifle squads use the artist's three full-color rifleman variants
   with a 30-frame smoking idle loop. Client graphics can assign horizontal
   idle strips, a frame height, and a team-color mask to individual skins,
   so teams stay distinct without tinting the whole figure.

Multi-tile buildings
   Rules give buildings a square ``footprint``. The headquarters covers 3×3
   tiles and the barracks 2×2: placement, construction, delivery, training,
   pathing, fog, and weapon range all use the covered tiles. Protocol 13 and
   replay version 10 carry the change; older recordings are refused with an
   explanation.

Animated rally flag
   A selected producer's rally point shows the artist's waving flag in the
   owner's color instead of a line drawing.

Android text fields
   The on-screen keyboard edits the player name, server address, and invite
   code. Typing goes through the field's filters and length limit.

Android restart after quitting
   Quitting or a crash ends the game process, so reopening the game right
   away, such as after changing the language, no longer fails to restart.

Translated status messages
   Match, save, replay, connection, crash-report, and hosting messages
   follow the selected language. Saving the same match twice keeps one copy.

Upcoming
--------

M4 — Combat
   Attack-move and patrol orders, with a long-press context menu on touch.

M5 — Economy and production
   A supply cap and an expanded building and unit roster.

M6 — Scripting
   omnilua in the simulation, deterministic math and random numbers, map
   script loading, regions, triggers, objectives, and victory and defeat
   conditions. See :doc:`scripting`.

M7 — Map editor
   An editor mode in the game binary that writes ``*.map.ron``. See
   :doc:`map-editor`.

M8 — Skirmish AI
   AI players in online rooms, run by the server through the same view and
   command API. See :doc:`skirmish-ai`.

M9 — Fog of war, minimap, UX polish
   Fog of war and the fog-aware minimap are done. Remaining work: control
   groups, a mobile UX pass, and remembered enemy buildings (last-seen
   ghosts).

M10 — Scale
   Flow-field pathfinding for groups, local avoidance, a spatial index,
   chunked tilemap rendering, and performance targets such as 500 units at
   60 FPS on a mid-range Android device. Optimizations must preserve live
   occupancy behavior and determinism.

Open questions
--------------

* Whether omnilua's table iteration order is deterministic. Verify at the
  start of M6.
* Factions. Not needed before M5. The art direction is stylized pixel art;
  see :doc:`../architecture/assets`.

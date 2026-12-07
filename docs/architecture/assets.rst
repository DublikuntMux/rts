Assets and data loading
=======================

All game content lives in ``assets/`` at the repository root. The
``rts_assets`` crate (``crates/assets``) packs it into one file at build time,
opens that file on each platform, and registers Bevy loaders for the RON data
files.

Content
-------

.. kroki::
   :type: plantuml
   :caption: Content in the assets folder.
   :align: center

   @startsalt
   skinparam backgroundColor transparent
   scale 1.2
   {
       {T
           + assets/ | .
           ++ data/ | .
           +++ core.rules.ron | Terrain and unit types
           +++ client.graphics.ron | Player palette, selection and order markers, terrain and unit detail
           ++ maps/ | .
           +++ proving_grounds.map.ron | Two-player map, 48×32 tiles
           +++ crossroads.map.ron | Four-player map, 40×40 tiles
           +++ frontier.map.ron | Two-player skirmish, 34×24 tiles
           ++ locales/ | Bundled translation files (en, de, es, uk)
           ++ textures/terrain/ | 128×128 PNG per terrain type, wood and gold deposit overlays
           ++ textures/units/ | Transparent PNG sprites for units and buildings
           ++ textures/ui/commands/ | Transparent PNG command-card icons
           ++ fonts/ | .
           +++ Exo2.ttf | Interface font
           +++ Exo2-OFL.txt | Font license
       }
   }
   @endsalt

The rules and map are simulation data and also travel over the network.
Graphics settings, textures, translations, and the font are presentation
assets: they never affect simulation state. Servers can optionally distribute
custom textures (``textures/**/*.png``) and translations
(``locales/*.lang.ron``) to connecting clients over QUIC; see below.

The asset pack
--------------

``crates/assets/build.rs`` runs ``bevy_asset_packer``'s ``AssetBundler`` on
``assets/`` and writes ``assets.pack`` into the Cargo profile directory (for
example ``target/debug/``). It reruns whenever ``assets/`` changes, so editing
a map, texture, or translation and running ``cargo run`` picks up the change.

``with_bundle`` opens the pack and then starts the app:

.. list-table::
   :header-rows: 1
   :widths: 20 80

   * - Platform
     - How the pack is opened
   * - Desktop
     - ``AssetBundle::from_file`` on ``assets.pack`` next to the running
       executable.
   * - Android
     - Opened through the ``AssetManager`` from the APK, where it is stored
       uncompressed, and read as one mapped buffer. The asset handle is leaked
       so the bytes stay valid for the whole process.

A missing or corrupt pack panics at startup with the path and the error.

.. kroki::
   :type: plantuml
   :caption: Startup from the asset pack to the main menu.
   :align: center

   @startuml
   skinparam backgroundColor transparent
   hide footbox
   participant "rts_client::run" as run
   participant "rts_assets::with_bundle" as bundle
   participant "Bevy App" as app
   participant "game.rs" as game
   run -> bundle : open this platform's pack
   bundle -> app : build_app(bundle).run()
   app -> app : BundledAssetPlugin\nserves AssetServer reads
   app -> game : Startup: load_match_data
   game -> app : load data/core.rules.ron\nload_folder maps/\nload data/client.graphics.ron
   app --> game : RulesAsset, LoadedFolder, MapAsset handles, Graphics
   game -> game : build and validate each MatchSetup\nskip invalid maps, sort by name\ngenerate preview images
   game -> app : install MapCatalog and Graphics\nif at least one valid map: Loading → Menu
   @enduml

Data loaders
------------

``DataPlugin`` registers four asset types through one generic loader:

.. list-table::
   :header-rows: 1
   :widths: 25 20 55

   * - Asset
     - Extension
     - Content
   * - ``RulesAsset(Rules, String)``
     - ``rules.ron``
     - Parsed and validated rules, plus the original text.
   * - ``MapAsset(MapData, String)``
     - ``map.ron``
     - Parsed map structure, plus the original text.
   * - ``Graphics``
     - ``graphics.ron``
     - Validated local presentation settings; also used as a resource.
   * - ``LocaleData``
     - ``lang.ron``
     - Validated translation table (``code``, ``name``, ``strings`` map).

Rules and map assets keep the original text because the match setup carries text, not parsed
values. The client builds its solo ``MatchSetup`` from these strings, exactly
as the server does from files, so solo play, online play, and replays all load
the simulation through ``MatchSetup::simulation``. See
:ref:`fixed-point-data` for why the text is preserved.

The loader reads the file, checks UTF-8, and calls ``Rules::from_ron`` or
``MapData::from_ron``, or ``Graphics::from_ron``. A failure becomes a Bevy load
error. Startup waits for rules, the maps folder, and graphics. A failed
rules, folder, or graphics load logs the path and error once and leaves the
client in ``Loading``. Individual maps that fail to load or simulate are
skipped. Bevy logs asset-load failures; simulation failures log the map name
and reason. If no playable map remains, startup logs
``no playable map in `maps``` and stays in ``Loading``.

Map catalog and previews
------------------------

``game.rs`` calls ``AssetServer::load_folder("maps")`` and collects
``MapAsset`` handles for ``*.map.ron`` files. It waits for pending map loads,
builds a ``MatchSetup`` for each valid map with the bundled rules and seed 0,
and validates each setup through ``simulation()``. ``MapCatalog`` stores
the maps sorted by name, with their setups and preview handles.
**Singleplayer → New game** lists this catalog automatically.

``preview.rs`` generates an image with four pixels per tile, terrain colors,
and player start markers in the local player palette. Library records reuse
a catalog preview when their map text matches. ``menu/previews.rs`` generates
other previews on first use and caches them by setup checksum. A broken
record setup leaves the image blank without hiding its details.

``Graphics`` is cloned into a resource before entering the menu and retained
across matches. It supplies player colors, selection and order feedback, and
terrain detail thresholds. See :doc:`../reference/graphics-format`. The
client reads these settings at startup; live reloading is not supported.

Textures and fonts
------------------

* Terrain textures are loaded when a match starts, with
  ``RenderAssetUsages::MAIN_WORLD`` so their pixels stay on the CPU until they
  are assembled into one texture array. See :doc:`rendering`.
* Unit sprites load through the unit rules' required ``sprite`` paths when
  their first unit appears. Images are shared by kind; see :doc:`rendering`.
* Squad skins, their team masks, and the rally flag load through
  ``units::load_pixel_art``: nearest filtering when enlarged, linear when
  reduced. Other images use the global nearest sampler.
* ``GameFont`` loads ``fonts/Exo2.ttf`` at startup. Bevy's built-in font is
  disabled. Menu widgets resolve the same font path through scene templates
  when they spawn.

Art style
---------

The battlefield uses stylized pixel art drawn on a small grid and enlarged
with nearest-neighbour scaling, so every art pixel is a crisp square block.

* **Terrain** tiles are 32×32 art pixels enlarged four times to 128×128. Each
  tile wraps on both axes, so neighbouring tiles of one type join without a
  seam. Each texture's average color stays within a few sRGB steps of its
  rules ``color``, so the switch to colors at distant zoom does not shift
  hue.
* **Deposit overlays** ``textures/terrain/wood.png`` and
  ``textures/terrain/gold.png`` are 128×128 with transparent backgrounds and
  soft ground shadows. They are drawn over whatever terrain lies beneath and
  are not tinted.
* **Units and buildings** are grayscale with a dark outline, transparent
  backgrounds, and no partial alpha outside building shadows. The player tint
  multiplies them, so light areas carry the team color and dark areas stay
  dark. Workers are squat tracked machines, soldiers are upright riflemen, and
  scouts are slim lone troopers in a peaked cap with binoculars raised, so all
  three read apart by silhouette at gameplay scale. Sprite sizes follow
  roughly 2.5 to 3 screen pixels per art pixel at camera scale 1. The rules
  ``soldier.png`` still follows this convention; it is the HUD portrait and
  the stand-in while skins load.

  .. list-table::
     :header-rows: 1
     :widths: 30 25 45

     * - Sprite
       - Art pixels
       - File
     * - ``worker.png``
       - 24×24, ×8
       - 192×192
     * - ``soldier.png``
       - 16×24, ×8
       - 128×192; the 2:3 shape fills a squad cell
     * - ``scout.png``
       - 16×24, ×8
       - 128×192; same palette and scale as the soldier
     * - ``headquarters.png``
       - 64×64, ×4
       - 256×256
     * - ``barracks.png``
       - 64×64, ×4
       - 256×256

* **Rifleman skins** are the exception: hand-drawn full-color pixel art,
  one art pixel per texel, with no partial alpha. Each is a horizontal strip
  of 30 frames of 64×64, an idle loop in which the rifleman raises a
  cigarette and smokes. The figure fills rows 3 to 63 and columns 18 to 48,
  with the feet on the bottom row. ``rifleman.png``, ``rifleman-card.png``
  (helmet badge), and ``rifleman-beard.png`` (grey beard) are versions of
  the same soldier. Each ``*-team.png`` mask has the same layout and is
  opaque only on the jacket and helmet, in gray levels scaled so the
  jacket's main tone is 0.8. A mask was generated from its art by selecting
  the jacket and helmet palette colors (68, 82, 69), (75, 91, 64), and
  (39, 46, 34). Regenerate it the same way when the art changes. See
  :doc:`rendering` for drawing and sampling.
* **Rally flag** ``rally-flag.png`` is a strip of 15 grayscale 64×64 frames
  of a waving flag on a pole, with the pole's foot centered on column 23 of
  the bottom row. It is tinted by the player color.

Localization and server-synced assets
-------------------------------------

``LocalePlugin`` (``crates/client/src/locale.rs``) loads bundled translations
from ``assets/locales/*.lang.ron`` and any user-placed files from
``<data_dir>/locales/*.lang.ron``. ``Localization`` resolves keys through
three layers (server overlay → external disk file → bundled asset), falling
back to English (``en``) and finally the raw key. Switching language in
**Settings** persists in ``settings.ron`` and rebuilds the menu immediately.

Session status lines, load and save failures, crash-report exports, and
hosting errors are ``Notice`` values: a ``status.*``, ``dialog.*``, or
``host.*`` key with named arguments. ``Localization::notice`` translates them
when they are shown, so a status line follows a language change. Details
from the operating system, the network stack, or a server's own error text
are arguments and stay as written; text without a key, such as a server's
rejection, falls through as the raw key.

When connecting to an ``rts-server`` launched with ``--assets DIR``, the client
downloads any uncached ``textures/**/*.png`` and ``locales/*.lang.ron`` files
over ``STREAM_ASSETS``, verifies each file's SHA-256 digest, caches it under
``<data_dir>/asset_cache/<sha256>``, and installs textures into
``ServerAssets`` and translations into ``Localization``. Renderers check
``ServerAssets`` before falling back to ``AssetServer``. Disconnecting or
starting a solo or replay match clears both server overlays cleanly.

Adding an asset
---------------

1. Put the file under ``assets/`` (or pass ``--assets DIR`` to ``rts-server``
   for server-distributed textures and translations).
2. Load textures through ``server_assets::load_image`` with a path relative to
   ``assets/``.
3. Use only formats enabled in the workspace Bevy features (PNG for images,
   ``*.lang.ron`` for translations).

See :doc:`../guides/modding` for distributing custom textures and translations
from a server.

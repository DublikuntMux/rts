Rules file format
=================

A rules file (``*.rules.ron``) defines terrain and unit types shared by every
match. The bundled file is ``assets/data/core.rules.ron``. It is parsed by
``rts_base::Rules::from_ron`` (``crates/base/src/rules.rs``) and written in
`RON <https://github.com/ron-rs/ron>`_.

Example
-------

.. code-block:: rust

   // Core game data. Distances are in tiles; speeds are in tiles per second.
   (
       tile_capacity: 4,
       terrain: [
           (id: "grass", symbol: '.', speed_modifier: 1.0, color: "#4a7a3e",
            texture: Some("textures/terrain/grass.png")),
           (id: "water", symbol: '~', speed_modifier: 0.0, color: "#2e5d8c",
            texture: Some("textures/terrain/water.png")),
       ],
       units: [
           (id: "worker", sprite: "textures/units/worker.png",
            size: 1, max_health: 40, radius: 0.3, speed: 3.0),
           (id: "soldier", sprite: "textures/units/soldier.png",
            size: 2, squad: 6, max_health: 30, radius: 0.45, speed: 2.5,
            weapon: Some((range: 3.0, damage: 4, cooldown: 1.0))),
       ],
   )

Top level
---------

.. list-table::
   :header-rows: 1
   :widths: 22 18 60

   * - Field
     - Type
     - Meaning
   * - ``tile_capacity``
     - integer
     - Required. Total unit ``size`` one tile can hold, shared by all
       players. 1 to 65535.
   * - ``terrain``
     - list
     - Required. At least 1 and at most 256 terrain types. A type's position
       in the list is its ``TerrainId``.
   * - ``units``
     - list
     - Required. At most 65536 unit types. A type's position is its
       ``UnitKind``.
   * - ``ranks``
     - list
     - Veterancy ranks above the starting rank. Defaults to none. See
       :ref:`ranks`.
   * - ``economy``
     - optional structure
     - Starting resources, prices, capacity, and timings for skirmish maps.

Unknown fields are errors in every structure, so a typo never silently falls
back to a default.

Terrain types
-------------

.. list-table::
   :header-rows: 1
   :widths: 22 18 60

   * - Field
     - Type
     - Meaning
   * - ``id``
     - string
     - Unique name.
   * - ``symbol``
     - character
     - Unique character that stands for this terrain in map ``tiles``.
   * - ``speed_modifier``
     - decimal
     - Required movement multiplier. ``0.0`` blocks movement, ``1.0`` is
       normal speed, ``0.5`` is half, ``2.0`` is double.
   * - ``color``
     - string
     - ``#rrggbb`` color for distant zoom and the future minimap, and for
       terrain without a texture. Client only.
   * - ``texture``
     - optional string
     - ``Some("path")`` to a square image in the asset pack, or ``None``
       (the default). Client only.

``speed_modifier`` must be finite and nonnegative. It is rounded to Q10 fixed
point (1024 represents 1.0), so the smallest positive value is
``0.0009765625`` and the largest is ``2097151.9990234375``. A positive value
that rounds to zero is rejected rather than silently blocking movement. See
:ref:`fixed-point-data`.

All textures must have the same square size. The bundled textures are
128×128 PNG images in ``assets/textures/terrain/``. The simulation never reads
``color`` or ``texture``; they do not affect state hashes.

Unit types
----------

.. list-table::
   :header-rows: 1
   :widths: 22 18 60

   * - Field
     - Type
     - Meaning
   * - ``id``
     - string
     - Unique name, used by map ``units`` entries.
   * - ``sprite``
     - string
     - Required image path in the asset pack. Empty and whitespace-only
       paths are rejected. Client only.
   * - ``size``
     - integer
     - Tile capacity the unit consumes. 1 to ``tile_capacity``.
   * - ``squad``
     - integer
     - Soldiers in one unit, 1 to 255. Defaults to 1. The client draws each
       soldier with ``sprite`` in ranks inside the unit's bounds; see
       :ref:`squads`.
   * - ``max_health``
     - integer
     - Positive starting health of each soldier.
   * - ``radius``
     - decimal tiles
     - Positive nominal drawing radius. Crowded visual groups scale to fit
       inside their tile. See :doc:`../architecture/rendering`.
   * - ``visual_bounds``
     - optional bounds
     - ``Some((offset: (x, y), size: (width, height)))`` in tiles. Used for
       visual packing, hit tests, box selection, and selection outlines.
       Omitted or ``None`` uses a centered square of diameter ``2 × radius``
       for packing and preserves circular selection.
   * - ``speed``
     - decimal tiles/second
     - Speed on terrain with modifier 1.0. Positive for mobile units.
   * - ``building``
     - boolean, optional
     - Stationary unit with one health pool and no weapon. Defaults to false.
   * - ``footprint``
     - integer, optional
     - Tiles per side of the square a building covers, 1 to 4. Defaults to 1;
       other units must leave it at 1. Every covered tile uses ``size`` of its
       capacity, units train and workers deliver or build from any tile that
       shares an edge with the square, and weapons measure range to the
       nearest covered tile. Give a wide building a matching ``radius`` or
       ``visual_bounds`` so its sprite spans the square.
   * - ``weapon``
     - optional weapon
     - ``Some((range, damage, cooldown))``, or ``None`` (the default) for a
       unit that never attacks. See :ref:`weapons`.
   * - ``sight``
     - integer tiles, optional
     - Vision radius in whole tiles around the unit's tile, 1 to 32.
       Defaults to 4, so rules written before the field existed keep their
       meaning. Fog of war reads it; it never changes movement, combat, or
       state hashes.

``radius`` and ``speed`` are converted to world units (1024 per tile) when the
file loads: ``speed: 2.5`` becomes 2560 world units per second. Values that
round to zero or exceed the 32-bit range are rejected.

The client draws ``sprite`` inside the size and offset given by
``visual_bounds``. When bounds are absent or ``None``, the bounds are a
centered square with width and height ``2 × radius``. Images may have any
width and height: they keep their aspect ratio, so the longer side fills the
bounds and the image is centered on them. Crowded visual groups scale the
sprite and its bounds together to fit within the tile. The simulation
never reads ``sprite``; changing only its path does not affect movement or
state hashes.

.. _squads:

Squads
------

A unit with ``squad`` greater than 1 is a squad: it moves, occupies tile
capacity, and takes orders as one unit, but each soldier has its own health.
Soldiers stand in a near-square grid filled row by row from the top-left:
``columns`` is the smallest number whose square holds the squad and ``rows`` is
``ceil(squad / columns)``, so six soldiers form two ranks of three. The
simulation and the client share this grid (``rts_base::SquadGrid``). Fallen
soldiers leave their slot empty instead of shuffling the survivors, and the
unit dies when its last soldier falls.

Artists draw one soldier; the client repeats the sprite in every living slot,
each fitted to its cell of the unit's bounds. Distant zoom draws the whole
squad as one solid rectangle.

.. _weapons:

Weapons
-------

.. list-table::
   :header-rows: 1
   :widths: 22 18 60

   * - Field
     - Type
     - Meaning
   * - ``range``
     - decimal tiles
     - Positive greatest distance between unit centers.
   * - ``damage``
     - integer
     - Positive health one shot removes from one soldier.
   * - ``cooldown``
     - decimal seconds
     - Time between volleys, rounded to whole ticks (20 per second). Must be
       at least one tick.

Every living soldier fires one shot per volley, so a squad that loses
soldiers also loses firepower. Each shot hits the living soldier of the target
standing nearest the shooter. See :ref:`combat`.

.. _ranks:

Ranks
-----

Units earn veterancy by defeating enemy soldiers. Every soldier a unit's
shots bring to zero health counts as one kill. Each entry in ``ranks``:

.. list-table::
   :header-rows: 1
   :widths: 22 18 60

   * - Field
     - Type
     - Meaning
   * - ``name``
     - string
     - Display name. Client only.
   * - ``kills``
     - integer
     - Kills needed. Positive and strictly greater than the previous rank's.
   * - ``damage_bonus``
     - integer
     - Extra damage per shot in percent, 0 to 10000. ``25`` turns 4 damage
       into 5; the result rounds down.

A unit's rank is the number of entries whose ``kills`` it has reached.
Reaching a new rank restores every soldier of the squad to ``max_health``,
including fallen ones, once per rank. One volley that crosses several ranks
still restores the squad once.

Custom sprite bounds
--------------------

For a sprite whose visible body is wider than it is tall and centered above
its root, add this field to its unit entry:

.. code-block:: text

   visual_bounds: Some((
       offset: (0.0, -0.125),
       size: (0.75, 0.5),
   )),

``offset`` is the center of the bounding box relative to the unit's visual
root. Positive x is right and positive y is down, matching map coordinates.
``size`` is the full width and height, not half-extents. Both pairs use tiles
and are converted to integer world units at load time. An offset may be signed;
each size component must round to a positive world-unit value. Both fields
are required when bounds are supplied, and unknown nested fields are errors.

Bounds describe the sprite footprint and the largest displayed dimensions;
they do not crop artwork. Images are scaled to fit inside them without
stretching.
The client scales the footprint and its offset with the sprite, placing the
bounds center in its assigned tile slot. Rectangular groups choose the grid
orientation that best fits the group area. See :doc:`../architecture/rendering`.
These fields affect presentation only: paths, tile capacity, unit positions,
and simulation hashes are unchanged. They travel with the rules text through
server setup and replays.

Validation
----------

``Rules::from_ron`` rejects:

* A missing field, an unknown field, or a value of the wrong type.
* ``tile_capacity`` of 0, or a capacity or size outside 0..65535.
* No terrain, more than 256 terrain types, or more than 65536 unit types.
* Duplicate terrain IDs, terrain symbols, or unit IDs.
* A unit with ``size`` of 0 or larger than ``tile_capacity``.
* A unit with zero ``squad`` or nonpositive ``max_health``, ``radius``, or
  ``speed``.
* A weapon with nonpositive ``range`` or ``damage``, or a ``cooldown`` that
  rounds to less than one tick.
* A ``sight`` of 0 or greater than 32.
* A rank whose ``kills`` is zero or not greater than the previous rank's, or
  whose ``damage_bonus`` exceeds 10000.
* A missing ``sprite`` path, or a path that is empty or contains only whitespace.
* Nonfinite or out-of-range ``visual_bounds`` components, or a size component
  that rounds to zero or is negative.
* An invalid ``speed_modifier`` as described above.

The legacy ``walkable`` field is no longer accepted; use ``speed_modifier``.

A malformed ``color`` is not a load error. The client logs a warning and draws
that terrain magenta.

Bundled content
---------------

.. list-table::
   :header-rows: 1
   :widths: 15 10 15 60

   * - Terrain
     - Symbol
     - Modifier
     - Color
   * - ``grass``
     - ``.``
     - 1.0
     - ``#4a7a3e``
   * - ``dirt``
     - ``,``
     - 1.1
     - ``#8a7350``
   * - ``sand``
     - ``:``
     - 0.9
     - ``#c9b27a``
   * - ``water``
     - ``~``
     - 0.0
     - ``#2e5d8c``
   * - ``rock``
     - ``#``
     - 0.0
     - ``#5a5852``

.. list-table::
   :header-rows: 1
   :widths: 18 10 10 22 12 28

   * - Unit
     - Size
     - Squad
     - Health per soldier
     - Radius
     - Speed
   * - ``worker``
     - 1
     - 1
     - 40
     - 0.3
     - 3.0 tiles/s
   * - ``soldier``
     - 2
     - 6
     - 30
     - 0.45
     - 2.5 tiles/s
   * - ``scout``
     - 1
     - 1
     - 35
     - 0.3
     - 4.5 tiles/s

With ``tile_capacity: 4``, a tile holds four workers, two soldiers, or two
workers and one soldier. Workers are unarmed. Each soldier carries a weapon
with a range of 3 tiles that deals 4 damage once per second, so a full squad
deals 24 damage per volley. A scout is a lone, fast recon trooper with
``sight: 8``, twice the default, and a light carbine with a range of 2.5 tiles
that deals 2 damage once per second. Every other bundled unit uses the default
sight of 4.

.. list-table::
   :header-rows: 1
   :widths: 25 25 50

   * - Rank
     - Kills
     - Damage bonus
   * - Veteran
     - 6
     - 25%
   * - Elite
     - 18
     - 50%
   * - Hero
     - 36
     - 100%

The bundled sprites are ``textures/units/worker.png``,
``textures/units/soldier.png``, and ``textures/units/scout.png``, relative to
the asset pack root.


Skirmish economy
----------------

A skirmish requires ``worker``, armed ``soldier``, ``headquarters``,
and ``barracks`` unit kinds. Both buildings set ``building: true``, use
the full tile capacity of every tile in their ``footprint``, and have one
health pool and no weapon. The bundled headquarters covers 3×3 tiles and the
barracks 2×2. They remain
stationary and can have zero speed.

In ``economy: Some((...))``, specify ``initial``, ``worker_cost``,
``barracks_cost``, and ``rifle_cost`` as ``(wood: u32, gold: u32)``
pairs. Each cost must be positive for both resources. Specify
``worker_ticks``, ``barracks_ticks``, ``rifle_ticks``, and
``harvest_ticks`` in whole simulation ticks (20 per second).
``carry_capacity`` is the stock one worker can carry per trip. Timings
and carry capacity must be positive.

The optional ``scout: Some((cost: (wood, gold), ticks))`` entry lets owned
barracks train the ``scout`` unit kind, which must then exist, be mobile, and
carry a weapon. Its cost needs both resources and its duration must be positive.
When the entry is absent, as in rules written before scouts, ``TrainScout``
orders are ignored and simulation hashes match earlier builds. The bundled rules
price a scout at 35 wood and 25 gold and train it in 70 ticks (3.5 seconds).

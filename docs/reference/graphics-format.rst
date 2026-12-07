Graphics format
===============

``assets/data/client.graphics.ron`` configures local presentation. It is
loaded and validated by ``rts_assets::Graphics`` before the main menu opens,
then kept across solo, online, and replay sessions. It does not travel in
match setup or replays and does not affect simulation hashes.

Edit the file and run ``cargo run`` to rebuild the asset pack. Settings are
read at startup; changing the source while the game runs requires a rebuild
and restart.

The ``squad_skins`` map is optional. Unknown fields are rejected. Colors are sRGB
``(red, green, blue)`` tuples with finite components from 0 to 1.

.. code-block:: rust

   (
       player_colors: [
           (0.20, 0.45, 0.90),
           (0.85, 0.20, 0.20),
       ],
       selection: (
           color: (0.95, 0.83, 0.45),
           padding: 4.0,
           accepted_order_color: (0.60, 0.90, 0.65),
           blocked_order_color: (1.0, 0.35, 0.25),
           attack_order_color: (1.0, 0.55, 0.20),
           marker_radius: 12.0,
           marker_cross_size: 5.0,
           marker_duration: 0.6,
       ),
       health_bar: (
           full_color: (0.45, 0.85, 0.40),
           empty_color: (0.90, 0.25, 0.20),
           background_color: (0.10, 0.10, 0.10),
           gap: 3.0,
       ),
       terrain_detail: (
           colors_below: 12.0,
           textures_at: 16.0,
       ),
       squad_skins: {
           "textures/units/soldier.png": [
               (
                   image: "textures/units/rifleman.png",
                   team_mask: Some("textures/units/rifleman-team.png"),
                   idle: Some((frames: 30, ticks_per_frame: 3)),
                   height: Some(1.049),
               ),
           ],
       },
   )

``player_colors`` must contain at least one color. Player slots index the
palette from zero and wrap when the palette is shorter than the player list.
The bundled palette has eight entries.

``selection.padding`` is the nonnegative distance in screen pixels between
the displayed unit footprint and its outline. ``selection.color`` also
colors the drag box. ``marker_radius`` and ``marker_cross_size`` are positive
screen pixel sizes for move feedback; ``marker_duration`` is a positive
number of seconds. All sizes and durations must be finite. Marker colors
distinguish accepted move targets, blocked terrain, and attack orders.

``health_bar`` draws a line above every damaged unit and every selected unit,
``gap`` screen pixels (finite and nonnegative) above its footprint. The
background spans the footprint; the filled part shows the remaining fraction
of the squad's total health and blends from ``empty_color`` to
``full_color`` as health rises.

``terrain_detail`` sets the shared terrain texture/color and unit sprite/rectangle
switch in screen pixels per tile.
Both thresholds must be finite and positive, and ``textures_at`` must exceed
``colors_below``. Textures remain visible at exactly ``colors_below``;
colors switch to textures at exactly ``textures_at``. See
:doc:`../architecture/rendering` for the hysteresis behavior.

Units and terrain use one shared zoom state. Unit size and crowded-group
scaling do not affect when units become rectangles. The bundled thresholds are
12 and 16 pixels per tile. Unit bounds, anchors, and hit tests stay the same.

``squad_skins`` maps a rules sprite path to a non-empty list of soldier
images. Each path is relative to the asset pack. Static skins omit
``idle``. An idle PNG lays out equal frames in one horizontal row without
gutters. Both ``frames`` and ``ticks_per_frame`` are positive integers.
Frame zero is the resting pose used while moving. A server-provided
replacement for the rules sprite takes priority over its local skin pool.

A skin without ``team_mask`` follows the grayscale convention: the player
color multiplies the whole image. With ``team_mask``, the image is
full-color art drawn untinted, and the mask is drawn over it in the player
color. The mask has the same size and frame layout as the image. It is
opaque only where the team color goes, with gray levels for shading.

``height`` is optional and must be finite and positive. It sets the frame
height as a multiple of the soldier's cell height, keeps the frame's aspect
ratio, and lets transparent margins overhang the cell. Without it, the frame
fits inside the cell. Either way, a soldier stands on the bottom edge of its
cell. The bundled riflemen use ``1.049``: their figure fills rows 3 to 63 of
each 64-pixel frame, so it is exactly as tall as the cell.

The rules sprite also appears, tinted, while a skin or its mask loads, when
a strip cannot be divided into equal frames, or when the mask's size differs
from the image's.

Invalid or missing graphics data logs an asset loading error and keeps the
client in its loading state. There is no hardcoded graphics fallback.
Terrain colors, textures, unit sprites, unit radius, and unit visual bounds continue to
come from :doc:`rules-format`. Interface styling and camera controls are
defined in client code.

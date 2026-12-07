//! Unit rendering from simulation state.

mod layout;
mod motion;

use bevy::{
    image::{ImageFilterMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor},
    platform::collections::HashMap,
    prelude::*,
    sprite::Anchor,
};
use rts_assets::{Graphics, SoldierIdle};
use rts_base::{SquadGrid, Unit, UnitDef, UnitId, UnitKind};

pub use self::layout::UnitBounds;
use self::{
    layout::{Placement, UnitLayout},
    motion::UnitMotion,
};

use crate::{
    game::{AppState, Match, ReplaySeeked},
    map::{UpdateZoomDetail, ZoomDetail, to_world},
    server_assets::{ServerAssets, load_image},
    session::SessionStatus,
};

const UNIT_Z: f32 = 1.0;
/// Soldiers draw just above their unit's transparent root.
const SOLDIER_Z: f32 = 0.01;
/// Team masks draw just above their soldier.
const TEAM_MASK_Z: f32 = 0.001;

#[derive(Component, Clone)]
pub struct UnitVisual(pub UnitId);

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SyncUnits;

pub struct UnitsPlugin;

impl Plugin for UnitsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<UnitVisuals>()
            .add_systems(
                Update,
                sync_units
                    .in_set(SyncUnits)
                    .after(UpdateZoomDetail)
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(OnExit(AppState::InGame), clear_units)
            .add_observer(reset_unit_motion_on_seek);
    }
}

/// Entities drawing simulation units, plus shared sprite images.
#[derive(Resource, Default)]
struct UnitVisuals {
    entities: HashMap<UnitId, Entity>,
    images: HashMap<UnitKind, Handle<Image>>,
    skins: HashMap<UnitKind, Vec<SoldierVisual>>,
    motion: HashMap<UnitId, UnitMotion>,
    layout: UnitLayout,
    /// Child sprites of multi-soldier units, by squad slot.
    soldiers: HashMap<UnitId, Vec<SoldierSprites>>,
}

/// A soldier's sprite and the optional team-color overlay drawn as its child.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SoldierSprites {
    body: Entity,
    team_mask: Option<Entity>,
}

/// Marks the player-tinted overlay of a full-color soldier skin.
#[derive(Component)]
struct TeamMask;

/// Pixel art keeps hard texel edges when enlarged. Reduced, it averages neighbouring
/// texels instead of dropping some of them, which would make one-pixel outlines flicker.
pub fn load_pixel_art(assets: &AssetServer, path: String) -> Handle<Image> {
    assets
        .load_builder()
        .with_settings(|settings: &mut ImageLoaderSettings| {
            settings.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                mag_filter: ImageFilterMode::Nearest,
                min_filter: ImageFilterMode::Linear,
                ..ImageSamplerDescriptor::nearest()
            });
        })
        .load(path)
}

/// One soldier's place in the ranks, relative to its unit's visual root.
fn soldier_cell(bounds: UnitBounds, grid: SquadGrid, index: u8) -> (Vec2, UnitBounds) {
    let cells = Vec2::new(f32::from(grid.columns), f32::from(grid.rows));
    let size = bounds.size / cells;
    let (column, row) = grid.cell(index);
    // Row zero is the top rank, as in the simulation, whose y axis points down.
    let center = Vec2::new(
        (f32::from(column) + 0.5).mul_add(size.x, -bounds.size.x / 2.0),
        (f32::from(row) + 0.5).mul_add(-size.y, bounds.size.y / 2.0),
    ) + bounds.offset;
    (
        center,
        UnitBounds {
            offset: Vec2::ZERO,
            size,
        },
    )
}

/// Where a soldier of a unit whose root is drawn at `root` stands in world space. A unit
/// without a squad has one slot at its footprint's center.
pub fn soldier_point(root: &Transform, definition: &UnitDef, slot: u8) -> Vec2 {
    let bounds = UnitBounds::from_definition(definition);
    let (center, _) = soldier_cell(bounds, definition.ranks(), slot);
    root.translation.truncate() + center * root.scale.truncate()
}

/// The sprite and distant rectangle share exactly the same size and anchor.
fn unit_scene(id: UnitId, sprite: Sprite, anchor: Anchor, placement: Placement) -> impl Scene {
    let visual = UnitVisual(id);
    let transform = placement_transform(placement);
    bsn! {
        DespawnOnExit<AppState>(AppState::InGame)
        visual
        Sprite {
            image: {sprite.image},
            color: {sprite.color},
            custom_size: {sprite.custom_size},
        }
        anchor
        transform
    }
}

/// Spawns, moves, and despawns unit entities to match the simulation.
#[expect(
    clippy::too_many_lines,
    reason = "one pass keeps every unit visual in step with the simulation"
)]
fn sync_units(
    mut commands: Commands,
    game: Res<Match>,
    status: Res<SessionStatus>,
    graphics: Res<Graphics>,
    time: Res<Time>,
    fixed: Res<Time<Fixed>>,
    mut visuals: ResMut<UnitVisuals>,
    assets: Res<AssetServer>,
    server_assets: Option<Res<ServerAssets>>,
    textures: Res<Assets<Image>>,
    detail: Res<ZoomDetail>,
    mut sprites: RootQuery,
    mut soldier_sprites: (SoldierQuery, TeamMaskQuery),
) {
    let UnitVisuals {
        entities,
        images,
        skins,
        motion,
        layout,
        soldiers,
    } = &mut *visuals;
    let tick = game.view.tick();
    let now = time.elapsed_secs_f64();
    let tick_seconds = fixed.timestep().as_secs_f64();
    layout.update(game.view.units().map(|(id, unit)| {
        let definition = game.view.rules().unit(unit.kind);
        let traveling = motion.get(&id).is_some_and(|motion| {
            motion.is_traveling(to_world(unit.pos), tick, now, tick_seconds, status.stopped)
        });
        (
            id,
            unit.pos,
            UnitBounds::from_definition(definition),
            traveling,
            definition.footprint,
        )
    }));
    for (id, unit) in game.view.units() {
        let definition = game.view.rules().unit(unit.kind);
        let bounds = UnitBounds::from_definition(definition);
        let position = to_world(unit.pos);
        let target = layout.placement(id);
        let motion = motion
            .entry(id)
            .or_insert_with(|| UnitMotion::new(position, target, tick, fixed.elapsed_secs_f64()));
        motion.observe(position, tick, fixed.elapsed_secs_f64());
        let placement = motion.draw(target, now, tick_seconds, time.delta_secs());
        let image = images
            .entry(unit.kind)
            .or_insert_with(|| load_image(server_assets.as_deref(), &assets, &definition.sprite));
        let image_size = textures.get(&*image).map(Image::size_f32);
        let squad = (definition.squad > 1).then(|| Squad {
            id,
            unit,
            bounds,
            grid: definition.ranks(),
            textures: &textures,
            base_image: image,
            detail: detail.0,
            tick,
            traveling: motion.is_traveling(position, tick, now, tick_seconds, status.stopped),
            player: graphics.player_color(unit.owner.0),
        });
        let player = graphics.player_color(unit.owner.0);
        let RootStyle {
            size,
            anchor,
            image: desired_image,
            color: desired_color,
        } = RootStyle::new(bounds, image_size, squad.is_some(), detail.0, image, player);
        if let Some(&entity) = entities.get(&id) {
            if let Ok((mut transform, mut sprite, mut current_anchor)) = sprites.get_mut(entity) {
                *transform = placement_transform(placement);
                update_sprite(&mut sprite, &desired_image, None, size, desired_color);
                current_anchor.set_if_neq(anchor);
            }
            if let (Some(squad), Some(children)) = (&squad, soldiers.get(&id)) {
                squad.update(children, &mut soldier_sprites);
            }
            continue;
        }
        let sprite = Sprite {
            image: desired_image,
            color: desired_color,
            custom_size: Some(size),
            ..default()
        };
        let entity = commands
            .spawn_scene(unit_scene(id, sprite, anchor, placement))
            .id();
        if let Some(squad) = &squad {
            let variants = skins.entry(unit.kind).or_insert_with(|| {
                load_squad_skins(
                    &assets,
                    &graphics,
                    server_assets.as_deref(),
                    &definition.sprite,
                )
            });
            soldiers.insert(id, squad.spawn(&mut commands, entity, variants));
        }
        entities.insert(id, entity);
    }
    entities.retain(|&id, &mut entity| {
        let alive = game.view.unit(id).is_some();
        if !alive {
            commands.entity(entity).despawn();
        }
        alive
    });
    motion.retain(|id, _| entities.contains_key(id));
    soldiers.retain(|id, _| entities.contains_key(id));
}

fn load_squad_skins(
    assets: &AssetServer,
    graphics: &Graphics,
    server_assets: Option<&ServerAssets>,
    sprite: &str,
) -> Vec<SoldierVisual> {
    if server_assets.is_some_and(|assets| assets.image(sprite).is_some()) {
        return Vec::new();
    }
    graphics
        .squad_skins(sprite)
        .iter()
        .map(|skin| SoldierVisual {
            image: load_pixel_art(assets, skin.image.clone()),
            team_mask: skin
                .team_mask
                .clone()
                .map(|mask| load_pixel_art(assets, mask)),
            idle: skin.idle,
            height: skin.height,
        })
        .collect()
}

/// Marks a soldier sprite inside a multi-soldier unit.
#[derive(Component, Clone)]
struct SoldierVisual {
    image: Handle<Image>,
    team_mask: Option<Handle<Image>>,
    idle: Option<SoldierIdle>,
    height: Option<f32>,
}

impl SoldierVisual {
    const fn plain(image: Handle<Image>) -> Self {
        Self {
            image,
            team_mask: None,
            idle: None,
            height: None,
        }
    }
}

type RootQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut Transform,
        &'static mut Sprite,
        &'static mut Anchor,
    ),
    (Without<SoldierVisual>, Without<TeamMask>),
>;
type SoldierQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static SoldierVisual,
        &'static mut Sprite,
        &'static mut Visibility,
    ),
>;
type TeamMaskQuery<'w, 's> = Query<
    'w,
    's,
    (&'static mut Sprite, &'static mut Visibility),
    (With<TeamMask>, Without<SoldierVisual>),
>;

/// How one soldier is drawn this frame.
struct SoldierStyle<'s> {
    image: &'s Handle<Image>,
    rect: Option<Rect>,
    size: Vec2,
    color: Color,
    /// The overlay to show in the player color, if the skin has one and it is ready.
    team_mask: Option<&'s Handle<Image>>,
}

/// Size, anchor, image, and tint of a unit's root sprite.
struct RootStyle {
    size: Vec2,
    anchor: Anchor,
    image: Handle<Image>,
    color: Color,
}

impl RootStyle {
    /// Both detail modes draw the image's shape once it has loaded. A squad's root is the
    /// whole formation: a solid rectangle when distant, transparent behind its soldiers.
    fn new(
        bounds: UnitBounds,
        image_size: Option<Vec2>,
        squad: bool,
        detail: bool,
        image: &Handle<Image>,
        player: Color,
    ) -> Self {
        let size = if squad {
            bounds.size
        } else {
            bounds.sprite_size(image_size)
        };
        Self {
            size,
            anchor: Anchor(-bounds.offset / size),
            image: if detail && !squad {
                image.clone()
            } else {
                Handle::default()
            },
            color: if detail && squad { Color::NONE } else { player },
        }
    }
}

/// What a squad's soldier sprites are drawn from this frame.
struct Squad<'a> {
    id: UnitId,
    unit: &'a Unit,
    bounds: UnitBounds,
    grid: SquadGrid,
    textures: &'a Assets<Image>,
    base_image: &'a Handle<Image>,
    detail: bool,
    tick: u32,
    traveling: bool,
    player: Color,
}

impl Squad<'_> {
    fn spawn(
        &self,
        commands: &mut Commands,
        root: Entity,
        skins: &[SoldierVisual],
    ) -> Vec<SoldierSprites> {
        (0..self.unit.soldiers.len())
            .map(|index| {
                let soldier_slot = slot(index);
                let visual = if skins.is_empty() {
                    SoldierVisual::plain(self.base_image.clone())
                } else {
                    let squad_offset =
                        usize::try_from(self.id.0).expect("unit IDs fit usize") % skins.len();
                    let (_, rank) = self.grid.cell(soldier_slot);
                    let variant = (squad_offset + index + usize::from(rank)) % skins.len();
                    skins[variant].clone()
                };
                let (foot, cell) = soldier_foot(self.bounds, self.grid, soldier_slot);
                let style = self.sprite_style(&visual, cell, soldier_slot);
                let sprite = Sprite {
                    image: style.image.clone(),
                    color: style.color,
                    custom_size: Some(style.size),
                    rect: style.rect,
                    ..default()
                };
                let mask = visual.team_mask.as_ref().map(|mask| {
                    (
                        TeamMask,
                        Sprite {
                            image: mask.clone(),
                            color: self.player,
                            custom_size: Some(style.size),
                            rect: style.rect,
                            ..default()
                        },
                        Anchor::BOTTOM_CENTER,
                        Transform::from_xyz(0.0, 0.0, TEAM_MASK_Z),
                        team_mask_visibility(&style),
                    )
                });
                let body = commands
                    .spawn((
                        sprite,
                        Anchor::BOTTOM_CENTER,
                        Transform::from_translation(foot.extend(SOLDIER_Z)),
                        soldier_visibility(self.unit, index, self.detail),
                        ChildOf(root),
                    ))
                    .id();
                let team_mask = mask.map(|mask| commands.spawn((mask, ChildOf(body))).id());
                commands.entity(body).insert(visual);
                SoldierSprites { body, team_mask }
            })
            .collect()
    }

    fn update(
        &self,
        soldiers: &[SoldierSprites],
        (sprites, masks): &mut (SoldierQuery, TeamMaskQuery),
    ) {
        for (index, soldier) in soldiers.iter().enumerate() {
            let Ok((visual, mut sprite, mut visibility)) = sprites.get_mut(soldier.body) else {
                continue;
            };
            let visible = soldier_visibility(self.unit, index, self.detail);
            visibility.set_if_neq(visible);
            if visible == Visibility::Hidden {
                continue;
            }
            let soldier_slot = slot(index);
            let (_, cell) = soldier_foot(self.bounds, self.grid, soldier_slot);
            let style = self.sprite_style(visual, cell, soldier_slot);
            update_sprite(
                &mut sprite,
                style.image,
                style.rect,
                style.size,
                style.color,
            );
            if let Some(Ok((mut mask, mut mask_visibility))) =
                soldier.team_mask.map(|entity| masks.get_mut(entity))
            {
                mask_visibility.set_if_neq(team_mask_visibility(&style));
                if let Some(image) = style.team_mask {
                    update_sprite(&mut mask, image, style.rect, style.size, self.player);
                }
            }
        }
    }

    /// A skin draws once its strip divides into frames and its team mask, if any, has
    /// loaded with the same size. Until then the tinted rules sprite stands in.
    fn sprite_style<'s>(
        &'s self,
        visual: &'s SoldierVisual,
        cell: UnitBounds,
        slot: u8,
    ) -> SoldierStyle<'s> {
        let size =
            self.textures
                .get(&visual.image)
                .map(Image::size)
                .filter(|size| {
                    size.min_element() > 0
                        && visual
                            .idle
                            .is_none_or(|idle| size.x.is_multiple_of(u32::from(idle.frames.get())))
                        && visual.team_mask.as_ref().is_none_or(|mask| {
                            self.textures.get(mask).map(Image::size) == Some(*size)
                        })
                });
        let Some(size) = size else {
            let base_size = self.textures.get(self.base_image).map(Image::size_f32);
            return SoldierStyle {
                image: self.base_image,
                rect: None,
                size: cell.sprite_size(base_size),
                color: self.player,
                team_mask: None,
            };
        };
        let rect = visual.idle.map(|idle| {
            let frames = u32::from(idle.frames.get());
            let width = size.x / frames;
            // The viewed tick keeps poses stable across seeks and playback pauses.
            let frame = if self.traveling {
                0
            } else {
                let elapsed_frames = self.tick / u32::from(idle.ticks_per_frame.get());
                let (_, rank) = self.grid.cell(slot);
                // Golden-ratio steps (89/144) spread neighbouring soldiers across the loop.
                let spread = u32::from(slot) * frames * 89 / 144;
                let phase = self.id.0 % frames + spread + u32::from(rank);
                (elapsed_frames % frames + phase) % frames
            };
            URect::new(frame * width, 0, (frame + 1) * width, size.y).as_rect()
        });
        let frame = rect.map_or_else(|| size.as_vec2(), |rect| rect.size());
        SoldierStyle {
            image: &visual.image,
            rect,
            size: visual.height.map_or_else(
                || cell.sprite_size(Some(frame)),
                |height| frame * (height * cell.size.y / frame.y),
            ),
            color: if visual.team_mask.is_some() {
                Color::WHITE
            } else {
                self.player
            },
            team_mask: visual.team_mask.as_ref(),
        }
    }
}

fn update_sprite(
    sprite: &mut Sprite,
    image: &Handle<Image>,
    rect: Option<Rect>,
    size: Vec2,
    color: Color,
) {
    if &sprite.image != image {
        sprite.image = image.clone();
    }
    if sprite.custom_size != Some(size) {
        sprite.custom_size = Some(size);
    }
    if sprite.rect != rect {
        sprite.rect = rect;
    }
    if sprite.color != color {
        sprite.color = color;
    }
}

/// Where a soldier stands: the bottom center of its cell, which every sprite is anchored to.
fn soldier_foot(bounds: UnitBounds, grid: SquadGrid, slot: u8) -> (Vec2, UnitBounds) {
    let (center, cell) = soldier_cell(bounds, grid, slot);
    (center - Vec2::new(0.0, cell.size.y / 2.0), cell)
}

const fn team_mask_visibility(style: &SoldierStyle) -> Visibility {
    if style.team_mask.is_some() {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    }
}

fn slot(index: usize) -> u8 {
    u8::try_from(index).expect("squads have at most 255 soldiers")
}

/// Fallen soldiers disappear; distant units show only their solid formation rectangle.
fn soldier_visibility(unit: &Unit, index: usize, detail: bool) -> Visibility {
    if detail && unit.soldiers[index] > 0 {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    }
}

fn clear_units(mut visuals: ResMut<UnitVisuals>) {
    *visuals = UnitVisuals::default();
}

fn reset_unit_motion_on_seek(_: On<ReplaySeeked>, mut visuals: ResMut<UnitVisuals>) {
    visuals.motion.clear();
}

const fn placement_transform(placement: Placement) -> Transform {
    Transform::from_translation(placement.position.extend(UNIT_Z)).with_scale(Vec3::new(
        placement.scale,
        placement.scale,
        1.0,
    ))
}

#[cfg(test)]
mod tests {
    use bevy::{scene::ScenePlugin, state::app::StatesPlugin, time::TimeUpdateStrategy};
    use rts_base::{Command, IVec2 as SimPos, MapData, PlayerId, Rules, Sim, TILE};

    use crate::{
        camera::RtsCamera,
        map::{to_world_distance, update_zoom_detail},
        units::layout::group_area,
    };

    use super::*;

    fn scene_app(sim: Sim) -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            StatesPlugin,
            ScenePlugin,
        ))
        .init_resource::<ZoomDetail>()
        .init_resource::<SessionStatus>()
        .add_systems(Update, update_zoom_detail.in_set(UpdateZoomDetail))
        .init_asset::<Image>()
        .insert_state(AppState::InGame)
        .insert_resource(Match::new(sim, PlayerId(0), true))
        .insert_resource(
            Graphics::from_ron(include_str!("../../../../assets/data/client.graphics.ron"))
                .unwrap(),
        )
        .insert_resource(TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_secs_f32(1.0 / 60.0),
        ))
        .add_plugins(UnitsPlugin);
        app
    }

    fn decode_bundled(path: &str) -> Image {
        use bevy::{
            asset::RenderAssetUsages,
            image::{CompressedImageFormats, ImageType},
        };
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets")
            .join(path);
        Image::from_buffer(
            &std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display())),
            ImageType::Extension("png"),
            CompressedImageFormats::NONE,
            true,
            ImageSampler::linear(),
            RenderAssetUsages::MAIN_WORLD,
        )
        .unwrap()
    }

    /// Alpha values of one frame of a horizontal strip, row by row.
    fn frame_alpha(image: &Image, frames: u32, frame: u32) -> Vec<Vec<u8>> {
        let width = usize::try_from(image.width()).unwrap();
        let frame_width = width / usize::try_from(frames).unwrap();
        let start = usize::try_from(frame).unwrap() * frame_width;
        let data = image.data.as_ref().unwrap();
        data.as_chunks::<4>()
            .0
            .chunks_exact(width)
            .map(|row| {
                row[start..start + frame_width]
                    .iter()
                    .map(|pixel| pixel[3])
                    .collect()
            })
            .collect()
    }

    #[test]
    fn required_bundled_sprites_decode_with_transparent_backgrounds() {
        let rules =
            Rules::from_ron(include_str!("../../../../assets/data/core.rules.ron")).unwrap();
        let graphics =
            Graphics::from_ron(include_str!("../../../../assets/data/client.graphics.ron"))
                .unwrap();
        let skins = graphics.squad_skins(&rules.unit(UnitKind(1)).sprite);
        let strips = std::iter::once((rules.unit(UnitKind(0)).sprite.as_str(), 1)).chain(
            skins.iter().flat_map(|skin| {
                let frames = skin.idle.map_or(1, |idle| u32::from(idle.frames.get()));
                std::iter::once(skin.image.as_str())
                    .chain(skin.team_mask.as_deref())
                    .map(move |path| (path, frames))
            }),
        );
        for (path, frames) in strips {
            let image = decode_bundled(path);
            assert!(image.width().is_multiple_of(frames), "{path}");
            for frame in 0..frames {
                let alpha = frame_alpha(&image, frames, frame);
                let alpha = || alpha.iter().flatten();
                assert!(alpha().any(|&alpha| alpha == 0), "{path} frame {frame}");
                assert!(alpha().any(|&alpha| alpha == 255), "{path} frame {frame}");
            }
        }
    }

    #[test]
    fn bundled_rifle_skins_stand_inside_their_cells_with_matching_team_masks() {
        let rules =
            Rules::from_ron(include_str!("../../../../assets/data/core.rules.ron")).unwrap();
        let graphics =
            Graphics::from_ron(include_str!("../../../../assets/data/client.graphics.ron"))
                .unwrap();
        let definition = rules.unit(UnitKind(1));
        let (_, cell) = soldier_cell(
            UnitBounds::from_definition(definition),
            definition.ranks(),
            0,
        );
        for skin in graphics.squad_skins(&definition.sprite) {
            let image = decode_bundled(&skin.image);
            let mask = decode_bundled(skin.team_mask.as_deref().unwrap());
            assert_eq!(image.size(), mask.size());
            let frames = skin.idle.unwrap().frames.get();
            let frame = image.size_f32() / Vec2::new(f32::from(frames), 1.0);
            // World units per art pixel, with the frame's bottom edge on the cell's.
            let texel = skin.height.unwrap() * cell.size.y / frame.y;
            let pixel = |x: usize, y: usize| {
                Vec2::new(
                    f32::from(u16::try_from(x).unwrap()),
                    f32::from(u16::try_from(y).unwrap()),
                )
            };
            for index in 0..u32::from(frames) {
                let alpha = frame_alpha(&image, u32::from(frames), index);
                let mask_alpha = frame_alpha(&mask, u32::from(frames), index);
                let mut figure = Rect::EMPTY;
                for (y, (row, mask_row)) in alpha.iter().zip(&mask_alpha).enumerate() {
                    for (x, (&alpha, &mask)) in row.iter().zip(mask_row).enumerate() {
                        assert!(mask == 0 || alpha == 255, "{} frame {index}", skin.image);
                        if alpha > 0 {
                            figure = figure.union_point(pixel(x, y));
                        }
                    }
                }
                let left = (figure.min.x - frame.x / 2.0) * texel;
                let right = (figure.max.x + 1.0 - frame.x / 2.0) * texel;
                let height = (frame.y - figure.min.y) * texel;
                assert!(
                    left >= -cell.size.x / 2.0 && right <= cell.size.x / 2.0,
                    "{} frame {index}: {left}..{right}",
                    skin.image
                );
                assert!(
                    height <= cell.size.y && height > cell.size.y * 0.98,
                    "{} frame {index}: {height}",
                    skin.image
                );
            }
        }
    }

    #[test]
    fn rendered_travel_keeps_constant_speed_through_tile_centers() {
        for (fps, count) in [30_u16, 60, 120, 144]
            .into_iter()
            .flat_map(|fps| [1, 4].map(|count| (fps, count)))
        {
            let rules =
                Rules::from_ron(include_str!("../../../../assets/data/core.rules.ron")).unwrap();
            let speed = to_world_distance(rules.unit(UnitKind(0)).speed);
            let units = r#"(kind:"worker",owner:0,pos:(0.5,0.5)),"#.repeat(count);
            let map = MapData::from_ron(&format!(
                r#"(name: "steady travel", players: [(start: (0.5,0.5))],
                tiles: ["........."], units: [{units}])"#,
            ))
            .unwrap();
            let mut sim = Sim::new(rules, &map).unwrap();
            sim.queue_command(
                PlayerId(0),
                Command::Move {
                    units: (0..u32::try_from(count).unwrap()).map(UnitId).collect(),
                    target: SimPos::new(15 * TILE / 2, TILE / 2),
                },
            );
            let mut app = scene_app(sim);
            app.insert_resource(Time::<Fixed>::from_hz(f64::from(rts_base::TICK_RATE)))
                .insert_resource(TimeUpdateStrategy::ManualDuration(
                    std::time::Duration::from_secs_f64(1.0 / f64::from(fps)),
                ))
                .add_systems(FixedUpdate, |mut game: ResMut<Match>| game.step());
            let mut last = None;
            for _ in 0..fps * 5 / 2 {
                app.update();
                let entity = app.world().resource::<UnitVisuals>().entities[&UnitId(0)];
                let position = app.world().get::<Transform>(entity).unwrap().translation;
                let now = app.world().resource::<Time>().elapsed_secs();
                // Stop before the destination so arrival deceleration is not measured.
                if position.x > 880.0 {
                    break;
                }
                if let Some(previous) = last
                    && now > 0.3
                {
                    let step: Vec3 = position - previous;
                    let expected = speed / f32::from(fps);
                    // Simulation positions are integer world units, so a tick that does not
                    // divide evenly still jitters by up to one world unit of travel.
                    let tolerance = to_world_distance(1) + 0.02;
                    assert!(
                        (step.x - expected).abs() < tolerance,
                        "{count} workers at {fps} FPS and {now}s: step {} instead of {expected}",
                        step.x
                    );
                    assert_eq!(step.y, 0.0);
                }
                last = Some(position);
            }
        }
    }

    #[test]
    fn moving_formation_holds_its_position_when_frames_stall() {
        let rules =
            Rules::from_ron(include_str!("../../../../assets/data/core.rules.ron")).unwrap();
        let map = MapData::from_ron(
            r#"(name: "stalled crossing", players: [(start: (0.95,0.5))],
                tiles: ["...."], units: [
                    (kind:"worker",owner:0,pos:(0.95,0.5)),
                    (kind:"worker",owner:0,pos:(0.95,0.5)),
                    (kind:"worker",owner:0,pos:(0.95,0.5)),
                    (kind:"worker",owner:0,pos:(0.95,0.5))])"#,
        )
        .unwrap();
        let mut sim = Sim::new(rules, &map).unwrap();
        sim.queue_command(
            PlayerId(0),
            Command::Move {
                units: (0..4).map(UnitId).collect(),
                target: SimPos::new(7 * TILE / 2, TILE / 2),
            },
        );
        let mut app = scene_app(sim);
        app.insert_resource(Time::<Fixed>::from_hz(f64::from(rts_base::TICK_RATE)))
            .add_systems(FixedUpdate, |mut game: ResMut<Match>| {
                if game.view.unit(UnitId(0)).unwrap().pos.x < TILE {
                    game.step();
                }
            });

        for _ in 0..60 {
            app.update();
        }
        let world = app.world();
        let game = world.resource::<Match>();
        let position = game.view.unit(UnitId(0)).unwrap().pos;
        assert!(
            (TILE..TILE + TILE / 4).contains(&position.x),
            "expected a sample just past the crossing, got {position:?} at tick {}",
            game.view.tick()
        );
        let center = world
            .resource::<UnitVisuals>()
            .entities
            .values()
            .map(|&entity| {
                world
                    .get::<Transform>(entity)
                    .unwrap()
                    .translation
                    .truncate()
            })
            .sum::<Vec2>()
            / 4.0;
        assert!(
            center.abs_diff_eq(to_world(position), 0.1),
            "formation moved off its last sample: {center:?}"
        );
    }

    #[test]
    fn scene_visuals_follow_unit_and_match_lifetimes() {
        let rules =
            Rules::from_ron(include_str!("../../../../assets/data/core.rules.ron")).unwrap();
        let map = MapData::from_ron(
            r#"(name: "scenes", players: [(start: (0.5,0.5))],
            tiles: [".."], units: [
                (kind:"worker",owner:0,pos:(0.5,0.5)),
                (kind:"worker",owner:0,pos:(1.5,0.5))])"#,
        )
        .unwrap();
        let sim = Sim::new(rules, &map).unwrap();
        let hash = sim.state_hash();
        let mut app = scene_app(sim);
        app.update();

        let entities = app.world().resource::<UnitVisuals>().entities.clone();
        assert_eq!(entities.len(), 2);
        for (&id, &entity) in &entities {
            let world = app.world();
            assert_eq!(world.get::<UnitVisual>(entity).unwrap().0, id);
            assert!(world.get::<Sprite>(entity).is_some());
            assert_eq!(
                world.get::<Transform>(entity).unwrap().translation,
                to_world(world.resource::<Match>().view.unit(id).unwrap().pos).extend(UNIT_Z)
            );
        }
        assert_eq!(
            app.world()
                .resource::<Match>()
                .local_sim()
                .unwrap()
                .state_hash(),
            hash
        );
        app.update();
        let visuals = app.world().resource::<UnitVisuals>();
        assert_eq!(visuals.entities, entities);
        assert_eq!(visuals.images.len(), 1);

        app.world_mut()
            .resource_mut::<Match>()
            .remove_unit(UnitId(0));
        app.update();
        assert!(app.world().get_entity(entities[&UnitId(0)]).is_err());
        assert_eq!(app.world().resource::<UnitVisuals>().entities.len(), 1);

        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Menu);
        app.update();
        assert!(app.world().get_entity(entities[&UnitId(1)]).is_err());
        let visuals = app.world().resource::<UnitVisuals>();
        assert!(visuals.entities.is_empty());
        assert!(visuals.images.is_empty());
    }

    #[test]
    fn configured_palette_tints_shared_sprites_without_changing_simulation() {
        let rules =
            Rules::from_ron(include_str!("../../../../assets/data/core.rules.ron")).unwrap();
        let map = MapData::from_ron(
            r#"(name: "palette", players: [(start: (0.5,0.5)), (start: (1.5,0.5))],
            tiles: [".."], units: [
                (kind:"worker",owner:0,pos:(0.5,0.5)),
                (kind:"worker",owner:0,pos:(0.5,0.5)),
                (kind:"worker",owner:1,pos:(1.5,0.5))])"#,
        )
        .unwrap();
        let sim = Sim::new(rules, &map).unwrap();
        let hash = sim.state_hash();
        let mut app = scene_app(sim);
        let mut graphics =
            Graphics::from_ron(include_str!("../../../../assets/data/client.graphics.ron"))
                .unwrap();
        let custom_color = Color::srgb(0.1, 0.2, 0.3);
        graphics.player_colors = vec![custom_color];
        app.insert_resource(graphics);
        app.update();

        let world = app.world();
        let visuals = world.resource::<UnitVisuals>();
        assert_eq!(visuals.images.len(), 1);
        for (id, unit) in world.resource::<Match>().view.units() {
            let sprite = world.get::<Sprite>(visuals.entities[&id]).unwrap();
            assert_eq!(sprite.image, visuals.images[&unit.kind]);
            assert_eq!(sprite.color, custom_color);
        }
        assert_eq!(
            world.resource::<Match>().local_sim().unwrap().state_hash(),
            hash
        );
    }

    #[test]
    fn zoom_switches_sprites_to_exact_bounds_with_hysteresis() {
        let rules = Rules::from_ron(
            &include_str!("../../../../assets/data/core.rules.ron").replace(
                "radius: 0.3,",
                "radius: 0.3, visual_bounds: Some((offset: (0.125, -0.0625), size: (0.75, 0.25))),",
            ),
        )
        .unwrap();
        let map = MapData::from_ron(
            r#"(name: "detail", players: [(start: (0.5,0.5))], tiles: ["."],
            units: [(kind:"worker",owner:0,pos:(0.5,0.5)),
                    (kind:"soldier",owner:0,pos:(0.5,0.5))])"#,
        )
        .unwrap();
        let sim = Sim::new(rules, &map).unwrap();
        let hash = sim.state_hash();
        let bounds = UnitBounds::from_definition(sim.rules().unit(UnitKind(0)));
        let mut app = scene_app(sim);
        let camera = app.world_mut().spawn(RtsCamera::default()).id();
        app.update();
        let entity = app.world().resource::<UnitVisuals>().entities[&UnitId(0)];
        let image = app.world().get::<Sprite>(entity).unwrap().image.clone();
        assert_ne!(image, Handle::default());
        assert_eq!(
            app.world().get::<Sprite>(entity).unwrap().custom_size,
            Some(bounds.size)
        );
        let anchor = app.world().get::<Anchor>(entity).unwrap();
        assert_eq!(-anchor.0 * bounds.size, bounds.offset);
        let original = *app.world().get::<Transform>(entity).unwrap();
        for (pixels, detailed) in [
            (32.0, true),
            (13.0, true),
            (11.0, false),
            (14.0, false),
            (16.0, true),
        ] {
            let mut projection = app.world_mut().get_mut::<Projection>(camera).unwrap();
            let Projection::Orthographic(ortho) = projection.as_mut() else {
                panic!("orthographic camera")
            };
            ortho.scale = to_world(SimPos::new(TILE, 0)).x / pixels;
            app.update();
            let visuals = app.world().resource::<UnitVisuals>();
            for (&id, &unit_entity) in &visuals.entities {
                let kind = app.world().resource::<Match>().view.unit(id).unwrap().kind;
                let squad = visuals.soldiers.get(&id);
                let expected = if detailed && squad.is_none() {
                    visuals.images[&kind].clone()
                } else {
                    Handle::default()
                };
                assert_eq!(
                    app.world().get::<Sprite>(unit_entity).unwrap().image,
                    expected
                );
                for soldier in squad.into_iter().flatten() {
                    assert_eq!(
                        *app.world().get::<Visibility>(soldier.body).unwrap(),
                        if detailed {
                            Visibility::Inherited
                        } else {
                            Visibility::Hidden
                        }
                    );
                }
            }
            assert_eq!(app.world().resource::<ZoomDetail>().0, detailed);
            let sprite = app.world().get::<Sprite>(entity).unwrap();
            assert_eq!(
                sprite.image,
                if detailed {
                    image.clone()
                } else {
                    Handle::default()
                }
            );
            assert_eq!(*app.world().get::<Transform>(entity).unwrap(), original);
            assert_eq!(sprite.custom_size, Some(bounds.size));
        }
        assert_eq!(
            app.world()
                .resource::<Match>()
                .local_sim()
                .unwrap()
                .state_hash(),
            hash
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one scenario follows a squad from spawn to despawn"
    )]
    fn squads_draw_one_sprite_per_soldier_in_ranks() {
        let rules =
            Rules::from_ron(include_str!("../../../../assets/data/core.rules.ron")).unwrap();
        let map = MapData::from_ron(
            r#"(name: "squad", players: [(start: (0.5,0.5))], tiles: ["."],
            units: [(kind:"soldier",owner:0,pos:(0.5,0.5))])"#,
        )
        .unwrap();
        let sim = Sim::new(rules, &map).unwrap();
        let hash = sim.state_hash();
        let definition = sim.rules().unit(UnitKind(1)).clone();
        let bounds = UnitBounds::from_definition(&definition);
        let mut app = scene_app(sim);
        app.world_mut().spawn(RtsCamera::default());
        app.update();
        let visuals = app.world().resource::<UnitVisuals>();
        let root = visuals.entities[&UnitId(0)];
        let soldiers = visuals.soldiers[&UnitId(0)].clone();
        assert_eq!(soldiers.len(), usize::from(definition.squad));
        let world = app.world();
        let skins = world.resource::<Graphics>().squad_skins(&definition.sprite);
        let root_sprite = world.get::<Sprite>(root).unwrap();
        assert_eq!(root_sprite.color, Color::NONE);
        assert_eq!(root_sprite.custom_size, Some(bounds.size));
        let grid = definition.ranks();
        let cell = bounds.size / Vec2::new(f32::from(grid.columns), f32::from(grid.rows));
        let mut centers = Vec::new();
        for (index, soldier) in soldiers.iter().enumerate() {
            let (column, row) = grid.cell(slot(index));
            assert_eq!(world.get::<ChildOf>(soldier.body).unwrap().parent(), root);
            let sprite = world.get::<Sprite>(soldier.body).unwrap();
            let skin = &skins[(index + usize::from(row)) % skins.len()];
            let visual = world.get::<SoldierVisual>(soldier.body).unwrap();
            assert_eq!(
                visual.image.path().unwrap().path(),
                std::path::Path::new(&skin.image)
            );
            // Until the skins load, the tinted rules sprite fills the cell.
            assert_eq!(sprite.custom_size, Some(cell));
            assert_eq!(sprite.color, Color::srgb(0.20, 0.45, 0.90));
            assert_eq!(
                *world.get::<Visibility>(soldier.body).unwrap(),
                Visibility::Inherited
            );
            let mask = soldier.team_mask.unwrap();
            assert_eq!(world.get::<ChildOf>(mask).unwrap().parent(), soldier.body);
            assert_eq!(
                world
                    .get::<Sprite>(mask)
                    .unwrap()
                    .image
                    .path()
                    .unwrap()
                    .path(),
                std::path::Path::new(skin.team_mask.as_ref().unwrap())
            );
            assert_eq!(*world.get::<Visibility>(mask).unwrap(), Visibility::Hidden);
            // Sprites stand on the bottom edge of their cell.
            assert_eq!(
                *world.get::<Anchor>(soldier.body).unwrap(),
                Anchor::BOTTOM_CENTER
            );
            let foot = world
                .get::<Transform>(soldier.body)
                .unwrap()
                .translation
                .truncate();
            let center = foot + Vec2::new(0.0, cell.y / 2.0);
            assert!(
                Rect::from_center_size(bounds.offset, bounds.size).contains(center),
                "{center}"
            );
            centers.push((column, row, center));
        }
        // The first rank is drawn above the second, left to right.
        let (first, second) = (centers[0].2, centers[usize::from(grid.columns)].2);
        assert!(first.y > second.y && (first.x - second.x).abs() < 0.001);
        assert!(centers[1].2.x > centers[0].2.x);
        assert_eq!(
            world.resource::<Match>().local_sim().unwrap().state_hash(),
            hash
        );

        // An enemy squad in range shoots; the fallen soldiers' sprites hide in place.
        let mut game = app.world_mut().resource_mut::<Match>();
        let rules = game.view.rules().clone();
        let map = MapData::from_ron(
            r#"(name: "squad", players: [(start: (0.5,0.5)), (start: (2.5,0.5))],
            tiles: ["..."], units: [(kind:"soldier",owner:0,pos:(0.5,0.5)),
            (kind:"soldier",owner:1,pos:(2.5,0.5))])"#,
        )
        .unwrap();
        game.replace_sim(Sim::new(rules, &map).unwrap());
        while game.view.unit(UnitId(0)).unwrap().alive() == soldiers.len() {
            game.step();
        }
        let fallen: Vec<_> = game
            .view
            .unit(UnitId(0))
            .unwrap()
            .soldiers
            .iter()
            .map(|&health| health == 0)
            .collect();
        assert!(fallen.contains(&false), "{fallen:?}");
        app.update();
        for (soldier, fallen) in soldiers.iter().zip(fallen) {
            let expected = if fallen {
                Visibility::Hidden
            } else {
                Visibility::Inherited
            };
            assert_eq!(
                *app.world().get::<Visibility>(soldier.body).unwrap(),
                expected
            );
        }

        app.world_mut()
            .resource_mut::<Match>()
            .remove_unit(UnitId(0));
        app.update();
        assert!(app.world().get_entity(root).is_err());
        for soldier in soldiers {
            assert!(app.world().get_entity(soldier.body).is_err());
            assert!(app.world().get_entity(soldier.team_mask.unwrap()).is_err());
        }
        assert!(
            !app.world()
                .resource::<UnitVisuals>()
                .soldiers
                .contains_key(&UnitId(0))
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one scenario follows the poses through playback, travel, seeking, and fallback"
    )]
    fn rifle_idle_frames_follow_the_view_tick_and_reset_during_motion() {
        use bevy::{
            asset::RenderAssetUsages,
            render::render_resource::{Extent3d, TextureDimension, TextureFormat},
        };

        let rules =
            Rules::from_ron(include_str!("../../../../assets/data/core.rules.ron")).unwrap();
        let map = MapData::from_ron(
            r#"(name: "idle", players: [(start: (0.5,0.5))], tiles: ["...."],
            units: [(kind:"soldier",owner:0,pos:(0.5,0.5))])"#,
        )
        .unwrap();
        let initial = Sim::new(rules, &map).unwrap();
        let mut app = scene_app(initial.clone());
        app.update();
        let visuals = app.world().resource::<UnitVisuals>();
        let root = visuals.entities[&UnitId(0)];
        let entities = &visuals.soldiers[&UnitId(0)];
        let (first, second) = (entities[2], entities[4]);
        let skin = |soldier: SoldierSprites| {
            app.world()
                .get::<SoldierVisual>(soldier.body)
                .unwrap()
                .clone()
        };
        let visual = skin(first);
        assert_eq!(visual.image.id(), skin(second).image.id());
        let (image_id, mask_id) = (visual.image.id(), visual.team_mask.unwrap().id());
        // 30 frames of 4x4 pixels.
        let sheet = |width| {
            Image::new_fill(
                Extent3d {
                    width,
                    height: 4,
                    depth_or_array_layers: 1,
                },
                TextureDimension::D2,
                &[255; 4],
                TextureFormat::Rgba8UnormSrgb,
                RenderAssetUsages::MAIN_WORLD,
            )
        };
        let mut images = app.world_mut().resource_mut::<Assets<Image>>();
        images.insert(image_id, sheet(120)).unwrap();
        images.insert(mask_id, sheet(120)).unwrap();
        let sprites = |app: &App| {
            [first, second].map(|soldier| {
                let body = app.world().get::<Sprite>(soldier.body).unwrap().clone();
                let mask = soldier.team_mask.unwrap();
                let mask_visible = app.world().get::<Visibility>(mask).unwrap();
                (
                    body,
                    app.world().get::<Sprite>(mask).unwrap().clone(),
                    *mask_visible,
                )
            })
        };
        let pose = |app: &App| sprites(app).map(|(body, _, _)| body.rect.unwrap());
        let frame = |index: f32| Rect::new(index * 4.0, 0.0, index.mul_add(4.0, 4.0), 4.0);
        let position = |app: &App| app.world().get::<Transform>(root).unwrap().translation;
        let start = position(&app);
        app.update();
        // Golden-ratio steps place slots 2 and 4 (second rank) 8 frames apart.
        assert_eq!(pose(&app), [frame(7.0), frame(15.0)]);
        let definition = app
            .world()
            .resource::<Match>()
            .view
            .rules()
            .unit(UnitKind(1))
            .clone();
        let (_, cell) = soldier_cell(
            UnitBounds::from_definition(&definition),
            definition.ranks(),
            0,
        );
        for (body, mask, mask_visible) in sprites(&app) {
            // The full-color frame is untinted and as tall as `height` cells; its mask carries
            // the player color over the same frame.
            assert_eq!(body.color, Color::WHITE);
            assert_eq!(body.custom_size, Some(Vec2::splat(1.049 * cell.size.y)));
            assert_eq!(mask.color, Color::srgb(0.20, 0.45, 0.90));
            assert_eq!((mask.rect, mask.custom_size), (body.rect, body.custom_size));
            assert_eq!(mask_visible, Visibility::Inherited);
        }
        for _ in 0..10 {
            app.world_mut().resource_mut::<Match>().step();
        }
        app.update();
        assert_eq!(pose(&app), [frame(10.0), frame(18.0)]);
        for _ in 0..80 {
            app.update();
        }
        assert_eq!(pose(&app), [frame(10.0), frame(18.0)]);

        let mut game = app.world_mut().resource_mut::<Match>();
        game.step_with([(
            PlayerId(0),
            Command::Move {
                units: vec![UnitId(0)],
                target: SimPos::new(3 * TILE, TILE / 2),
            },
        )]);
        game.step();
        app.update();
        assert_eq!(pose(&app), [frame(0.0), frame(0.0)]);
        for _ in 0..8 {
            app.update();
        }
        assert_ne!(position(&app), start);

        app.world_mut().resource_mut::<Match>().replace_sim(initial);
        app.world_mut().trigger(ReplaySeeked);
        app.update();
        assert_eq!(position(&app), start);
        assert_eq!(pose(&app), [frame(7.0), frame(15.0)]);

        // A strip that does not divide into frames, or a mask of another size, falls back to
        // the tinted rules sprite without its mask.
        let base = app.world().resource::<UnitVisuals>().images[&UnitKind(1)].clone();
        for (image, mask) in [(119, 119), (120, 116)] {
            let mut images = app.world_mut().resource_mut::<Assets<Image>>();
            images.insert(image_id, sheet(image)).unwrap();
            images.insert(mask_id, sheet(mask)).unwrap();
            app.update();
            let (fallback, _, mask_visible) = sprites(&app)[0].clone();
            assert_eq!(fallback.image, base);
            assert_eq!(fallback.rect, None);
            assert_eq!(fallback.color, Color::srgb(0.20, 0.45, 0.90));
            assert_eq!(mask_visible, Visibility::Hidden);
        }
        app.world_mut()
            .resource_mut::<Match>()
            .remove_unit(UnitId(0));
        app.update();
        let visuals = app.world().resource::<UnitVisuals>();
        assert_eq!(visuals.skins[&UnitKind(1)][2].image.id(), image_id);
    }

    #[test]
    fn loaded_images_keep_their_aspect_ratio_inside_the_bounds() {
        let rules = Rules::from_ron(
            &include_str!("../../../../assets/data/core.rules.ron").replace(
                "radius: 0.3,",
                "radius: 0.3, visual_bounds: Some((offset: (0.125, -0.0625), size: (0.5, 0.5))),",
            ),
        )
        .unwrap();
        let map = MapData::from_ron(
            r#"(name: "aspect", players: [(start: (0.5,0.5))], tiles: ["."],
            units: [(kind:"worker",owner:0,pos:(0.5,0.5))])"#,
        )
        .unwrap();
        let sim = Sim::new(rules, &map).unwrap();
        let bounds = UnitBounds::from_definition(sim.rules().unit(UnitKind(0)));
        let mut app = scene_app(sim);
        app.update();
        let entity = app.world().resource::<UnitVisuals>().entities[&UnitId(0)];
        // Before the image loads, the sprite fills its bounds.
        assert_eq!(
            app.world().get::<Sprite>(entity).unwrap().custom_size,
            Some(bounds.size)
        );

        let handle = app.world().resource::<UnitVisuals>().images[&UnitKind(0)].clone();
        let wide = Image::new_fill(
            bevy::render::render_resource::Extent3d {
                width: 4,
                height: 2,
                depth_or_array_layers: 1,
            },
            bevy::render::render_resource::TextureDimension::D2,
            &[255; 4],
            bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
            bevy::asset::RenderAssetUsages::MAIN_WORLD,
        );
        app.world_mut()
            .resource_mut::<Assets<Image>>()
            .insert(handle.id(), wide)
            .unwrap();
        app.update();

        let size = app
            .world()
            .get::<Sprite>(entity)
            .unwrap()
            .custom_size
            .unwrap();
        assert_eq!(size, Vec2::new(bounds.size.x, bounds.size.x / 2.0));
        // The anchor keeps the narrower image centered on the bounds.
        let anchor = app.world().get::<Anchor>(entity).unwrap();
        assert_eq!(-anchor.0 * size, bounds.offset);
    }

    #[test]
    fn grouped_visuals_use_offsets_and_scale_without_changing_occupancy() {
        let rules =
            Rules::from_ron(include_str!("../../../../assets/data/core.rules.ron")).unwrap();
        let map = MapData::from_ron(
            r#"(name: "group", players: [(start: (0.5,0.5)), (start: (1.5,0.5))],
            tiles: [".."], units: [
                (kind:"worker",owner:0,pos:(0.5,0.5)),
                (kind:"worker",owner:1,pos:(0.5,0.5)),
                (kind:"soldier",owner:0,pos:(0.5,0.5))])"#,
        )
        .unwrap();
        let sim = Sim::new(rules, &map).unwrap();
        let hash = sim.state_hash();
        let mut app = scene_app(sim);
        app.update();
        let entities = app.world().resource::<UnitVisuals>().entities.clone();
        let transforms: Vec<_> = entities
            .values()
            .map(|&entity| *app.world().get::<Transform>(entity).unwrap())
            .collect();
        assert!(transforms.iter().all(|transform| transform.scale.x < 1.0));
        for (index, transform) in transforms.iter().enumerate() {
            assert!(
                transforms[index + 1..]
                    .iter()
                    .all(|other| other.translation != transform.translation)
            );
        }
        assert_eq!(
            app.world()
                .resource::<Match>()
                .local_sim()
                .unwrap()
                .state_hash(),
            hash
        );

        for id in [UnitId(1), UnitId(2)] {
            app.world_mut().resource_mut::<Match>().remove_unit(id);
        }
        // Regroup from the last drawn placement, even while the simulation is stationary.
        let before = *app.world().get::<Transform>(entities[&UnitId(0)]).unwrap();
        app.update();
        let changing = *app.world().get::<Transform>(entities[&UnitId(0)]).unwrap();
        assert!(changing.scale.x > before.scale.x && changing.scale.x < 1.0);
        for _ in 0..120 {
            app.update();
        }
        let transform = app.world().get::<Transform>(entities[&UnitId(0)]).unwrap();
        assert_eq!(transform.scale, Vec3::ONE);
        assert_eq!(
            transform.translation,
            to_world(SimPos::splat(TILE / 2)).extend(UNIT_Z)
        );
    }

    #[test]
    fn configured_bounds_drive_scene_placement_and_scale() {
        let rules = Rules::from_ron(&include_str!("../../../../assets/data/core.rules.ron").replace(
            "radius: 0.3,",
            "radius: 0.125, visual_bounds: Some((offset: (0.125, -0.25), size: (0.875, 0.25))),",
        )).unwrap();
        let map = MapData::from_ron(
            r#"(name: "configured bounds", players: [(start: (0.5,0.5))], tiles: ["."],
            units: [(kind:"worker",owner:0,pos:(0.5,0.5)),
                    (kind:"worker",owner:0,pos:(0.5,0.5))])"#,
        )
        .unwrap();
        let sim = Sim::new(rules, &map).unwrap();
        let hash = sim.state_hash();
        let bounds = UnitBounds::from_definition(sim.rules().unit(UnitKind(0)));
        assert_eq!(bounds.offset, Vec2::new(16.0, 32.0));
        assert_eq!(bounds.size, Vec2::new(112.0, 32.0));
        let area = Rect::from_center_size(
            to_world(SimPos::splat(TILE / 2)),
            Vec2::splat(group_area() + 0.05),
        );
        let mut app = scene_app(sim);
        app.update();
        let entities = &app.world().resource::<UnitVisuals>().entities;
        let rectangles: Vec<_> = entities
            .values()
            .map(|&entity| {
                let transform = app.world().get::<Transform>(entity).unwrap();
                assert_eq!(transform.scale, Vec3::ONE);
                let rect = bounds.world_rect(transform);
                assert_eq!(
                    rect.center(),
                    transform.translation.truncate() + bounds.offset
                );
                assert!(
                    area.contains(rect.min) && area.contains(rect.max),
                    "{rect:?}"
                );
                rect
            })
            .collect();
        assert_eq!(rectangles[0].center().x, rectangles[1].center().x);
        assert!(
            rectangles[0].max.y <= rectangles[1].min.y
                || rectangles[1].max.y <= rectangles[0].min.y
        );
        assert_eq!(
            app.world()
                .resource::<Match>()
                .local_sim()
                .unwrap()
                .state_hash(),
            hash
        );
    }

    #[test]
    fn a_moved_group_keeps_its_exact_order_and_settles_inside_the_destination_tile() {
        let rules =
            Rules::from_ron(include_str!("../../../../assets/data/core.rules.ron")).unwrap();
        let map = MapData::from_ron(
            r#"(name: "arrival", players: [(start: (0.5,0.5))],
            tiles: [".."], units: [
                (kind:"worker",owner:0,pos:(0.5,0.5)),
                (kind:"worker",owner:0,pos:(0.5,0.5)),
                (kind:"worker",owner:0,pos:(0.5,0.5)),
                (kind:"worker",owner:0,pos:(0.5,0.5))])"#,
        )
        .unwrap();
        let mut sim = Sim::new(rules, &map).unwrap();
        // Near the right edge of the second tile, far from its center.
        let target = SimPos::new(2 * TILE - 1, TILE / 2);
        let tile_center = to_world(SimPos::new(TILE + TILE / 2, TILE / 2));
        sim.queue_command(
            PlayerId(0),
            Command::Move {
                units: (0..4).map(UnitId).collect(),
                target,
            },
        );
        let mut app = scene_app(sim);
        let arrived = move |game: &Match| {
            (0..4).map(UnitId).all(|id| {
                game.view.unit(id).unwrap().pos == target && game.view.move_target(id).is_none()
            })
        };
        app.insert_resource(Time::<Fixed>::from_hz(f64::from(rts_base::TICK_RATE)))
            .insert_resource(TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_secs_f64(1.0 / 60.0),
            ))
            .add_systems(
                FixedUpdate,
                move |mut game: ResMut<Match>, mut status: ResMut<SessionStatus>| {
                    if arrived(&game) {
                        status.stopped = true;
                    } else {
                        game.step();
                    }
                },
            );
        let mut arrived_at = None;
        let mut arrival_checks = 0;
        for _ in 0..180 {
            app.update();
            let world = app.world();
            let game = world.resource::<Match>();
            if arrived(game) {
                let now = world.resource::<Time>().elapsed_secs_f64();
                let arrival = *arrived_at.get_or_insert(now);
                // Allow the final travel sample and the layout easing to settle.
                if now - arrival > 0.9 {
                    let visuals = world.resource::<UnitVisuals>();
                    let center = visuals
                        .entities
                        .values()
                        .map(|&entity| {
                            world
                                .get::<Transform>(entity)
                                .unwrap()
                                .translation
                                .truncate()
                        })
                        .sum::<Vec2>()
                        / 4.0;
                    assert!(
                        center.abs_diff_eq(tile_center, 0.1),
                        "{center:?} did not settle near {tile_center:?} after {:.2}s",
                        now - arrival,
                    );
                    arrival_checks += 1;
                }
            }
        }
        assert!(arrival_checks > 60);
        let game = app.world().resource::<Match>();
        for id in (0..4).map(UnitId) {
            assert_eq!(game.view.unit(id).unwrap().pos, target);
            assert_eq!(game.view.move_target(id), None);
        }
        let entities: Vec<_> = app
            .world()
            .resource::<UnitVisuals>()
            .entities
            .values()
            .copied()
            .collect();
        let center = entities
            .iter()
            .map(|&entity| {
                app.world()
                    .get::<Transform>(entity)
                    .unwrap()
                    .translation
                    .truncate()
            })
            .sum::<Vec2>()
            / 4.0;
        assert_eq!(center, tile_center);
    }

    #[test]
    fn interpolates_tick_snapshots_without_changing_simulation() {
        let rules =
            Rules::from_ron(include_str!("../../../../assets/data/core.rules.ron")).unwrap();
        let map = MapData::from_ron(
            r#"(name: "interpolation", players: [(start: (0.5,0.5))],
            tiles: ["...."], units: [(kind:"worker",owner:0,pos:(0.5,0.5))])"#,
        )
        .unwrap();
        let mut sim = Sim::new(rules, &map).unwrap();
        let id = UnitId(0);
        sim.queue_command(
            PlayerId(0),
            Command::Move {
                units: vec![id],
                target: SimPos::new(3 * TILE, TILE / 2),
            },
        );
        sim.step();
        let start = sim.unit(id).unwrap().pos;
        sim.step();
        let end = sim.unit(id).unwrap().pos;
        assert_ne!(start, end);
        let hash = sim.state_hash();
        let previous = Placement {
            position: to_world(start),
            scale: 1.0,
        };
        let current = Placement {
            position: to_world(end),
            scale: 0.75,
        };
        assert_eq!(previous.interpolate(current, 0.0).position, to_world(start));
        let middle = previous.interpolate(current, 0.5);
        assert_eq!(middle.position, (to_world(start) + to_world(end)) / 2.0);
        assert_eq!(middle.scale, 0.875);
        assert_eq!(previous.interpolate(current, 1.0).position, to_world(end));
        assert_eq!(
            previous.interpolate(current, -1.0).position,
            to_world(start)
        );
        assert_eq!(previous.interpolate(current, 2.0).position, to_world(end));
        assert_eq!(sim.state_hash(), hash);
    }
}

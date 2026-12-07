//! The animated flag planted at the rally point of each selected producer.

use bevy::{prelude::*, sprite::Anchor};
use rts_assets::Graphics;

use crate::{
    game::{AppState, Match},
    input::Selection,
    map::to_world,
    units::load_pixel_art,
};

const IMAGE: &str = "textures/units/rally-flag.png";
const FRAMES: u32 = 15;
const FRAME_MILLIS: u128 = 100;
/// One world pixel per art pixel, so the flag is crisp at camera scale 1.
const SIZE: f32 = 64.0;
/// The pole's foot stands on the rally point: column 23 of 64, on the bottom row.
const ANCHOR: Anchor = Anchor(Vec2::new(23.0 / 64.0 - 0.5, -0.5));
/// Above resource deposits, below units.
const Z: f32 = 0.75;

pub struct RallyFlagPlugin;

impl Plugin for RallyFlagPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RallyFlags>()
            .add_systems(Update, sync_rally_flags.run_if(in_state(AppState::InGame)))
            .add_systems(OnExit(AppState::InGame), clear_rally_flags);
    }
}

#[derive(Resource, Default)]
struct RallyFlags {
    image: Option<Handle<Image>>,
    flags: Vec<Entity>,
}

/// Rally points are private, so only their owner sees them. Producers that share a
/// rally point share one flag.
fn sync_rally_flags(
    mut commands: Commands,
    game: Res<Match>,
    selection: Res<Selection>,
    graphics: Res<Graphics>,
    time: Res<Time>,
    assets: Res<AssetServer>,
    textures: Res<Assets<Image>>,
    mut state: ResMut<RallyFlags>,
    mut sprites: Query<(&mut Transform, &mut Sprite)>,
) {
    let mut points: Vec<_> = selection
        .units
        .iter()
        .filter_map(|&id| {
            let point = game.view.rally_point(id)?;
            let owner = game.view.unit(id)?.owner;
            Some(((point.x, point.y), graphics.player_color(owner.0)))
        })
        .collect();
    points.sort_by_key(|&(point, _)| point);
    points.dedup_by_key(|&mut (point, _)| point);

    let RallyFlags { image, flags } = &mut *state;
    let image = image.get_or_insert_with(|| load_pixel_art(&assets, IMAGE.to_owned()));
    // A strip that does not divide into frames draws nothing.
    let rect = textures
        .get(&*image)
        .map(Image::size)
        .filter(|size| size.min_element() > 0 && size.x.is_multiple_of(FRAMES))
        .map(|size| {
            let width = size.x / FRAMES;
            let frame =
                u32::try_from((time.elapsed().as_millis() / FRAME_MILLIS) % u128::from(FRAMES))
                    .expect("frame index is below FRAMES");
            URect::new(frame * width, 0, (frame + 1) * width, size.y).as_rect()
        });
    let points = if rect.is_some() { &points[..] } else { &[] };

    while flags.len() > points.len() {
        if let Some(entity) = flags.pop() {
            commands.entity(entity).despawn();
        }
    }
    for (index, &((x, y), color)) in points.iter().enumerate() {
        let transform = Transform::from_translation(to_world(rts_base::IVec2::new(x, y)).extend(Z));
        let sprite = Sprite {
            image: image.clone(),
            color,
            custom_size: Some(Vec2::splat(SIZE)),
            rect,
            ..default()
        };
        if let Some(&entity) = flags.get(index) {
            if let Ok((mut current_transform, mut current_sprite)) = sprites.get_mut(entity) {
                current_transform.set_if_neq(transform);
                if current_sprite.rect != rect || current_sprite.color != color {
                    *current_sprite = sprite;
                }
            }
        } else {
            flags.push(
                commands
                    .spawn((DespawnOnExit(AppState::InGame), sprite, ANCHOR, transform))
                    .id(),
            );
        }
    }
}

fn clear_rally_flags(mut state: ResMut<RallyFlags>) {
    state.flags.clear();
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::{
        asset::RenderAssetUsages,
        render::render_resource::{Extent3d, TextureDimension, TextureFormat},
        state::app::StatesPlugin,
        time::TimeUpdateStrategy,
    };
    use rts_base::{Command, IVec2 as SimPos, PlayerId, TILE};

    use super::*;

    fn strip(width: u32) -> Image {
        Image::new_fill(
            Extent3d {
                width,
                height: 2,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            &[255; 4],
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::MAIN_WORLD,
        )
    }

    fn flags(app: &mut App) -> Vec<(Transform, Sprite, Anchor)> {
        app.world_mut()
            .query::<(&Transform, &Sprite, &Anchor)>()
            .iter(app.world())
            .map(|(transform, sprite, anchor)| (*transform, sprite.clone(), *anchor))
            .collect()
    }

    #[test]
    fn selected_producers_show_their_own_animated_rally_flag() {
        let sim = crate::skirmish::test_setup().simulation().unwrap();
        let mut game = Match::new(sim, PlayerId(0), true);
        let hq = game.view.headquarters().unwrap();
        let enemy_hq = game
            .view
            .units()
            .find_map(|(id, unit)| {
                (unit.owner == PlayerId(1) && game.view.rules().unit(unit.kind).building)
                    .then_some(id)
            })
            .unwrap();
        let target = SimPos::new(TILE + TILE / 2, TILE / 2);
        game.step_with([
            (
                PlayerId(0),
                Command::SetRallyPoint {
                    units: vec![hq],
                    target,
                },
            ),
            (
                PlayerId(1),
                Command::SetRallyPoint {
                    units: vec![enemy_hq],
                    target,
                },
            ),
        ]);
        assert_eq!(game.view.rally_point(hq), Some(target));
        let graphics =
            Graphics::from_ron(include_str!("../../../assets/data/client.graphics.ron")).unwrap();
        let color = graphics.player_color(0);
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), StatesPlugin))
            .init_asset::<Image>()
            .insert_state(AppState::InGame)
            .insert_resource(game)
            .insert_resource(graphics)
            .init_resource::<Selection>()
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                100,
            )))
            .add_plugins(RallyFlagPlugin);
        app.world_mut()
            .resource_mut::<Selection>()
            .units
            .extend([hq, enemy_hq]);
        app.update();
        // Nothing is drawn until the strip has loaded.
        assert_eq!(flags(&mut app).len(), 0);

        let image = app.world().resource::<RallyFlags>().image.clone().unwrap();
        app.world_mut()
            .resource_mut::<Assets<Image>>()
            .insert(image.id(), strip(30))
            .unwrap();
        let mut frames = Vec::new();
        for _ in 0..16 {
            app.update();
            // Only the local player's rally point is known, so the enemy's has no flag.
            let [(transform, sprite, anchor)] = flags(&mut app).try_into().unwrap();
            assert_eq!(transform.translation, to_world(target).extend(Z));
            assert_eq!(anchor, ANCHOR);
            assert_eq!(sprite.image, image);
            assert_eq!(sprite.color, color);
            assert_eq!(sprite.custom_size, Some(Vec2::splat(SIZE)));
            let rect = sprite.rect.unwrap();
            assert_eq!(rect.size(), Vec2::new(2.0, 2.0));
            frames.push(rect.min.x / 2.0);
        }
        // The flag waves continuously and loops after its last frame.
        let expected: Vec<_> = (0..16_u8)
            .map(|step| (frames[0] + f32::from(step)) % 15.0)
            .collect();
        assert_eq!(frames, expected);

        app.world_mut()
            .resource_mut::<Assets<Image>>()
            .insert(image.id(), strip(29))
            .unwrap();
        app.update();
        assert_eq!(flags(&mut app).len(), 0);

        app.world_mut()
            .resource_mut::<Assets<Image>>()
            .insert(image.id(), strip(30))
            .unwrap();
        app.update();
        assert_eq!(flags(&mut app).len(), 1);
        app.world_mut().resource_mut::<Selection>().units.clear();
        app.update();
        assert_eq!(flags(&mut app).len(), 0);
    }

    #[test]
    fn bundled_flag_strip_has_square_frames_and_a_grayscale_flag() {
        use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets")
            .join(IMAGE);
        let image = Image::from_buffer(
            &std::fs::read(path).unwrap(),
            ImageType::Extension("png"),
            CompressedImageFormats::NONE,
            true,
            ImageSampler::Default,
            RenderAssetUsages::MAIN_WORLD,
        )
        .unwrap();
        assert_eq!(image.size(), UVec2::new(64 * FRAMES, 64));
        let data = image.data.unwrap();
        let pixels = data.as_chunks::<4>().0;
        // The pole's foot is on the bottom row, centered on the anchor column.
        let bottom = &pixels[pixels.len() - 64 * 15..][..64];
        let foot: Vec<_> = (0..64).filter(|&x| bottom[x][3] == 255).collect();
        assert_eq!(foot.first().zip(foot.last()), Some((&18, &27)));
        // Multiplying by the player color needs gray art, without partial alpha.
        for pixel in pixels {
            assert!(pixel[3] == 0 || pixel[3] == 255);
            assert!(pixel[3] == 0 || (pixel[0].abs_diff(pixel[2]) < 20 && pixel[0] == pixel[1]));
        }
    }
}

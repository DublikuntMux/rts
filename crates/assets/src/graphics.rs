//! Local presentation settings, independent of simulation rules and match setup.

use std::{collections::BTreeMap, num::NonZeroU16};

use bevy::prelude::*;
use serde::{Deserialize, Deserializer, de::Error};

/// A validated `*.graphics.ron` asset, installed as a resource before the lobby opens.
#[derive(Asset, TypePath, Resource, Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Graphics {
    /// sRGB colors by player slot; slots wrap when the palette is shorter than the player list.
    #[serde(deserialize_with = "colors")]
    pub player_colors: Vec<Color>,
    pub selection: SelectionStyle,
    pub health_bar: HealthBarStyle,
    pub terrain_detail: TerrainDetail,
    /// Optional local variants for the soldiers of a squad, keyed by its rules sprite path.
    #[serde(default)]
    squad_skins: BTreeMap<String, Vec<SquadSkin>>,
}

/// A single soldier sprite or horizontal idle strip.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SquadSkin {
    pub image: String,
    /// Full-color art drawn untinted, with this same-layout overlay tinted by the player color.
    /// Without it, the whole image is tinted.
    #[serde(default)]
    pub team_mask: Option<String>,
    #[serde(default)]
    pub idle: Option<SoldierIdle>,
    /// Frame height as a multiple of the soldier's cell height. The frame keeps its aspect
    /// ratio and may overhang the cell where it is transparent. Without it, the frame fits
    /// inside the cell.
    #[serde(default)]
    pub height: Option<f32>,
}

/// Consecutive equal-size frames, with the resting pose first.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SoldierIdle {
    pub frames: NonZeroU16,
    pub ticks_per_frame: NonZeroU16,
}

/// Selection and move feedback. Sizes are screen pixels; duration is in seconds.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SelectionStyle {
    #[serde(deserialize_with = "color")]
    pub color: Color,
    pub padding: f32,
    #[serde(deserialize_with = "color")]
    pub accepted_order_color: Color,
    #[serde(deserialize_with = "color")]
    pub blocked_order_color: Color,
    #[serde(deserialize_with = "color")]
    pub attack_order_color: Color,
    pub marker_radius: f32,
    pub marker_cross_size: f32,
    pub marker_duration: f64,
}

/// Bars above damaged or selected units. Sizes are screen pixels.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HealthBarStyle {
    #[serde(deserialize_with = "color")]
    pub full_color: Color,
    #[serde(deserialize_with = "color")]
    pub empty_color: Color,
    #[serde(deserialize_with = "color")]
    pub background_color: Color,
    /// Gap between the unit footprint and the bar.
    pub gap: f32,
}

/// Hysteresis thresholds in screen pixels per tile.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TerrainDetail {
    pub colors_below: f32,
    pub textures_at: f32,
}

impl Graphics {
    /// Parses and validates presentation settings.
    ///
    /// # Errors
    ///
    /// Returns an error for malformed RON, invalid colors, an empty palette, nonfinite sizes,
    /// negative padding, nonpositive marker sizes/duration, unordered detail thresholds, or
    /// invalid squad skins.
    pub fn from_ron(text: &str) -> Result<Self, BevyError> {
        let graphics: Self = ron::from_str(text)?;
        if graphics.player_colors.is_empty() {
            return Err("player_colors must not be empty".into());
        }
        let selection = &graphics.selection;
        if !selection.padding.is_finite() || selection.padding < 0.0 {
            return Err("selection.padding must be finite and nonnegative".into());
        }
        if !graphics.health_bar.gap.is_finite() || graphics.health_bar.gap < 0.0 {
            return Err("health_bar.gap must be finite and nonnegative".into());
        }
        for (field, value) in [
            (
                "selection.marker_radius",
                f64::from(selection.marker_radius),
            ),
            (
                "selection.marker_cross_size",
                f64::from(selection.marker_cross_size),
            ),
            ("selection.marker_duration", selection.marker_duration),
            (
                "terrain_detail.colors_below",
                f64::from(graphics.terrain_detail.colors_below),
            ),
            (
                "terrain_detail.textures_at",
                f64::from(graphics.terrain_detail.textures_at),
            ),
        ] {
            if !value.is_finite() || value <= 0.0 {
                return Err(format!("{field} must be finite and positive").into());
            }
        }
        if graphics.terrain_detail.colors_below >= graphics.terrain_detail.textures_at {
            return Err("terrain_detail.colors_below must be less than textures_at".into());
        }
        for (sprite, skins) in &graphics.squad_skins {
            if sprite.trim().is_empty() || skins.is_empty() {
                return Err("squad_skins entries need a sprite path and at least one skin".into());
            }
            if skins.iter().any(|skin| {
                skin.image.trim().is_empty()
                    || skin
                        .team_mask
                        .as_ref()
                        .is_some_and(|mask| mask.trim().is_empty())
            }) {
                return Err(
                    format!("squad_skins for {sprite:?} contains an empty image path").into(),
                );
            }
            if skins.iter().any(|skin| {
                skin.height
                    .is_some_and(|height| !height.is_finite() || height <= 0.0)
            }) {
                return Err(format!(
                    "squad_skins for {sprite:?} contains a nonpositive or nonfinite height"
                )
                .into());
            }
        }
        Ok(graphics)
    }

    /// Looks up the color for a player slot.
    #[must_use]
    pub fn player_color(&self, slot: u8) -> Color {
        self.player_colors[usize::from(slot) % self.player_colors.len()]
    }

    /// Returns the local skin pool for a squad's normal sprite path, if configured.
    #[must_use]
    pub fn squad_skins(&self, sprite: &str) -> &[SquadSkin] {
        self.squad_skins.get(sprite).map_or(&[], Vec::as_slice)
    }
}

fn srgb<E: Error>((r, g, b): (f32, f32, f32)) -> Result<Color, E> {
    if [r, g, b].iter().all(|value| (0.0..=1.0).contains(value)) {
        Ok(Color::srgb(r, g, b))
    } else {
        Err(E::custom(
            "sRGB components must be finite and between 0 and 1",
        ))
    }
}

fn color<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Color, D::Error> {
    srgb(<(f32, f32, f32)>::deserialize(deserializer)?)
}

fn colors<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<Color>, D::Error> {
    Vec::<(f32, f32, f32)>::deserialize(deserializer)?
        .into_iter()
        .map(srgb)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const BUNDLED: &str = include_str!("../../../assets/data/client.graphics.ron");

    #[test]
    fn bundled_graphics_preserve_palette_and_allow_slot_wrapping() {
        let graphics = Graphics::from_ron(BUNDLED).unwrap();
        assert_eq!(graphics.player_colors.len(), 8);
        assert_eq!(graphics.player_color(0), Color::srgb(0.20, 0.45, 0.90));
        assert_eq!(graphics.player_color(7), Color::srgb(0.90, 0.90, 0.90));
        assert_eq!(graphics.player_color(8), graphics.player_color(0));
    }

    #[test]
    fn rejects_invalid_graphics() {
        for (from, to) in [
            ("(0.20, 0.45, 0.90)", "(NaN, 0.45, 0.90)"),
            ("(0.20, 0.45, 0.90)", "(inf, 0.45, 0.90)"),
            ("(0.20, 0.45, 0.90)", "(-0.1, 0.45, 0.90)"),
            ("(0.20, 0.45, 0.90)", "(1.1, 0.45, 0.90)"),
            ("color: (0.95, 0.83, 0.45)", "color: (0.95, NaN, 0.45)"),
            ("padding: 4.0", "padding: -1.0"),
            ("padding: 4.0", "padding: NaN"),
            ("gap: 3.0", "gap: -1.0"),
            (
                "attack_order_color: (1.0, 0.55, 0.20)",
                "attack_order_color: (2.0, 0.55, 0.20)",
            ),
            ("marker_radius: 12.0", "marker_radius: 0.0"),
            ("marker_cross_size: 5.0", "marker_cross_size: inf"),
            ("marker_duration: 0.6", "marker_duration: -0.6"),
            ("marker_duration: 0.6", "marker_duration: NaN"),
            ("colors_below: 12.0", "colors_below: 0.0"),
            ("textures_at: 16.0", "textures_at: NaN"),
            ("textures_at: 16.0", "textures_at: 12.0"),
            ("textures_at: 16.0", "textures_at: 11.0"),
            ("padding: 4.0", "paddding: 4.0"),
            ("frames: 30", "frames: 0"),
            ("ticks_per_frame: 3", "ticks_per_frame: 0"),
            (
                r#"image: "textures/units/rifleman-card.png""#,
                r#"image: """#,
            ),
            (
                r#"team_mask: Some("textures/units/rifleman-card-team.png")"#,
                r#"team_mask: Some("")"#,
            ),
            ("height: Some(1.049)", "height: Some(0.0)"),
            ("height: Some(1.049)", "height: Some(-1.0)"),
            ("height: Some(1.049)", "height: Some(inf)"),
        ] {
            assert!(BUNDLED.contains(from));
            assert!(
                Graphics::from_ron(&BUNDLED.replace(from, to)).is_err(),
                "{to}"
            );
        }
        let start = BUNDLED.find('[').unwrap();
        let end = BUNDLED.find(']').unwrap();
        let empty_palette = format!("{}[]{}", &BUNDLED[..start], &BUNDLED[end + 1..]);
        assert!(
            Graphics::from_ron(&empty_palette)
                .unwrap_err()
                .to_string()
                .contains("player_colors must not be empty")
        );
        assert!(Graphics::from_ron("()").is_err());
    }

    #[test]
    fn squad_skins_are_optional_and_configured_for_bundled_riflemen() {
        let rifleman = "textures/units/soldier.png";
        let graphics = Graphics::from_ron(BUNDLED).unwrap();
        assert_eq!(graphics.squad_skins(rifleman).len(), 3);
        assert!(graphics.squad_skins("textures/units/scout.png").is_empty());

        let without_skins = BUNDLED.split_once("    squad_skins:").unwrap().0;
        let graphics = Graphics::from_ron(&format!("{without_skins})")).unwrap();
        assert!(graphics.squad_skins(rifleman).is_empty());
    }
}

//! Light worked out in advance. The engine's own materials work out every lamp, the moon, its shadow
//! and the relief of the stone for every dot of every picture, and on a phone that left three
//! pictures a second. Here the town is lit once, at each corner of its stones, as it is built.

use std::f32::consts::PI;

use bevy::{
    asset::embedded_asset,
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    reflect::TypePath,
    render::render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError},
    shader::ShaderRef,
};

pub const LAMPS: usize = 9;

#[derive(ShaderType, Clone, Copy, Debug, Default)]
pub struct Paint {
    pub glow: Vec4,
    sky: Vec4,
    moon: Vec4,
    moon_from: Vec4,
    lamp_at: [Vec4; LAMPS],
    lamp_light: [Vec4; LAMPS],
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
#[bind_group_data(Loose)]
pub struct Painted {
    #[uniform(0)]
    pub paint: Paint,
    #[texture(1)]
    #[sampler(2)]
    pub picture: Option<Handle<Image>>,
    #[texture(3)]
    #[sampler(4)]
    pub glow: Option<Handle<Image>>,
    pub mode: AlphaMode,
}

/// Whether it is loose cards, which are seen from behind as well.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Loose(bool);

impl From<&Painted> for Loose {
    fn from(p: &Painted) -> Self {
        Self(p.mode != AlphaMode::Opaque)
    }
}

impl Material for Painted {
    fn fragment_shader() -> ShaderRef {
        "embedded://hellrift3d/painted.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        self.mode
    }
    fn depth_bias(&self) -> f32 {
        // Light is put on after shade.
        if self.mode == AlphaMode::Add { 10.0 } else { 0.0 }
    }
    fn specialize(_: &MaterialPipeline, pipeline: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, key: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        if key.bind_group_data.0 {
            pipeline.primitive.cull_mode = None;
        }
        Ok(())
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
}

pub struct PaintedPlugin;

impl Plugin for PaintedPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "painted.wesl");
        app.add_plugins(MaterialPlugin::<Painted>::default());
    }
}

/// What a painted thing is, as the shader counts them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Lit,
    Light,
    Shade,
    Sky,
}

/// A lamp that stands still.
#[derive(Clone, Copy)]
pub struct Lamp {
    pub at: Vec3,
    /// What it gives a metre off.
    pub light: Vec3,
    pub range: f32,
    /// Whether it is a fire, and flickers.
    pub fire: bool,
}

/// Lumens as the engine counts them, as they come out in the picture at its usual exposure.
const EXPOSURE: f32 = 0.001_002;

impl Lamp {
    pub fn new(at: Vec3, color: Color, lumens: f32, range: f32, fire: bool) -> Self {
        Self { at, light: color.to_linear().to_vec3() * lumens / (4.0 * PI) * EXPOSURE / PI, range, fire }
    }
    /// The same strength in another colour.
    pub fn tint(&mut self, color: Color) {
        let to = color.to_linear().to_vec3();
        self.light = to * (self.light.max_element() / to.max_element().max(0.001));
    }
    fn on(&self, at: Vec3, out: Vec3) -> Vec3 {
        let to = self.at - at;
        let d2 = to.length_squared().max(0.2);
        let edge = (1.0 - d2 * d2 / self.range.powi(4)).max(0.0);
        self.light * (out.dot(to) / d2.sqrt()).max(0.0) * edge * edge / d2
    }
}

/// All the light there is.
#[derive(Resource, Clone)]
pub struct Lights {
    pub lamps: [Lamp; LAMPS],
    pub sky: Vec3,
    pub moon: Vec3,
    /// Towards the moon.
    pub moon_from: Vec3,
}

impl Lights {
    /// What falls on a place that faces `out`, and the share of it that is fire's. `moonlit` is how much
    /// of the moon reaches it, `open` how much of the sky.
    pub fn on(&self, at: Vec3, out: Vec3, moonlit: f32, open: f32) -> Vec4 {
        let still = self.sky * open + self.moon * out.dot(self.moon_from).max(0.0) * moonlit;
        let (mut all, mut fire) = (still, 0.0);
        for lamp in &self.lamps {
            let l = lamp.on(at, out) * (0.45 + 0.55 * open);
            all += l;
            fire += if lamp.fire { l.element_sum() } else { 0.0 };
        }
        all.extend(fire / all.element_sum().max(0.001))
    }

    pub fn paint(&self, glow: Vec3, kind: Kind) -> Paint {
        Paint {
            glow: glow.extend(kind as u32 as f32),
            sky: self.sky.extend(0.0),
            moon: self.moon.extend(0.0),
            moon_from: self.moon_from.extend(0.0),
            lamp_at: self.lamps.map(|l| l.at.extend(l.range.powi(-4))),
            lamp_light: self.lamps.map(|l| l.light.extend(0.0)),
        }
    }

    pub fn material(&self, picture: Option<Handle<Image>>, glow: Option<(Handle<Image>, f32)>, kind: Kind) -> Painted {
        let strength = glow.as_ref().map_or(0.0, |g| g.1);
        let mode = match kind {
            Kind::Light => AlphaMode::Add,
            Kind::Shade => AlphaMode::Blend,
            _ => AlphaMode::Opaque,
        };
        Painted { paint: self.paint(Vec3::splat(strength), kind), picture, glow: glow.map(|g| g.0), mode }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_falls_off_and_only_on_what_faces_it() {
        let lamp = Lamp::new(vec3(0.0, 2.0, 0.0), Color::WHITE, 330_000.0, 10.0, true);
        let lights = Lights { lamps: [lamp; LAMPS], sky: Vec3::splat(0.5), moon: Vec3::ONE, moon_from: Vec3::X };
        let floor = |x: f32| lights.on(vec3(x, 0.0, 0.0), Vec3::Y, 1.0, 1.0);
        assert!(floor(0.0).x > floor(2.0).x && floor(2.0).x > floor(6.0).x);
        assert_eq!(floor(11.0), vec4(0.5, 0.5, 0.5, 0.0));
        assert!(floor(0.0).w > 0.8 && floor(0.0).w <= 1.0);
        assert_eq!(lights.on(Vec3::ZERO, Vec3::NEG_Y, 1.0, 1.0).truncate(), Vec3::splat(0.5));
        assert_eq!(lights.on(vec3(0.0, 0.0, 20.0), Vec3::X, 0.0, 1.0).x, 0.5);
    }
}

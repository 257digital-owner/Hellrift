//! Solid figures, bent by the graphics chip. Every model is handed over once; after that a frame only
//! says where its joints are, so a hall full of finely made figures costs hardly more than one.
//! `solid.rs` can still do the same corner by corner, for browsers that will not take these shaders.

use macroquad::miniquad::{
    Bindings, BlendFactor, BlendState, BlendValue, BufferId, BufferLayout, BufferSource, BufferType, BufferUsage, Comparison, CullFace, Equation, FrontFaceOrder,
    PassAction, Pipeline, PipelineParams, RenderPass, ShaderMeta, ShaderSource, TextureId, UniformBlockLayout, UniformDesc, UniformType, UniformsSource, VertexAttribute,
    VertexFormat,
};
use macroquad::prelude::{Color, Mat4, Vec2};
use macroquad::window::get_internal_gl;

/// Four numbers for each of three rows, for every joint there is.
pub const ROWS: usize = crate::solid::JOINTS * 3;

const BENT: &str = "#version 100
attribute vec3 place; attribute vec2 paint; attribute vec3 way; attribute vec4 joint; attribute vec4 share;
uniform mat4 Projection; uniform vec4 Joints[78]; uniform vec4 Feet; uniform vec4 Deep; uniform vec4 Tint; uniform highp vec4 Screen;
varying highp vec2 uv; varying highp vec4 tint; varying highp vec4 nd; varying highp vec2 at; varying highp vec2 wp;
void main() {
  ivec4 j = ivec4(joint + 0.5) * 3; vec4 s = share / 255.0;
  vec4 a = Joints[j.x] * s.x + Joints[j.y] * s.y + Joints[j.z] * s.z + Joints[j.w] * s.w;
  vec4 b = Joints[j.x + 1] * s.x + Joints[j.y + 1] * s.y + Joints[j.z + 1] * s.z + Joints[j.w + 1] * s.w;
  vec4 c = Joints[j.x + 2] * s.x + Joints[j.y + 2] * s.y + Joints[j.z + 2] * s.z + Joints[j.w + 2] * s.w;
  vec4 o = vec4(place, 1.0); vec3 p = vec3(dot(a, o), dot(b, o), dot(c, o));
  vec3 n = vec3(dot(a.xyz, way), dot(b.xyz, way), dot(c.xyz, way));
  // Feet: where it stands, and how large. Deep: how far down one looks, what fits in the picture, how near it is, the flash of a blow.
  vec3 on = vec3(p.x * Feet.z, (p.z * Deep.x - p.y) * Feet.w, (p.y * Deep.x + p.z) * Feet.w * Deep.y);
  gl_Position = Projection * vec4(on + vec3(Feet.xy, Deep.z), 1.0);
  uv = paint + vec2(0.0, Deep.w); tint = Tint; nd = vec4(n.x, n.y * 0.8253 - n.z * 0.5646, Feet.xy);
  at = Feet.xy * Screen.zw; wp = on.xy;
}";

const LAID: &str = "#version 100
attribute vec3 place; attribute vec2 paint; attribute vec3 way; attribute vec4 joint; attribute vec4 share;
uniform mat4 Projection; uniform vec4 Joints[78]; uniform vec4 Feet; uniform vec4 Deep; uniform vec4 Tint;
varying lowp vec4 tint;
void main() {
  ivec4 j = ivec4(joint + 0.5) * 3; vec4 s = share / 255.0; vec4 o = vec4(place, 1.0);
  vec3 p = vec3(dot(Joints[j.x] * s.x + Joints[j.y] * s.y + Joints[j.z] * s.z + Joints[j.w] * s.w, o),
    dot(Joints[j.x + 1] * s.x + Joints[j.y + 1] * s.y + Joints[j.z + 1] * s.z + Joints[j.w + 1] * s.w, o),
    dot(Joints[j.x + 2] * s.x + Joints[j.y + 2] * s.y + Joints[j.z + 2] * s.z + Joints[j.w + 2] * s.w, o));
  // Deep, for a shadow: how far it leans across and down the floor for every pixel of height.
  vec2 to = Feet.xy + vec2(p.x * Feet.z, p.z * Feet.w * 0.82) + Deep.xy * max(p.y, 0.0) * Feet.w;
  gl_Position = Projection * vec4(to, Deep.z, 1.0); tint = Tint + 0.0 * (way.x + paint.x);
}";

#[repr(C)]
pub struct Corner {
    pub place: [f32; 3],
    pub paint: [f32; 2],
    pub way: [f32; 3],
    pub joint: [u8; 4],
    pub share: [u8; 4],
}

/// Everything about one figure that changes from frame to frame, in the order the shaders are told it.
#[repr(C)]
#[derive(Clone, Copy)]
struct Terms {
    projection: [[f32; 4]; 4],
    joints: [[f32; 4]; ROWS],
    feet: [f32; 4],
    deep: [f32; 4],
    tint: [f32; 4],
    screen: [f32; 4],
    here: [f32; 4],
    fine: [f32; 4],
}

/// The shaders, ready for use.
pub struct Mould {
    /// For pictures whose first row is at the top, and for the screen itself, where it is at the bottom.
    solid: [Pipeline; 2],
    laid: Pipeline,
}

impl Mould {
    /// `lit` is the shader that lights a solid surface.
    pub fn new(lit: &str, dark: &str) -> Option<Self> {
        use UniformType::{Float1, Float4, Mat4};
        // SAFETY: nothing else holds the drawing context here, and it is let go at once.
        let ctx = unsafe { get_internal_gl() }.quad_context;
        let meta = |images: &[&str]| ShaderMeta {
            images: images.iter().map(|i| (*i).to_owned()).collect(),
            uniforms: UniformBlockLayout {
                uniforms: vec![
                    UniformDesc::new("Projection", Mat4), UniformDesc::new("Joints", Float4).array(ROWS), UniformDesc::new("Feet", Float4), UniformDesc::new("Deep", Float4),
                    UniformDesc::new("Tint", Float4), UniformDesc::new("Screen", Float4), UniformDesc::new("Here", Float4), UniformDesc::new("Fine", Float1),
                ],
            },
        };
        let mut shader = |vertex, fragment, images: &[&str]| match ctx.new_shader(ShaderSource::Glsl { vertex, fragment }, meta(images)) {
            Ok(s) => Some(s),
            Err(e) => {
                println!("figures are bent corner by corner here: {e:?}");
                None
            }
        };
        let (solid, laid) = (shader(BENT, lit, &["Texture", "Light", "Grain"])?, shader(LAID, dark, &[])?);
        let attributes = [
            VertexAttribute::new("place", VertexFormat::Float3), VertexAttribute::new("paint", VertexFormat::Float2), VertexAttribute::new("way", VertexFormat::Float3),
            VertexAttribute::new("joint", VertexFormat::Byte4), VertexAttribute::new("share", VertexFormat::Byte4),
        ];
        let over = Some(BlendState::new(Equation::Add, BlendFactor::One, BlendFactor::OneMinusValue(BlendValue::SourceAlpha)));
        let mut pipeline = |shader, cull_face, front_face_order, depth_test| {
            let params = PipelineParams { cull_face, front_face_order, depth_test, depth_write: true, color_blend: over, ..Default::default() };
            ctx.new_pipeline(&[BufferLayout::default()], &attributes, shader, params)
        };
        Some(Self {
            solid: [FrontFaceOrder::Clockwise, FrontFaceOrder::CounterClockwise].map(|o| pipeline(solid, CullFace::Back, o, Comparison::LessOrEqual)),
            laid: pipeline(laid, CullFace::Nothing, FrontFaceOrder::CounterClockwise, Comparison::Less),
        })
    }
}

/// A model as the graphics chip keeps it.
pub struct Flesh {
    corners: BufferId,
    faces: BufferId,
    count: i32,
}

impl Flesh {
    pub fn new(corners: &[Corner], faces: &[u16]) -> Self {
        // SAFETY: as above.
        let ctx = unsafe { get_internal_gl() }.quad_context;
        Self {
            corners: ctx.new_buffer(BufferType::VertexBuffer, BufferUsage::Immutable, BufferSource::slice(corners)),
            faces: ctx.new_buffer(BufferType::IndexBuffer, BufferUsage::Immutable, BufferSource::slice(faces)),
            count: faces.len() as i32,
        }
    }
}

impl Drop for Flesh {
    fn drop(&mut self) {
        // SAFETY: as above.
        let ctx = unsafe { get_internal_gl() }.quad_context;
        ctx.delete_buffer(self.corners);
        ctx.delete_buffer(self.faces);
    }
}

/// Where figures are being drawn, and by what light.
#[derive(Clone)]
pub struct Place {
    pub pass: Option<RenderPass>,
    pub projection: Mat4,
    /// The size of the screen, and one over it.
    pub screen: [f32; 4],
    /// The light, and the grain of rough surfaces. A menu has no light of its own to look up.
    pub light: Option<TextureId>,
    pub grain: TextureId,
    /// A light that is the same everywhere, and how far it takes the place of the other.
    pub here: [f32; 4],
    /// Nothing drawn before is in the way.
    pub fresh: bool,
}

struct One {
    corners: BufferId,
    faces: BufferId,
    count: i32,
    paint: Option<TextureId>,
    terms: Terms,
}

/// How one of them is to stand there.
pub struct Stand {
    pub joints: [[f32; 4]; ROWS],
    pub feet: Vec2,
    /// Screen pixels to one unit of the model.
    pub size: Vec2,
    pub deep: [f32; 4],
    pub tint: Color,
}

/// Figures waiting to be drawn together.
pub struct Crowd {
    place: Place,
    waiting: Vec<One>,
}

impl Crowd {
    pub fn new(place: Place) -> Self {
        Self { place, waiting: Vec::new() }
    }

    /// `paint` is what it is painted with, or nothing for its shadow.
    pub fn add(&mut self, m: &Flesh, paint: Option<TextureId>, s: &Stand) {
        let c = s.tint;
        let terms = Terms {
            projection: self.place.projection.to_cols_array_2d(),
            joints: s.joints,
            feet: [s.feet.x, s.feet.y, s.size.x, s.size.y],
            deep: s.deep,
            tint: [c.r, c.g, c.b, c.a],
            screen: self.place.screen,
            here: self.place.here,
            fine: [0.22, 0.0, 0.0, 0.0],
        };
        self.waiting.push(One { corners: m.corners, faces: m.faces, count: m.count, paint, terms });
    }

    pub fn flush(&mut self, mould: &Mould) {
        if self.waiting.is_empty() {
            return;
        }
        crate::art::flush();
        // SAFETY: as above.
        let mut gl = unsafe { get_internal_gl() };
        // Whatever was drawn before this comes first.
        gl.flush();
        let ctx = gl.quad_context;
        let fresh = std::mem::take(&mut self.place.fresh);
        ctx.begin_pass(self.place.pass, if fresh { PassAction::Clear { color: None, depth: Some(1.0), stencil: None } } else { PassAction::Nothing });
        let p = self.place.projection.to_cols_array_2d();
        let solid = &mould.solid[usize::from(p[0][0] * p[1][1] < 0.0)];
        let mut painted = None;
        for one in self.waiting.drain(..) {
            if painted != Some(one.paint.is_some()) {
                painted = Some(one.paint.is_some());
                ctx.apply_pipeline(if one.paint.is_some() { solid } else { &mould.laid });
            }
            let images = one.paint.map_or(Vec::new(), |t| vec![t, self.place.light.unwrap_or(t), self.place.grain]);
            ctx.apply_bindings(&Bindings { vertex_buffers: vec![one.corners], index_buffer: one.faces, images });
            ctx.apply_uniforms(UniformsSource::table(&one.terms));
            ctx.draw(0, one.count, 1);
        }
        ctx.end_render_pass();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shaders_are_told_as_much_as_they_ask_for() {
        // The length of the list of joints is written out in the shaders.
        for s in [BENT, LAID] {
            assert!(s.contains(&format!("Joints[{ROWS}]")));
        }
        assert_eq!(std::mem::size_of::<Corner>(), 40);
        assert_eq!(std::mem::size_of::<Terms>(), (4 + ROWS + 6) * 16);
        // Every phone has room for this many.
        assert!(4 + ROWS + 6 <= 128);
    }
}

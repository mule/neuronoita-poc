//! The new look: materials, glow and soft light. It works on miniquad, which
//! macroquad sits on, because it needs its own shaders and targets.
//!
//! One picture goes through these passes: smoothed liquids, particles, light
//! sources, light spreading in rings, the scene, glow, screen colours.
mod materials;
mod scene;
mod shaders;

use macroquad::miniquad::{self as mq, *};
use macroquad::prelude::{RenderTarget, Texture2D, get_internal_gl, render_target};
use scene::{ART, CELLS};
use shaders as sh;
use viewer::{
    art,
    effects::{Dot, Kind},
};

pub use scene::{Figures, Look, SLOTS, Slot, pick, picture_size};

/// Rings of light. Each reaches four times as far as the one before.
const RINGS: usize = 6;
/// Halvings of the picture for the glow.
const GLOWS: usize = 6;
/// Light is also worked out for a few rows below the picture.
const LIT: (u32, u32) = (640, 384);
const MAX_DOTS: usize = 6000;
/// The art's picture: the wall, metal and signs below each other, and the city
/// to the right of them. One picture leaves a texture free for others.
const SHEET: (u32, u32) = (ART.0 + art::CITY.0 as u32, art::CITY.1 as u32);
const _: () = assert!(SHEET.1 == 3 * ART.1);
/// The scene without characters is drawn at this size.
const STILL: (u32, u32) = ART;

type Ctx<'a> = &'a mut dyn RenderingBackend;

/// Uniforms: time, scale and whether there is haze, then one row for each
/// figure.
type Uniforms = [[f32; 4]; 1 + SLOTS];

#[derive(Clone, Copy)]
#[repr(C)]
struct Vertex {
    pos: [f32; 2],
    tex: [f32; 2],
    colour: [f32; 4],
    kind: f32,
}

/// Macroquad's own renderer, with everything that macroquad collected drawn.
/// Drop the result before anything of macroquad's is made, changed or dropped:
/// that takes the renderer again, and there may be only one reference to it.
fn renderer<'a>() -> Ctx<'a> {
    // Sound: macroquad runs while this program's own code does, on one thread,
    // and all callers keep to the rule above.
    unsafe {
        get_internal_gl().flush();
        get_internal_gl().quad_context
    }
}

struct Target {
    pass: RenderPass,
    tex: TextureId,
    size: (u32, u32),
}

fn target_as_is(ctx: Ctx, w: u32, h: u32) -> Target {
    let tex = ctx.new_render_texture(TextureParams {
        width: w,
        height: h,
        format: TextureFormat::RGBA16F,
        min_filter: FilterMode::Linear,
        mag_filter: FilterMode::Linear,
        wrap: TextureWrap::Clamp,
        ..Default::default()
    });
    Target {
        pass: ctx.new_render_pass(tex, None),
        tex,
        size: (w, h),
    }
}

/// A light picture that starts out black.
fn target(ctx: Ctx, w: u32, h: u32) -> Target {
    let target = target_as_is(ctx, w, h);
    ctx.begin_pass(Some(target.pass), PassAction::clear_color(0., 0., 0., 0.));
    ctx.end_render_pass();
    target
}

fn halvings(ctx: Ctx, (w, h): (u32, u32), from: u32, count: usize) -> Vec<Target> {
    (from..from + count as u32)
        .map(|i| target(ctx, (w >> i).max(1), (h >> i).max(1)))
        .collect()
}

fn upload(ctx: Ctx, w: u32, h: u32, bytes: &[u8]) -> TextureId {
    let tex = ctx.new_texture_from_rgba8(w as u16, h as u16, bytes);
    ctx.texture_set_filter(tex, FilterMode::Nearest, MipmapFilterMode::None);
    tex
}

/// What to tell someone whose graphics card refuses a shader.
fn complaint(name: &str, error: &ShaderError) -> String {
    let (part, text) = match error {
        ShaderError::CompilationError {
            shader_type,
            error_message,
        } => (format!("{shader_type:?} part"), error_message.clone()),
        ShaderError::LinkError(text) => ("linking".into(), text.clone()),
        ShaderError::FFINulError(e) => ("text".into(), e.to_string()),
    };
    let text = text.trim_end();
    format!("Shader error in \"{name}\", {part}:\n{text}\nStart with --plain to play without it.")
}

/// One shader with its textures and the number of its uniforms.
struct Recipe<'a> {
    name: &'a str,
    fragment: &'a str,
    images: &'a [&'a str],
    uniforms: usize,
    blend: Option<BlendState>,
}

fn pipeline(ctx: Ctx, recipe: Recipe) -> Result<(Pipeline, ShaderId), String> {
    let dots = recipe.name.starts_with("dots");
    let vertex = if dots { sh::DOT_VERTEX } else { sh::VERTEX };
    let colour = |[r, g, b]: [f32; 3]| format!("vec3({r:?},{g:?},{b:?})");
    let fragment = format!(
        "{}
const int SLOTS={SLOTS}, INDOORS={};
const vec3 SKY_TOP={}, SKY_LOW={}, ABOVE={};
uniform vec4 u[{}];
{}{}",
        sh::HEAD,
        art::INDOORS,
        colour(sh::SKY[0]),
        colour(sh::SKY[1]),
        colour(sh::ABOVE),
        recipe.uniforms.max(1),
        sh::COMMON,
        recipe.fragment
    );
    let uniforms = match recipe.uniforms {
        0 => vec![],
        n => vec![UniformDesc::new("u", UniformType::Float4).array(n)],
    };
    let meta = ShaderMeta {
        images: recipe.images.iter().map(|s| s.to_string()).collect(),
        uniforms: UniformBlockLayout { uniforms },
    };
    let source = ShaderSource::Glsl {
        vertex,
        fragment: &fragment,
    };
    let shader = ctx
        .new_shader(source, meta)
        .map_err(|e| complaint(recipe.name, &e))?;
    let layout = [
        VertexAttribute::new("pos", VertexFormat::Float2),
        VertexAttribute::new("tex", VertexFormat::Float2),
        VertexAttribute::new("colour", VertexFormat::Float4),
        VertexAttribute::new("kind", VertexFormat::Float1),
    ];
    let params = PipelineParams {
        color_blend: recipe.blend,
        alpha_blend: recipe.blend,
        ..Default::default()
    };
    let layout = if dots { &layout[..] } else { &layout[..1] };
    let pipe = ctx.new_pipeline(&[BufferLayout::default()], layout, shader, params);
    Ok((pipe, shader))
}

/// Graphics card time, read back a few frames later so that nothing waits.
struct Timer {
    ring: [[u32; 2]; 5],
    used: [[bool; 2]; 5],
    at: usize,
}
const TIME_ELAPSED: u32 = 0x88BF;
const QUERY_RESULT: u32 = 0x8866;
const QUERY_READY: u32 = 0x8867;
const MAJOR_VERSION: u32 = 0x821B;
const MINOR_VERSION: u32 = 0x821C;
const EXTENSIONS: u32 = 0x1F03;
const EXTENSION_COUNT: u32 = 0x821D;

/// One number that OpenGL knows, or 0 if it does not know the name.
fn number(name: u32) -> i32 {
    let mut value = 0;
    // Sound: every name used in this file has one value.
    unsafe { mq::gl::glGetIntegerv(name, &mut value) };
    value
}

/// Whether timers are there. Miniquad stops the program if a function that it
/// did not find is called, so this comes before any other call about timers.
/// `extension` is asked only from OpenGL 3.0, which first had the list.
fn has_timers(version: (i32, i32), extension: impl FnOnce(&str) -> bool) -> bool {
    version >= (3, 3) || version >= (3, 0) && extension("GL_ARB_timer_query")
}

fn has_extension(name: &str) -> bool {
    (0..number(EXTENSION_COUNT)).any(|i| {
        // Sound: OpenGL returns null or a text that it keeps and ends with 0.
        unsafe {
            let text = mq::gl::glGetStringi(EXTENSIONS, i as u32);
            !text.is_null() && std::ffi::CStr::from_ptr(text.cast()).to_bytes() == name.as_bytes()
        }
    })
}

impl Timer {
    /// None if the card has no timers.
    fn new() -> Option<Self> {
        let version = (number(MAJOR_VERSION), number(MINOR_VERSION));
        if !has_timers(version, has_extension) {
            return None;
        }
        let mut ring = [[0; 2]; 5];
        for slot in &mut ring {
            // Sound: room for exactly two names.
            unsafe { mq::gl::glGenQueries(2, slot.as_mut_ptr()) };
        }
        Some(Self {
            ring,
            used: [[false; 2]; 5],
            at: 0,
        })
    }

    /// Milliseconds of an older frame's picture and of its still.
    fn next(&mut self) -> [Option<f64>; 2] {
        self.at = (self.at + 1) % self.ring.len();
        let used = std::mem::take(&mut self.used[self.at]);
        [0, 1].map(|i| {
            if !used[i] {
                return None;
            }
            let (query, mut ready, mut ns) = (self.ring[self.at][i], 0, 0u64);
            // Sound: the query has ended, and each result is one number. A
            // late one is left out, because asking for it would wait.
            unsafe {
                mq::gl::glGetQueryObjectiv(query, QUERY_READY, &mut ready);
                if ready == 0 {
                    return None;
                }
                mq::gl::glGetQueryObjectui64v(query, QUERY_RESULT, &mut ns);
            }
            Some(ns as f64 / 1e6)
        })
    }
    fn start(&mut self, i: usize) {
        self.used[self.at][i] = true;
        // Sound: the two parts of a frame never overlap.
        unsafe { mq::gl::glBeginQuery(TIME_ELAPSED, self.ring[self.at][i]) };
    }
    fn stop(&mut self) {
        // Sound: follows `start`.
        unsafe { mq::gl::glEndQuery(TIME_ELAPSED) };
    }
}

impl Drop for Timer {
    fn drop(&mut self) {
        for slot in &self.ring {
            // Sound: exactly two names, made in `new`.
            unsafe { mq::gl::glDeleteQueries(2, slot.as_ptr()) };
        }
    }
}

struct Pipelines {
    field: Pipeline,
    emit: Pipeline,
    halve: Pipeline,
    fill: Pipeline,
    ring: Pipeline,
    scene: Pipeline,
    up: Pipeline,
    grade: Pipeline,
    shine: Pipeline,
    smoke: Pipeline,
    /// To give back at the end.
    all: Vec<(Pipeline, ShaderId)>,
}

impl Pipelines {
    fn new(ctx: Ctx) -> Result<Self, String> {
        let blend = |to| Some(BlendState::new(Equation::Add, BlendFactor::One, to));
        let sum = blend(BlendFactor::One);
        let over = blend(BlendFactor::OneMinusValue(BlendValue::SourceAlpha));
        let mut all = Vec::new();
        let mut make = |name, fragment, images: &[&str], uniforms, blend| {
            let recipe = Recipe {
                name,
                fragment,
                images,
                uniforms,
                blend,
            };
            let made = pipeline(ctx, recipe)?;
            all.push(made);
            Ok::<_, String>(made.0)
        };
        let lights = ["cells", "field", "art", "chars", "smoke", "lights"];
        let picture = [
            "cells", "field", "light", "art", "artn", "chars", "add", "smoke", "prev", "fill",
            "fill2",
        ];
        Ok(Self {
            field: make("field", sh::FIELD, &["cells", "old"], 1, None)?,
            emit: make("emit", sh::EMIT, &lights, 1 + SLOTS, None)?,
            halve: make("halve", sh::HALVE, &["src"], 1, None)?,
            fill: make("fill", sh::FILL, &["light", "cells"], 0, None)?,
            ring: make("ring", sh::CASCADE, &["scene", "upper"], 2, None)?,
            scene: make("scene", sh::SCENE, &picture, 1 + SLOTS, None)?,
            up: make("glow", sh::BLUR_UP, &["src"], 1, sum)?,
            grade: make("grade", sh::GRADE, &["hdr", "bloom"], 1, None)?,
            shine: make("dots that shine", sh::DOT, &[], 0, sum)?,
            smoke: make("dots of smoke", sh::DOT, &[], 0, over)?,
            all,
        })
    }
}

/// Does this card run the new look? If not, says why. It is tried with a small
/// shader and picture: the version a window reports is often just the one that
/// it asked for.
pub fn able() -> Result<(), String> {
    let needed = (2 * LIT.0).max(SHEET.0);
    let largest = largest();
    if largest < needed {
        return Err(format!(
            "it needs pictures {needed} pixels wide, and this takes {largest}"
        ));
    }
    let ctx = renderer();
    let version = ctx.info().gl_version_string;
    let source = ShaderSource::Glsl {
        vertex: sh::VERTEX,
        fragment: sh::TRIAL,
    };
    let meta = ShaderMeta {
        images: vec![],
        uniforms: UniformBlockLayout { uniforms: vec![] },
    };
    match ctx.new_shader(source, meta) {
        Ok(shader) => ctx.delete_shader(shader),
        Err(_) => {
            return Err(format!(
                "it needs OpenGL 3.3 shaders, and this is {version}"
            ));
        }
    }
    let trial = target_as_is(ctx, 4, 4);
    ctx.begin_pass(Some(trial.pass), PassAction::Nothing);
    // Sound: only asks about the picture that was just bound.
    let whole = unsafe { mq::gl::glCheckFramebufferStatus(FRAMEBUFFER) } == FRAMEBUFFER_COMPLETE;
    ctx.end_render_pass();
    ctx.delete_render_pass(trial.pass);
    if whole {
        Ok(())
    } else {
        Err(format!(
            "it cannot draw light pictures, and this is {version}"
        ))
    }
}
const FRAMEBUFFER: u32 = 0x8D40;
const FRAMEBUFFER_COMPLETE: u32 = 0x8CD5;

/// Largest side of a texture.
fn largest() -> u32 {
    number(0x0D33).max(0) as u32
}

pub struct Gpu {
    quad: BufferId,
    quad_index: BufferId,
    dots: BufferId,
    dots_index: BufferId,
    pipes: Pipelines,
    art: TextureId,
    artn: TextureId,
    chars: TextureId,
    chars_size: (usize, usize),
    cells: TextureId,
    field: [Target; 2],
    add: Target,
    smoke: Target,
    /// Light that is not seen itself.
    lights: Target,
    /// Stands in for these three when there are none.
    nothing: Target,
    emit: Vec<Target>,
    rings: Vec<Target>,
    fill: Vec<Target>,
    /// This picture and the last one, which water and wet metal mirror.
    scene: [Target; 2],
    glow: Vec<Target>,
    /// The same for the scene without characters.
    still: [Target; 2],
    out: RenderTarget,
    timer: Option<Timer>,
    /// What the last picture showed.
    uniforms: Uniforms,
    tick: Option<u64>,
    /// The lamps that the signs' picture shows.
    lamps: Vec<game::Lamp>,
    /// The lamps whose boards are on the wall. None before the first picture.
    boards: Option<Vec<game::Lamp>>,
    /// Particles, haze, rain and the lens. `VIEWER_EFFECTS=off` leaves them out.
    effects: bool,
    tones: Vec<u8>,
    bytes: Vec<u8>,
    particles: Vec<Dot>,
    vertices: Vec<Vertex>,
    largest: u32,
}

impl Gpu {
    /// `world` is the scene at tick 0, whose metal gets its own art. The error
    /// is ready to be shown. `timed` measures the graphics card if it can.
    pub fn new(world: &sim::World, timed: bool) -> Result<Self, String> {
        // Macroquad makes this one, so before `ctx`.
        let out = render_target(1, 1);
        let ctx = renderer();
        let pipes = Pipelines::new(ctx)?;
        let corners: [f32; 8] = [-1., -1., 1., -1., 1., 1., -1., 1.];
        let fixed = BufferUsage::Immutable;
        let index: Vec<u16> = (0..MAX_DOTS as u16)
            .flat_map(|i| [0, 1, 2, 0, 2, 3].map(|k| i * 4 + k))
            .collect();
        // Room for the wall and the signs, which `draw` paints.
        let metal = materials::metal(world);
        let mut sheet = vec![[0; 4]; (SHEET.0 * SHEET.1) as usize];
        let rows = metal.colour.as_chunks::<4>().0.chunks(ART.0 as usize);
        let lines = sheet.chunks_mut(SHEET.0 as usize);
        for (line, row) in lines.skip(ART.1 as usize).zip(rows) {
            line[..row.len()].copy_from_slice(row);
        }
        let city = art::city();
        let lines = sheet.chunks_mut(SHEET.0 as usize);
        for (line, row) in lines.zip(city.chunks(art::CITY.0)) {
            line[ART.0 as usize..].copy_from_slice(row);
        }
        let mut surface = vec![0; metal.surface.len()];
        surface.extend(metal.surface);
        surface.resize((ART.0 * SHEET.1 * 4) as usize, 0);
        let cells = vec![0; (CELLS.0 * CELLS.1 * 4) as usize];
        Ok(Self {
            quad: ctx.new_buffer(
                BufferType::VertexBuffer,
                fixed,
                BufferSource::slice(&corners),
            ),
            quad_index: ctx.new_buffer(
                BufferType::IndexBuffer,
                fixed,
                BufferSource::slice(&index[..6]),
            ),
            dots: ctx.new_buffer(
                BufferType::VertexBuffer,
                BufferUsage::Stream,
                BufferSource::empty::<Vertex>(MAX_DOTS * 4),
            ),
            dots_index: ctx.new_buffer(BufferType::IndexBuffer, fixed, BufferSource::slice(&index)),
            pipes,
            art: upload(ctx, SHEET.0, SHEET.1, sheet.as_flattened()),
            artn: upload(ctx, ART.0, SHEET.1, &surface),
            chars: upload(ctx, 1, 1, &[0; 4]),
            chars_size: (1, 1),
            cells: upload(ctx, CELLS.0, CELLS.1, &cells),
            field: [(); 2].map(|_| target(ctx, CELLS.0, CELLS.1)),
            add: target(ctx, ART.0, ART.1),
            smoke: target(ctx, ART.0, ART.1),
            lights: target(ctx, ART.0, ART.1),
            nothing: target(ctx, 1, 1),
            emit: halvings(ctx, LIT, 0, RINGS),
            rings: (0..RINGS)
                .map(|_| target(ctx, 2 * LIT.0, 2 * LIT.1))
                .collect(),
            fill: halvings(ctx, LIT, 0, 6),
            scene: [(); 2].map(|_| target(ctx, 1, 1)),
            glow: halvings(ctx, (1, 1), 1, GLOWS),
            still: [(); 2].map(|_| target(ctx, STILL.0, STILL.1)),
            out,
            timer: timed.then(Timer::new).flatten(),
            uniforms: [[0.; 4]; 1 + SLOTS],
            tick: None,
            lamps: Vec::new(),
            boards: None,
            effects: std::env::var_os("VIEWER_EFFECTS").is_none_or(|v| v != "off"),
            tones: scene::tones(),
            bytes: cells,
            particles: Vec::new(),
            vertices: Vec::with_capacity(MAX_DOTS * 4),
            largest: largest(),
        })
    }

    /// The finished picture. Row 0 is the top.
    pub fn picture(&self) -> &Texture2D {
        &self.out.texture
    }

    fn resize(&mut self, size: (u32, u32)) {
        if self.scene[0].size == size {
            return;
        }
        let ctx = renderer();
        for t in self.scene.iter().chain(&self.glow) {
            // Also deletes the texture.
            ctx.delete_render_pass(t.pass);
        }
        self.scene = [(); 2].map(|_| target(ctx, size.0, size.1));
        self.glow = halvings(ctx, size, 1, GLOWS);
        // Macroquad makes the new one and drops the old, so `ctx` ends here.
        self.out = render_target(size.0, size.1);
    }

    fn run(
        &self,
        ctx: Ctx,
        (pipe, to): (&Pipeline, RenderPass),
        images: &[TextureId],
        uniforms: &[[f32; 4]],
    ) {
        ctx.begin_pass(Some(to), PassAction::Nothing);
        ctx.apply_pipeline(pipe);
        ctx.apply_bindings_from_slice(&[self.quad], self.quad_index, images);
        if !uniforms.is_empty() {
            ctx.apply_uniforms_from_bytes(uniforms.as_ptr().cast(), size_of_val(uniforms));
        }
        ctx.draw(0, 6, 1);
        ctx.end_render_pass();
    }

    fn halve(&self, ctx: Ctx, from: &Target, to: &Target) {
        let d = [0.5 / from.size.0 as f32, 0.5 / from.size.1 as f32, 0., 0.];
        self.run(ctx, (&self.pipes.halve, to.pass), &[from.tex], &[d]);
    }

    /// Particles, smoke first because it is drawn into its own picture.
    fn particles(&mut self, ctx: Ctx) {
        self.vertices.clear();
        let count = scene::room(&self.particles, MAX_DOTS);
        for (i, &count) in count.iter().enumerate() {
            let of = |dot: &&Dot| scene::picture_of(dot.kind) == i;
            for dot in self.particles.iter().filter(of).take(count) {
                let kind = match dot.kind {
                    Kind::Spark => 0.,
                    Kind::Glow | Kind::Light => 0.5,
                    Kind::Smoke(shape) => 1. + shape,
                };
                for (u, v) in [(0., 0.), (1., 0.), (1., 1.), (0., 1.)] {
                    let place = |at: f32, k: f32| at + (k * 2. - 1.) * dot.half;
                    self.vertices.push(Vertex {
                        pos: [place(dot.at.0, u), place(dot.at.1, v)],
                        tex: [u, v],
                        colour: dot.colour,
                        kind,
                    });
                }
            }
        }
        if !self.vertices.is_empty() {
            ctx.buffer_update(self.dots, BufferSource::slice(&self.vertices));
        }
        let count = count.map(|n| n as i32);
        for (pipe, to, first, count) in [
            (&self.pipes.smoke, self.smoke.pass, 0, count[0]),
            (&self.pipes.shine, self.add.pass, count[0], count[1]),
            (
                &self.pipes.shine,
                self.lights.pass,
                count[0] + count[1],
                count[2],
            ),
        ] {
            ctx.begin_pass(Some(to), PassAction::clear_color(0., 0., 0., 0.));
            if count > 0 {
                ctx.apply_pipeline(pipe);
                ctx.apply_bindings_from_slice(&[self.dots], self.dots_index, &[]);
                ctx.draw(first * 6, count * 6, 1);
            }
            ctx.end_render_pass();
        }
    }

    /// Spread the light of the scene: `lights` and all that shines in cells,
    /// signs and figures. `smoke` dims it.
    fn light(&self, ctx: Ctx, uniforms: &Uniforms, smoke: &Target, lights: &Target) {
        let pipes = &self.pipes;
        let images = [
            self.cells,
            self.field[0].tex,
            self.art,
            self.chars,
            smoke.tex,
            lights.tex,
        ];
        self.run(ctx, (&pipes.emit, self.emit[0].pass), &images, uniforms);
        for pair in self.emit.windows(2) {
            self.halve(ctx, &pair[0], &pair[1]);
        }
        for i in (0..RINGS).rev() {
            let far = 4f32.powi(i as i32);
            // One level finer than the step length keeps shadow edges.
            let fine = i.saturating_sub(1);
            let steps = (far / (1 << fine) as f32).clamp(2., 48.);
            // The outermost ring reads no other. Any texture will do.
            let upper = self.rings.get(i + 1).unwrap_or(&self.emit[0]).tex;
            let numbers = [
                [i as f32, (far - 1.) / 3., far, steps],
                [RINGS as f32 - 1., 0., 0., 0.],
            ];
            let images = [self.emit[fine].tex, upper];
            self.run(ctx, (&pipes.ring, self.rings[i].pass), &images, &numbers);
        }
        let images = [self.rings[0].tex, self.cells];
        self.run(ctx, (&pipes.fill, self.fill[0].pass), &images, &[]);
        for pair in self.fill.windows(2) {
            self.halve(ctx, &pair[0], &pair[1]);
        }
    }

    /// Draw the scene into the first of two pictures. The second is the one
    /// before.
    fn scene(
        &self,
        ctx: Ctx,
        [now, before]: &[Target; 2],
        uniforms: &Uniforms,
        (add, smoke): (&Target, &Target),
    ) {
        let images = [
            self.cells,
            self.field[0].tex,
            self.rings[0].tex,
            self.art,
            self.artn,
            self.chars,
            add.tex,
            smoke.tex,
            before.tex,
            self.fill[4].tex,
            self.fill[5].tex,
        ];
        self.run(ctx, (&self.pipes.scene, now.pass), &images, uniforms);
    }

    /// Draw one frame. `dots` are the sparks and smoke of the effects, and
    /// `size` is in screen pixels.
    pub fn draw(
        &mut self,
        game: &game::Game,
        figures: &mut Figures,
        dots: &[Dot],
        size: (u32, u32),
    ) {
        self.resize(picture_size(size.0 as f32, size.1 as f32, self.largest));
        let ctx = renderer();
        self.particles.clear();
        // First, so that they never lack room.
        scene::action(game, &mut self.particles);
        if self.effects {
            self.particles.extend_from_slice(dots);
        }
        scene::cells(game, &self.tones, &mut self.bytes);

        self.start(0);
        ctx.texture_update(self.cells, &self.bytes);
        let (w, h) = (ART.0 as i32, ART.1 as i32);
        if self.boards.as_deref() != Some(game.lamps()) {
            let wall = materials::wall(game.world(), game.lamps());
            ctx.texture_update_part(self.art, 0, 0, w, h, &wall.colour);
            ctx.texture_update_part(self.artn, 0, 0, w, h, &wall.surface);
            let contacts = scene::contacts(game.lamps());
            ctx.texture_update_part(self.artn, 0, 2 * h, w, h, contacts.as_flattened());
            self.boards = Some(game.lamps().to_vec());
        }
        if !scene::shining(game).eq(self.lamps.iter()) {
            self.lamps = scene::shining(game).copied().collect();
            let mut signs = vec![[0; 4]; (ART.0 * ART.1) as usize];
            art::signs(&self.lamps, &mut signs);
            ctx.texture_update_part(self.art, 0, 2 * h, w, h, signs.as_flattened());
        }
        let (w, h) = figures.size();
        let new = self.chars_size != (w, h);
        if new {
            ctx.delete_texture(self.chars);
            self.chars = upload(ctx, w as u32, h as u32, &vec![0; w * h * 4]);
            self.chars_size = (w, h);
        }
        // Most figures look the same for many frames.
        let (side, h) = ((w / SLOTS) as i32, h as i32);
        figures.changes(new, |i, pixels| {
            ctx.texture_update_part(self.chars, i as i32 * side, 0, side, h, pixels);
        });
        // Even without a tick, so that paint shows while paused. A restart
        // begins afresh.
        let tick = game.world().tick();
        let new = match self.tick.replace(tick) {
            Some(last) if last <= tick => 1. - 0.8f32.powi((tick - last).clamp(1, 60) as i32),
            _ => 1.,
        };
        let images = [self.cells, self.field[0].tex];
        let to = (&self.pipes.field, self.field[1].pass);
        self.run(ctx, to, &images, &[[new, 0., 0., 0.]]);
        self.field.swap(0, 1);
        self.particles(ctx);

        // Ticks, not a clock: a pause stands still and a replay looks the same.
        // An hour of ticks stays exact, and patterns repeat after it.
        let time = (tick % 216_000) as f32 / 60.;
        let effects = f32::from(u8::from(self.effects));
        self.uniforms[0] = [time, figures.scale as f32, effects, 0.];
        for (row, slot) in self.uniforms[1..].iter_mut().zip(&figures.slots) {
            let flag = |on| f32::from(u8::from(on));
            *row = [slot.at.0, slot.at.1, flag(slot.shown), flag(slot.hurt)];
        }
        self.light(ctx, &self.uniforms, &self.smoke, &self.lights);
        self.scene.swap(0, 1);
        self.scene(ctx, &self.scene, &self.uniforms, (&self.add, &self.smoke));
        let mut from = &self.scene[0];
        for to in &self.glow {
            self.halve(ctx, from, to);
            from = to;
        }
        for pair in self.glow.windows(2).rev() {
            let (w, h) = pair[1].size;
            let numbers = [[1. / w as f32, 1. / h as f32, 0.95, 0.]];
            let to = (&self.pipes.up, pair[0].pass);
            self.run(ctx, to, &[pair[1].tex], &numbers);
        }
        let to = (&self.pipes.grade, self.out.render_pass.raw_miniquad_id());
        let images = [self.scene[0].tex, self.glow[0].tex];
        self.run(ctx, to, &images, &self.uniforms[..1]);
        self.stop();
    }

    /// Draw the moment of the last `draw` again, small and without characters,
    /// bolts, sparks and smoke. Their light, shade and mirror images are gone
    /// too. Player sight keeps this as its memory (E4.12). The result is light,
    /// not screen colours, in `still`.
    pub fn draw_still(&mut self) {
        let ctx = renderer();
        let mut empty: Uniforms = [[0.; 4]; 1 + SLOTS];
        empty[0] = self.uniforms[0];
        self.start(1);
        self.light(ctx, &empty, &self.nothing, &self.nothing);
        self.still.swap(0, 1);
        self.scene(ctx, &self.still, &empty, (&self.nothing, &self.nothing));
        self.stop();
    }

    fn start(&mut self, part: usize) {
        if let Some(timer) = &mut self.timer {
            timer.start(part);
        }
    }
    fn stop(&mut self) {
        if let Some(timer) = &mut self.timer {
            timer.stop();
        }
    }

    /// Width and pixels of the last still. Slow, for checks.
    pub fn read_still(&self) -> (usize, Vec<[f32; 4]>) {
        let ctx = renderer();
        // Miniquad reads these targets as four floats for each pixel.
        let mut bytes = vec![0; (STILL.0 * STILL.1) as usize * 16];
        ctx.texture_read_pixels(self.still[0].tex, &mut bytes);
        let floats = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_ne_bytes(*b));
        let floats: Vec<f32> = floats.collect();
        (STILL.0 as usize, floats.as_chunks::<4>().0.to_vec())
    }

    /// Milliseconds the graphics card spent on a picture and on a still a few
    /// frames ago, if they are measured. Call once per frame, before drawing.
    pub fn times(&mut self) -> [Option<f64>; 2] {
        self.timer.as_mut().map_or([None; 2], Timer::next)
    }
}

/// Give everything back. `main` ends its loop itself when the window closes,
/// so OpenGL still runs here.
impl Drop for Gpu {
    fn drop(&mut self) {
        let ctx = renderer();
        for (pipe, shader) in self.pipes.all.drain(..) {
            ctx.delete_pipeline(pipe);
            ctx.delete_shader(shader);
        }
        let single = [&self.add, &self.smoke, &self.lights, &self.nothing];
        let pairs = self.field.iter().chain(&self.scene).chain(&self.still);
        let lists = [&self.emit, &self.rings, &self.fill, &self.glow];
        for t in single
            .into_iter()
            .chain(pairs)
            .chain(lists.into_iter().flatten())
        {
            // Also deletes the texture.
            ctx.delete_render_pass(t.pass);
        }
        for tex in [self.art, self.artn, self.chars, self.cells] {
            ctx.delete_texture(tex);
        }
        for buffer in [self.quad, self.quad_index, self.dots, self.dots_index] {
            ctx.delete_buffer(buffer);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timers_need_a_new_version_or_the_extension() {
        let unasked = |_: &str| panic!("not a question for this version");
        assert!(has_timers((3, 3), unasked));
        assert!(has_timers((4, 0), unasked));
        // What Windows gives. The extension decides.
        assert!(has_timers((3, 1), |name| name == "GL_ARB_timer_query"));
        assert!(!has_timers((3, 1), |_| false));
        assert!(!has_timers((2, 1), unasked));
        assert!(!has_timers((0, 0), unasked));
    }

    #[test]
    fn a_shader_error_names_the_shader_and_the_way_out() {
        let error = ShaderError::CompilationError {
            shader_type: ShaderType::Fragment,
            error_message: "0(12) : error C1008: undefined variable \"x\"\n".into(),
        };
        let text = complaint("scene", &error);
        for part in [
            "\"scene\"",
            "Fragment",
            "undefined variable \"x\"",
            "--plain",
        ] {
            assert!(text.contains(part), "{text}");
        }
    }
}

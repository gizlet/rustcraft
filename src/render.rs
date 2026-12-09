//! Drawing the world. Column meshes are grouped into clusters of 2×2
//! columns and four sections (32×64×32 blocks); each cluster has one vertex
//! buffer per pass (opaque, cut-out, water) and is drawn in one call. A
//! changed cluster gets new buffers: a buffer the GPU may still be reading
//! is never rewritten, which stalls Panfrost.
//!
//! Positions are uploaded relative to the cluster and the camera's whole
//! block, so far from the origin nothing shakes. Light and occlusion are in
//! the vertices; the fragment shader only samples the atlas, multiplies and
//! fogs.

use crate::art;
use crate::math::{box_visible, v3, M4, V3};
use crate::mesh::{SecMesh, Vtx};
use crate::world::SECTIONS;
use raylib_sys as ffi;
use std::collections::{HashMap, HashSet, VecDeque};
use std::ffi::CString;

pub const CW: i32 = 2;
pub const BAND: usize = 4;
pub const BANDS: usize = SECTIONS / BAND;

const GL_SHORT: i32 = 0x1402;
const GL_UNSIGNED_BYTE: i32 = 0x1401;
const GL_FLOAT: i32 = 0x1406;

pub fn is_gles() -> bool {
    unsafe { ffi::rlGetVersion() >= 5 }
}

fn header(fragment: bool) -> &'static str {
    if is_gles() {
        if fragment {
            "#version 300 es\nprecision mediump float;\n"
        } else {
            "#version 300 es\nprecision highp float;\n"
        }
    } else {
        "#version 330\n"
    }
}

const TERRAIN_VS: &str = r#"
layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec2 a_uv;
layout(location = 2) in vec4 a_x;
uniform mat4 u_mvp;
uniform vec3 u_off;
uniform vec3 u_sky;
uniform vec2 u_fog;
uniform float u_time;
out highp vec2 v_uv;
flat out highp vec2 v_tile;
out vec3 v_light;
out float v_fog;
float curve(float l) { return exp(-3.4 * (1.0 - l)); }
void main() {
    vec3 p = a_pos / 16.0 + u_off;
    float face = mod(a_x.w, 8.0);
    if (a_x.w >= 7.5) {
        p.y -= 0.1 + 0.05 * sin(u_time * 1.7 + p.x * 0.8 + p.z * 0.6);
    }
    gl_Position = u_mvp * vec4(p, 1.0);
    v_uv = a_uv / 16.0;
    v_tile = vec2(mod(a_x.x, 16.0), floor(a_x.x / 16.0)) / 16.0;
    float shade = face < 1.5 ? 0.64 : face < 2.5 ? 1.0 : face < 3.5 ? 0.5 : face < 5.5 ? 0.8 : 0.92;
    vec3 sky = u_sky * curve(a_x.y / 255.0);
    vec3 blk = vec3(1.0, 0.86, 0.66) * curve(a_x.z / 255.0);
    v_light = max(sky, blk) * shade + 0.015;
    float d = length(p.xz);
    v_fog = clamp((d - u_fog.x) / (u_fog.y - u_fog.x), 0.0, 1.0);
}
"#;

const TERRAIN_FS: &str = r#"
in highp vec2 v_uv;
flat in highp vec2 v_tile;
in vec3 v_light;
in float v_fog;
uniform sampler2D u_atlas;
uniform vec3 u_fogc;
uniform float u_alpha;
out vec4 o;
void main() {
    highp vec2 f = clamp(fract(v_uv), 0.001, 0.999);
    vec4 c = texture(u_atlas, v_tile + f / 16.0);
#ifdef CUT
    if (c.a < 0.5) discard;
#endif
    o = vec4(mix(c.rgb * v_light, u_fogc, v_fog), c.a * u_alpha);
}
"#;

/// Boxes for creatures, dropped items, arrows and the hand: a unit cube
/// placed by a per-box matrix, colored or textured from the atlas.
const BOX_VS: &str = r#"
layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec3 a_nrm;
uniform mat4 u_vp;
uniform mat4 u_models[24];
uniform vec4 u_colors[24];
uniform vec4 u_tiles[24];
uniform vec2 u_lights[24];
uniform vec3 u_sky;
uniform vec2 u_fog;
out highp vec2 v_uv;
out vec4 v_color;
out float v_fog;
flat out float v_textured;
float curve(float l) { return exp(-3.4 * (1.0 - l)); }
void main() {
    int i = gl_InstanceID;
    vec4 w = u_models[i] * vec4(a_pos, 1.0);
    gl_Position = u_vp * w;
    vec3 n = normalize(mat3(u_models[i]) * a_nrm);
    float shade = 0.74 + 0.26 * n.y + 0.08 * abs(n.x);
    vec2 li = u_lights[i];
    vec3 l = max(u_sky * curve(li.x), vec3(1.0, 0.86, 0.66) * curve(li.y));
    v_color = vec4(u_colors[i].rgb * l * shade + 0.02, u_colors[i].a);
    vec3 a = abs(a_nrm);
    vec2 t = a.x > 0.5 ? a_pos.zy : (a.y > 0.5 ? a_pos.xz : a_pos.xy);
    vec4 tile = u_tiles[i];
    v_textured = tile.z > 0.0 ? 1.0 : 0.0;
    v_uv = tile.xy + vec2(t.x + 0.5, 0.5 - t.y) * tile.zw;
    v_fog = clamp((length(w.xz) - u_fog.x) / (u_fog.y - u_fog.x), 0.0, 1.0);
}
"#;

const BOX_FS: &str = r#"
in highp vec2 v_uv;
in vec4 v_color;
in float v_fog;
flat in float v_textured;
uniform sampler2D u_atlas;
uniform vec3 u_fogc;
out vec4 o;
void main() {
    vec4 c = v_color;
    if (v_textured > 0.5) {
        vec4 t = texture(u_atlas, v_uv);
        if (t.a < 0.5) discard;
        c.rgb *= t.rgb;
    }
    o = vec4(mix(c.rgb, u_fogc, v_fog), c.a);
}
"#;

pub const BATCH: usize = 24;

struct Prog {
    id: u32,
    locs: HashMap<&'static str, i32>,
}

impl Prog {
    fn new(vs: &str, fs: &str, defines: &str, names: &[&'static str]) -> Prog {
        let vs = CString::new(format!("{}{}", header(false), vs)).unwrap();
        let fs = CString::new(format!("{}{}{}", header(true), defines, fs)).unwrap();
        let id = unsafe { ffi::rlLoadShaderProgram(vs.as_ptr(), fs.as_ptr()) };
        if id == 0 {
            eprintln!("rustcraft: a shader failed to compile");
        }
        let mut locs = HashMap::new();
        for n in names {
            let c = CString::new(*n).unwrap();
            locs.insert(*n, unsafe { ffi::rlGetLocationUniform(id, c.as_ptr()) });
        }
        Prog { id, locs }
    }
    fn loc(&self, n: &str) -> i32 {
        *self.locs.get(n).unwrap_or(&-1)
    }
    fn vec(&self, n: &str, v: &[f32]) {
        let ty = match v.len() {
            1 => ffi::rlShaderUniformDataType::RL_SHADER_UNIFORM_FLOAT,
            2 => ffi::rlShaderUniformDataType::RL_SHADER_UNIFORM_VEC2,
            3 => ffi::rlShaderUniformDataType::RL_SHADER_UNIFORM_VEC3,
            _ => ffi::rlShaderUniformDataType::RL_SHADER_UNIFORM_VEC4,
        };
        unsafe { ffi::rlSetUniform(self.loc(n), v.as_ptr() as *const _, ty as i32, 1) };
    }
    fn int(&self, n: &str, v: i32) {
        unsafe { ffi::rlSetUniform(self.loc(n), &v as *const i32 as *const _, ffi::rlShaderUniformDataType::RL_SHADER_UNIFORM_INT as i32, 1) };
    }
    fn mat(&self, n: &str, m: &M4) {
        unsafe { ffi::rlSetUniformMatrix(self.loc(n), m.to_raylib()) };
    }
}

impl Drop for Prog {
    fn drop(&mut self) {
        if self.id != 0 && self.id != unsafe { ffi::rlGetShaderIdDefault() } {
            unsafe { ffi::rlUnloadShaderProgram(self.id) };
        }
    }
}

struct Gpu {
    vao: u32,
    vbo: u32,
    count: i32,
}

impl Gpu {
    fn upload(verts: &[Vtx]) -> Option<Gpu> {
        if verts.is_empty() {
            return None;
        }
        unsafe {
            let vao = ffi::rlLoadVertexArray();
            ffi::rlEnableVertexArray(vao);
            let vbo = ffi::rlLoadVertexBuffer(verts.as_ptr() as *const _, std::mem::size_of_val(verts) as i32, false);
            ffi::rlSetVertexAttribute(0, 3, GL_SHORT, false, 12, 0);
            ffi::rlEnableVertexAttribute(0);
            ffi::rlSetVertexAttribute(1, 2, GL_UNSIGNED_BYTE, false, 12, 6);
            ffi::rlEnableVertexAttribute(1);
            ffi::rlSetVertexAttribute(2, 4, GL_UNSIGNED_BYTE, false, 12, 8);
            ffi::rlEnableVertexAttribute(2);
            ffi::rlDisableVertexArray();
            Some(Gpu { vao, vbo, count: verts.len() as i32 })
        }
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe {
            ffi::rlUnloadVertexArray(self.vao);
            ffi::rlUnloadVertexBuffer(self.vbo);
        }
    }
}

#[derive(Default)]
struct Cluster {
    pass: [Option<Gpu>; 3],
    dirty: bool,
}

struct ColMesh {
    secs: Vec<SecMesh>,
    vis: [u64; SECTIONS],
}

/// Where the camera is and what it sees.
#[derive(Clone, Copy)]
pub struct View {
    pub eye: V3,
    pub yaw: f32,
    pub pitch: f32,
    pub fov: f32,
    pub aspect: f32,
    pub far: f32,
}

impl View {
    pub fn forward(&self) -> V3 {
        v3(self.yaw.sin() * self.pitch.cos(), self.pitch.sin(), -self.yaw.cos() * self.pitch.cos())
    }
    /// The camera-relative view-projection (origin at the eye's whole block).
    pub fn matrix(&self) -> M4 {
        let base = v3(self.eye.x.floor(), self.eye.y.floor(), self.eye.z.floor());
        let rel = self.eye - base;
        let proj = M4::perspective(self.fov, self.aspect, 0.06, self.far);
        let look = M4::look_dir(self.forward(), v3(0.0, 1.0, 0.0));
        proj.mul(&look).mul(&M4::translate(-rel))
    }
    pub fn base(&self) -> V3 {
        v3(self.eye.x.floor(), self.eye.y.floor(), self.eye.z.floor())
    }
}

#[derive(Clone, Copy)]
pub struct Env {
    /// Sky light color at full sky light (dims and warms with the day).
    pub sky: [f32; 3],
    pub fog: [f32; 3],
    pub fog_start: f32,
    pub fog_end: f32,
    pub time: f32,
}

#[derive(Default, Clone, Copy, Debug)]
pub struct Stats {
    pub draws: u32,
    pub tris: u32,
    pub clusters: u32,
}

/// One box to draw: a unit cube (−0.5..0.5) placed by `model` (world space),
/// colored and lit; `tile` textures it from the atlas.
#[derive(Clone, Copy)]
pub struct BoxDraw {
    pub model: M4,
    pub color: [f32; 4],
    pub light: (f32, f32),
    pub tile: Option<u8>,
}

pub struct Renderer {
    pub atlas: ffi::Texture2D,
    terrain: Prog,
    cutout: Prog,
    boxes: Prog,
    cube: Gpu,
    clusters: HashMap<(i32, i32, usize), Cluster>,
    cols: HashMap<(i32, i32), ColMesh>,
    dirty: HashSet<(i32, i32, usize)>,
    pub stats: Stats,
}

impl Renderer {
    pub fn new() -> Renderer {
        let mut px = art::atlas();
        let image = ffi::Image {
            data: px.as_mut_ptr() as *mut _,
            width: art::ATLAS as i32,
            height: art::ATLAS as i32,
            mipmaps: 1,
            format: ffi::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8 as i32,
        };
        let atlas = unsafe {
            let t = ffi::LoadTextureFromImage(image);
            ffi::SetTextureFilter(t, ffi::TextureFilter::TEXTURE_FILTER_POINT as i32);
            ffi::SetTextureWrap(t, ffi::TextureWrap::TEXTURE_WRAP_CLAMP as i32);
            t
        };
        drop(px);
        let names = ["u_mvp", "u_off", "u_sky", "u_fog", "u_time", "u_atlas", "u_fogc", "u_alpha"];
        let terrain = Prog::new(TERRAIN_VS, TERRAIN_FS, "", &names);
        let cutout = Prog::new(TERRAIN_VS, TERRAIN_FS, "#define CUT\n", &names);
        let boxes = Prog::new(
            BOX_VS,
            BOX_FS,
            "",
            &["u_vp", "u_models", "u_colors", "u_tiles", "u_lights", "u_sky", "u_fog", "u_atlas", "u_fogc"],
        );
        let cube = unit_cube();
        Renderer {
            atlas,
            terrain,
            cutout,
            boxes,
            cube,
            clusters: HashMap::new(),
            cols: HashMap::new(),
            dirty: HashSet::new(),
            stats: Stats::default(),
        }
    }

    fn key(cx: i32, cz: i32, band: usize) -> (i32, i32, usize) {
        (cx.div_euclid(CW), cz.div_euclid(CW), band)
    }

    /// A column's new meshes; marks the clusters that show them.
    pub fn set_column(&mut self, cx: i32, cz: i32, secs: Vec<SecMesh>, vis: [u64; SECTIONS]) {
        let old = self.cols.insert((cx, cz), ColMesh { secs, vis });
        for band in 0..BANDS {
            let changed = match &old {
                None => true,
                Some(o) => {
                    let now = &self.cols[&(cx, cz)];
                    (band * BAND..band * BAND + BAND).any(|s| {
                        let (a, b2) = (&o.secs[s], &now.secs[s]);
                        a.opaque.len() != b2.opaque.len()
                            || a.cutout.len() != b2.cutout.len()
                            || a.water.len() != b2.water.len()
                            || a.opaque != b2.opaque
                            || a.cutout != b2.cutout
                            || a.water != b2.water
                    })
                }
            };
            if changed {
                self.dirty.insert(Renderer::key(cx, cz, band));
            }
        }
    }

    pub fn drop_column(&mut self, cx: i32, cz: i32) {
        if self.cols.remove(&(cx, cz)).is_some() {
            for band in 0..BANDS {
                self.dirty.insert(Renderer::key(cx, cz, band));
            }
        }
    }

    pub fn has_column(&self, cx: i32, cz: i32) -> bool {
        self.cols.contains_key(&(cx, cz))
    }

    pub fn clear(&mut self) {
        self.clusters.clear();
        self.cols.clear();
        self.dirty.clear();
    }

    /// Rebuilds up to `budget` changed clusters, nearest first.
    pub fn upload(&mut self, eye: V3, budget: usize) {
        if self.dirty.is_empty() {
            return;
        }
        let mut keys: Vec<_> = self.dirty.iter().copied().collect();
        let center = |k: &(i32, i32, usize)| {
            let c = v3((k.0 * CW * 16 + CW * 8) as f32, (k.2 * BAND * 16 + 32) as f32, (k.1 * CW * 16 + CW * 8) as f32);
            (c - eye).len()
        };
        keys.sort_by(|a, b2| center(a).total_cmp(&center(b2)));
        let mut buf: [Vec<Vtx>; 3] = Default::default();
        for k in keys.into_iter().take(budget) {
            self.dirty.remove(&k);
            for b2 in buf.iter_mut() {
                b2.clear();
            }
            let mut any = false;
            for dx in 0..CW {
                for dz in 0..CW {
                    let (cx, cz) = (k.0 * CW + dx, k.1 * CW + dz);
                    let Some(cm) = self.cols.get(&(cx, cz)) else { continue };
                    any = true;
                    let (ox, oz) = ((dx * 256) as i16, (dz * 256) as i16);
                    for s in k.2 * BAND..k.2 * BAND + BAND {
                        let sm = &cm.secs[s];
                        for (pi, src) in [&sm.opaque, &sm.cutout, &sm.water].into_iter().enumerate() {
                            buf[pi].extend(src.iter().map(|v| Vtx { x: v.x + ox, z: v.z + oz, ..*v }));
                        }
                    }
                }
            }
            if !any {
                self.clusters.remove(&k);
                continue;
            }
            let c = self.clusters.entry(k).or_default();
            for (pi, b2) in buf.iter().enumerate() {
                c.pass[pi] = Gpu::upload(b2);
            }
            c.dirty = false;
        }
    }

    /// Which sections the camera can see through open space (cave culling),
    /// as a set of (cx, cz, section).
    fn visible_sections(&self, view: &View, frustum: &[[f32; 4]; 6], base: V3, radius: i32) -> HashSet<(i32, i32, i32)> {
        let start = (
            (view.eye.x.floor() as i32).div_euclid(16),
            (view.eye.z.floor() as i32).div_euclid(16),
            (view.eye.y.floor() as i32).clamp(0, 127) / 16,
        );
        // Each section by the faces it was entered through: one entrance may
        // lead only to a dead end where another goes on, so each is followed.
        let mut entered: HashMap<(i32, i32, i32), u8> = HashMap::new();
        let mut q = VecDeque::new();
        entered.insert(start, 0);
        q.push_back((start, 6usize));
        const DIRS: [(i32, i32, i32); 6] = [(1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1), (0, 1, 0), (0, -1, 0)];
        // Section faces in mesh order: 0 +x, 1 −x, 2 +y, 3 −y, 4 +z, 5 −z.
        const FACE_OF: [usize; 6] = [0, 1, 4, 5, 2, 3];
        const OPP: [usize; 6] = [1, 0, 3, 2, 5, 4];
        while let Some(((cx, cz, sy), from)) = q.pop_front() {
            let vis = self.cols.get(&(cx, cz)).map(|c| c.vis[sy as usize]).unwrap_or(u64::MAX);
            for (k, d) in DIRS.iter().enumerate() {
                let face = FACE_OF[k];
                if from != 6 && vis & (1u64 << (from * 6 + face)) == 0 {
                    continue;
                }
                let n = (cx + d.0, cz + d.2, sy + d.1);
                if !(0..8).contains(&n.2) || (n.0 - start.0).abs() > radius || (n.1 - start.1).abs() > radius {
                    continue;
                }
                // Only move away from the camera, as in a flood through the view.
                let to_n = v3(d.0 as f32, d.1 as f32, d.2 as f32);
                let center = v3((cx * 16 + 8) as f32, (sy * 16 + 8) as f32, (cz * 16 + 8) as f32);
                if (start.0, start.1, start.2) != (cx, cz, sy) && to_n.dot(center - view.eye) < -16.0 {
                    continue;
                }
                let entry = OPP[face];
                if entered.get(&n).is_some_and(|m| m & (1 << entry) != 0) {
                    continue;
                }
                let lo = v3((n.0 * 16) as f32, (n.2 * 16) as f32, (n.1 * 16) as f32) - base;
                if !box_visible(frustum, lo, lo + v3(16.0, 16.0, 16.0)) {
                    continue;
                }
                *entered.entry(n).or_insert(0) |= 1 << entry;
                q.push_back((n, entry));
            }
        }
        entered.into_keys().collect()
    }

    /// Draws the terrain: opaque, cut-out, then water.
    pub fn draw_world(&mut self, view: &View, env: &Env, radius: i32) {
        let mvp = view.matrix();
        let base = view.base();
        let frustum = mvp.frustum();
        let sections = self.visible_sections(view, &frustum, base, radius + 1);
        let mut list: Vec<((i32, i32, usize), f32)> = Vec::new();
        for (k, c) in &self.clusters {
            if c.pass.iter().all(|p| p.is_none()) {
                continue;
            }
            let lo = v3((k.0 * CW * 16) as f32, (k.2 * BAND * 16) as f32, (k.1 * CW * 16) as f32) - base;
            let hi = lo + v3((CW * 16) as f32, (BAND * 16) as f32, (CW * 16) as f32);
            if !box_visible(&frustum, lo, hi) {
                continue;
            }
            let any = (0..CW).any(|dx| {
                (0..CW).any(|dz| {
                    (k.2 * BAND..k.2 * BAND + BAND).any(|s| sections.contains(&(k.0 * CW + dx, k.1 * CW + dz, s as i32)))
                })
            });
            if !any {
                continue;
            }
            let mid = (lo + hi) * 0.5;
            list.push((*k, mid.len()));
        }
        list.sort_by(|a, b2| a.1.total_cmp(&b2.1));
        self.stats = Stats { clusters: list.len() as u32, ..Default::default() };
        unsafe {
            ffi::rlDrawRenderBatchActive();
            ffi::rlEnableDepthTest();
            ffi::rlEnableDepthMask();
            ffi::rlEnableBackfaceCulling();
            ffi::rlDisableColorBlend();
        }
        for (pi, prog) in [(0usize, &self.terrain), (1, &self.cutout)] {
            unsafe { ffi::rlEnableShader(prog.id) };
            self.setup(prog, &mvp, env, 1.0);
            if pi == 1 {
                unsafe { ffi::rlDisableBackfaceCulling() };
            }
            for (k, _) in &list {
                if let Some(g) = &self.clusters[k].pass[pi] {
                    draw_cluster(prog, g, *k, base, &mut self.stats);
                }
            }
        }
        // Water, far to near, blended and without writing depth.
        unsafe {
            ffi::rlEnableColorBlend();
            ffi::rlSetBlendMode(ffi::BlendMode::BLEND_ALPHA as i32);
            ffi::rlDisableDepthMask();
            ffi::rlEnableShader(self.terrain.id);
        }
        self.setup(&self.terrain, &mvp, env, 0.85);
        for (k, _) in list.iter().rev() {
            if let Some(g) = &self.clusters[k].pass[2] {
                draw_cluster(&self.terrain, g, *k, base, &mut self.stats);
            }
        }
        unsafe {
            ffi::rlEnableDepthMask();
            ffi::rlEnableBackfaceCulling();
            ffi::rlDisableVertexArray();
            ffi::rlDisableShader();
        }
    }

    fn setup(&self, prog: &Prog, mvp: &M4, env: &Env, alpha: f32) {
        prog.mat("u_mvp", mvp);
        prog.vec("u_sky", &env.sky);
        prog.vec("u_fog", &[env.fog_start, env.fog_end]);
        prog.vec("u_time", &[env.time]);
        prog.vec("u_fogc", &env.fog);
        prog.vec("u_alpha", &[alpha]);
        prog.int("u_atlas", 0);
        unsafe {
            ffi::rlActiveTextureSlot(0);
            ffi::rlEnableTexture(self.atlas.id);
        }
    }

    /// Draws boxes (creatures, items, the hand). Depth tested; `overlay`
    /// clears depth first (for the held item drawn over the world).
    pub fn draw_boxes(&mut self, view: &View, env: &Env, boxes: &[BoxDraw], overlay: bool) {
        if boxes.is_empty() {
            return;
        }
        let vp = view.matrix();
        let base = view.base();
        unsafe {
            ffi::rlDrawRenderBatchActive();
            if overlay {
                ffi::rlDisableDepthTest();
            } else {
                ffi::rlEnableDepthTest();
            }
            ffi::rlEnableDepthMask();
            ffi::rlDisableBackfaceCulling();
            ffi::rlEnableColorBlend();
            ffi::rlEnableShader(self.boxes.id);
        }
        let p = &self.boxes;
        p.mat("u_vp", &vp);
        p.vec("u_sky", &env.sky);
        p.vec("u_fog", &[env.fog_start, env.fog_end]);
        p.vec("u_fogc", &env.fog);
        p.int("u_atlas", 0);
        unsafe {
            ffi::rlActiveTextureSlot(0);
            ffi::rlEnableTexture(self.atlas.id);
            ffi::rlEnableVertexArray(self.cube.vao);
        }
        let shift = M4::translate(-base);
        let s = 1.0 / art::ATLAS_TILES as f32;
        let gles = is_gles();
        for chunk in boxes.chunks(BATCH) {
            let mats: Vec<[f32; 16]> = chunk.iter().map(|bx| uniform_matrix(&shift.mul(&bx.model), gles)).collect();
            let colors: Vec<f32> = chunk.iter().flat_map(|bx| bx.color).collect();
            let tiles: Vec<f32> = chunk
                .iter()
                .flat_map(|bx| match bx.tile {
                    Some(t) => [(t as usize % art::ATLAS_TILES) as f32 * s, (t as usize / art::ATLAS_TILES) as f32 * s, s, s],
                    None => [0.0; 4],
                })
                .collect();
            let lights: Vec<f32> = chunk.iter().flat_map(|bx| [bx.light.0, bx.light.1]).collect();
            let n = chunk.len() as i32;
            unsafe {
                ffi::rlSetUniformMatrices(p.loc("u_models"), mats.as_ptr().cast(), n);
                let v4 = ffi::rlShaderUniformDataType::RL_SHADER_UNIFORM_VEC4 as i32;
                ffi::rlSetUniform(p.loc("u_colors"), colors.as_ptr() as *const _, v4, n);
                ffi::rlSetUniform(p.loc("u_tiles"), tiles.as_ptr() as *const _, v4, n);
                let v2 = ffi::rlShaderUniformDataType::RL_SHADER_UNIFORM_VEC2 as i32;
                ffi::rlSetUniform(p.loc("u_lights"), lights.as_ptr() as *const _, v2, n);
                ffi::rlDrawVertexArrayInstanced(0, self.cube.count, n);
            }
            self.stats.draws += 1;
            self.stats.tris += 12 * n as u32;
        }
        unsafe {
            ffi::rlDisableVertexArray();
            ffi::rlDisableShader();
            ffi::rlEnableBackfaceCulling();
        }
    }
}

/// One matrix for `rlSetUniformMatrices`. On desktop GL raylib asks GL to
/// transpose the array; on GLES (the handheld and WebGL) it cannot, and the
/// floats go up as they are. So GLES gets the columns in order and desktop GL
/// their transpose, and the shader sees `m` either way. Which applies is
/// raylib's backend at run time, not the build target: the handheld is GLES
/// like the browser.
fn uniform_matrix(m: &M4, gles: bool) -> [f32; 16] {
    if gles {
        m.0
    } else {
        std::array::from_fn(|i| m.0[(i % 4) * 4 + i / 4])
    }
}

fn draw_cluster(prog: &Prog, g: &Gpu, k: (i32, i32, usize), base: V3, stats: &mut Stats) {
    let off = [(k.0 * CW * 16) as f32 - base.x, -base.y, (k.1 * CW * 16) as f32 - base.z];
    prog.vec("u_off", &off);
    unsafe {
        ffi::rlEnableVertexArray(g.vao);
        ffi::rlDrawVertexArray(0, g.count);
    }
    stats.draws += 1;
    stats.tris += g.count as u32 / 3;
}

fn unit_cube() -> Gpu {
    // 36 vertices: position and normal, 6 floats each.
    let mut v: Vec<f32> = Vec::with_capacity(36 * 6);
    let faces: [([f32; 3], [f32; 3], [f32; 3]); 6] = [
        ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
        ([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
        ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
        ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
        ([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
        ([0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]),
    ];
    for (n, u, w) in faces {
        let c = |a: f32, b2: f32| -> [f32; 3] {
            [n[0] * 0.5 + u[0] * a + w[0] * b2, n[1] * 0.5 + u[1] * a + w[1] * b2, n[2] * 0.5 + u[2] * a + w[2] * b2]
        };
        let q = [c(-0.5, -0.5), c(0.5, -0.5), c(0.5, 0.5), c(-0.5, 0.5)];
        for i in [0, 1, 2, 0, 2, 3] {
            v.extend_from_slice(&q[i]);
            v.extend_from_slice(&n);
        }
    }
    unsafe {
        let vao = ffi::rlLoadVertexArray();
        ffi::rlEnableVertexArray(vao);
        let vbo = ffi::rlLoadVertexBuffer(v.as_ptr() as *const _, (v.len() * 4) as i32, false);
        ffi::rlSetVertexAttribute(0, 3, GL_FLOAT, false, 24, 0);
        ffi::rlEnableVertexAttribute(0);
        ffi::rlSetVertexAttribute(1, 3, GL_FLOAT, false, 24, 12);
        ffi::rlEnableVertexAttribute(1);
        ffi::rlDisableVertexArray();
        Gpu { vao, vbo, count: 36 }
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        self.clusters.clear();
        unsafe { ffi::UnloadTexture(self.atlas) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::v3;

    /// The matrix a shader receives from glUniformMatrix4fv: the floats read
    /// as columns, transposed first when GL is asked to.
    fn received(data: [f32; 16], transpose: bool) -> [f32; 16] {
        if transpose {
            std::array::from_fn(|i| data[(i % 4) * 4 + i / 4])
        } else {
            data
        }
    }

    #[test]
    fn box_matrices_reach_the_shader_unchanged_on_gl_and_gles() {
        let m = M4::translate(v3(3.0, -2.0, 7.5)).mul(&M4::rot_y(0.7)).mul(&M4::rot_x(-0.3));
        // Desktop GL: raylib passes transpose = true.
        assert_eq!(received(uniform_matrix(&m, false), true), m.0);
        // GLES, on the handheld and in the browser: transpose = false.
        assert_eq!(received(uniform_matrix(&m, true), false), m.0);
        // The desktop order is raylib's own Matrix layout, as before.
        let r = m.to_raylib();
        let fields = [r.m0, r.m4, r.m8, r.m12, r.m1, r.m5, r.m9, r.m13, r.m2, r.m6, r.m10, r.m14, r.m3, r.m7, r.m11, r.m15];
        assert_eq!(uniform_matrix(&m, false), fields);
    }
}

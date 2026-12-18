//! Port of `three.js/examples/jsm/generators/TerrainGenerator.js` — a
//! procedural mountain range baked into one indexed mesh: a domain-warped,
//! derivative-damped fractal of [`ImprovedNoise`] sampled on a square grid,
//! relaxed by thermal erosion, and shaded grass, forest, rock and snow by a
//! TSL material from altitude and slope.
//!
//! Ported from three.js r187 (5f610f5), MIT; see `LICENSE-three.js`.
//!
//! The bake is the JS one in the same order: the same mulberry32 draws, the
//! noise on `f64` (JavaScript's only number type) with the heights stored as
//! `f32`, as the JS stores them in a `Float32Array`, and every read-modify-
//! write of that array rounded back to `f32` where the JS rounds it.
//! `tests/addons_terrain_generator.rs` holds the port to three's class run
//! under node, for `webgpu_custom_fog`'s terrain.

use crate::addons::improved_noise::ImprovedNoise;
use crate::core::{BufferAttribute, BufferGeometry, Index, ObjectRef};
use crate::materials::MeshStandardNodeMaterial;
use crate::math::Color;
use crate::nodes::materialx::mx_noise_float;
use crate::nodes::node::SettableValue;
use crate::nodes::tsl::{
    block, camera_position, color, cross, distance, dot, dpdx, dpdy, float, if_then, mix,
    normal_view, normal_world, position_view, position_world, saturation, sign, smoothstep, to_var,
    uniform_settable,
};
use crate::nodes::{NodeRef, Type};
use crate::objects::{Group, Mesh};

use super::skyscraper_generator::js_hypot;
use super::tree_generator::Mulberry32;

/// `TerrainGenerator.defaults`, and every value the page changed.
#[derive(Clone, Debug, PartialEq)]
pub struct TerrainParameters {
    /// `seed`, the mulberry32 seed; `0` acts as `1`.
    pub seed: u32,
    /// `size`, world units across the square patch.
    pub size: f64,
    /// `segments`, grid quads per side; the grid has `( segments + 1 )²`
    /// vertices.
    pub segments: usize,
    /// `heightScale`, the peak-to-valley exaggeration in world units.
    pub height_scale: f64,
    /// `frequency`, the base noise frequency.
    pub frequency: f64,
    /// `octaves`.
    pub octaves: usize,
    /// `lacunarity`, the per-octave frequency step.
    pub lacunarity: f64,
    /// `gain`, the per-octave amplitude step.
    pub gain: f64,
    /// `erosion`, the derivative damping.
    pub erosion: f64,
    /// `warp`, the domain-warp strength in noise units.
    pub warp: f64,
    /// `valleyBias`, the power curve over the height.
    pub valley_bias: f64,
    /// `seaLevel`, subtracted before scaling.
    pub sea_level: f64,
    /// `talus`, the thermal erosion's angle of repose (rise / run).
    pub talus: f64,
    /// `talusPasses`, thermal-erosion iterations (0 is off).
    pub talus_passes: usize,
}

impl Default for TerrainParameters {
    /// `TerrainGenerator.defaults`.
    fn default() -> Self {
        Self {
            seed: 1,
            size: 200.0,
            segments: 192,
            height_scale: 65.0,
            frequency: 0.01,
            octaves: 5,
            lacunarity: 1.97,
            gain: 0.5,
            erosion: 0.7,
            warp: 0.35,
            valley_bias: 1.2,
            sea_level: 0.15,
            talus: 1.0,
            talus_passes: 12,
        }
    }
}

/// `new TerrainGenerator( parameters )`.
pub struct TerrainGenerator {
    /// `this.parameters`.
    pub parameters: TerrainParameters,
    /// `this.minHeight`, `uniform( 0 )`: the baked altitude range the
    /// material's colour bands track.
    pub min_height: NodeRef,
    min_height_value: SettableValue,
    /// `this.maxHeight`, `uniform( 1 )`.
    pub max_height: NodeRef,
    max_height_value: SettableValue,
    /// `this.material`, `terrainMaterial( minHeight, maxHeight )`.
    pub material: MeshStandardNodeMaterial,
    /// `this.heights`, the baked grid, `gridSize²` heights row by row (z, then
    /// x); empty before [`build`](Self::build).
    pub heights: Vec<f32>,
    /// `this.gridSize`, `segments + 1`.
    pub grid_size: usize,
    /// `this.minY`, the lowest baked height.
    pub min_y: f64,
    /// `this.maxY`, the highest.
    pub max_y: f64,
    /// `this.geometry`.
    pub geometry: Option<BufferGeometry>,
    /// `this.group`.
    pub group: Option<ObjectRef>,
}

impl TerrainGenerator {
    /// `new TerrainGenerator( parameters )`: `parameters` are the defaults
    /// with the caller's overrides.
    pub fn new(parameters: TerrainParameters) -> Self {
        let (min_height, min_height_value) = uniform_settable(Type::F32, vec![0.0]);
        let (max_height, max_height_value) = uniform_settable(Type::F32, vec![1.0]);
        let material = terrain_material(&min_height, &max_height);
        Self {
            parameters,
            min_height,
            min_height_value,
            max_height,
            max_height_value,
            material,
            heights: Vec::new(),
            grid_size: 0,
            min_y: 0.0,
            max_y: 0.0,
            geometry: None,
            group: None,
        }
    }

    /// The baked grid and its geometry, without the mesh: `build()` up to
    /// `new BufferGeometry()`. Sets `heights`, `gridSize`, `minY`, `maxY` and
    /// the two height uniforms as `build()` does.
    pub fn build_geometry(&mut self) -> BufferGeometry {
        let p = self.parameters.clone();
        let n = p.segments + 1;
        let half = p.size / 2.0;

        // world coordinate of each grid line, shared by the bake and layout below
        let coord: Vec<f64> = (0..n)
            .map(|i| i as f64 / p.segments as f64 * p.size - half)
            .collect();

        let height = HeightField::new(&p);
        let mut heights = vec![0f32; n * n];
        for iz in 0..n {
            for ix in 0..n {
                heights[iz * n + ix] = height.at(coord[ix], coord[iz]) as f32;
            }
        }

        if p.talus_passes > 0 {
            thermal_erode(
                &mut heights,
                n,
                p.size / p.segments as f64,
                p.talus,
                p.talus_passes,
            );
        }

        let mut positions = vec![0f32; n * n * 3];
        let mut normals = vec![0f32; n * n * 3];
        let cell_size = p.size / p.segments as f64;
        let (mut min, mut max) = (f64::INFINITY, f64::NEG_INFINITY);

        for iz in 0..n {
            for ix in 0..n {
                let o = iz * n + ix;
                let y = f64::from(heights[o]);

                positions[o * 3] = coord[ix] as f32;
                positions[o * 3 + 1] = y as f32;
                positions[o * 3 + 2] = coord[iz] as f32;

                let left = ix.saturating_sub(1);
                let right = (ix + 1).min(n - 1);
                let back = iz.saturating_sub(1);
                let front = (iz + 1).min(n - 1);
                let nx = (f64::from(heights[iz * n + left]) - f64::from(heights[iz * n + right]))
                    / ((right - left) as f64 * cell_size);
                let nz = (f64::from(heights[back * n + ix]) - f64::from(heights[front * n + ix]))
                    / ((front - back) as f64 * cell_size);
                let length = js_hypot(&[nx, 1.0, nz]);
                normals[o * 3] = (nx / length) as f32;
                normals[o * 3 + 1] = (1.0 / length) as f32;
                normals[o * 3 + 2] = (nz / length) as f32;

                if y < min {
                    min = y;
                }
                if y > max {
                    max = y;
                }
            }
        }

        // flip the quad diagonal on every other quad, so the mesh reads as
        // diamonds rather than a one-way grain
        let mut indices = Vec::with_capacity(p.segments * p.segments * 6);
        for iz in 0..p.segments {
            for ix in 0..p.segments {
                let a = (iz * n + ix) as u32;
                let b = a + 1;
                let c = a + n as u32;
                let d = c + 1;
                let even = (ix + iz) % 2 == 0;
                indices.extend([
                    a,
                    c,
                    if even { b } else { d },
                    if even { b } else { a },
                    if even { c } else { d },
                    if even { d } else { b },
                ]);
            }
        }

        let mut geometry = BufferGeometry::new();
        geometry.set_attribute("position", BufferAttribute::new(positions, 3));
        geometry.set_attribute("normal", BufferAttribute::new(normals, 3));
        // `N * N > 65535 ? Uint32Array : Uint16Array`
        geometry.set_index_attribute(if n * n > 65535 {
            Index::U32(indices)
        } else {
            Index::U16(indices.into_iter().map(|i| i as u16).collect())
        });

        self.heights = heights;
        self.grid_size = n;
        self.min_y = min;
        self.max_y = max;
        self.min_height_value.set(vec![min]);
        self.max_height_value.set(vec![max]);
        geometry
    }

    /// `build()`: the terrain mesh, casting and receiving shadows, in a group
    /// named `Terrain`.
    pub fn build(&mut self) -> ObjectRef {
        let geometry = self.build_geometry();
        let mesh = Mesh::new(std::rc::Rc::new(geometry.clone()), self.material.clone());
        {
            let mut m = mesh.borrow_mut();
            m.cast_shadow = true;
            m.receive_shadow = true;
        }
        let group = Group::new();
        group.borrow_mut().name = "Terrain".to_string();
        group.add(&mesh);
        self.geometry = Some(geometry);
        self.group = Some(group.clone());
        group
    }

    /// `sampleHeight( x, z )`: the world-space height at `( x, z )`,
    /// bilinearly interpolated from the baked grid.
    pub fn sample_height(&self, x: f64, z: f64) -> f64 {
        let p = &self.parameters;
        let n = self.grid_size;
        let half = p.size / 2.0;
        let segments = p.segments as f64;

        let fx = 0f64.max(segments.min((x + half) / p.size * segments));
        let fz = 0f64.max(segments.min((z + half) / p.size * segments));

        let ix = ((n - 2) as f64).min(fx.floor()) as usize;
        let iz = ((n - 2) as f64).min(fz.floor()) as usize;
        let tx = fx - ix as f64;
        let tz = fz - iz as f64;

        let h = &self.heights;
        let h00 = f64::from(h[iz * n + ix]);
        let h10 = f64::from(h[iz * n + ix + 1]);
        let h01 = f64::from(h[(iz + 1) * n + ix]);
        let h11 = f64::from(h[(iz + 1) * n + ix + 1]);

        (h00 * (1.0 - tx) + h10 * tx) * (1.0 - tz) + (h01 * (1.0 - tx) + h11 * tx) * tz
    }

    /// `sampleSlope( x, z )`: the surface's flatness at `( x, z )`, the
    /// normal's `y` (1 on the flat, toward 0 on a cliff).
    pub fn sample_slope(&self, x: f64, z: f64) -> f64 {
        let e = self.parameters.size / self.parameters.segments as f64;
        let hx = self.sample_height(x + e, z) - self.sample_height(x - e, z);
        let hz = self.sample_height(x, z + e) - self.sample_height(x, z - e);
        2.0 * e / (hx * hx + 4.0 * e * e + hz * hz).sqrt()
    }
}

/// `heightField( p )`: the `height( worldX, worldZ )` closure for one seed.
struct HeightField {
    perlin: ImprovedNoise,
    offset_x: f64,
    offset_z: f64,
    slice: f64,
    p: TerrainParameters,
}

impl HeightField {
    fn new(p: &TerrainParameters) -> Self {
        let mut random = Mulberry32::new(p.seed);
        // ImprovedNoise's permutation is fixed, so a seed can only shift the
        // sample window: a translation and a per-octave z-slice
        let offset_x = random.next() * 256.0;
        let offset_z = random.next() * 256.0;
        let slice = random.next() * 256.0;
        Self {
            perlin: ImprovedNoise::new(),
            offset_x,
            offset_z,
            slice,
            p: p.clone(),
        }
    }

    /// `warpField( x, z, zr )`: a two-octave fractal sum that warps the
    /// sample position.
    fn warp_field(&self, x: f64, z: f64, zr: f64) -> f64 {
        let (mut freq, mut amp, mut sum, mut norm) = (1.0, 1.0, 0.0, 0.0);
        for i in 0..2 {
            sum += amp
                * self.perlin.noise(
                    x * freq + self.offset_x,
                    z * freq + self.offset_z,
                    zr + f64::from(i) * 1.7,
                );
            norm += amp;
            freq *= self.p.lacunarity;
            amp *= self.p.gain;
        }
        sum / norm
    }

    /// `eroded( x, z )`: the derivative-damped fractal sum.
    fn eroded(&self, x: f64, z: f64) -> f64 {
        let (mut sum, mut amp, mut d_x, mut d_z) = (0.0, 1.0, 0.0, 0.0);
        let (mut px, mut pz, mut freq) = (x, z, 1.0);
        let e = 0.004;
        for i in 0..self.p.octaves {
            let zr = self.slice + i as f64 * 1.7;
            let bx = px * freq + self.offset_x;
            let bz = pz * freq + self.offset_z;
            let n = self.perlin.noise(bx, bz, zr);
            let nx = self.perlin.noise(bx + e, bz, zr);
            let nz = self.perlin.noise(bx, bz + e, zr);

            d_x += (nx - n) / e * freq;
            d_z += (nz - n) / e * freq;

            sum += amp * n / (1.0 + self.p.erosion * (d_x * d_x + d_z * d_z));

            let rx = 0.8 * px - 0.6 * pz;
            pz = 0.6 * px + 0.8 * pz;
            px = rx;

            freq *= self.p.lacunarity;
            amp *= self.p.gain;
        }
        sum * 0.5 + 0.5
    }

    /// `height( worldX, worldZ )`.
    fn at(&self, world_x: f64, world_z: f64) -> f64 {
        let p = &self.p;
        let x = world_x * p.frequency;
        let z = world_z * p.frequency;

        let wx = x + p.warp * self.warp_field(x + 1.3, z + 7.2, self.slice + 40.0);
        let wz = z + p.warp * self.warp_field(x + 5.2, z + 1.3, self.slice + 70.0);

        let h = (self.eroded(wx, wz) * 1.1).min(1.0).powf(p.valley_bias);

        (h - p.sea_level) * p.height_scale
    }
}

/// `thermalErode( h, N, cellSize, talus, passes )`: a cell overhanging a
/// neighbour by more than the talus drop sheds the excess downhill. `h` and
/// the delta buffer are `Float32Array`s in the JS, so each write rounds to
/// `f32`; the overhangs live in a plain JS array, so they stay `f64`.
fn thermal_erode(h: &mut [f32], n: usize, cell_size: f64, talus: f64, passes: usize) {
    let drop = talus * cell_size;
    let carry = 0.5;
    let mut delta = vec![0f32; n * n];
    let mut ex = [0f64; 4];

    for _ in 0..passes {
        delta.fill(0.0);

        for z in 0..n {
            for x in 0..n {
                let i = z * n + x;
                let hi = f64::from(h[i]);

                ex[0] = if x > 0 {
                    hi - f64::from(h[i - 1]) - drop
                } else {
                    0.0
                };
                ex[1] = if x < n - 1 {
                    hi - f64::from(h[i + 1]) - drop
                } else {
                    0.0
                };
                ex[2] = if z > 0 {
                    hi - f64::from(h[i - n]) - drop
                } else {
                    0.0
                };
                ex[3] = if z < n - 1 {
                    hi - f64::from(h[i + n]) - drop
                } else {
                    0.0
                };

                let (mut sum, mut peak) = (0.0, 0.0);
                for d in ex.iter_mut() {
                    if *d <= 0.0 {
                        *d = 0.0;
                        continue;
                    }
                    sum += *d;
                    if *d > peak {
                        peak = *d;
                    }
                }

                if sum <= 0.0 {
                    continue;
                }

                let movement = carry * peak;
                delta[i] = (f64::from(delta[i]) - movement) as f32;

                for (k, d) in ex.iter().enumerate() {
                    if *d > 0.0 {
                        let j = match k {
                            0 => i - 1,
                            1 => i + 1,
                            2 => i - n,
                            _ => i + n,
                        };
                        delta[j] = (f64::from(delta[j]) + movement * d / sum) as f32;
                    }
                }
            }
        }

        for (v, d) in h.iter_mut().zip(&delta) {
            *v = (f64::from(*v) + f64::from(*d)) as f32;
        }
    }
}

// --- shading -------------------------------------------------------------

/// `bumpNormal( height, strength )`: perturbs the normal by a world-space
/// height field with Mikkelsen's surface-gradient method, the height's
/// screen-space derivatives fed in directly; a view-space normal.
fn bump_normal(height: &NodeRef, strength: NodeRef) -> NodeRef {
    let dpdx_p = dpdx(position_view());
    let dpdy_p = dpdy(position_view());
    let r1 = cross(&dpdy_p, normal_view());
    let r2 = cross(normal_view(), &dpdx_p);
    let det = dot(&dpdx_p, &r1);
    let grad = sign(&det).mul(dpdx(height).mul(&r1).add(dpdy(height).mul(&r2)));

    det.abs()
        .mul(normal_view())
        .sub(grad.mul(strength))
        .normalize()
}

/// `terrainMaterial( minHeight, maxHeight )`: altitude- and slope-based
/// shading, all in TSL (no textures).
pub fn terrain_material(min_height: &NodeRef, max_height: &NodeRef) -> MeshStandardNodeMaterial {
    let mut material = MeshStandardNodeMaterial::standard(Color::from_hex(0xffffff), 1.0, 0.0);

    let distance = distance(position_world(), camera_position());

    // the two drivers: normalised altitude ( valley 0 → peak 1 ) and surface flatness
    let altitude = position_world()
        .y()
        .sub(min_height)
        .div(max_height.sub(min_height))
        .clamp(0.0, 1.0);
    let flatness = normal_world().y().clamp(0.0, 1.0);
    let steep = flatness.one_minus();

    // three reused noise scales: fine band-edge jitter, grain and macro
    let detail = mx_noise_float(position_world().xz().mul(0.05), 1.0, 0.0);
    let grain = mx_noise_float(position_world().xz().mul(0.18), 1.0, 0.0);
    let macro_ = mx_noise_float(position_world().xz().mul(0.012), 1.0, 0.0);

    let grass = color(0x6e7253);
    let dry_grass = color(0x8a8550);
    let forest = color(0x39402f);
    let rock = color(0x716e68);
    let scree = color(0x837a6f);
    let lichen = color(0x6c7355);
    let snow = color(0xe9ecf0);
    let snow_deep = color(0xccd6e2);

    // two band frequencies of lighter / darker stone, wobbled by noise
    let band_a = position_world()
        .y()
        .mul(0.5)
        .add(position_world().x().mul(0.08))
        .add(position_world().z().mul(0.05))
        .add(detail.mul(3.0))
        .add(macro_.mul(4.0))
        .sin();
    let band_b = position_world().y().mul(1.4).add(grain.mul(2.0)).sin();
    let strata = band_a.mul(0.6).add(band_b.mul(0.4)).mul(0.5).add(0.5);

    // lichen creeps onto the lower, gentler rock
    let lichen_mask = smoothstep(0.45, 0.72, &grain)
        .mul(smoothstep(0.62, 0.32, &steep))
        .mul(smoothstep(0.66, 0.34, &altitude));
    let rock_shade = mix(&rock, lichen, lichen_mask.mul(0.45))
        .mul(strata.mul(0.36).add(0.8))
        .mul(grain.mul(0.18).add(1.0));

    // meadow, drifting to dry grass in macro-noise patches over a mid band
    let mut surface = mix(
        grass,
        dry_grass,
        smoothstep(0.15, 0.75, &macro_).mul(smoothstep(0.22, 0.5, &altitude)),
    );

    // dark forested band on the gentle mid-slopes
    surface = mix(
        &surface,
        forest,
        smoothstep(0.16, 0.34, &altitude)
            .mul(smoothstep(0.5, 0.72, &flatness))
            .mul(0.75),
    );

    // rock by altitude, and on every steep face regardless of height
    surface = mix(
        &surface,
        &rock_shade,
        smoothstep(0.46, 0.64, altitude.add(detail.mul(0.06))),
    );
    surface = mix(&surface, &rock_shade, smoothstep(0.34, 0.62, &steep));

    // scree on the medium-steep ground below the cliffs
    let scree_mask = smoothstep(0.42, 0.7, &steep)
        .mul(smoothstep(0.35, 0.7, &flatness))
        .mul(detail.mul(0.5).add(0.5));
    surface = mix(&surface, scree, scree_mask.mul(0.5));

    // snow on high, flat ground
    let snow_mask = smoothstep(
        0.56,
        0.78,
        altitude.add(detail.mul(0.08)).add(grain.mul(0.05)),
    )
    .mul(smoothstep(0.45, 0.75, &flatness));
    let snow_color = mix(snow, snow_deep, smoothstep(0.2, 0.7, &grain).mul(0.6));
    surface = mix(&surface, snow_color, &snow_mask);

    // dark, damp ground pooling in the low flat creases
    let cavity = smoothstep(0.24, 0.06, &altitude).mul(&flatness);
    surface = surface.mul(cavity.mul(0.32).one_minus());

    // macro drift then a fine grain mottle
    surface = surface.mul(macro_.mul(0.5).add(0.5).mul(0.3).add(0.84));
    surface = surface.mul(grain.mul(0.5).add(0.5).mul(0.12).add(0.94));

    // aerial perspective
    let aerial = smoothstep(180.0, 820.0, &distance);
    surface = saturation(surface, aerial.one_minus().mul(0.5).add(0.5));
    surface = mix(&surface, color(0xcfc8ba), aerial.mul(0.62));

    material.color_node = Some(surface);
    material.roughness_node = Some(mix(float(0.95), float(0.72), &snow_mask));

    // volumetric relief noise, the fine grain skipped in the distance
    let detail_fade = smoothstep(420.0, 60.0, &distance);
    let grain_fade = smoothstep(180.0, 40.0, &distance);
    let relief_strength = mix(
        mix(float(0.25), float(0.55), &steep),
        float(0.04),
        &snow_mask,
    );
    let relief = {
        let r = to_var(None, float(0.0));
        block(
            vec![
                r.clone(),
                if_then(
                    detail_fade.greater_than(0.01),
                    vec![
                        r.assign(mx_noise_float(position_world().mul(0.6), 1.0, 0.0)),
                        if_then(
                            grain_fade.greater_than(0.01),
                            vec![r.add_assign(
                                mx_noise_float(position_world().mul(1.7), 1.0, 0.0)
                                    .mul(0.5)
                                    .mul(&grain_fade),
                            )],
                        ),
                    ],
                ),
            ],
            r,
        )
    };

    material.normal_node = Some(bump_normal(
        &relief,
        relief_strength.mul(&detail_fade).mul(0.25),
    ));

    material
}

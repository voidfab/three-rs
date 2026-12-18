//! Port of `three.js/examples/jsm/generators/city/SkyscraperGenerator.js` —
//! intricate, tripartite "Beaux-Arts / Neo-Gothic" terracotta skyscrapers
//! from a small set of parameters, baked into one non-indexed
//! [`BufferGeometry`] whose per-vertex `partId` lets one material shade every
//! zone — and `pickBuildingColor()` / `buildingPalette`, the masonry colours
//! a tower is dressed from. The material, `createSkyscraperMaterial()`, is
//! [`create_skyscraper_material`](super::create_skyscraper_material).
//!
//! Ported from three.js r187 (5f610f5), MIT; see `LICENSE-three.js`.
//!
//! The layout is the JS one in the same order: the same mulberry32 stream
//! drawn at the same points, the same snapping of floors and bays to the
//! brick module, the same face frames, bays and instance matrices, and the
//! same bake, on `f64` (JavaScript's only number type) with every attribute
//! stored as `f32`, as the JS stores them in `Float32Array`s.
//! `tests/addons_skyscraper_generator.rs` holds the port to three's class run
//! under node, for `webgpu_generator_building`'s tower, three's defaults, two
//! arcade towers and plain seeds.
//!
//! # Parameters
//!
//! The JS keeps the caller's overrides in `this.parameters` and resolves them
//! at `build()` as `Object.assign( {}, defaults, randomStyle( random ),
//! parameters )`. [`SkyscraperParameters`] is that object: every field an
//! `Option`, `None` where the caller passes nothing, so the seeded style and
//! then the defaults fill it in the same precedence.

use std::f64::consts::PI;
use std::rc::Rc;

use super::tree_generator::Mulberry32;
use crate::addons::buffer_geometry_utils::merge_geometries;
use crate::core::{BoundingSphere, BufferAttribute, BufferGeometry, ObjectRef};
use crate::extras::{Curve, Path, Shape};
use crate::geometries::{
    box_geometry, extrude_geometry, lathe_geometry, plane_geometry, shape_geometry,
    ExtrudeGeometryOptions,
};
use crate::materials::{MeshBasicNodeMaterial, MeshStandardNodeMaterial};
use crate::math::{Color, Matrix3, Matrix4, Vector2, Vector3};
use crate::objects::Mesh;

/// `PartId`: the material-zone codes baked per vertex into the merged
/// geometry, so one material can branch on `partId` and shade every zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum PartId {
    /// `WALL`: the brick walls, spandrel bands, cornices, parapets, slabs and arcade.
    Wall = 0,
    /// `PIER`: the piers between the bays.
    Pier = 1,
    /// `FRAME`: the window frames and mullions.
    Frame = 2,
    /// `ORNAMENT`: the finials.
    Ornament = 3,
    /// `GLASS`: the upper floors' panes, interior-mapped rooms behind them.
    Glass = 4,
    /// `AC`: the window AC units.
    Ac = 5,
    /// `SHOPGLASS`: the storefront glazing, interior-mapped shops behind it.
    ShopGlass = 6,
    /// `STORE`: the storefronts' bulkheads and signboards.
    Store = 7,
    /// `AWNING`: the storefronts' awnings.
    Awning = 8,
}

impl PartId {
    /// The code as the `partId` attribute stores it.
    pub fn value(self) -> f32 {
        f32::from(self as u8)
    }
}

/// `WINDOW_HEIGHT_RATIO`: the fraction of a floor's height taken by the
/// glazed opening; the remainder is the spandrel band.
const WINDOW_HEIGHT_RATIO: f64 = 0.62;

/// `WINDOW_BORDER`: the width of the flat window-frame band around the
/// glazing, shared by the frame module and the glass pane.
pub(super) const WINDOW_BORDER: f64 = 0.1;

/// `BRICK.height`: the masonry course module's height. The generator snaps
/// floors to it and the material's coursing reads the same value.
pub(super) const BRICK_HEIGHT: f64 = 0.3;
/// `BRICK.length`.
pub(super) const BRICK_LENGTH: f64 = 0.6;

/// `parameters.footprint`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Footprint {
    /// Along x, in metres.
    pub width: f64,
    /// Along z, in metres.
    pub depth: f64,
}

/// `parameters.tierFractions`: the base and crown as fractions of the
/// floors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TierFractions {
    /// The base tier's share of the floors.
    pub base: f64,
    /// The crown tier's share of the floors.
    pub crown: f64,
}

/// `parameters.baseStyle`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BaseStyle {
    /// `'storefront'`: retail storefronts along the ground floor.
    Storefront,
    /// `'arcade'`: a grand gothic arcade through the base.
    Arcade,
}

/// The parameters a [`SkyscraperGenerator`] is built from: the JS's
/// `parameters` object. Every field left `None` comes from the seeded style
/// (`randomStyle()`) or else `SkyscraperGenerator.defaults`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SkyscraperParameters {
    /// `seed` (default 35): the mulberry32 seed; `0` acts as `1`.
    pub seed: Option<f64>,
    /// `totalHeight` (default 140), rounded to whole floors.
    pub total_height: Option<f64>,
    /// `floorHeight` (default 4), snapped to the course module.
    pub floor_height: Option<f64>,
    /// `bayWidth` (default 2.6), snapped to the brick length.
    pub bay_width: Option<f64>,
    /// `stringCourseEvery` (default 6): floors between the shaft's string
    /// courses; 0 for none.
    pub string_course_every: Option<f64>,
    /// `chamferWidth` (default 4).
    pub chamfer_width: Option<f64>,
    /// `chamferCornerX` (default 1): `±1`, which corner is cut.
    pub chamfer_corner_x: Option<f64>,
    /// `chamferCornerZ` (default 1).
    pub chamfer_corner_z: Option<f64>,
    /// `setbackDepth` (default 1.5), in bays.
    pub setback_depth: Option<f64>,
    /// `acChance` (default 0.12).
    pub ac_chance: Option<f64>,
    /// `footprint` (seeded).
    pub footprint: Option<Footprint>,
    /// `tierFractions` (seeded).
    pub tier_fractions: Option<TierFractions>,
    /// `pierWidth` (seeded).
    pub pier_width: Option<f64>,
    /// `pierDepth` (seeded).
    pub pier_depth: Option<f64>,
    /// `windowReveal` (seeded).
    pub window_reveal: Option<f64>,
    /// `stringCourseHeight` (seeded).
    pub string_course_height: Option<f64>,
    /// `archBayWidthRatio` (seeded).
    pub arch_bay_width_ratio: Option<f64>,
    /// `archRise` (seeded).
    pub arch_rise: Option<f64>,
    /// `baseStyle` (seeded).
    pub base_style: Option<BaseStyle>,
}

/// `SkyscraperGenerator.defaults`.
const DEFAULT_SEED: f64 = 35.0;

/// The resolved `p` of `build()`: defaults, then the seeded style, then the
/// caller, with the masonry dimensions snapped.
#[derive(Clone, Debug)]
struct Resolved {
    total_height: f64,
    floor_height: f64,
    window_height: f64,
    bay_width: f64,
    string_course_every: f64,
    chamfer_width: f64,
    chamfer_corner_x: f64,
    chamfer_corner_z: f64,
    setback_depth: f64,
    ac_chance: f64,
    footprint: Footprint,
    tier_fractions: TierFractions,
    pier_width: f64,
    pier_depth: f64,
    window_reveal: f64,
    string_course_height: f64,
    arch_bay_width_ratio: f64,
    arch_rise: f64,
    base_style: BaseStyle,
}

/// `randomStyle( random )`'s object.
struct Style {
    footprint: Footprint,
    tier_fractions: TierFractions,
    pier_width: f64,
    pier_depth: f64,
    window_reveal: f64,
    string_course_height: f64,
    arch_bay_width_ratio: f64,
    arch_rise: f64,
    base_style: BaseStyle,
}

/// `randomStyle( random )`: the seed-driven style of a tower, drawn in the
/// JS's order (the object literal's fields evaluate top to bottom).
fn random_style(random: &mut Mulberry32) -> Style {
    let base = 0.10 + random.next() * 0.07;
    let crown = 0.08 + random.next() * 0.08;
    let width = 26.0 + random.next() * 18.0;
    let depth = 20.0 + random.next() * 14.0;
    let pier_width = 0.4 + random.next() * 0.4;
    let pier_depth = 0.3 + random.next() * 0.3;
    let window_reveal = 0.12 + random.next() * 0.1;
    let string_course_height = 0.5 + random.next() * 0.5;
    let arch_bay_width_ratio = js_round(1.5 + random.next() * 1.5);
    let arch_rise = 0.4 + random.next() * 0.5;
    // most towers get retail storefronts; a few take a grand arcade
    let base_style = if random.next() < 0.22 {
        BaseStyle::Arcade
    } else {
        BaseStyle::Storefront
    };
    Style {
        footprint: Footprint { width, depth },
        tier_fractions: TierFractions { base, crown },
        pier_width,
        pier_depth,
        window_reveal,
        string_course_height,
        arch_bay_width_ratio,
        arch_rise,
        base_style,
    }
}

/// Generates intricate, tripartite "Beaux-Arts / Neo-Gothic" terracotta
/// skyscrapers from a small set of parameters.
///
/// The mass is read as a footprint polygon (a rectangle with one chamfered
/// corner) split into vertical faces, each split into three tiers — a tall
/// arcaded base, a repeating shaft and an ornate crown — then into floors and
/// bays. A handful of authored pieces (a pier, a window, a cornice profile, a
/// gothic arch) are instanced across the whole tower, then baked — together
/// with the bespoke base arcade — into a single non-indexed
/// [`BufferGeometry`] tagged with a per-vertex `partId` ([`PartId`]) so one
/// material can shade every zone.
///
/// The generator is material agnostic — it only produces geometry. Pass a
/// single material (e.g. [`create_skyscraper_material`](super::create_skyscraper_material))
/// to dress it.
pub struct SkyscraperGenerator {
    /// `this.parameters`: the caller's overrides.
    pub parameters: SkyscraperParameters,
    /// `this.material`: a single material; the look is driven by the baked
    /// `partId` attribute. `None` builds with a plain standard material.
    pub material: Option<MeshBasicNodeMaterial>,
    /// `this.mesh`: the last `build()`'s mesh.
    pub mesh: Option<ObjectRef>,
}

impl SkyscraperGenerator {
    /// `new SkyscraperGenerator( parameters, material )`.
    pub fn new(parameters: SkyscraperParameters, material: Option<MeshBasicNodeMaterial>) -> Self {
        Self {
            parameters,
            material,
            mesh: None,
        }
    }

    /// `setParameters( parameters )`: replaces the fields `parameters` sets
    /// (`Object.assign`), keeping the rest.
    pub fn set_parameters(&mut self, parameters: SkyscraperParameters) -> &mut Self {
        macro_rules! assign {
            ($($field:ident),*) => {
                $(if parameters.$field.is_some() {
                    self.parameters.$field = parameters.$field;
                })*
            };
        }
        assign!(
            seed,
            total_height,
            floor_height,
            bay_width,
            string_course_every,
            chamfer_width,
            chamfer_corner_x,
            chamfer_corner_z,
            setback_depth,
            ac_chance,
            footprint,
            tier_fractions,
            pier_width,
            pier_depth,
            window_reveal,
            string_course_height,
            arch_bay_width_ratio,
            arch_rise,
            base_style
        );
        self
    }

    /// The precedence of `build()`: fixed defaults < seed-driven style <
    /// caller parameters, then the masonry dimensions snapped to the brick
    /// module so the procedural brickwork (courses up local Y, columns along
    /// each face) lines up with the geometry.
    fn resolve(&self) -> Resolved {
        let c = &self.parameters;
        let mut random = Mulberry32::new(js_to_uint32(c.seed.unwrap_or(DEFAULT_SEED)));
        let style = random_style(&mut random);

        let mut p = Resolved {
            total_height: c.total_height.unwrap_or(140.0),
            floor_height: c.floor_height.unwrap_or(4.0),
            window_height: 0.0,
            bay_width: c.bay_width.unwrap_or(2.6),
            string_course_every: c.string_course_every.unwrap_or(6.0),
            chamfer_width: c.chamfer_width.unwrap_or(4.0),
            chamfer_corner_x: c.chamfer_corner_x.unwrap_or(1.0),
            chamfer_corner_z: c.chamfer_corner_z.unwrap_or(1.0),
            setback_depth: c.setback_depth.unwrap_or(1.5),
            ac_chance: c.ac_chance.unwrap_or(0.12),
            footprint: c.footprint.unwrap_or(style.footprint),
            tier_fractions: c.tier_fractions.unwrap_or(style.tier_fractions),
            pier_width: c.pier_width.unwrap_or(style.pier_width),
            pier_depth: c.pier_depth.unwrap_or(style.pier_depth),
            window_reveal: c.window_reveal.unwrap_or(style.window_reveal),
            string_course_height: c.string_course_height.unwrap_or(style.string_course_height),
            arch_bay_width_ratio: c.arch_bay_width_ratio.unwrap_or(style.arch_bay_width_ratio),
            arch_rise: c.arch_rise.unwrap_or(style.arch_rise),
            base_style: c.base_style.unwrap_or(style.base_style),
        };

        // a course pair, so floor / window halves still land on a joint
        let v_module = BRICK_HEIGHT * 2.0;
        p.floor_height = js_max(
            v_module * 3.0,
            js_round(p.floor_height / v_module) * v_module,
        );
        p.window_height = js_round(p.floor_height * WINDOW_HEIGHT_RATIO / v_module) * v_module;
        p.bay_width = js_max(
            BRICK_LENGTH * 3.0,
            js_round(p.bay_width / BRICK_LENGTH) * BRICK_LENGTH,
        );
        p.pier_width = js_max(
            BRICK_LENGTH,
            js_round(p.pier_width / BRICK_LENGTH) * BRICK_LENGTH,
        );
        p
    }

    /// `build()`'s geometry: every part of the tower baked into one
    /// non-indexed [`BufferGeometry`] with `position`, `normal`, `uv`,
    /// `partId`, `roomCenter` and `roomSize`, and the bounding sphere the
    /// bake gathers.
    pub fn build_geometry(&self) -> BufferGeometry {
        let mut p = self.resolve();

        // vertical layout: base / shaft / crown as whole floor counts, so every
        // floor line sits on a course ( the requested total height is rounded
        // to suit )
        let floors = js_max(3.0, js_round(p.total_height / p.floor_height));
        let base_floors = js_max(1.0, js_round(floors * p.tier_fractions.base));
        let crown_floors = js_max(1.0, js_round(floors * p.tier_fractions.crown));
        let shaft_floors = js_max(1.0, floors - base_floors - crown_floors);

        let base_height = base_floors * p.floor_height;
        let crown_height = crown_floors * p.floor_height;
        let shaft_height = shaft_floors * p.floor_height;
        p.total_height = base_height + shaft_height + crown_height;

        let base_top = base_height;
        let shaft_top = base_height + shaft_height;

        // one accumulator per kind of part, mostly instance matrices. kept
        // separate so the bake below can order them by draw order ( which
        // controls overdraw ), not build order.

        let mut parts = Parts::default();

        // footprints: full mass, and the inset crown after the setback

        let footprint = build_footprint(
            p.footprint.width,
            p.footprint.depth,
            p.chamfer_width,
            p.chamfer_corner_x,
            p.chamfer_corner_z,
        );
        let faces = build_faces(&footprint);

        let inset = p.setback_depth * p.bay_width;
        let crown_footprint = build_footprint(
            js_max(p.bay_width * 2.0, p.footprint.width - inset * 2.0),
            js_max(p.bay_width * 2.0, p.footprint.depth - inset * 2.0),
            js_max(0.0, p.chamfer_width - inset),
            p.chamfer_corner_x,
            p.chamfer_corner_z,
        );
        let crown_faces = build_faces(&crown_footprint);

        // --- generate the parts -----------------------------------------------

        let crown_cornice = p.string_course_height * 1.6; // the crown's heavy cap; its piers stop below it

        // the street-level retail floor; a few larger towers take a grand arcade instead
        let ground_height = p.floor_height;
        let use_arcade = p.base_style == BaseStyle::Arcade && base_height > ground_height * 1.5;

        // shaft and crown are the same facade over different faces, spans and
        // pier heights; the masonry base above the storefront is that facade again
        let mut tiers: Vec<Tier<'_>> = vec![
            Tier {
                faces: &faces,
                bottom: base_top,
                height: shaft_height,
                pier_height: shaft_height,
                ac: true,
            },
            Tier {
                faces: &crown_faces,
                bottom: shaft_top,
                height: crown_height,
                pier_height: crown_height - crown_cornice,
                ac: false,
            },
        ];

        if !use_arcade && base_height > ground_height + 0.1 {
            tiers.push(Tier {
                faces: &faces,
                bottom: ground_height,
                height: base_height - ground_height,
                pier_height: base_height - ground_height,
                ac: false,
            });
        }

        for t in &tiers {
            for frame in t.faces {
                add_windows(frame, &mut parts, t.ac, t.bottom, t.height, &p);
                add_wall(
                    &mut parts.back_walls,
                    frame,
                    t.bottom,
                    t.bottom + t.height,
                    0.8,
                    -0.6,
                );
                add_spandrel_bands(&mut parts.bands, frame, t.bottom, t.height, &p);
                add_piers(frame, t.bottom, t.pier_height, &p, &mut parts);
            }
        }

        // the ground floor: NYC retail storefronts, or a grand gothic arcade.
        // either is capped by the base string course
        for frame in &faces {
            if use_arcade {
                add_arcade(&mut parts.extras, frame, base_height, &p);
            } else {
                add_storefront(frame, ground_height, &p, &mut parts);
            }

            add_cornice(
                &mut parts.trim,
                frame,
                base_top - p.string_course_height,
                p.string_course_height,
                0.5,
            );
        }

        // periodic string courses banding the shaft
        if p.string_course_every > 0.0 {
            let mut f = p.string_course_every;
            while f < shaft_floors {
                for frame in &faces {
                    add_cornice(
                        &mut parts.trim,
                        frame,
                        base_top + f * p.floor_height - p.string_course_height * 0.5,
                        p.string_course_height,
                        0.3,
                    );
                }
                f += p.string_course_every;
            }
        }

        // the crown's heavy cornice, its parapet and the finials along the top
        for frame in &crown_faces {
            add_cornice(
                &mut parts.trim,
                frame,
                p.total_height - crown_cornice,
                crown_cornice,
                0.9,
            );
            add_parapet(&mut parts.trim, frame, p.total_height, &p);
            add_finials(frame, &mut parts.finials, shaft_top, crown_height, &p);
        }

        // thin slabs capping the setback ledge and the roof
        parts.extras.push(slab(&footprint, shaft_top, 0.6));
        parts
            .extras
            .push(slab(&crown_footprint, p.total_height, 0.6));

        // --- bake every part into one geometry ---------------------------------

        // one mesh = one draw the renderer can't sort, so bake order is draw
        // order: the facade front-to-back, the backing wall last so its hidden
        // fragments never shade.

        let unit_box = box_geometry(1.0, 1.0, 1.0, 1, 1, 1).to_non_indexed();
        let unit_plane = plane_geometry(1.0, 1.0, 1, 1).to_non_indexed();
        let window = build_window_geometry(&p);
        let glass = build_glass_geometry(&p).to_non_indexed();
        let finial = build_finial_geometry(&p).to_non_indexed();
        let piers: Vec<(BufferGeometry, Vec<Matrix4>)> = parts
            .piers
            .iter()
            .map(|(key, matrices)| {
                (
                    build_pier_geometry(&p, *key as f64 / 1000.0),
                    matrices.clone(),
                )
            })
            .collect();
        let extras: Vec<BufferGeometry> = parts
            .extras
            .iter()
            .map(BufferGeometry::to_non_indexed)
            .collect();
        let identity = [Matrix4::identity()];

        let mut groups = vec![
            BakeGroup::rigid(&window, &parts.windows, PartId::Frame),
            BakeGroup {
                rooms: Some(&parts.glass_rooms),
                ..BakeGroup::rigid(&glass, &parts.glass, PartId::Glass)
            },
            // scaled per shop, so not rigid
            BakeGroup {
                rooms: Some(&parts.shop_rooms),
                ..BakeGroup::scaled(&unit_plane, &parts.shop_glass, PartId::ShopGlass)
            },
            BakeGroup::scaled(&unit_box, &parts.mullions, PartId::Frame),
            BakeGroup::scaled(&unit_box, &parts.store_bands, PartId::Store),
            BakeGroup::scaled(&unit_box, &parts.awnings, PartId::Awning),
            BakeGroup::scaled(&unit_box, &parts.bands, PartId::Wall),
        ];

        for (geometry, matrices) in &piers {
            groups.push(BakeGroup::rigid(geometry, matrices, PartId::Pier));
        }

        groups.push(BakeGroup::scaled(&unit_box, &parts.trim, PartId::Wall)); // cornices, parapets
        groups.push(BakeGroup::scaled(&unit_box, &parts.ac_units, PartId::Ac));
        groups.push(BakeGroup::rigid(&finial, &parts.finials, PartId::Ornament));

        // base arcade + slabs, in building-local space
        for geometry in &extras {
            groups.push(BakeGroup::rigid(geometry, &identity, PartId::Wall));
        }

        groups.push(BakeGroup::scaled(
            &unit_box,
            &parts.back_walls,
            PartId::Wall,
        )); // last — hidden behind the facade

        bake_groups(&groups)
    }

    /// `build()`: a new [`Mesh`] named `Skyscraper` over a fresh geometry,
    /// with the generator's material or, without one, a plain
    /// `MeshStandardMaterial( { color: 0xddccaa, roughness: 0.9 } )`. The
    /// previous mesh is let go (`dispose()`).
    pub fn build(&mut self) -> ObjectRef {
        let geometry = Rc::new(self.build_geometry());
        let material = self.material.clone().unwrap_or_else(|| {
            MeshStandardNodeMaterial::standard(Color::from_hex(0xddccaa), 0.9, 0.0)
        });
        let mesh = Mesh::new(geometry, material);
        mesh.borrow_mut().name = "Skyscraper".to_string();

        self.dispose();
        self.mesh = Some(mesh.clone());

        mesh
    }

    /// `rebuild()`.
    pub fn rebuild(&mut self) -> ObjectRef {
        self.build()
    }

    /// `dispose()`: lets the last mesh go.
    pub fn dispose(&mut self) {
        self.mesh = None;
    }
}

/// The accumulators of `build()`, one per kind of part.
#[derive(Default)]
struct Parts {
    windows: Vec<Matrix4>,
    glass: Vec<Matrix4>,
    /// per-glass interior-mapping room ( centre + size ), aligned with `glass`
    glass_rooms: Vec<Room>,
    /// the thin wall closing the volume behind the glass
    back_walls: Vec<Matrix4>,
    /// spandrel bands, one at each floor line
    bands: Vec<Matrix4>,
    /// ground-floor display glazing ( scaled unit quads )
    shop_glass: Vec<Matrix4>,
    /// interior-mapping room per shop, aligned with `shop_glass`
    shop_rooms: Vec<Room>,
    /// slim shopfront dividers
    mullions: Vec<Matrix4>,
    /// storefront bulkhead and signboard fascia
    store_bands: Vec<Matrix4>,
    /// projecting shop awnings
    awnings: Vec<Matrix4>,
    /// pier height ( × 1000, rounded ) -> matrices, in insertion order (the
    /// JS's `Map`), so each tier's continuous piers share one geometry
    piers: Vec<(i64, Vec<Matrix4>)>,
    /// cornices and parapets ( axis-aligned unit boxes )
    trim: Vec<Matrix4>,
    /// window air-conditioner boxes on a random subset of shaft windows
    ac_units: Vec<Matrix4>,
    /// pinnacles along the crown
    finials: Vec<Matrix4>,
    /// bespoke geometry: the base arcade and the setback / roof slabs
    extras: Vec<BufferGeometry>,
}

impl Parts {
    /// `addPier( frame, u, vBottom, height )`: bucket equal pier heights.
    fn add_pier(&mut self, frame: &FaceFrame, u: f64, v_bottom: f64, height: f64) {
        let key = js_round(height * 1000.0) as i64;
        let matrix = frame.matrix(u, v_bottom, 0.0);
        match self.piers.iter_mut().find(|(k, _)| *k == key) {
            Some((_, matrices)) => matrices.push(matrix),
            None => self.piers.push((key, vec![matrix])),
        }
    }
}

/// One entry of `build()`'s `tiers`.
struct Tier<'a> {
    faces: &'a [FaceFrame],
    bottom: f64,
    height: f64,
    pier_height: f64,
    /// whether this tier's windows take AC units ( `ac: acUnits` )
    ac: bool,
}

/// The interior-mapping room a glass pane looks into: its centre on the
/// facade and its width × height.
#[derive(Clone, Copy, Debug)]
struct Room {
    center: Vector3,
    size: Vector2,
}

/// One group of `bakeGroups( groups )`.
struct BakeGroup<'a> {
    geometry: &'a BufferGeometry,
    matrices: &'a [Matrix4],
    part_id: PartId,
    /// per-instance rooms, glass only
    rooms: Option<&'a [Room]>,
    /// pure rotation ( + translation ): the normal matrix is the rotation itself
    rigid: bool,
}

impl<'a> BakeGroup<'a> {
    fn rigid(geometry: &'a BufferGeometry, matrices: &'a [Matrix4], part_id: PartId) -> Self {
        Self {
            geometry,
            matrices,
            part_id,
            rooms: None,
            rigid: true,
        }
    }

    fn scaled(geometry: &'a BufferGeometry, matrices: &'a [Matrix4], part_id: PartId) -> Self {
        Self {
            rigid: false,
            ..Self::rigid(geometry, matrices, part_id)
        }
    }
}

/// `bakeGroups( groups )`: bakes a list of instance groups into one
/// non-indexed [`BufferGeometry`]. Each group is a base geometry
/// ( position + normal + uv ), its `Matrix4` placements and a `partId`
/// written to a per-vertex attribute; the glass groups also write the room
/// each pane looks into. The bounding sphere falls out of the AABB gathered
/// while transforming.
fn bake_groups(groups: &[BakeGroup<'_>]) -> BufferGeometry {
    let total: usize = groups
        .iter()
        .map(|g| attribute(g.geometry, "position").count() * g.matrices.len())
        .sum();

    let mut position = vec![0.0f32; total * 3];
    let mut normal = vec![0.0f32; total * 3];
    let mut uv = vec![0.0f32; total * 2];
    let mut part_id = vec![0.0f32; total];
    // per-window interior-mapping room ( centre + size ) the glass pane looks
    // into; only the glass group writes it, every other vertex stays zero.
    let mut room_center = vec![0.0f32; total * 3];
    let mut room_size = vec![0.0f32; total * 2];

    let mut w = 0usize;

    let (mut min_x, mut min_y, mut min_z) = (f64::INFINITY, f64::INFINITY, f64::INFINITY);
    let (mut max_x, mut max_y, mut max_z) =
        (f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);

    let mut normal_matrix = Matrix3::identity();

    for group in groups {
        let p_attr = attribute(group.geometry, "position");
        let n_attr = attribute(group.geometry, "normal");
        let u_attr = attribute(group.geometry, "uv");
        let pa = p_attr.array();
        let na = n_attr.array();
        let ua = u_attr.array();
        let count = p_attr.count();
        let id = group.part_id.value();

        for (i, matrix) in group.matrices.iter().enumerate() {
            let room = group.rooms.map(|rooms| rooms[i]);

            let e = &matrix.elements;
            let (e0, e1, e2, e4, e5, e6, e8, e9, e10, e12, e13, e14) = (
                e[0], e[1], e[2], e[4], e[5], e[6], e[8], e[9], e[10], e[12], e[13], e[14],
            );

            // for a rigid frame the inverse-transpose equals the rotation, so
            // its columns are read straight from the matrix
            let n = if group.rigid {
                [e0, e1, e2, e4, e5, e6, e8, e9, e10]
            } else {
                normal_matrix.get_normal_matrix(matrix).elements
            };

            for v in 0..count {
                let (v3, w3) = (v * 3, w * 3);
                let (x, y, z) = (
                    f64::from(pa[v3]),
                    f64::from(pa[v3 + 1]),
                    f64::from(pa[v3 + 2]),
                );
                let wx = e0 * x + e4 * y + e8 * z + e12;
                let wy = e1 * x + e5 * y + e9 * z + e13;
                let wz = e2 * x + e6 * y + e10 * z + e14;
                position[w3] = wx as f32;
                position[w3 + 1] = wy as f32;
                position[w3 + 2] = wz as f32;
                if wx < min_x {
                    min_x = wx;
                }
                if wx > max_x {
                    max_x = wx;
                }
                if wy < min_y {
                    min_y = wy;
                }
                if wy > max_y {
                    max_y = wy;
                }
                if wz < min_z {
                    min_z = wz;
                }
                if wz > max_z {
                    max_z = wz;
                }

                let (nx, ny, nz) = (
                    f64::from(na[v3]),
                    f64::from(na[v3 + 1]),
                    f64::from(na[v3 + 2]),
                );
                let tx = n[0] * nx + n[3] * ny + n[6] * nz;
                let ty = n[1] * nx + n[4] * ny + n[7] * nz;
                let tz = n[2] * nx + n[5] * ny + n[8] * nz;
                let len = (tx * tx + ty * ty + tz * tz).sqrt();
                let inv = 1.0 / if len == 0.0 || len.is_nan() { 1.0 } else { len };
                normal[w3] = (tx * inv) as f32;
                normal[w3 + 1] = (ty * inv) as f32;
                normal[w3 + 2] = (tz * inv) as f32;

                uv[w * 2] = ua[v * 2];
                uv[w * 2 + 1] = ua[v * 2 + 1];
                part_id[w] = id;

                if let Some(room) = room {
                    room_center[w3] = room.center.x as f32;
                    room_center[w3 + 1] = room.center.y as f32;
                    room_center[w3 + 2] = room.center.z as f32;
                    room_size[w * 2] = room.size.x as f32;
                    room_size[w * 2 + 1] = room.size.y as f32;
                }

                w += 1;
            }
        }
    }

    let mut geometry = BufferGeometry::new();
    geometry.set_attribute("position", BufferAttribute::new(position, 3));
    geometry.set_attribute("normal", BufferAttribute::new(normal, 3));
    geometry.set_attribute("uv", BufferAttribute::new(uv, 2));
    geometry.set_attribute("partId", BufferAttribute::new(part_id, 1));
    geometry.set_attribute("roomCenter", BufferAttribute::new(room_center, 3));
    geometry.set_attribute("roomSize", BufferAttribute::new(room_size, 2));

    geometry.bounding_sphere = Some(BoundingSphere {
        center: Vector3::new(
            (min_x + max_x) / 2.0,
            (min_y + max_y) / 2.0,
            (min_z + max_z) / 2.0,
        ),
        radius: js_hypot(&[max_x - min_x, max_y - min_y, max_z - min_z]) / 2.0,
    });

    geometry
}

fn attribute<'a>(geometry: &'a BufferGeometry, name: &str) -> &'a BufferAttribute {
    geometry
        .get_attribute(name)
        .unwrap_or_else(|| panic!("a skyscraper part without `{name}`"))
}

/// `merge( geometries )`: merging requires all-indexed or all-non-indexed
/// inputs; extrusions are non-indexed while boxes/planes are indexed, so
/// normalize before merging.
fn merge(geometries: &[BufferGeometry]) -> BufferGeometry {
    let flat: Vec<BufferGeometry> = geometries
        .iter()
        .map(BufferGeometry::to_non_indexed)
        .collect();
    let refs: Vec<&BufferGeometry> = flat.iter().collect();
    merge_geometries(&refs, false).expect("the skyscraper's parts share position, normal and uv")
}

// --- footprint & faces ---------------------------------------------------

/// `buildFootprint( width, depth, chamfer, cornerX, cornerZ )`: a rectangle
/// (centred at the origin in the XZ plane) with one corner cut at 45
/// degrees, as an ordered list of `Vector2( x, z )`. `corner_x` /
/// `corner_z` ( each ±1 ) pick which corner is cut.
fn build_footprint(
    width: f64,
    depth: f64,
    chamfer: f64,
    corner_x: f64,
    corner_z: f64,
) -> Vec<Vector2> {
    let hw = width / 2.0;
    let hd = depth / 2.0;
    let c = js_min(js_min(chamfer, hw), hd);

    // the four corners, counter-clockwise
    let corners = [
        Vector2::new(hw, hd),
        Vector2::new(-hw, hd),
        Vector2::new(-hw, -hd),
        Vector2::new(hw, -hd),
    ];

    let mut points = Vec::new();

    for (i, corner) in corners.iter().enumerate() {
        // cut the requested corner: replace it with two points pulled back
        // along each adjacent edge, leaving a 45° face that points out to that
        // corner
        if c > 0.0 && js_sign(corner.x) == corner_x && js_sign(corner.y) == corner_z {
            let prev = corners[(i + 3) % 4];
            let next = corners[(i + 1) % 4];
            let mut a = *corner;
            a.lerp(&prev, c / corner.distance_to(&prev));
            points.push(a);
            let mut b = *corner;
            b.lerp(&next, c / corner.distance_to(&next));
            points.push(b);
        } else {
            points.push(*corner);
        }
    }

    points
}

/// `buildFaces( points )`: a face frame per footprint edge — an orthonormal
/// basis ( u along the edge, v up, n outward ) plus an origin and length.
fn build_faces(points: &[Vector2]) -> Vec<FaceFrame> {
    let mut faces = Vec::new();
    let up = Vector3::new(0.0, 1.0, 0.0);

    for i in 0..points.len() {
        let a = points[i];
        let b = points[(i + 1) % points.len()];

        // outward normal: perpendicular to the edge, pointing away from the
        // origin (the footprint is centred there)

        let mut n = Vector3::new(b.y - a.y, 0.0, -(b.x - a.x));
        n.normalize();
        let mid = Vector3::new((a.x + b.x) / 2.0, 0.0, (a.y + b.y) / 2.0);
        if n.dot(&mid) < 0.0 {
            n.negate();
        }

        // right-handed basis: u = v × n, so makeBasis( u, v, n ) is a pure rotation

        let mut u = Vector3::ZERO;
        u.cross_vectors(&up, &n);
        u.normalize();

        let pa = Vector3::new(a.x, 0.0, a.y);
        let pb = Vector3::new(b.x, 0.0, b.y);
        let length = pa.distance_to(&pb);

        // the edge end that u points away from becomes the origin

        let mut edge = pb;
        edge.sub(&pa);
        let origin = if edge.dot(&u) > 0.0 { pa } else { pb };

        faces.push(FaceFrame {
            origin,
            u,
            v: up,
            n,
            length,
        });
    }

    faces
}

/// `FaceFrame`: a face's local ( u along edge, v up, n outward ) frame in
/// world space.
#[derive(Clone, Copy, Debug)]
struct FaceFrame {
    origin: Vector3,
    u: Vector3,
    v: Vector3,
    n: Vector3,
    length: f64,
}

/// `frame.bays( bayWidth )`.
struct Bays {
    count: usize,
    margin: f64,
    width: f64,
}

impl FaceFrame {
    /// `point( u, v, w )`.
    fn point(&self, u: f64, v: f64, w: f64) -> Vector3 {
        let mut target = self.origin;
        target
            .add_scaled_vector(&self.u, u)
            .add_scaled_vector(&self.v, v)
            .add_scaled_vector(&self.n, w);
        target
    }

    /// `matrix( u, v, w )`: places a piece authored in the canonical local
    /// frame ( x across, y up, z outward ).
    fn matrix(&self, u: f64, v: f64, w: f64) -> Matrix4 {
        let p = self.point(u, v, w);
        let mut m = Matrix4::identity();
        m.make_basis(&self.u, &self.v, &self.n)
            .set_position(p.x, p.y, p.z);
        m
    }

    /// `bays( bayWidth )`: how many bays of `bay_width` fit, with the
    /// remainder split into end margins.
    fn bays(&self, bay_width: f64) -> Bays {
        let count = js_max(1.0, (self.length / bay_width).floor());
        let margin = (self.length - count * bay_width) / 2.0;
        Bays {
            count: count as usize,
            margin,
            width: bay_width,
        }
    }
}

// --- shell pieces --------------------------------------------------------

/// `boxMatrix( frame, u, v, w, sizeU, sizeV, sizeN )`: a `Matrix4` mapping
/// the shared unit box ( 1×1×1, centred ) onto a face-aligned box of the
/// given size, centred at the given face-local point.
#[allow(clippy::too_many_arguments)] // the JS signature
fn box_matrix(
    frame: &FaceFrame,
    u: f64,
    v: f64,
    w: f64,
    size_u: f64,
    size_v: f64,
    size_n: f64,
) -> Matrix4 {
    let p = frame.point(u, v, w);
    let mut m = Matrix4::identity();
    m.make_basis(&frame.u, &frame.v, &frame.n)
        .scale(&Vector3::new(size_u, size_v, size_n))
        .set_position(p.x, p.y, p.z);
    m
}

/// `addWall( target, frame, vBottom, vTop, thickness, front )`.
fn add_wall(
    target: &mut Vec<Matrix4>,
    frame: &FaceFrame,
    v_bottom: f64,
    v_top: f64,
    thickness: f64,
    front: f64,
) {
    let h = v_top - v_bottom;
    target.push(box_matrix(
        frame,
        frame.length / 2.0,
        v_bottom + h / 2.0,
        front - thickness / 2.0,
        frame.length + thickness * 2.0,
        h,
        thickness,
    ));
}

/// `addSpandrelBands( target, frame, vBottom, height, p )`: horizontal
/// terracotta bands at every floor line. Together with the projecting piers
/// they form the facade grid; the gaps between them are the window openings,
/// with glass set behind.
fn add_spandrel_bands(
    target: &mut Vec<Matrix4>,
    frame: &FaceFrame,
    v_bottom: f64,
    height: f64,
    p: &Resolved,
) {
    let floors = js_max(1.0, js_round(height / p.floor_height));
    let fh = height / floors;
    let band_height = p.floor_height - p.window_height; // whole courses: floor minus the glazed opening

    // pull the ends in by the band depth so a band doesn't poke its end-cap
    // into the plane of the perpendicular face at the corners ( overdraw )
    let band_length = js_max(0.2, frame.length - 0.6);

    let v_top = v_bottom + height;

    let mut f = 0.0;
    while f <= floors {
        // the end bands ( f = 0 / f = floors ) are centred on the tier
        // boundary; clamp them so they don't extend into the neighbouring tier
        let center = v_bottom + f * fh;
        let top = js_min(center + band_height / 2.0, v_top);
        let bottom = js_max(center - band_height / 2.0, v_bottom);
        let h = top - bottom;
        if h > 0.0 {
            // front flush at w = 0, meeting the backing wall behind
            target.push(box_matrix(
                frame,
                frame.length / 2.0,
                (top + bottom) / 2.0,
                -0.3,
                band_length,
                h,
                0.6,
            ));
        }
        f += 1.0;
    }
}

/// `slab( footprint, y, thickness )`: a thin cap following the footprint
/// outline ( so the chamfered corner is cut ), inset a little so its edge
/// tucks just behind the facade, its top dropped just below `y`.
fn slab(footprint: &[Vector2], y: f64, thickness: f64) -> BufferGeometry {
    let inset = 0.8;
    let (mut cx, mut cz) = (0.0, 0.0);
    for p in footprint {
        cx += p.x;
        cz += p.y;
    }

    cx /= footprint.len() as f64;
    cz /= footprint.len() as f64;

    // consistent ( CCW ) winding so the extrude caps face up / down correctly
    let mut area = 0.0;
    for i in 0..footprint.len() {
        let (a, b) = (footprint[i], footprint[(i + 1) % footprint.len()]);
        area += a.x * b.y - b.x * a.y;
    }

    let pts: Vec<Vector2> = if area < 0.0 {
        footprint.iter().rev().copied().collect()
    } else {
        footprint.to_vec()
    };

    let mut shape = Shape::new();
    for (i, p) in pts.iter().enumerate() {
        let (dx, dz) = (cx - p.x, cz - p.y);
        let d = js_or_one(js_hypot(&[dx, dz]));
        let x = p.x + dx / d * inset;
        let z = p.y + dz / d * inset;
        if i == 0 {
            shape.move_to(x, z);
        } else {
            shape.line_to(x, z);
        }
    }

    // extrude the XZ outline downward by the thickness, the top dropped just
    // below height y, out of the plane of the surrounding wall tops
    let drop = 0.2;
    let options = ExtrudeGeometryOptions {
        depth: thickness,
        bevel_enabled: false,
        ..ExtrudeGeometryOptions::default()
    };
    let mut geometry = extrude_geometry(&[shape], &options);
    geometry.rotate_x(PI / 2.0);
    geometry.translate(0.0, y - drop, 0.0);
    geometry
}

/// `addCornice( target, frame, vBottom, height, depth )`: a two-step
/// projecting cornice / string-course band wrapping a face.
fn add_cornice(
    target: &mut Vec<Matrix4>,
    frame: &FaceFrame,
    v_bottom: f64,
    height: f64,
    depth: f64,
) {
    target.push(box_matrix(
        frame,
        frame.length / 2.0,
        v_bottom + height * 0.275,
        depth / 2.0,
        frame.length,
        height * 0.55,
        depth,
    ));
    target.push(box_matrix(
        frame,
        frame.length / 2.0,
        v_bottom + height * 0.775,
        depth * 0.85,
        frame.length,
        height * 0.45,
        depth * 1.7,
    ));
}

/// `addParapet( target, frame, vTop, p )`: a low parapet wall capping the
/// crown.
fn add_parapet(target: &mut Vec<Matrix4>, frame: &FaceFrame, v_top: f64, p: &Resolved) {
    let height = 1.4;
    target.push(box_matrix(
        frame,
        frame.length / 2.0,
        v_top + height / 2.0,
        p.pier_depth * 0.4,
        frame.length,
        height,
        p.pier_depth * 0.8,
    ));
}

/// `buildArchReveals( holes, depth, curveSegments )`: the arch openings'
/// inner reveal walls, each hole outline swept back to the wall thickness;
/// holes wind clockwise, so an edge's inward normal is ( dy, -dx ).
fn build_arch_reveals(holes: &[Path], depth: f64, curve_segments: usize) -> BufferGeometry {
    let (mut positions, mut normals, mut uvs): (Vec<f32>, Vec<f32>, Vec<f32>) =
        (Vec::new(), Vec::new(), Vec::new());

    for hole in holes {
        let points = hole.get_points(curve_segments);

        for i in 0..points.len().saturating_sub(1) {
            let (a, b) = (points[i], points[i + 1]);
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let inv = 1.0 / js_or_one(js_hypot(&[dx, dy]));
            let (nx, ny) = (dy * inv, -dx * inv);

            // the two triangles of the quad a → b, both facing into the opening
            for value in [a.x, a.y, 0.0, a.x, a.y, -depth, b.x, b.y, -depth] {
                positions.push(value as f32);
            }
            for value in [a.x, a.y, 0.0, b.x, b.y, -depth, b.x, b.y, 0.0] {
                positions.push(value as f32);
            }

            for _ in 0..6 {
                normals.extend([nx as f32, ny as f32, 0.0]);
                uvs.extend([0.0f32, 0.0]);
            }
        }
    }

    let mut geometry = BufferGeometry::new();
    geometry.set_attribute("position", BufferAttribute::new(positions, 3));
    geometry.set_attribute("normal", BufferAttribute::new(normals, 3));
    geometry.set_attribute("uv", BufferAttribute::new(uvs, 2));
    geometry
}

/// `addArcade( target, frame, height, p )`: the base storey, a wall pierced
/// by tall pointed-arch openings, built as a flat front face and the
/// openings' reveals so they read as deep recesses, with a dark plane set
/// behind the openings.
fn add_arcade(target: &mut Vec<BufferGeometry>, frame: &FaceFrame, height: f64, p: &Resolved) {
    let arch_width = p.bay_width * p.arch_bay_width_ratio;
    let Bays { count, margin, .. } = frame.bays(arch_width);

    let sill = height * 0.04;
    let spring = height * 0.55;
    let apex = js_min(
        height * 0.96,
        spring + (arch_width / 2.0) * (0.8 + p.arch_rise),
    );

    let mut shape = Shape::new();
    shape.move_to(0.0, 0.0);
    shape.line_to(frame.length, 0.0);
    shape.line_to(frame.length, height);
    shape.line_to(0.0, height);
    shape.line_to(0.0, 0.0);

    for i in 0..count {
        let cx = margin + (i as f64 + 0.5) * arch_width;
        let hw = arch_width * 0.34;

        let mut hole = Path::new();
        hole.move_to(cx - hw, sill);
        hole.line_to(cx - hw, spring);
        hole.quadratic_curve_to(cx - hw, apex, cx, apex);
        hole.quadratic_curve_to(cx + hw, apex, cx + hw, spring);
        hole.line_to(cx + hw, sill);
        hole.line_to(cx - hw, sill);
        shape.holes.push(hole);
    }

    let thickness = 1.1;
    let curve_segments = 8;

    // flat front face plus the swept reveals; the openings show through to the dark plane behind
    let front = shape_geometry(&shape, curve_segments);
    let reveals = build_arch_reveals(&shape.holes, thickness, curve_segments);
    let mut geometry = merge(&[front, reveals]);
    geometry.apply_matrix4(&frame.matrix(0.0, 0.0, 0.0));

    target.push(geometry);

    // a dark plane set behind the openings so the recesses read

    let mut back = plane_geometry(frame.length, height, 1, 1);
    back.apply_matrix4(&frame.matrix(frame.length / 2.0, height / 2.0, -thickness - 0.4));
    target.push(back);
}

/// `addStorefront( frame, height, p, parts )`: the street-level retail
/// front — glazed shopfronts on a low bulkhead, under a signboard fascia,
/// framed by the building's ground-floor piers and split by slim mullions,
/// with a projecting awning over some shops.
fn add_storefront(frame: &FaceFrame, height: f64, p: &Resolved, parts: &mut Parts) {
    let bulkhead = 0.5; // the solid kickplate the glazing stands on
    let fascia = js_min(0.9, height * 0.22); // the signboard band above the glass
    let glass_bottom = bulkhead;
    let glass_height = height - fascia - bulkhead;
    let len = frame.length;

    // a stone bulkhead and a projecting signboard band run the full face
    parts.store_bands.push(box_matrix(
        frame,
        len / 2.0,
        bulkhead / 2.0,
        0.0,
        len,
        bulkhead,
        0.55,
    ));
    parts.store_bands.push(box_matrix(
        frame,
        len / 2.0,
        height - fascia / 2.0,
        0.08,
        len,
        fascia,
        0.72,
    ));

    // the shop interior wall behind the glazing
    add_wall(&mut parts.back_walls, frame, 0.0, height, 0.8, -0.6);

    // shopfronts are wider than the window bays above, so group bays into ~4 m shops
    let shop_width = js_max(4.0, p.bay_width * 2.0);
    let Bays {
        count,
        margin,
        width,
    } = frame.bays(shop_width);

    for i in 0..count {
        let i_f = i as f64;
        let x0 = margin + i_f * width;
        let cx = x0 + width / 2.0;

        // a structural pier at each shopfront edge, full ground-floor height
        parts.add_pier(frame, x0, 0.0, height);

        // the display glazing for this shop, set back behind the frame, with
        // the interior-mapping room it looks into
        let reveal = 0.18;
        let gw = width - p.pier_width - 0.12;
        let cy = glass_bottom + glass_height / 2.0;
        parts
            .shop_glass
            .push(box_matrix(frame, cx, cy, -reveal, gw, glass_height, 1.0));
        parts.shop_rooms.push(Room {
            center: frame.point(cx, cy, -reveal),
            size: Vector2::new(gw, glass_height),
        });

        // two slim mullions dividing the shopfront into three lights
        parts.mullions.push(box_matrix(
            frame,
            x0 + width / 3.0,
            glass_bottom + glass_height / 2.0,
            0.0,
            0.08,
            glass_height,
            0.16,
        ));
        parts.mullions.push(box_matrix(
            frame,
            x0 + width * 2.0 / 3.0,
            glass_bottom + glass_height / 2.0,
            0.0,
            0.08,
            glass_height,
            0.16,
        ));

        // an awning over roughly half the shops, projecting from below the signboard
        let r = (i_f * 23.7 + frame.origin.x * 0.21 + frame.origin.z * 0.11).sin() * 43758.5453;
        if r - r.floor() < 0.5 {
            let depth = 1.3;
            parts.awnings.push(box_matrix(
                frame,
                cx,
                height - fascia - 0.12,
                depth / 2.0 + 0.05,
                width - 0.3,
                0.14,
                depth,
            ));
        }
    }
}

// --- repeating field -----------------------------------------------------

/// `addPiers( frame, vBottom, height, p, addPier )`: a pier on every bay
/// edge except the far end, the corner the next face piers.
fn add_piers(frame: &FaceFrame, v_bottom: f64, height: f64, p: &Resolved, parts: &mut Parts) {
    let Bays {
        count,
        margin,
        width,
    } = frame.bays(p.bay_width);

    for i in 0..count {
        parts.add_pier(frame, margin + i as f64 * width, v_bottom, height);
    }
}

/// `floorHash( f, frame, k )`: a stable per-floor hash ( from the floor
/// index and the face origin ) used to pick the interior-mapping room module.
fn floor_hash(f: f64, frame: &FaceFrame, k: f64) -> f64 {
    let s = (f * 12.9898 + frame.origin.x * 0.07 + frame.origin.z * 0.131 + k).sin() * 43758.5453;
    s - s.floor()
}

/// `addWindows( frame, windows, glass, glassRooms, acUnits, vBottom, height, p )`.
fn add_windows(
    frame: &FaceFrame,
    parts: &mut Parts,
    ac: bool,
    v_bottom: f64,
    height: f64,
    p: &Resolved,
) {
    let Bays {
        count,
        margin,
        width,
    } = frame.bays(p.bay_width);
    let floors = js_max(1.0, js_round(height / p.floor_height));
    let fh = height / floors;

    // a window AC unit sitting on the sill, protruding from the facade
    let ac_w = js_min((p.bay_width - p.pier_width) * 0.55, 0.66);
    let ac_h = ac_w * 0.6;
    let ac_d = ac_w * 0.5;
    let ac_v = -p.window_height / 2.0 + ac_h / 2.0 + WINDOW_BORDER; // bottom rests on the sill

    // only fit ACs where a real unit still spans a fair share of the window
    let ac_fits = ac_w >= (width - p.pier_width) * 0.34;

    let mut f = 0.0;
    while f < floors {
        let cy = v_bottom + (f + 0.5) * fh;

        // the interior-mapping room module: one floor tall, a run of two or
        // three bays wide, chosen per floor so neighbouring windows share an
        // interior
        let room_bays = if floor_hash(f, frame, 0.0) > 0.5 {
            3.0
        } else {
            2.0
        };
        let room_phase = (floor_hash(f, frame, 1.0) * room_bays).floor();

        for b in 0..count {
            let b_f = b as f64;
            let cx = margin + (b_f + 0.5) * width;

            parts.windows.push(frame.matrix(cx, cy, 0.0));
            parts.glass.push(frame.matrix(cx, cy, -p.window_reveal));

            // the run of bays this window's room spans, clamped at the face ends
            let room = ((b_f + room_phase) / room_bays).floor();
            let b_start = js_max(0.0, room * room_bays - room_phase);
            let b_end = js_min(count as f64, (room + 1.0) * room_bays - room_phase);
            let span = b_end - b_start;
            parts.glass_rooms.push(Room {
                center: frame.point(
                    margin + (b_start + span / 2.0) * width,
                    cy,
                    -p.window_reveal,
                ),
                size: Vector2::new(span * width, fh - 1.0),
            });

            if ac && ac_fits {
                // deterministic per-window hash ( varies per face via the frame origin )
                let r = (f * 41.3 + b_f * 12.7 + frame.origin.x * 0.13 + frame.origin.z * 0.31)
                    .sin()
                    * 43758.5453;
                // the back tucks into the window reveal ( just in front of the glass )
                let ac_w0 = ac_d / 2.0 - p.window_reveal + 0.04;
                if r - r.floor() < p.ac_chance {
                    parts
                        .ac_units
                        .push(box_matrix(frame, cx, cy + ac_v, ac_w0, ac_w, ac_h, ac_d));
                }
            }
        }

        f += 1.0;
    }
}

/// `addFinials( frame, finials, vBottom, height, p )`: a pinnacle on every
/// bay edge but the far end.
fn add_finials(
    frame: &FaceFrame,
    finials: &mut Vec<Matrix4>,
    v_bottom: f64,
    height: f64,
    p: &Resolved,
) {
    let Bays {
        count,
        margin,
        width,
    } = frame.bays(p.bay_width);
    let top = v_bottom + height;

    for i in 0..count {
        let point = frame.point(margin + i as f64 * width, top, p.pier_depth * 0.5);
        let mut m = Matrix4::identity();
        m.set_position(point.x, point.y, point.z);
        finials.push(m);
    }
}

// --- authored modules ----------------------------------------------------

/// `buildPierGeometry( p, height )`: a wide pier with a slimmer pilaster
/// raised on its face.
fn build_pier_geometry(p: &Resolved, height: f64) -> BufferGeometry {
    let mut back = box_geometry(p.pier_width, height, p.pier_depth * 0.6, 1, 1, 1);
    back.translate(0.0, height / 2.0, p.pier_depth * 0.3);

    // the pilaster stops just short of the pier top
    let pilaster_height = js_max(1.0, height - 0.6);
    let mut front = box_geometry(
        p.pier_width * 0.55,
        pilaster_height,
        p.pier_depth * 0.45,
        1,
        1,
        1,
    );
    front.translate(
        0.0,
        pilaster_height / 2.0,
        p.pier_depth * 0.6 + p.pier_depth * 0.225,
    );

    merge(&[back, front])
}

/// `buildWindowGeometry( p )`: the flat frame face ( a rectangle with the
/// glazing hole ), the four reveal walls of the opening and a glazing bar,
/// merged into one instanced module.
fn build_window_geometry(p: &Resolved) -> BufferGeometry {
    let w = p.bay_width - p.pier_width;
    let h = p.window_height;
    let border = WINDOW_BORDER;
    let depth = p.window_reveal; // reveal walls run all the way back to the glass
    let iw = w / 2.0 - border;
    let ih = h / 2.0 - border;

    let mut shape = Shape::new();
    shape.move_to(-w / 2.0, -h / 2.0);
    shape.line_to(w / 2.0, -h / 2.0);
    shape.line_to(w / 2.0, h / 2.0);
    shape.line_to(-w / 2.0, h / 2.0);
    shape.line_to(-w / 2.0, -h / 2.0);

    let mut hole = Path::new();
    hole.move_to(-iw, -ih);
    hole.line_to(-iw, ih);
    hole.line_to(iw, ih);
    hole.line_to(iw, -ih);
    hole.line_to(-iw, -ih);
    shape.holes.push(hole);

    let front = shape_geometry(&shape, 12); // visible frame face, flush with the facade

    // the four reveal walls of the opening, set back to the glazing
    let wall = |x: f64, y: f64, rx: f64, ry: f64, sw: f64, sh: f64| {
        let mut pl = plane_geometry(sw, sh, 1, 1);
        pl.rotate_x(rx);
        pl.rotate_y(ry);
        pl.translate(x, y, -depth / 2.0);
        pl
    };

    let left = wall(-iw, 0.0, 0.0, PI / 2.0, depth, ih * 2.0);
    let right = wall(iw, 0.0, 0.0, -PI / 2.0, depth, ih * 2.0);
    let sill = wall(0.0, -ih, -PI / 2.0, 0.0, iw * 2.0, depth);
    let head = wall(0.0, ih, PI / 2.0, 0.0, iw * 2.0, depth);

    // a single horizontal glazing bar ( transom ), flat, just in front of the glass
    let mut transom = plane_geometry(iw * 2.0, 0.05, 1, 1);
    transom.translate(0.0, h * 0.04, -depth + 0.02); // meeting rail, just above centre

    merge(&[front, left, right, sill, head, transom])
}

/// `buildGlassGeometry( p )`.
fn build_glass_geometry(p: &Resolved) -> BufferGeometry {
    let w = p.bay_width - p.pier_width - WINDOW_BORDER * 2.0;
    let h = p.window_height - WINDOW_BORDER * 2.0;

    plane_geometry(w, h, 1, 1)
}

/// `buildFinialGeometry( p )`: a tapering pinnacle revolved around its axis.
fn build_finial_geometry(p: &Resolved) -> BufferGeometry {
    let s = p.pier_width;
    let profile = [
        (0.0, 0.0),
        (s * 0.9, 0.0),
        (s * 0.9, s * 0.4),
        (s * 0.55, s * 1.0),
        (0.0, s * 3.2),
    ];

    lathe_geometry(&profile, 8) // round enough to read as a smooth pinnacle, still light
}

// --- palette ---------------------------------------------------------------

/// `buildingPalette`: the NYC masonry palette every tower is dressed from
/// ( hex colours ), limestone-dominant with terracotta accents.
pub const BUILDING_PALETTE: [u32; 17] = [
    0xa8553c, 0x9c4a34, // terracotta & red brick ( occasional accent )
    0x8a6a52, 0x7d6450, // warm brick / brownstone ( muted )
    0xc4a370, 0xb89a6f, 0xc2b183, // buff / tan
    0xc6c0b2, 0xc6c0b2, 0xbdb7a8, 0xd1ccbe,
    0xb4afa1, // limestone / pale dressed stone — the common default
    0x9a988f, 0x8b8983, 0xa5a39a, // grey granite / concrete
    0xdbd6cb, // pale glazed ( accent )
    0x7c868d, // steel / glass ( cool accent )
];

/// `pickBuildingColor( seed )`: one [`BUILDING_PALETTE`] colour ( a hex
/// number ) for a tower from its seed.
pub fn pick_building_color(seed: f64) -> u32 {
    let h = ((seed * 12.9898).sin() * 43758.5453).abs();
    BUILDING_PALETTE[((h - h.floor()) * BUILDING_PALETTE.len() as f64).floor() as usize]
}

// --- JavaScript number helpers -----------------------------------------------

/// `Math.round()`: the nearest integer, halves toward +∞ (exact, unlike
/// `( x + 0.5 ).floor()` at `0.49999999999999994`).
fn js_round(x: f64) -> f64 {
    let r = x.floor();
    if x - r >= 0.5 {
        r + 1.0
    } else {
        r
    }
}

/// `Math.max()` of two numbers (neither is NaN here).
fn js_max(a: f64, b: f64) -> f64 {
    if a > b {
        a
    } else {
        b
    }
}

/// `Math.min()` of two numbers (neither is NaN here).
fn js_min(a: f64, b: f64) -> f64 {
    if a < b {
        a
    } else {
        b
    }
}

/// `Math.sign()`.
fn js_sign(x: f64) -> f64 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        x
    }
}

/// `x || 1`: zero and NaN fall back to 1.
fn js_or_one(x: f64) -> f64 {
    if x == 0.0 || x.is_nan() {
        1.0
    } else {
        x
    }
}

/// `Math.hypot( ...values )` as V8 computes it: every value scaled by the
/// largest magnitude, the squares summed with Kahan compensation, the square
/// root scaled back — not libm's `hypot`, which can land an ulp away.
pub(super) fn js_hypot(values: &[f64]) -> f64 {
    let mut max = 0.0f64;
    for &value in values {
        let a = value.abs();
        if a.is_infinite() {
            return f64::INFINITY;
        }
        if a.is_nan() {
            return f64::NAN;
        }
        if a > max {
            max = a;
        }
    }
    if max == 0.0 {
        return 0.0;
    }
    let (mut sum, mut compensation) = (0.0f64, 0.0f64);
    for &value in values {
        let n = value.abs() / max;
        let summand = n * n - compensation;
        let preliminary = sum + summand;
        compensation = (preliminary - sum) - summand;
        sum = preliminary;
    }
    sum.sqrt() * max
}

/// `x >>> 0` (ToUint32).
fn js_to_uint32(x: f64) -> u32 {
    if !x.is_finite() {
        return 0;
    }
    let t = x.trunc().rem_euclid(4_294_967_296.0);
    t as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn math_round_rounds_halves_up_and_keeps_the_float_edge() {
        assert_eq!(js_round(2.5), 3.0);
        assert_eq!(js_round(-2.5), -2.0);
        assert_eq!(js_round(0.499_999_999_999_999_94), 0.0);
    }

    #[test]
    fn hypot_matches_the_plain_formula_on_easy_inputs() {
        assert_eq!(js_hypot(&[3.0, 4.0]), 5.0);
        assert_eq!(js_hypot(&[0.0, 0.0]), 0.0);
        assert_eq!(js_hypot(&[-6.0, 8.0, 0.0]), 10.0);
    }

    #[test]
    fn to_uint32_wraps_like_unsigned_shift() {
        assert_eq!(js_to_uint32(7.0), 7);
        assert_eq!(js_to_uint32(-1.0), u32::MAX);
        assert_eq!(js_to_uint32(4_294_967_297.5), 1);
    }

    #[test]
    fn the_chamfer_cuts_the_requested_corner() {
        let points = build_footprint(34.0, 28.0, 5.0, 1.0, 1.0);
        assert_eq!(points.len(), 5);
        assert_eq!(points[0], Vector2::new(17.0, 9.0));
        assert_eq!(points[1], Vector2::new(12.0, 14.0));
        let faces = build_faces(&points);
        assert_eq!(faces.len(), 5);
        assert!((faces[0].length - 5.0 * 2f64.sqrt()).abs() < 1e-12);
    }
}

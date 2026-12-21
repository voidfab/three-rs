//! Not a port: the fork's own builder for heads-up chrome in one-pixel lines
//! (TRS66). three.js has no such helper; every heads-up frame built on
//! `LineDashedNodeMaterial` otherwise hand-builds the same few shapes
//! (`examples/hairline_dashes.rs` does). Here they are data:
//!
//! - [`Piece::Ring`] and [`Piece::Arc`], strips (a [`Line`]) whose distances
//!   run on round them, so a closed ring's dashes march all the way round;
//! - [`Piece::Gauge`], an arc built whole whose leading share a value in
//!   `0..=1` shows (TRS67, below);
//! - [`Piece::Ticks`], a tick ring with optional longer majors, pointing out
//!   or (a negative length) in;
//! - [`Piece::Brackets`], arcs centred on evenly spaced angles;
//! - [`Piece::Corners`], crop marks at a rectangle's four corners;
//! - [`Piece::Grid`], a floor grid on `y = 0`;
//! - [`Piece::Wire`], any line-pair geometry, indexed or not.
//!
//! [`HudChrome`] collects pieces with a [`Stroke`] each and builds them into
//! one [`Group`] ([`Hud`]): every piece a `Line` or [`LineSegments`] whose
//! `lineDistance` attribute `computeLineDistances()` wrote, drawn with
//! `LineDashedNodeMaterial` for a dashed stroke or `LineBasicNodeMaterial`
//! for a solid one. Pieces sit at the origin, rings and corners in the `xy`
//! plane and the grid on the floor; a host places them by moving the parts or
//! the group.
//!
//! Two of three's rules it stands on, kept as three has them:
//! `computeLineDistances()` measures only a non-indexed geometry (three
//! warns and leaves an indexed one undashed), so [`measured_line`] runs
//! `BufferGeometry.toNonIndexed()` first; and a material built at
//! `dashOffset = 0` takes the literal `0.0` in place of the offset uniform
//! (`MaterialNode`), so the first move off zero builds the program once more.
//! A part that will march starts its [`Stroke::offset`] off zero; after that
//! [`Hud::set_dash_offset`] moves a uniform and rebuilds nothing.
//!
//! A value moves without a rebuild too (TRS67): [`Hud::set_value`] sets a
//! part's `geometry.drawRange` (three's `setDrawRange( start, count )`) to
//! the leading share of its vertices, whole chords of a strip or whole pairs
//! of a [`LineSegments`], so a [`Piece::Gauge`] fills to its value and a tick
//! ring lights its first ticks (a segmented gauge). The geometry, its
//! attributes and their versions stay as built, so the renderer uploads
//! nothing and builds nothing; it reads the range per draw. The dashes stay
//! where they are on the arc as it fills, since the distances were measured
//! once over the whole of it.
//!
//! A stroke with a width ([`Stroke::width`], TRS68) builds its piece as a
//! fat line instead, a screen-space ribbon that many pixels wide: a strip as
//! a [`Line2`] over a [`LineGeometry`], pairs as a [`LineSegments2`], each
//! drawn with `Line2NodeMaterial` (dashed when the stroke is, over the
//! distances `LineSegments2.computeLineDistances()` writes) with
//! `alphaToCoverage` off, since a frame of chrome has no multisampling
//! unless its host turns it on ([`HudChrome::alpha_to_coverage`], TRS69,
//! for a renderer with `antialias`). A fat
//! line is one instance a segment, so [`Hud::set_value`] moves its value by
//! `geometry.instanceCount` (three's `InstancedBufferGeometry.instanceCount`)
//! in place of the draw range, through `&self` with nothing rebuilt, as for
//! a one-pixel part.
//!
//! [`Hud::set_value`] draws whole chords; [`Hud::set_value_exact`] stops a
//! strip exactly at its value: the whole chords below it as before, and the
//! drawn part of the next chord as the part's tail ([`TAIL`]), a one-chord
//! line of the part's own kind under it, placed by its transform alone (from
//! the last whole chord's end, turned along the chord and stretched to the
//! value's point on it). No vertex is written, so nothing is uploaded either.
//! On a dashed part the tail carries the dashes through that partial chord
//! (TRS69): it is drawn with the part's own dashed material over distances
//! that run 0 to 1 along its chord, with its `dashOffset` at the dash
//! coordinate the part has at the chord's start and its `scale` the part's
//! times the tail's length, so the pattern runs on to the value's point
//! without a jump, and [`Hud::set_dash_offset`] marches the tail with its
//! part. Both are uniforms: a moving value rebuilds nothing. A tail's offset
//! is never exactly zero (one whole period stands in, the same dashes), since
//! a first build at zero would take the literal in place of the uniform.
//!
//! The ring and arc segment counts the shorthand methods use
//! ([`RING_SEGMENTS`], [`ARC_SEGMENTS_PER_TURN`]) keep a one-pixel ring
//! round at the sizes a frame draws, and a gauge's
//! ([`GAUGE_SEGMENTS_PER_TURN`]) moves it in half-degree steps;
//! [`HudChrome::piece`] takes any count.

use std::f64::consts::TAU;
use std::rc::Rc;

use crate::addons::lines::{Line2, LineGeometry, LineSegments2, LineSegmentsGeometry};
use crate::core::{BufferAttribute, BufferGeometry, Object3D, ObjectRef};
use crate::materials::{MaterialKind, MeshBasicNodeMaterial};
use crate::math::{Color, Vector3};
use crate::objects::{Group, Line, LineSegments};

/// The segments [`HudChrome::ring`] gives a ring.
pub const RING_SEGMENTS: usize = 192;

/// The segments a full turn of arc gets from [`HudChrome::arc`] and
/// [`HudChrome::brackets`]; a shorter arc gets its share, at least four.
pub const ARC_SEGMENTS_PER_TURN: usize = 192;

/// The segments a full turn of gauge gets from [`HudChrome::gauge`]: a value
/// moves it a whole chord at a time, so half a degree a step (about a pixel at
/// a radius of 115 pixels).
pub const GAUGE_SEGMENTS_PER_TURN: usize = 720;

/// The name of a part's tail, the child line [`Hud::set_value_exact`] adds
/// to a strip to draw the part of a chord its value reaches into.
pub const TAIL: &str = "hud_chrome.tail";

/// How a piece is drawn: its colour, either solid or cut into dashes, and one
/// pixel or a fat line's width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    /// The line's colour.
    pub color: Color,
    /// `Some(( dashSize, gapSize ))` for a dashed stroke
    /// (`LineDashedNodeMaterial`), `None` for a solid one
    /// (`LineBasicNodeMaterial`).
    pub dash: Option<(f64, f64)>,
    /// `LineDashedMaterial.scale`: the distances' multiplier.
    pub scale: f64,
    /// `LineDashedMaterial.dashOffset`.
    pub offset: f64,
    /// `None` for a one-pixel line (a [`Line`] or [`LineSegments`]), or
    /// `Some( linewidth )` for a fat line that many screen pixels wide (a
    /// [`Line2`] or [`LineSegments2`] drawn with `Line2NodeMaterial`).
    pub width: Option<f64>,
}

impl Stroke {
    /// A solid one-pixel line.
    pub fn solid(color: Color) -> Self {
        Self {
            color,
            dash: None,
            scale: 1.0,
            offset: 0.0,
            width: None,
        }
    }

    /// A one-pixel line cut into `dash_size` dashes and `gap_size` gaps, at
    /// three's default scale (1) and offset (0).
    pub fn dashed(color: Color, dash_size: f64, gap_size: f64) -> Self {
        Self {
            dash: Some((dash_size, gap_size)),
            ..Self::solid(color)
        }
    }

    /// The same stroke with `dashOffset` set. Start a part that will march off
    /// zero (see the module notes).
    pub fn offset(self, offset: f64) -> Self {
        Self { offset, ..self }
    }

    /// The same stroke with `scale` set.
    pub fn scale(self, scale: f64) -> Self {
        Self { scale, ..self }
    }

    /// The same stroke as a fat line `linewidth` screen pixels wide (TRS68).
    pub fn width(self, linewidth: f64) -> Self {
        Self {
            width: Some(linewidth),
            ..self
        }
    }

    /// The same stroke solid: no dashes, everything else kept.
    pub fn solid_twin(self) -> Self {
        Self { dash: None, ..self }
    }

    /// The material for this stroke: for a fat stroke `Line2NodeMaterial` at
    /// its width with `alphaToCoverage` off, dashed with the four values or
    /// not; else `LineDashedNodeMaterial` with its four values, or
    /// `LineBasicNodeMaterial`.
    pub fn material(&self) -> MeshBasicNodeMaterial {
        if let Some(linewidth) = self.width {
            let mut material = MeshBasicNodeMaterial::line2(self.color);
            material.alpha_to_coverage = false;
            material.linewidth = linewidth;
            if let Some((dash_size, gap_size)) = self.dash {
                material.dashed = true;
                material.dash_size = dash_size;
                material.gap_size = gap_size;
                material.dash_scale = self.scale;
                material.dash_offset = self.offset;
            }
            return material;
        }
        match self.dash {
            Some((dash_size, gap_size)) => {
                let mut material = MeshBasicNodeMaterial::line_dashed(self.color);
                material.dash_size = dash_size;
                material.gap_size = gap_size;
                material.dash_scale = self.scale;
                material.dash_offset = self.offset;
                material
            }
            None => MeshBasicNodeMaterial::line(self.color),
        }
    }
}

/// One shape of heads-up chrome, as data. Angles are radians, counter-clockwise
/// from `+x`; sizes are world units.
#[derive(Clone)]
pub enum Piece {
    /// A closed circle in the `xy` plane.
    Ring {
        /// The circle's radius.
        radius: f64,
        /// Its chords (at least 3).
        segments: usize,
    },
    /// An arc in the `xy` plane.
    Arc {
        /// The arc's radius.
        radius: f64,
        /// The angle it starts at.
        start: f64,
        /// How far it turns; its sign is its direction.
        sweep: f64,
        /// Its chords (at least 1).
        segments: usize,
    },
    /// An arc in the `xy` plane built whole, of which the leading `value`
    /// (in `0..=1`, whole chords from `start`) is drawn: its
    /// `geometry.drawRange`, which [`Hud::set_value`] moves after the build
    /// without rebuilding anything.
    Gauge {
        /// The arc's radius.
        radius: f64,
        /// The angle it starts (and fills from) at.
        start: f64,
        /// How far it turns when full; its sign is its direction.
        sweep: f64,
        /// Its chords (at least 1): the steps it fills in.
        segments: usize,
        /// The share drawn when built.
        value: f64,
    },
    /// Radial ticks round a circle, the first at angle 0.
    Ticks {
        /// The circle the ticks start on.
        radius: f64,
        /// How many, evenly spaced.
        count: usize,
        /// A minor tick's length; negative points it in.
        length: f64,
        /// Every `major_every`-th tick from the first is a major; 0 for none.
        major_every: usize,
        /// A major tick's length; negative points it in.
        major_length: f64,
    },
    /// Arcs centred on evenly spaced angles.
    Brackets {
        /// The arcs' radius.
        radius: f64,
        /// How many, one every `1 / count` turn.
        count: usize,
        /// The first arc's centre angle.
        start: f64,
        /// Each arc's width, as an angle.
        sweep: f64,
        /// Each arc's chords (at least 1).
        segments: usize,
    },
    /// Crop marks at the four corners of a rectangle centred on the origin:
    /// from each corner, one mark along each edge, into the frame.
    Corners {
        /// The frame's width, along `x`.
        width: f64,
        /// The frame's height, along `y`.
        height: f64,
        /// Each mark's length.
        length: f64,
    },
    /// A floor on `y = 0`, centred: `columns + 1` lines running away from the
    /// near edge (`+z`), then `rows + 1` lines across.
    Grid {
        /// The floor's width, along `x`.
        width: f64,
        /// The floor's depth, along `z`.
        depth: f64,
        /// Cells across (at least 1).
        columns: usize,
        /// Cells deep (at least 1).
        rows: usize,
    },
    /// Any geometry whose positions pair into segments, indexed or not.
    Wire(Rc<BufferGeometry>),
}

fn on_circle(radius: f64, angle: f64) -> [f32; 3] {
    [
        (radius * angle.cos()) as f32,
        (radius * angle.sin()) as f32,
        0.0,
    ]
}

fn arc_points(radius: f64, start: f64, sweep: f64, segments: usize) -> Vec<[f32; 3]> {
    let segments = segments.max(1);
    (0..=segments)
        .map(|i| on_circle(radius, start + sweep * i as f64 / segments as f64))
        .collect()
}

/// The chords a `sweep` gets at [`ARC_SEGMENTS_PER_TURN`], at least four.
fn arc_segments(sweep: f64) -> usize {
    ((sweep.abs() / TAU * ARC_SEGMENTS_PER_TURN as f64).ceil() as usize).max(4)
}

fn positions(geometry: &BufferGeometry) -> Vec<[f32; 3]> {
    geometry.position().map_or_else(Vec::new, |position| {
        (0..position.count())
            .map(|i| {
                let v = position.get_vector3(i);
                [v.x as f32, v.y as f32, v.z as f32]
            })
            .collect()
    })
}

impl Piece {
    /// Whether the piece is one strip (a [`Line`]) rather than pairs (a
    /// [`LineSegments`]).
    pub fn is_strip(&self) -> bool {
        matches!(
            self,
            Self::Ring { .. } | Self::Arc { .. } | Self::Gauge { .. }
        )
    }

    /// The piece's vertices: a strip's in order, or two per segment. A wire's
    /// are its positions read through its index, if it has one.
    pub fn points(&self) -> Vec<[f32; 3]> {
        match self {
            Self::Ring { radius, segments } => {
                let segments = (*segments).max(3);
                let mut points = arc_points(*radius, 0.0, TAU, segments);
                // closed exactly: the last vertex is the first, not cos(TAU)'s rounding
                points[segments] = points[0];
                points
            }
            Self::Arc {
                radius,
                start,
                sweep,
                segments,
            }
            | Self::Gauge {
                radius,
                start,
                sweep,
                segments,
                ..
            } => arc_points(*radius, *start, *sweep, *segments),
            Self::Ticks {
                radius,
                count,
                length,
                major_every,
                major_length,
            } => (0..*count)
                .flat_map(|i| {
                    let angle = TAU * i as f64 / *count as f64;
                    let major = *major_every > 0 && i % major_every == 0;
                    let reach = if major { *major_length } else { *length };
                    [on_circle(*radius, angle), on_circle(radius + reach, angle)]
                })
                .collect(),
            Self::Brackets {
                radius,
                count,
                start,
                sweep,
                segments,
            } => (0..*count)
                .flat_map(|k| {
                    let centre = start + TAU * k as f64 / *count as f64;
                    let arc = arc_points(*radius, centre - sweep / 2.0, *sweep, *segments);
                    arc.windows(2)
                        .flat_map(|w| [w[0], w[1]])
                        .collect::<Vec<_>>()
                })
                .collect(),
            Self::Corners {
                width,
                height,
                length,
            } => {
                let (hw, hh) = (width / 2.0, height / 2.0);
                [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                    .into_iter()
                    .flat_map(|(sx, sy): (f64, f64)| {
                        let corner = [(sx * hw) as f32, (sy * hh) as f32, 0.0];
                        let along_x = [(sx * (hw - length)) as f32, corner[1], 0.0];
                        let along_y = [corner[0], (sy * (hh - length)) as f32, 0.0];
                        [corner, along_x, corner, along_y]
                    })
                    .collect()
            }
            Self::Grid {
                width,
                depth,
                columns,
                rows,
            } => {
                let (hw, hd) = (width / 2.0, depth / 2.0);
                let (columns, rows) = ((*columns).max(1), (*rows).max(1));
                let away = (0..=columns).flat_map(|i| {
                    let x = (-hw + width * i as f64 / columns as f64) as f32;
                    [[x, 0.0, hd as f32], [x, 0.0, -hd as f32]]
                });
                let across = (0..=rows).flat_map(|k| {
                    let z = (hd - depth * k as f64 / rows as f64) as f32;
                    [[-hw as f32, 0.0, z], [hw as f32, 0.0, z]]
                });
                away.chain(across).collect()
            }
            Self::Wire(geometry) => positions(&geometry.to_non_indexed()),
        }
    }

    /// The piece as a non-indexed line geometry with its `position`
    /// attribute (a wire keeps its other attributes, read through its index).
    pub fn geometry(&self) -> BufferGeometry {
        if let Self::Wire(geometry) = self {
            return geometry.to_non_indexed();
        }
        let mut geometry = BufferGeometry::new();
        geometry.set_attribute("position", BufferAttribute::new(self.points().concat(), 3));
        geometry
    }
}

/// A line object for `geometry` drawn with `material`, measured: the geometry
/// is de-indexed by `toNonIndexed()` if it is indexed, then
/// `computeLineDistances()` writes its `lineDistance` attribute. `segments`
/// picks a [`LineSegments`] (pairs) over a [`Line`] (one strip).
pub fn measured_line(
    geometry: &BufferGeometry,
    material: MeshBasicNodeMaterial,
    segments: bool,
) -> ObjectRef {
    let geometry = Rc::new(geometry.to_non_indexed());
    let line = if segments {
        LineSegments::new(geometry, material)
    } else {
        Line::new(geometry, material)
    };
    Line::compute_line_distances(&line);
    line
}

/// A fat line through `points` drawn with `material` (a
/// `Line2NodeMaterial`), measured: a strip (`strip`) as a [`Line2`] over a
/// [`LineGeometry`], else pairs as a [`LineSegments2`]; then
/// `computeLineDistances()` writes its `instanceDistanceStart` /
/// `instanceDistanceEnd`. One instance a segment.
pub fn measured_fat_line(
    points: &[[f32; 3]],
    material: MeshBasicNodeMaterial,
    strip: bool,
) -> ObjectRef {
    let flat = points.concat();
    let line = if strip {
        let mut geometry = LineGeometry::new();
        geometry.set_positions(&flat);
        Line2::new(&geometry, material)
    } else {
        let mut geometry = LineSegmentsGeometry::new();
        geometry.set_positions(flat);
        LineSegments2::new(&geometry, material)
    };
    LineSegments2::compute_line_distances(&line);
    line
}

/// Heads-up chrome as a list of pieces, each with its stroke; [`build`]
/// makes the lines.
///
/// [`build`]: HudChrome::build
#[derive(Clone, Default)]
pub struct HudChrome {
    parts: Vec<(Piece, Stroke)>,
    alpha_to_coverage: bool,
}

impl HudChrome {
    /// No pieces yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds any piece.
    pub fn piece(mut self, piece: Piece, stroke: Stroke) -> Self {
        self.parts.push((piece, stroke));
        self
    }

    /// A closed ring of `radius`, [`RING_SEGMENTS`] chords.
    pub fn ring(self, radius: f64, stroke: Stroke) -> Self {
        self.piece(
            Piece::Ring {
                radius,
                segments: RING_SEGMENTS,
            },
            stroke,
        )
    }

    /// An arc of `radius` from `start` through `sweep`.
    pub fn arc(self, radius: f64, start: f64, sweep: f64, stroke: Stroke) -> Self {
        self.piece(
            Piece::Arc {
                radius,
                start,
                sweep,
                segments: arc_segments(sweep),
            },
            stroke,
        )
    }

    /// A gauge of `radius` from `start` through `sweep` when full, drawn to
    /// `value`, [`GAUGE_SEGMENTS_PER_TURN`] chords a turn (at least four).
    pub fn gauge(self, radius: f64, start: f64, sweep: f64, value: f64, stroke: Stroke) -> Self {
        let segments =
            ((sweep.abs() / TAU * GAUGE_SEGMENTS_PER_TURN as f64).ceil() as usize).max(4);
        self.piece(
            Piece::Gauge {
                radius,
                start,
                sweep,
                segments,
                value,
            },
            stroke,
        )
    }

    /// `count` ticks `length` long round `radius`, no majors.
    pub fn ticks(self, radius: f64, count: usize, length: f64, stroke: Stroke) -> Self {
        self.piece(
            Piece::Ticks {
                radius,
                count,
                length,
                major_every: 0,
                major_length: length,
            },
            stroke,
        )
    }

    /// `count` bracket arcs of `radius`, `sweep` wide, centred on `start` and
    /// every `1 / count` turn after it.
    pub fn brackets(
        self,
        radius: f64,
        count: usize,
        start: f64,
        sweep: f64,
        stroke: Stroke,
    ) -> Self {
        self.piece(
            Piece::Brackets {
                radius,
                count,
                start,
                sweep,
                segments: arc_segments(sweep),
            },
            stroke,
        )
    }

    /// Crop marks `length` long at the corners of a `width` by `height` frame.
    pub fn corners(self, width: f64, height: f64, length: f64, stroke: Stroke) -> Self {
        self.piece(
            Piece::Corners {
                width,
                height,
                length,
            },
            stroke,
        )
    }

    /// A `width` by `depth` floor grid of `columns` by `rows` cells.
    pub fn grid(self, width: f64, depth: f64, columns: usize, rows: usize, stroke: Stroke) -> Self {
        self.piece(
            Piece::Grid {
                width,
                depth,
                columns,
                rows,
            },
            stroke,
        )
    }

    /// Any line-pair geometry (an edges or wireframe geometry, or a host's own
    /// indexed one).
    pub fn wire(self, geometry: BufferGeometry, stroke: Stroke) -> Self {
        self.piece(Piece::Wire(Rc::new(geometry)), stroke)
    }

    /// The pieces and their strokes, in the order added.
    pub fn parts(&self) -> &[(Piece, Stroke)] {
        &self.parts
    }

    /// Builds every fat stroke with `alphaToCoverage` on (`on`), three's
    /// default for `Line2NodeMaterial`, or off, the builder's default (TRS69).
    /// Turn it on for a renderer with multisampling (`antialias`): each fat
    /// line's edge then resolves from its coverage to in-between values, a
    /// smooth stroke in place of a stepped one. Without multisampling there is
    /// no coverage to write, so leave it off there. One-pixel strokes are
    /// lines and have no coverage of their own either way.
    pub fn alpha_to_coverage(mut self, on: bool) -> Self {
        self.alpha_to_coverage = on;
        self
    }

    /// The chrome as lines, each stroke as given.
    pub fn build(&self) -> Hud {
        self.build_with(true)
    }

    /// The chrome as lines, dashed strokes dashed (`dashed`) or every stroke
    /// solid: the same lines, distances, colours and widths, for a host that
    /// times what the dashes cost.
    pub fn build_with(&self, dashed: bool) -> Hud {
        let group = Group::new();
        let parts = self
            .parts
            .iter()
            .map(|(piece, stroke)| {
                let stroke = if dashed { *stroke } else { stroke.solid_twin() };
                let line = if stroke.width.is_some() {
                    let mut material = stroke.material();
                    material.alpha_to_coverage = self.alpha_to_coverage;
                    measured_fat_line(&piece.points(), material, piece.is_strip())
                } else {
                    measured_line(&piece.geometry(), stroke.material(), !piece.is_strip())
                };
                if let Piece::Gauge { value, .. } = piece {
                    set_value(&line, *value);
                }
                group.add(&line);
                line
            })
            .collect();
        Hud { group, parts }
    }
}

/// Built heads-up chrome: one group holding a line per piece.
pub struct Hud {
    /// The group to add to a scene; move it to place the whole frame.
    pub group: ObjectRef,
    /// The lines, one per piece in the order added; move one to place it.
    pub parts: Vec<ObjectRef>,
}

impl Hud {
    /// Sets part `part`'s `dashOffset`, marching its dashes; a solid part has
    /// none and is left as built. Once the offset is off zero this moves a
    /// uniform and builds no program.
    pub fn set_dash_offset(&self, part: usize, offset: f64) {
        let Some(line) = self.parts.get(part) else {
            return;
        };
        let moved = match line.borrow_mut().payload.material_mut() {
            Some(material) if is_dashed(material) => {
                let by = offset - material.dash_offset;
                material.dash_offset = offset;
                by
            }
            _ => return,
        };
        // a dashed tail marches with its part, in phase at the value (TRS69)
        if let Some(tail) = find_tail(line) {
            if let Some(material) = tail.borrow_mut().payload.material_mut() {
                if is_dashed(material) {
                    material.dash_offset = never_zero(material.dash_offset + moved, material);
                }
            }
        }
    }

    /// Draws the leading `value` (in `0..=1`; NaN is 0) of part `part`: its
    /// `geometry.drawRange` from the first vertex, to the nearest whole chord
    /// of a strip (a [`Piece::Gauge`], an arc or a ring) or whole pair of a
    /// [`LineSegments`] (a tick ring lights its first ticks counter-clockwise
    /// from angle 0, a segmented gauge); a fat part's `geometry.instanceCount`
    /// to the same whole chords or pairs, one instance each. Returns the share
    /// actually drawn (chords or pairs drawn over all of them), or `None` for
    /// no such part. A tail [`set_value_exact`](Self::set_value_exact) drew
    /// is hidden.
    ///
    /// Nothing is rebuilt: the range (a fat part's instance count) is set on
    /// the geometry in place ([`BufferGeometry::set_draw_range`] and
    /// [`BufferGeometry::set_instance_count`] take `&self`), which keeps its id,
    /// its attributes and their versions, so the renderer uploads nothing and
    /// reads the range per draw. A host holding its own handle on the
    /// geometry sees the same range: it is the one geometry.
    pub fn set_value(&self, part: usize, value: f64) -> Option<f64> {
        self.parts.get(part).map(|line| set_value(line, value))
    }

    /// Draws exactly the leading `value` (in `0..=1`; NaN is 0) of a strip
    /// part, one-pixel or fat: the whole chords below it as
    /// [`set_value`](Self::set_value) draws them, and the share of the next
    /// chord it reaches into as the part's tail ([`TAIL`], a one-chord line
    /// of the part's kind and stroke, made the first time and hidden when the
    /// value falls on a chord's end). The tail moves by its transform alone:
    /// from the last whole chord's end, turned along the chord in the part's
    /// `xy` plane (where every strip piece lies) and stretched to the value's
    /// point on it. A dashed part's tail is dashed in the part's phase (TRS69):
    /// its `dashOffset` is the part's dash coordinate at the chord's start
    /// (`scale * lineDistance + dashOffset` there) and its `scale` the part's
    /// times the tail's length, both uniforms, so the dashes run on through
    /// the partial chord to the value's point (a stroke's dash nodes, which
    /// the builder never sets, are not followed). Nothing is written to the
    /// part's geometry, so nothing is uploaded. Returns the share drawn (the value, clamped), or
    /// `None` for no such part. Pairs have no partial pair: a
    /// [`LineSegments`] part is drawn by whole pairs, as `set_value` does.
    pub fn set_value_exact(&self, part: usize, value: f64) -> Option<f64> {
        self.parts
            .get(part)
            .map(|line| set_value_exact(line, value))
    }
}

/// `value` clamped to `0..=1`, NaN as 0.
fn unit(value: f64) -> f64 {
    if value.is_nan() {
        0.0
    } else {
        value.clamp(0.0, 1.0)
    }
}

/// A one-pixel `LineDashedNodeMaterial`, or a dashed `Line2NodeMaterial`.
fn is_dashed(material: &MeshBasicNodeMaterial) -> bool {
    material.kind == MaterialKind::LineDashed
        || (material.kind == MaterialKind::Line2 && material.dashed)
}

/// `offset` for a tail's `dashOffset`, with exactly zero written as one whole
/// period (`dashSize + gapSize`, the same dashes): a material first built at
/// zero takes the literal `0.0` in place of the offset uniform, and a later
/// offset would then be lost.
fn never_zero(offset: f64, material: &MeshBasicNodeMaterial) -> f64 {
    if offset == 0.0 {
        material.dash_size + material.gap_size
    } else {
        offset
    }
}

/// What a built part draws its value in.
struct Steps {
    /// The part's geometry (the line's, or the fat line's instanced one).
    geometry: Rc<BufferGeometry>,
    /// Its chords (a strip) or pairs, all of them.
    count: usize,
    /// A strip (one-pixel `Line` or fat `Line2`), not pairs.
    strip: bool,
    /// A fat line, drawn by instance count.
    fat: bool,
}

impl Steps {
    fn of(node: &Object3D) -> Option<Self> {
        if let Some(line) = node.payload.line() {
            let vertices = line.geometry.position().map_or(0, BufferAttribute::count);
            let strip = !line.is_line_segments;
            let count = if strip {
                vertices.saturating_sub(1)
            } else {
                vertices / 2
            };
            return Some(Self {
                geometry: line.geometry.clone(),
                count,
                strip,
                fat: false,
            });
        }
        let mesh = node.payload.mesh()?;
        mesh.line_segments.as_ref()?;
        let count = mesh
            .geometry
            .get_attribute("instanceStart")
            .map_or(0, BufferAttribute::count);
        Some(Self {
            geometry: mesh.geometry.clone(),
            count,
            strip: node.object_type == "Line2",
            fat: true,
        })
    }

    /// Draws the first `whole` chords or pairs: a one-pixel line's draw range
    /// (a strip's chords share their ends), a fat line's instance count.
    fn show(&self, whole: usize) {
        if self.fat {
            self.geometry.set_instance_count(Some(whole));
            return;
        }
        let count = match (whole, self.strip) {
            (0, _) => 0,
            (whole, true) => whole + 1,
            (whole, false) => whole * 2,
        };
        // through `&self`: the geometry the renderer has seen (and holds a `Weak` on) takes it in place
        self.geometry.set_draw_range(0, count);
    }

    /// The distance measured along the part to chord `i`'s start: a
    /// one-pixel line's `lineDistance` at point `i`, a fat line's
    /// `instanceDistanceStart` at instance `i`.
    fn distance(&self, i: usize) -> Option<f64> {
        let name = if self.fat {
            "instanceDistanceStart"
        } else {
            "lineDistance"
        };
        Some(self.geometry.get_attribute(name)?.get_x(i))
    }

    /// Chord `i`'s two ends: a strip's points `i` and `i + 1`, or a fat
    /// line's instance `i`.
    fn chord(&self, i: usize) -> Option<(Vector3, Vector3)> {
        if self.fat {
            let start = self.geometry.get_attribute("instanceStart")?;
            let end = self.geometry.get_attribute("instanceEnd")?;
            Some((start.get_vector3(i), end.get_vector3(i)))
        } else {
            let position = self.geometry.position()?;
            Some((position.get_vector3(i), position.get_vector3(i + 1)))
        }
    }
}

/// The part's tail, if it has one.
fn find_tail(line: &ObjectRef) -> Option<ObjectRef> {
    line.borrow()
        .children
        .iter()
        .find(|child| child.borrow().name == TAIL)
        .cloned()
}

/// The part's tail, made the first time: a one-chord line from `( 0, 0, 0 )`
/// to `( 1, 0, 0 )` of the part's kind, drawn with a copy of the part's
/// material, dashed or solid as the part is; a dashed tail is measured (its
/// distances run 0 to 1 along the chord) and starts its offset off zero.
fn tail(line: &ObjectRef, fat: bool) -> ObjectRef {
    if let Some(tail) = find_tail(line) {
        return tail;
    }
    let material = line.borrow().payload.material().cloned();
    let mut material =
        material.unwrap_or_else(|| MeshBasicNodeMaterial::line(Color::new(1.0, 1.0, 1.0)));
    if is_dashed(&material) {
        material.dash_offset = never_zero(material.dash_offset, &material);
    }
    let chord = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]];
    let tail = if fat {
        measured_fat_line(&chord, material, true)
    } else {
        let dashed = is_dashed(&material);
        let mut geometry = BufferGeometry::new();
        geometry.set_attribute("position", BufferAttribute::new(chord.concat(), 3));
        let tail = Line::new(Rc::new(geometry), material);
        if dashed {
            Line::compute_line_distances(&tail);
        }
        tail
    };
    tail.borrow_mut().name = TAIL.to_string();
    line.add(&tail);
    tail
}

fn hide_tail(line: &ObjectRef) {
    if let Some(tail) = find_tail(line) {
        tail.borrow_mut().visible = false;
    }
}

/// [`Hud::set_value`] on one line: whole chords or pairs shown, the share
/// drawn returned.
fn set_value(line: &ObjectRef, value: f64) -> f64 {
    hide_tail(line);
    let Some(steps) = Steps::of(&line.borrow()) else {
        return 0.0;
    };
    let drawn = (unit(value) * steps.count as f64).round() as usize;
    steps.show(drawn);
    if steps.count == 0 {
        0.0
    } else {
        drawn as f64 / steps.count as f64
    }
}

/// [`Hud::set_value_exact`] on one line: whole chords shown, the tail placed
/// over the drawn share of the next, the value drawn returned.
fn set_value_exact(line: &ObjectRef, value: f64) -> f64 {
    let Some(steps) = Steps::of(&line.borrow()) else {
        return 0.0;
    };
    if !steps.strip {
        return set_value(line, value);
    }
    let value = unit(value);
    // a value a rounding error short of a chord's end draws that whole chord, not a tail of all but nothing
    let reach = value * steps.count as f64;
    let whole = ((reach + 1e-9).floor() as usize).min(steps.count);
    let part = reach - whole as f64;
    steps.show(whole);
    let chord = (whole < steps.count && part > 1e-9)
        .then(|| steps.chord(whole))
        .flatten();
    let Some((from, next)) = chord else {
        hide_tail(line);
        return value;
    };
    let to = Vector3::new(
        from.x + (next.x - from.x) * part,
        from.y + (next.y - from.y) * part,
        from.z + (next.z - from.z) * part,
    );
    let tail = tail(line, steps.fat);
    let length = from.distance_to(&to);
    // the part's dash coordinate at the chord's start, and its scale: the tail's dashes run on from there
    let phase = line
        .borrow()
        .payload
        .material()
        .filter(|material| is_dashed(material))
        .map(|material| {
            let start = steps.distance(whole).unwrap_or(0.0);
            (
                material.dash_scale * start + material.dash_offset,
                material.dash_scale,
            )
        });
    let mut node = tail.borrow_mut();
    node.position = from;
    node.set_rotation(0.0, 0.0, (to.y - from.y).atan2(to.x - from.x));
    node.scale = Vector3::new(length, 1.0, 1.0);
    node.visible = true;
    if let (Some((offset, scale)), Some(material)) = (phase, node.payload.material_mut()) {
        if is_dashed(material) {
            material.dash_offset = never_zero(offset, material);
            material.dash_scale = scale * length;
        }
    }
    value
}

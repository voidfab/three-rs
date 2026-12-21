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
//! The ring and arc segment counts the shorthand methods use
//! ([`RING_SEGMENTS`], [`ARC_SEGMENTS_PER_TURN`]) keep a one-pixel ring
//! round at the sizes a frame draws, and a gauge's
//! ([`GAUGE_SEGMENTS_PER_TURN`]) moves it in half-degree steps;
//! [`HudChrome::piece`] takes any count.

use std::f64::consts::TAU;
use std::rc::Rc;

use crate::core::{BufferAttribute, BufferGeometry, ObjectRef};
use crate::materials::MeshBasicNodeMaterial;
use crate::math::Color;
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

/// How a piece is drawn: its colour, and either solid or cut into dashes.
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
}

impl Stroke {
    /// A solid one-pixel line.
    pub fn solid(color: Color) -> Self {
        Self {
            color,
            dash: None,
            scale: 1.0,
            offset: 0.0,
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

    /// The material for this stroke: `LineDashedNodeMaterial` with its four
    /// values, or `LineBasicNodeMaterial`.
    pub fn material(&self) -> MeshBasicNodeMaterial {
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

/// Heads-up chrome as a list of pieces, each with its stroke; [`build`]
/// makes the lines.
///
/// [`build`]: HudChrome::build
#[derive(Clone, Default)]
pub struct HudChrome {
    parts: Vec<(Piece, Stroke)>,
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

    /// The chrome as lines, each stroke as given.
    pub fn build(&self) -> Hud {
        self.build_with(true)
    }

    /// The chrome as lines, dashed strokes dashed (`dashed`) or every stroke
    /// solid: the same lines, distances and colours, for a host that times
    /// what the dashes cost.
    pub fn build_with(&self, dashed: bool) -> Hud {
        let group = Group::new();
        let parts = self
            .parts
            .iter()
            .map(|(piece, stroke)| {
                let material = if dashed {
                    stroke.material()
                } else {
                    Stroke::solid(stroke.color).material()
                };
                let line = measured_line(&piece.geometry(), material, !piece.is_strip());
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
        if let Some(material) = line.borrow_mut().payload.material_mut() {
            if material.kind == crate::materials::MaterialKind::LineDashed {
                material.dash_offset = offset;
            }
        }
    }

    /// Draws the leading `value` (in `0..=1`; NaN is 0) of part `part`: its
    /// `geometry.drawRange` from the first vertex, to the nearest whole chord
    /// of a strip (a [`Piece::Gauge`], an arc or a ring) or whole pair of a
    /// [`LineSegments`] (a tick ring lights its first ticks counter-clockwise
    /// from angle 0, a segmented gauge). Returns the share actually drawn
    /// (chords or pairs drawn over all of them), or `None` for no such part.
    ///
    /// Nothing is rebuilt: the range is set on the geometry in place
    /// ([`BufferGeometry::set_draw_range`] takes `&self`), which keeps its id,
    /// its attributes and their versions, so the renderer uploads nothing and
    /// reads the range per draw. A host holding its own handle on the
    /// geometry sees the same range: it is the one geometry.
    pub fn set_value(&self, part: usize, value: f64) -> Option<f64> {
        self.parts.get(part).map(|line| set_value(line, value))
    }
}

/// [`Hud::set_value`] on one line: the range set, the share drawn returned.
fn set_value(line: &ObjectRef, value: f64) -> f64 {
    let node = line.borrow();
    let Some(line) = node.payload.line() else {
        return 0.0;
    };
    let vertices = line.geometry.position().map_or(0, BufferAttribute::count);
    // a strip's steps are its chords (one vertex fewer); a LineSegments' its pairs
    let (steps, per_step, lead) = if line.is_line_segments {
        (vertices / 2, 2, 0)
    } else {
        (vertices.saturating_sub(1), 1, 1)
    };
    let value = if value.is_nan() {
        0.0
    } else {
        value.clamp(0.0, 1.0)
    };
    let drawn = (value * steps as f64).round() as usize;
    let count = if drawn == 0 {
        0
    } else {
        drawn * per_step + lead
    };
    // through `&self`: the geometry the renderer has seen (and holds a `Weak` on) takes it in place
    line.geometry.set_draw_range(0, count);
    if steps == 0 {
        0.0
    } else {
        drawn as f64 / steps as f64
    }
}

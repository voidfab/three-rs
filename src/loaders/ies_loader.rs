//! Ported from three.js r187 (5f610f5), MIT; see LICENSE-three.js.
//!
//! Port of `three.js/examples/jsm/loaders/IESLoader.js`: an IES photometric
//! profile (IESNA LM-63 text) as the `DataTexture` an
//! [`IESSpotLight`](crate::lights::IesSpotLight) reads its attenuation from.
//!
//! The texture is `RedFormat`, one texel per degree: 180 texels across for
//! the vertical angle 0..180 (inclusive), and 360 rows for the horizontal
//! angle 0..359 (wrapping), or a single row for a profile with one horizontal
//! angle. Each texel is the normalized candela value, bilinearly interpolated
//! between the measured angles, the measured horizontal range mirrored round
//! the cycle. `HalfFloatType` (the loader's default), `FloatType` and
//! `UnsignedByteType` are the three storage types, as upstream.
//!
//! The parse follows `IESLamp` line by line, quirks included: a blank line
//! read while filling an array contributes one `0` (`Number( '' )`), and an
//! array is complete only when its length equals the count exactly.

use std::path::{Path, PathBuf};

use crate::extras::data_utils::to_half_float;
use crate::textures::{MinFilter, Texture, TextureFilter, Wrapping};

/// `iesLoader.type`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IesType {
    /// `HalfFloatType` (the default): `r16float`.
    #[default]
    HalfFloat,
    /// `FloatType`: `r32float`.
    Float,
    /// `UnsignedByteType`: `r8unorm`, each value `min( v * 0xFF, 0xFF )`
    /// truncated into a `Uint8Array`.
    UnsignedByte,
}

/// What the loader hands back: the texel values in the storage type, the
/// texture built from them, and the size.
#[derive(Clone, Debug, PartialEq)]
pub enum IesData {
    /// `Uint16Array` of binary16 bit patterns.
    HalfFloat(Vec<u16>),
    /// `Float32Array`.
    Float(Vec<f32>),
    /// `Uint8Array`.
    UnsignedByte(Vec<u8>),
}

impl IesData {
    /// `data.length`.
    pub fn len(&self) -> usize {
        match self {
            IesData::HalfFloat(d) => d.len(),
            IesData::Float(d) => d.len(),
            IesData::UnsignedByte(d) => d.len(),
        }
    }

    /// Whether there are no texels.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Why a profile did not parse.
#[derive(Debug)]
pub enum IesError {
    /// The file could not be read.
    Io(crate::error::Error),
    /// The text ran out before a `TILT` line, or inside an array (where
    /// three's loader throws reading past the last line).
    Truncated(&'static str),
}

impl std::fmt::Display for IesError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            IesError::Io(e) => write!(f, "IESLoader: {e}"),
            IesError::Truncated(what) => write!(f, "IESLoader: the profile ends inside {what}"),
        }
    }
}

impl std::error::Error for IesError {}

/// `new IESLoader()`.
#[derive(Clone, Debug, Default)]
pub struct IesLoader {
    /// `loader.type`.
    pub texture_type: IesType,
    path: PathBuf,
}

/// `IESLamp`: the parsed profile, normalized.
#[derive(Clone, Debug, Default)]
pub struct IesLamp {
    /// `verAngles`: the vertical angles, degrees, `[ 0, 180 ]`.
    pub ver_angles: Vec<f64>,
    /// `horAngles`: the horizontal angles, degrees, shifted to start at 0 (and closed at 360 for an asymmetric range).
    pub hor_angles: Vec<f64>,
    /// One row per horizontal angle, one value per vertical angle.
    pub candela_values: Vec<Vec<f64>>,
    /// `tiltData.angles`, read when the profile says `TILT=INCLUDE`.
    pub tilt_angles: Vec<f64>,
    /// `tiltData.mulFactors`, beside `tilt_angles`.
    pub tilt_mul_factors: Vec<f64>,
    /// `tiltData.lampToLumGeometry`.
    pub lamp_to_lum_geometry: f64,
    /// `count`: the number of lamps.
    pub count: f64,
    /// `lumens` per lamp.
    pub lumens: f64,
    /// `multiplier`, applied to every candela value.
    pub multiplier: f64,
    /// `numVerAngles`.
    pub num_ver_angles: usize,
    /// `numHorAngles` (one more when the range was closed at 360).
    pub num_hor_angles: usize,
    /// `gonioType`: the photometric type.
    pub gonio_type: f64,
    /// `units`: 1 feet, 2 metres.
    pub units: f64,
    /// `width` of the luminous opening.
    pub width: f64,
    /// `length` of the luminous opening.
    pub length: f64,
    /// `height` of the luminous opening.
    pub height: f64,
    /// `ballFactor`, applied to every candela value.
    pub ball_factor: f64,
    /// `blpFactor`, the ballast-lamp photometric factor, applied to every candela value.
    pub blp_factor: f64,
    /// `inputWatts`.
    pub input_watts: f64,
}

/// JavaScript's `Number( string )` for the tokens a profile holds: the empty
/// string is 0, anything unparsable is NaN.
fn number(token: &str) -> f64 {
    let token = token.trim();
    if token.is_empty() {
        return 0.0;
    }
    token.parse::<f64>().unwrap_or(f64::NAN)
}

/// `textToArray( text )`: trimmed, commas to spaces, each run of two or more
/// white-space characters to one space (a lone tab stays), split on the space.
/// An empty line is one empty token.
fn text_to_array(text: &str) -> Vec<String> {
    let text = text.trim().replace(',', " ");
    let mut collapsed = String::with_capacity(text.len());
    let mut run = String::new();
    for c in text.chars() {
        if c.is_whitespace() {
            run.push(c);
            continue;
        }
        match run.chars().count() {
            0 => {}
            1 => collapsed.push_str(&run),
            _ => collapsed.push(' '),
        }
        run.clear();
        collapsed.push(c);
    }
    match run.chars().count() {
        0 => {}
        1 => collapsed.push_str(&run),
        _ => collapsed.push(' '),
    }
    collapsed.split(' ').map(str::to_string).collect()
}

/// `MathUtils.lerp( x, y, t )`.
fn lerp(x: f64, y: f64, t: f64) -> f64 {
    (1.0 - t) * x + t * y
}

struct Lines<'a> {
    lines: Vec<&'a str>,
    at: usize,
}

impl<'a> Lines<'a> {
    fn next(&mut self, what: &'static str) -> Result<&'a str, IesError> {
        let line = self
            .lines
            .get(self.at)
            .copied()
            .ok_or(IesError::Truncated(what))?;
        self.at += 1;
        Ok(line)
    }

    /// `readArray( count, array )`.
    fn read_array(
        &mut self,
        count: usize,
        array: &mut Vec<f64>,
        what: &'static str,
    ) -> Result<(), IesError> {
        loop {
            let line = self.next(what)?;
            for token in text_to_array(line) {
                array.push(number(&token));
            }
            if array.len() == count {
                return Ok(());
            }
        }
    }
}

/// A count read as a JavaScript number and used as an array length.
fn count(value: f64) -> usize {
    if value.is_finite() && value > 0.0 {
        value as usize
    } else {
        0
    }
}

impl IesLamp {
    /// `new IESLamp( text )`.
    pub fn parse(text: &str) -> Result<IesLamp, IesError> {
        let mut lines = Lines {
            lines: text.split('\n').collect(),
            at: 0,
        };
        let mut lamp = IesLamp::default();

        let line = loop {
            let line = lines.next("the header (no TILT line)")?;
            if line.contains("TILT") {
                break line;
            }
        };

        if !line.contains("NONE") && line.contains("INCLUDE") {
            // `readTilt()`
            let data = text_to_array(lines.next("the tilt data")?);
            lamp.lamp_to_lum_geometry = number(&data[0]);
            let data = text_to_array(lines.next("the tilt data")?);
            let num_angles = count(number(&data[0]));
            lines.read_array(num_angles, &mut lamp.tilt_angles, "the tilt angles")?;
            lines.read_array(num_angles, &mut lamp.tilt_mul_factors, "the tilt factors")?;
        }
        // (`TILT=<file>`: three has a TODO and reads nothing.)

        // `readLampValues()`
        let mut values = Vec::new();
        lines.read_array(10, &mut values, "the lamp values")?;
        lamp.count = values[0];
        lamp.lumens = values[1];
        lamp.multiplier = values[2];
        lamp.num_ver_angles = count(values[3]);
        lamp.num_hor_angles = count(values[4]);
        lamp.gonio_type = values[5];
        lamp.units = values[6];
        lamp.width = values[7];
        lamp.length = values[8];
        lamp.height = values[9];

        // `readLampFactors()`
        let mut values = Vec::new();
        lines.read_array(3, &mut values, "the lamp factors")?;
        lamp.ball_factor = values[0];
        lamp.blp_factor = values[1];
        lamp.input_watts = values[2];

        lamp.candela_values = vec![Vec::new(); lamp.num_hor_angles];

        // Parse Angles
        lines.read_array(
            lamp.num_ver_angles,
            &mut lamp.ver_angles,
            "the vertical angles",
        )?;
        lines.read_array(
            lamp.num_hor_angles,
            &mut lamp.hor_angles,
            "the horizontal angles",
        )?;

        // Parse Candela values
        for i in 0..lamp.num_hor_angles {
            let mut row = Vec::new();
            lines.read_array(lamp.num_ver_angles, &mut row, "the candela values")?;
            lamp.candela_values[i] = row;
        }

        // Calculate actual candela values, and normalize.
        let factor = lamp.multiplier * lamp.ball_factor * lamp.blp_factor;
        for row in &mut lamp.candela_values {
            for value in row.iter_mut() {
                *value *= factor;
            }
        }

        let base_angle = lamp.hor_angles.first().copied().unwrap_or(0.0);

        let mut max_val = -1.0_f64;
        for i in 0..lamp.num_hor_angles {
            // Shift the measured range to start at 0 so it can be mirrored
            // across the full cycle when sampling.
            lamp.hor_angles[i] -= base_angle;
            for &value in &lamp.candela_values[i] {
                // `maxVal = maxVal < value ? value : maxVal`
                if max_val < value {
                    max_val = value;
                }
            }
        }

        // A range wider than a half cycle is asymmetric, so it wraps back
        // around to the first angle (some files skip the final 360 entry).
        if let Some(&end_angle) = lamp.hor_angles.last() {
            if end_angle > 180.0 && end_angle < 360.0 {
                lamp.hor_angles.push(360.0);
                let first = lamp.candela_values[0].clone();
                lamp.candela_values.push(first);
                lamp.num_hor_angles = lamp.hor_angles.len();
            }
        }

        if max_val > 0.0 {
            for row in &mut lamp.candela_values {
                for value in row.iter_mut() {
                    *value /= max_val;
                }
            }
        }

        Ok(lamp)
    }

    /// `interpolateCandelaValues( phi, theta )`.
    fn interpolate(&self, phi: f64, theta: f64) -> f64 {
        let (mut theta_index, mut start_theta, mut end_theta) = (0, 0.0, 0.0);
        let (mut phi_index, mut start_phi, mut end_phi) = (0, 0.0, 0.0);

        for i in 0..self.num_hor_angles.saturating_sub(1) {
            if theta < self.hor_angles[i + 1] || i == self.num_hor_angles - 2 {
                theta_index = i;
                start_theta = self.hor_angles[i];
                end_theta = self.hor_angles[i + 1];
                break;
            }
        }

        for i in 0..self.num_ver_angles.saturating_sub(1) {
            if phi < self.ver_angles[i + 1] || i == self.num_ver_angles - 2 {
                phi_index = i;
                start_phi = self.ver_angles[i];
                end_phi = self.ver_angles[i + 1];
                break;
            }
        }

        let delta_theta = end_theta - start_theta;
        let delta_phi = end_phi - start_phi;

        if delta_phi == 0.0 {
            // Outside range
            return 0.0;
        }

        let t1 = if delta_theta == 0.0 {
            0.0
        } else {
            (theta - start_theta) / delta_theta
        };
        let t2 = (phi - start_phi) / delta_phi;

        let next_theta_index = if delta_theta == 0.0 {
            theta_index
        } else {
            theta_index + 1
        };

        let c = &self.candela_values;
        let v1 = lerp(
            c[theta_index][phi_index],
            c[next_theta_index][phi_index],
            t1,
        );
        let v2 = lerp(
            c[theta_index][phi_index + 1],
            c[next_theta_index][phi_index + 1],
            t1,
        );
        lerp(v1, v2, t2)
    }

    /// `_getIESValues( iesLamp, type )` before the storage conversion: the
    /// `180 x (360 | 1)` values, vertical angle fastest.
    pub fn values(&self) -> Vec<f64> {
        let width = if self.num_hor_angles == 1 { 1 } else { 360 };
        let height = 180;
        let size = width * height;
        let mut data = vec![0.0; size];

        let end_theta = self
            .hor_angles
            .get(self.num_hor_angles.wrapping_sub(1))
            .copied()
            .unwrap_or(f64::NAN);

        for i in 0..size {
            // the horizontal angles cover 0 to 359 degrees
            let theta = i % width;
            let phi = i / width;

            let mut sample_theta = theta as f64;

            // mirror the measured range around the cycle
            if end_theta != 0.0 && sample_theta > end_theta {
                sample_theta %= end_theta * 2.0;
                if sample_theta > end_theta {
                    sample_theta = end_theta * 2.0 - sample_theta;
                }
            }

            // the vertical angles span [0, 180]
            let sample_phi = phi as f64 * 180.0 / (height - 1) as f64;
            data[phi + theta * height] = self.interpolate(sample_phi, sample_theta);
        }

        data
    }
}

impl IesLoader {
    /// `new IESLoader()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `setPath( path )`.
    pub fn set_path(mut self, path: impl AsRef<Path>) -> Self {
        self.path = path.as_ref().to_path_buf();
        self
    }

    /// `parse( text )`'s data, in the loader's storage type.
    pub fn parse_data(&self, text: &str) -> Result<IesData, IesError> {
        let values = IesLamp::parse(text)?.values();
        Ok(match self.texture_type {
            IesType::HalfFloat => {
                IesData::HalfFloat(values.iter().map(|&v| to_half_float(v)).collect())
            }
            IesType::Float => IesData::Float(values.iter().map(|&v| v as f32).collect()),
            // `Uint8Array.from( data.map( v => Math.min( v * 0xFF, 0xFF ) ) )`:
            // the typed array's conversion truncates toward zero, modulo 256.
            IesType::UnsignedByte => IesData::UnsignedByte(
                values
                    .iter()
                    .map(|&v| {
                        let x = (v * 255.0).min(255.0);
                        if x.is_finite() {
                            (x.trunc() as i64).rem_euclid(256) as u8
                        } else {
                            0
                        }
                    })
                    .collect(),
            ),
        })
    }

    /// `parse( text )`: the `DataTexture( data, 180, data.length / 180,
    /// RedFormat, type )`, `LinearFilter` both ways and `RepeatWrapping` on T
    /// (the horizontal angle wraps).
    pub fn parse(&self, text: &str) -> Result<Texture, IesError> {
        let data = self.parse_data(text)?;
        let height = (data.len() / 180) as u32;
        let texture = match &data {
            IesData::HalfFloat(d) => Texture::data_r16float(180, height, d),
            IesData::Float(d) => Texture::data_r32float(180, height, d),
            IesData::UnsignedByte(d) => Texture::data_r8(180, height, d),
        };
        texture.set_min_filter(MinFilter::Linear);
        texture.set_mag_filter(TextureFilter::Linear);
        let (wrap_s, _) = texture.wrapping();
        texture.set_wrapping(wrap_s, Wrapping::Repeat);
        Ok(texture)
    }

    /// `load( url )`, synchronous: the file under the loader's path.
    pub fn load(&self, url: impl AsRef<Path>) -> Result<Texture, IesError> {
        // through `crate::io`, so the browser shell's manifest records the
        // profile and finds it preloaded on wasm32
        let text = crate::io::read_to_string(&self.path.join(url)).map_err(IesError::Io)?;
        self.parse(&text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAMP: &str = "IESNA:LM-63-1995\n[TEST] synthetic\nTILT=NONE\n1 1000 1 3 1 1 2 0 0 0\n1 1 100\n0 45 90\n0\n100 50 0\n";

    #[test]
    fn a_one_angle_profile_is_one_row_normalized_to_its_peak() {
        let lamp = IesLamp::parse(LAMP).unwrap();
        assert_eq!(lamp.num_ver_angles, 3);
        assert_eq!(lamp.num_hor_angles, 1);
        assert_eq!(lamp.candela_values, vec![vec![1.0, 0.5, 0.0]]);
        let values = lamp.values();
        assert_eq!(values.len(), 180);
        assert_eq!(values[0], 1.0);
        // 180 degrees / 179 texels: texel 179 is the 180 degree end, past the
        // last measured angle (90). `interpolateCandelaValues` keeps the last
        // segment (45-90) for it and extrapolates: `lerp( 0.5, 0, 3 )`, -1
        assert_eq!(values[179], -1.0);
    }

    #[test]
    fn a_blank_line_inside_an_array_reads_as_a_zero() {
        let text = LAMP.replace("0 45 90\n", "0 45\n\n");
        let lamp = IesLamp::parse(&text).unwrap();
        assert_eq!(lamp.ver_angles, vec![0.0, 45.0, 0.0]);
    }

    #[test]
    fn an_asymmetric_range_wraps_back_to_the_first_angle() {
        let text = "TILT=NONE\n1 1000 1 2 3 1 2 0 0 0\n1 1 100\n0 90\n0 90 270\n1 0\n2 0\n3 0\n";
        let lamp = IesLamp::parse(text).unwrap();
        assert_eq!(lamp.hor_angles, vec![0.0, 90.0, 270.0, 360.0]);
        assert_eq!(lamp.num_hor_angles, 4);
        assert_eq!(lamp.candela_values[3], lamp.candela_values[0]);
    }

    #[test]
    fn a_profile_that_ends_inside_an_array_is_an_error() {
        assert!(IesLamp::parse("TILT=NONE\n1 1000 1 3 1 1 2 0 0 0\n1 1 100\n0 45\n").is_err());
        assert!(IesLamp::parse("no tilt line\n").is_err());
    }
}

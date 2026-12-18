// Writes `tests/gltf/animation_pointer.gltf`, the glTF document
// `tests/gltf_animation_pointer.rs` and `tools/gltf_animation_pointer_reference.mjs`
// load: `KHR_animation_pointer` channels on every kind of target three.js
// animates through `@needle-tools/three-animation-pointer` (the plugin
// three's `webgl_loader_gltf_animation_pointer` page registers), in one small
// file of our own (MIT/Apache, like the rest of the crate; no third-party
// data).
//
//   node tools/gltf_animation_pointer_fixture.mjs [output]
//
// What it holds:
//
// - Nodes: `/nodes/<i>/translation`, `rotation`, `scale` and `weights`
//   through pointers, and a plain `translation` channel in the same clip.
// - Materials: a standard material (`Paint`, used by two nodes) with every
//   core factor the plugin maps, `KHR_materials_emissive_strength`, and
//   `KHR_texture_transform` offset and scale on `baseColorTexture` (three's
//   `map`) and on `emissiveTexture` (`emissiveMap`); a physical one (`Glass`)
//   with transmission, IOR, volume, clearcoat, iridescence, sheen and
//   specular factors.
// - `KHR_lights_punctual`: a point light's colour, intensity and range, a
//   spot light's cone angles (the plugin writes `innerConeAngle` to
//   `penumbra` as it is, not three's `1 - inner / outer`), a directional
//   light's intensity.
// - Cameras: a perspective camera's `yfov` (radians in the file, degrees
//   on the camera), `znear` and `zfar`, and an orthographic camera's `xmag`
//   (the plugin writes it to `zoom` as it is), `znear` and `zfar`.
// - A `STEP` clip, and a clip of pointers the plugin leaves unmapped
//   (`perspective/aspectRatio`, a texture-transform `rotation`): their
//   tracks exist and change nothing.
// - A `CUBICSPLINE` pointer beside the same sampler on a plain channel (see
//   the `Cubic` clip below for why the two differ in three).
// - `KHR_node_visibility` (TRS46): a `Visibility` clip of
//   `/nodes/<i>/extensions/KHR_node_visibility/visible` pointers, booleans
//   stored as `UNSIGNED_BYTE` (the plugin makes a `BooleanKeyframeTrack` of
//   them, `v > 0`), one `STEP`, one `LINEAR` (a boolean track interpolates
//   discretely whatever the sampler says) and one normalized; and a node
//   whose own `KHR_node_visibility` says `visible: false`, which three r187's
//   loader and the plugin leave visible.
//
// The buffers and the one image (a 2x2 PNG) are embedded as data URIs, so the
// file stands alone. Buffer 0 holds the floats, buffer 1 the bytes.

import * as fs from 'fs';
import * as path from 'path';
import * as zlib from 'zlib';
import { fileURLToPath } from 'url';

const root = path.join( path.dirname( fileURLToPath( import.meta.url ) ), '..' );
const output = process.argv[ 2 ] || path.join( root, 'tests/gltf/animation_pointer.gltf' );

const floats = [];
const bufferViews = [];
const accessors = [];

// One bufferView and one accessor per array, packed back to back.
function accessor( values, type, extra = {} ) {

	const byteOffset = floats.length * 4;
	floats.push( ...values );
	bufferViews.push( { buffer: 0, byteOffset, byteLength: values.length * 4 } );
	const size = { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4 }[ type ];
	accessors.push( {
		bufferView: bufferViews.length - 1,
		componentType: 5126,
		count: values.length / size,
		type,
		...extra,
	} );
	return accessors.length - 1;

}

function bounds( values, size ) {

	const min = [], max = [];
	for ( let c = 0; c < size; c ++ ) {

		let lo = Infinity, hi = - Infinity;
		for ( let i = c; i < values.length; i += size ) {

			lo = Math.min( lo, Math.fround( values[ i ] ) );
			hi = Math.max( hi, Math.fround( values[ i ] ) );

		}

		min.push( lo );
		max.push( hi );

	}

	return { min, max };

}

function axisAngle( x, y, z, angle ) {

	const l = Math.hypot( x, y, z ), s = Math.sin( angle / 2 ) / l;
	return [ x * s, y * s, z * s, Math.cos( angle / 2 ) ];

}

// A 2x2 RGBA PNG, so the materials have a `map` and an `emissiveMap` whose
// `offset` and `repeat` the pointers can reach.
function png() {

	const chunk = ( type, data ) => {

		const length = Buffer.alloc( 4 );
		length.writeUInt32BE( data.length );
		const body = Buffer.concat( [ Buffer.from( type, 'ascii' ), data ] );
		const crc = Buffer.alloc( 4 );
		crc.writeUInt32BE( zlib.crc32( body ) >>> 0 );
		return Buffer.concat( [ length, body, crc ] );

	};

	const header = Buffer.alloc( 13 );
	header.writeUInt32BE( 2, 0 );
	header.writeUInt32BE( 2, 4 );
	header[ 8 ] = 8; // bit depth
	header[ 9 ] = 6; // RGBA
	const rows = Buffer.from( [
		0, 255, 255, 255, 255, 40, 40, 40, 255,
		0, 40, 40, 40, 255, 255, 255, 255, 255,
	] );
	return Buffer.concat( [
		Buffer.from( [ 0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a ] ),
		chunk( 'IHDR', header ),
		chunk( 'IDAT', zlib.deflateSync( rows ) ),
		chunk( 'IEND', Buffer.alloc( 0 ) ),
	] );

}

// A quad (two triangles) with normals and UVs, and a triangle with two morph
// targets. Every primitive has normals, so `assignFinalMaterial` keeps the
// glTF material rather than a flat-shaded clone.
const quad = [ - 0.5, - 0.5, 0, 0.5, - 0.5, 0, 0.5, 0.5, 0, - 0.5, - 0.5, 0, 0.5, 0.5, 0, - 0.5, 0.5, 0 ];
const quadPosition = accessor( quad, 'VEC3', bounds( quad, 3 ) );
const quadNormal = accessor( [ 0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1 ], 'VEC3' );
const quadUv = accessor( [ 0, 1, 1, 1, 1, 0, 0, 1, 1, 0, 0, 0 ], 'VEC2' );
const triangle = [ 0, 0, 0, 1, 0, 0, 0, 1, 0 ];
const position = accessor( triangle, 'VEC3', bounds( triangle, 3 ) );
const normal = accessor( [ 0, 0, 1, 0, 0, 1, 0, 0, 1 ], 'VEC3' );
const lift = [ 0, 0, 0.5, 0, 0, 0.25, 0, 0, 0 ];
const target0 = accessor( lift, 'VEC3', bounds( lift, 3 ) );
const spread = [ - 0.25, 0, 0, 0.25, 0, 0, 0, 0.5, 0 ];
const target1 = accessor( spread, 'VEC3', bounds( spread, 3 ) );

// Keys at uneven spacing.
const times = [ 0, 0.5, 1.25, 2 ];
const input = accessor( times, 'SCALAR', { min: [ 0 ], max: [ 2 ] } );
const stepTimes = [ 0, 0.4, 1.5 ];
const stepInput = accessor( stepTimes, 'SCALAR', { min: [ 0 ], max: [ 1.5 ] } );

// `UNSIGNED_BYTE` scalars, in buffer 1.
const bytes1 = [];
function byteScalar( values, extra = {} ) {

	bufferViews.push( { buffer: 1, byteOffset: bytes1.length, byteLength: values.length } );
	bytes1.push( ...values );
	accessors.push( { bufferView: bufferViews.length - 1, componentType: 5121, count: values.length, type: 'SCALAR', ...extra } );
	return accessors.length - 1;

}

const scalar = ( ...v ) => accessor( v, 'SCALAR' );
const vec2 = ( ...v ) => accessor( v, 'VEC2' );
const vec3 = ( ...v ) => accessor( v, 'VEC3' );
const vec4 = ( ...v ) => accessor( v, 'VEC4' );

const channels = [];
const samplers = [];

function pointer( pointerPath, output, interpolation = 'LINEAR', list = channels, samplerList = samplers, inputAccessor = input ) {

	samplerList.push( { input: inputAccessor, output, interpolation } );
	list.push( {
		sampler: samplerList.length - 1,
		target: { path: 'pointer', extensions: { KHR_animation_pointer: { pointer: pointerPath } } },
	} );

}

// Nodes 8 (Mover) and 9 (Morph).
pointer( '/nodes/8/translation', vec3( 0, 0, 0, 1, 2, 3, - 1, 0.5, 2, 0, 1, 0 ) );
pointer( '/nodes/8/rotation', vec4( ...axisAngle( 0, 1, 0, 0 ), ...axisAngle( 0, 1, 0, 1.2 ), ...axisAngle( 1, 1, 0, 2.0 ), ...axisAngle( 1, 0, 0, - 0.5 ) ) );
pointer( '/nodes/8/scale', vec3( 1, 1, 1, 2, 1, 0.5, 0.5, 0.5, 0.5, 1, 2, 1 ) );
pointer( '/nodes/9/weights', scalar( 0, 1, 0.75, 0.25, 0.2, 0.9, 1, 0 ) );

// Material 0, Paint (standard).
pointer( '/materials/0/pbrMetallicRoughness/baseColorFactor', vec4( 0.8, 0.2, 0.1, 1, 0.1, 0.9, 0.3, 0.5, 0.4, 0.4, 1, 0.25, 1, 1, 1, 1 ) );
pointer( '/materials/0/pbrMetallicRoughness/roughnessFactor', scalar( 0.6, 0.1, 0.9, 0.4 ) );
pointer( '/materials/0/pbrMetallicRoughness/metallicFactor', scalar( 0.3, 0.8, 0, 1 ) );
pointer( '/materials/0/emissiveFactor', vec3( 0.1, 0.05, 0, 1, 0.5, 0, 0, 0.2, 1, 0.3, 0.3, 0.3 ) );
pointer( '/materials/0/extensions/KHR_materials_emissive_strength/emissiveStrength', scalar( 2, 6, 1, 4 ) );
pointer( '/materials/0/alphaCutoff', scalar( 0.4, 0.1, 0.8, 0.5 ) );
pointer( '/materials/0/occlusionTexture/strength', scalar( 0.7, 0.2, 1, 0 ) );
pointer( '/materials/0/pbrMetallicRoughness/baseColorTexture/extensions/KHR_texture_transform/offset', vec2( 0.1, 0.2, 0.5, - 0.25, 1, 0, 0.3, 0.3 ) );
pointer( '/materials/0/pbrMetallicRoughness/baseColorTexture/extensions/KHR_texture_transform/scale', vec2( 2, 2, 1, 3, 0.5, 0.5, 4, 1 ) );
pointer( '/materials/0/emissiveTexture/extensions/KHR_texture_transform/offset', vec2( 0, 0, 0.25, 0.5, - 0.5, 0.75, 0.1, 0 ) );
pointer( '/materials/0/emissiveTexture/extensions/KHR_texture_transform/scale', vec2( 1, 1, 2, 0.5, 1.5, 1.5, 3, 3 ) );

// Material 1, Glass (physical).
pointer( '/materials/1/extensions/KHR_materials_transmission/transmissionFactor', scalar( 0.5, 1, 0.2, 0.7 ) );
pointer( '/materials/1/extensions/KHR_materials_ior/ior', scalar( 1.4, 1.1, 2.0, 1.5 ) );
pointer( '/materials/1/extensions/KHR_materials_volume/thicknessFactor', scalar( 0.3, 1, 0.1, 2 ) );
pointer( '/materials/1/extensions/KHR_materials_volume/attenuationColor', vec3( 0.9, 0.8, 0.7, 1, 0.2, 0.2, 0.1, 1, 0.5, 0.5, 0.5, 0.5 ) );
pointer( '/materials/1/extensions/KHR_materials_volume/attenuationDistance', scalar( 2, 0.5, 8, 1 ) );
pointer( '/materials/1/extensions/KHR_materials_iridescence/iridescenceFactor', scalar( 0.4, 1, 0, 0.6 ) );
pointer( '/materials/1/extensions/KHR_materials_iridescence/iridescenceIor', scalar( 1.3, 1.8, 1.2, 1.5 ) );
pointer( '/materials/1/extensions/KHR_materials_iridescence/iridescenceThicknessMinimum', scalar( 100, 50, 200, 120 ) );
pointer( '/materials/1/extensions/KHR_materials_iridescence/iridescenceThicknessMaximum', scalar( 400, 800, 300, 500 ) );
pointer( '/materials/1/extensions/KHR_materials_clearcoat/clearcoatFactor', scalar( 0.2, 1, 0.5, 0 ) );
pointer( '/materials/1/extensions/KHR_materials_clearcoat/clearcoatRoughnessFactor', scalar( 0.3, 0.05, 0.9, 0.5 ) );
pointer( '/materials/1/extensions/KHR_materials_sheen/sheenColorFactor', vec3( 0.2, 0.3, 0.4, 1, 0, 0, 0, 1, 1, 0.5, 0.5, 0.5 ) );
pointer( '/materials/1/extensions/KHR_materials_sheen/sheenRoughnessFactor', scalar( 0.5, 0.1, 1, 0.3 ) );
pointer( '/materials/1/extensions/KHR_materials_specular/specularFactor', scalar( 0.8, 0.2, 1, 0.5 ) );
pointer( '/materials/1/extensions/KHR_materials_specular/specularColorFactor', vec3( 1, 0.9, 0.8, 0.2, 0.4, 1, 1, 1, 0, 0.5, 0.5, 0.5 ) );

// Lights 0 (point), 1 (spot), 2 (directional).
pointer( '/extensions/KHR_lights_punctual/lights/0/color', vec3( 1, 0.8, 0.6, 0.2, 0.4, 1, 1, 0, 0, 1, 1, 1 ) );
pointer( '/extensions/KHR_lights_punctual/lights/0/intensity', scalar( 5, 20, 0, 10 ) );
pointer( '/extensions/KHR_lights_punctual/lights/0/range', scalar( 8, 2, 12, 5 ) );
pointer( '/extensions/KHR_lights_punctual/lights/1/intensity', scalar( 20, 60, 5, 30 ) );
pointer( '/extensions/KHR_lights_punctual/lights/1/spot/outerConeAngle', scalar( 0.5, 0.9, 0.3, 0.6 ) );
pointer( '/extensions/KHR_lights_punctual/lights/1/spot/innerConeAngle', scalar( 0.2, 0.1, 0.25, 0 ) );
pointer( '/extensions/KHR_lights_punctual/lights/2/intensity', scalar( 2, 0.5, 4, 1 ) );
pointer( '/extensions/KHR_lights_punctual/lights/2/color', vec3( 1, 1, 1, 1, 0.6, 0.3, 0.3, 0.5, 1, 1, 1, 0.9 ) );

// Cameras 0 (perspective), 1 (orthographic).
pointer( '/cameras/0/perspective/yfov', scalar( 0.8, 0.4, 1.2, 0.7 ) );
pointer( '/cameras/0/perspective/znear', scalar( 0.1, 0.5, 0.05, 1 ) );
pointer( '/cameras/0/perspective/zfar', scalar( 100, 20, 500, 60 ) );
pointer( '/cameras/1/orthographic/xmag', scalar( 2, 4, 1, 3 ) );
pointer( '/cameras/1/orthographic/znear', scalar( 0.01, 0.5, 1, 0.1 ) );
pointer( '/cameras/1/orthographic/zfar', scalar( 50, 10, 80, 30 ) );

// A plain channel beside the pointers.
samplers.push( { input, output: vec3( 0, 0, 0, 0, 1, 0, 1, 1, 0, 2, 0, 0 ), interpolation: 'LINEAR' } );
channels.push( { sampler: samplers.length - 1, target: { node: 10, path: 'translation' } } );

// A STEP clip.
const stepChannels = [], stepSamplers = [];
pointer( '/extensions/KHR_lights_punctual/lights/0/intensity', scalar( 3, 9, 1 ), 'STEP', stepChannels, stepSamplers, stepInput );
pointer( '/materials/0/pbrMetallicRoughness/roughnessFactor', scalar( 0.2, 0.9, 0.5 ), 'STEP', stepChannels, stepSamplers, stepInput );
pointer( '/cameras/0/perspective/yfov', scalar( 0.5, 1, 0.75 ), 'STEP', stepChannels, stepSamplers, stepInput );
pointer( '/nodes/8/translation', vec3( 1, 0, 0, 0, 1, 0, 0, 0, 1 ), 'STEP', stepChannels, stepSamplers, stepInput );

// Pointers the plugin does not map: tracks that bind to nothing.
const unmappedChannels = [], unmappedSamplers = [];
pointer( '/cameras/0/perspective/aspectRatio', scalar( 1.5, 2, 1, 1.2 ), 'LINEAR', unmappedChannels, unmappedSamplers );
pointer( '/materials/0/pbrMetallicRoughness/baseColorTexture/extensions/KHR_texture_transform/rotation', scalar( 0, 1, 2, 3 ), 'LINEAR', unmappedChannels, unmappedSamplers );

// A CUBICSPLINE pointer, and the same sampler on a plain channel. The plugin
// passes `undefined` (`INTERPOLATION.CUBICSPLINE`) as the track's
// interpolation and then compares it with the string 'CUBICSPLINE', so the
// pointer track never gets `GLTFCubicSplineInterpolant`: it plays the
// tangent triples linearly. The port gives a pointer the interpolant a plain
// channel gets; `tests/gltf_animation_pointer.rs` holds its pointer track to
// three's plain one.
const cubicChannels = [], cubicSamplers = [];
const cubicValues = vec3(
	0, 0, 0, 1, 2, 0, 2, 0, - 1,
	0.5, 1, 0, - 1, 0, 2, 0, 3, 0,
	1, - 1, 0, 2, 2, 2, - 2, 0, 1,
	0, 0, 3, 0, 1, 0, 0, 0, 0,
);
pointer( '/nodes/8/translation', cubicValues, 'CUBICSPLINE', cubicChannels, cubicSamplers );
cubicSamplers.push( { input, output: cubicValues, interpolation: 'CUBICSPLINE' } );
cubicChannels.push( { sampler: cubicSamplers.length - 1, target: { node: 10, path: 'translation' } } );

// KHR_node_visibility on Body (0), Window (2) and Morph (9).
const visibilityChannels = [], visibilitySamplers = [];
pointer( '/nodes/0/extensions/KHR_node_visibility/visible', byteScalar( [ 1, 0, 1, 0 ] ), 'STEP', visibilityChannels, visibilitySamplers );
pointer( '/nodes/9/extensions/KHR_node_visibility/visible', byteScalar( [ 0, 1, 1, 0 ] ), 'LINEAR', visibilityChannels, visibilitySamplers );
pointer( '/nodes/2/extensions/KHR_node_visibility/visible', byteScalar( [ 255, 0, 3, 0 ], { normalized: true } ), 'STEP', visibilityChannels, visibilitySamplers );

const bytes = Buffer.from( new Float32Array( floats ).buffer );
const byteBuffer = Buffer.from( bytes1 );
const image = png();

const transform = ( offset, scale ) => ( { extensions: { KHR_texture_transform: { offset, scale } } } );

const document = {
	asset: { version: '2.0', generator: 'three-rs tools/gltf_animation_pointer_fixture.mjs' },
	extensionsUsed: [
		'KHR_animation_pointer', 'KHR_lights_punctual', 'KHR_texture_transform', 'KHR_materials_emissive_strength',
		'KHR_materials_transmission', 'KHR_materials_ior', 'KHR_materials_volume', 'KHR_materials_clearcoat',
		'KHR_materials_iridescence', 'KHR_materials_sheen', 'KHR_materials_specular', 'KHR_node_visibility',
	],
	extensions: {
		KHR_lights_punctual: {
			lights: [
				{ name: 'Bulb', type: 'point', color: [ 1, 0.8, 0.6 ], intensity: 5, range: 8 },
				{ name: 'Cone', type: 'spot', intensity: 20, range: 10, spot: { innerConeAngle: 0.2, outerConeAngle: 0.5 } },
				{ name: 'Daylight', type: 'directional', intensity: 2 },
			],
		},
	},
	cameras: [
		{ name: 'Lens', type: 'perspective', perspective: { yfov: 0.8, aspectRatio: 1.5, znear: 0.1, zfar: 100 } },
		{ name: 'Plan', type: 'orthographic', orthographic: { xmag: 2, ymag: 1.5, znear: 0.01, zfar: 50 } },
	],
	images: [ { name: 'Checker', uri: 'data:image/png;base64,' + image.toString( 'base64' ) } ],
	textures: [ { source: 0 }, { source: 0 }, { source: 0 } ],
	materials: [
		{
			name: 'Paint',
			pbrMetallicRoughness: {
				baseColorFactor: [ 0.8, 0.2, 0.1, 1 ], metallicFactor: 0.3, roughnessFactor: 0.6,
				baseColorTexture: { index: 0, ...transform( [ 0.1, 0.2 ], [ 2, 2 ] ) },
			},
			emissiveFactor: [ 0.1, 0.05, 0 ],
			emissiveTexture: { index: 1, ...transform( [ 0, 0 ], [ 1, 1 ] ) },
			occlusionTexture: { index: 2, strength: 0.7 },
			alphaMode: 'MASK',
			alphaCutoff: 0.4,
			extensions: { KHR_materials_emissive_strength: { emissiveStrength: 2 } },
		},
		{
			name: 'Glass',
			pbrMetallicRoughness: { baseColorFactor: [ 0.9, 0.95, 1, 1 ], metallicFactor: 0, roughnessFactor: 0.1 },
			extensions: {
				KHR_materials_transmission: { transmissionFactor: 0.5 },
				KHR_materials_ior: { ior: 1.4 },
				KHR_materials_volume: { thicknessFactor: 0.3, attenuationDistance: 2, attenuationColor: [ 0.9, 0.8, 0.7 ] },
				KHR_materials_clearcoat: { clearcoatFactor: 0.2, clearcoatRoughnessFactor: 0.3 },
				KHR_materials_iridescence: {
					iridescenceFactor: 0.4, iridescenceIor: 1.3,
					iridescenceThicknessMinimum: 100, iridescenceThicknessMaximum: 400,
				},
				KHR_materials_sheen: { sheenColorFactor: [ 0.2, 0.3, 0.4 ], sheenRoughnessFactor: 0.5 },
				KHR_materials_specular: { specularFactor: 0.8, specularColorFactor: [ 1, 0.9, 0.8 ] },
			},
		},
	],
	meshes: [
		{ name: 'Card', primitives: [ { attributes: { POSITION: quadPosition, NORMAL: quadNormal, TEXCOORD_0: quadUv }, material: 0 } ] },
		{ name: 'Pane', primitives: [ { attributes: { POSITION: quadPosition, NORMAL: quadNormal, TEXCOORD_0: quadUv }, material: 1 } ] },
		{
			name: 'Leaf',
			primitives: [ { attributes: { POSITION: position, NORMAL: normal }, targets: [ { POSITION: target0 }, { POSITION: target1 } ] } ],
			weights: [ 0, 0 ],
		},
	],
	nodes: [
		/* 0 */ { name: 'Body', mesh: 0, translation: [ - 1, 0, 0 ] },
		/* 1 */ { name: 'Twin', mesh: 0, translation: [ 1, 0, 0 ], extensions: { KHR_node_visibility: { visible: false } } },
		/* 2 */ { name: 'Window', mesh: 1, translation: [ 0, 1, 0 ] },
		/* 3 */ { name: 'Lamp', translation: [ 0, 2, 1 ], extensions: { KHR_lights_punctual: { light: 0 } } },
		/* 4 */ { name: 'Spot', translation: [ 2, 3, 2 ], rotation: axisAngle( 1, 0, 0, - 0.8 ),
			extensions: { KHR_lights_punctual: { light: 1 } } },
		/* 5 */ { name: 'Sun', rotation: axisAngle( 1, 0, 0.3, - 1.0 ), extensions: { KHR_lights_punctual: { light: 2 } } },
		/* 6 */ { name: 'Eye', camera: 0, translation: [ 0, 1, 5 ] },
		/* 7 */ { name: 'Top', camera: 1, translation: [ 0, 10, 0 ], rotation: axisAngle( 1, 0, 0, - Math.PI / 2 ) },
		/* 8 */ { name: 'Mover', translation: [ 0, 0, 0 ] },
		/* 9 */ { name: 'Morph', mesh: 2, translation: [ 0, - 1, 0 ] },
		/* 10 */ { name: 'Slider', translation: [ 3, 0, 0 ] },
	],
	scenes: [ { name: 'Stage', nodes: [ 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10 ] } ],
	scene: 0,
	animations: [
		{ name: 'Pointers', samplers, channels },
		{ name: 'Steps', samplers: stepSamplers, channels: stepChannels },
		{ name: 'Unmapped', samplers: unmappedSamplers, channels: unmappedChannels },
		{ name: 'Cubic', samplers: cubicSamplers, channels: cubicChannels },
		{ name: 'Visibility', samplers: visibilitySamplers, channels: visibilityChannels },
	],
	accessors,
	bufferViews,
	buffers: [
		{ byteLength: bytes.length, uri: 'data:application/octet-stream;base64,' + bytes.toString( 'base64' ) },
		{ byteLength: byteBuffer.length, uri: 'data:application/octet-stream;base64,' + byteBuffer.toString( 'base64' ) },
	],
};

fs.writeFileSync( output, JSON.stringify( document, null, '\t' ) + '\n' );
console.log( 'wrote', path.relative( process.cwd(), output ), bytes.length, 'buffer bytes' );

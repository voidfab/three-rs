// Writes `tests/gltf/extensions.gltf`, the glTF document `tests/gltf_extensions.rs`
// and `tools/gltf_extensions_reference.mjs` load: everything a DCC export puts
// in a scene besides meshes, in one small file of our own (MIT/Apache, like the
// rest of the crate; no third-party data).
//
//   node tools/gltf_extensions_fixture.mjs [output]
//
// What it holds, each case chosen for a rule of `GLTFLoader`'s:
//
// - Cameras: a named perspective camera with every field; an unnamed one with
//   no `aspectRatio` and no `zfar` (three's `|| 1` and `|| 2e6`), used by two
//   nodes (`_getNodeRef`'s clones); an orthographic one whose name collides
//   with its node's; one no node uses (`getDependencies( 'camera' )` still
//   loads it, after the scenes and the animations).
// - `KHR_lights_punctual`: a spot light with a range and both cone angles, a
//   spot light with no `spot` (three's defaults), a directional light, an
//   unnamed point light with a range (`light_<i>`), a point light three
//   nodes share, and a spot light two nodes share (a clone's `target` is a
//   copy outside the tree, beside a copied child).
// - A node with a mesh, a camera and a light (three makes it a `Group` of
//   the three), a light node with a child (the spot light's target comes
//   first), and a node name with a `.` (sanitized).
// - `EXT_mesh_gpu_instancing`: a node whose instances have TRANSLATION and
//   `_COLOR_0`, and one with ROTATION and SCALE but no TRANSLATION, both of a
//   mesh two nodes share (`_instance_<n>` names); each also carries a custom
//   instance attribute (`_ID`, `_FEATURE_WEIGHT`), which three puts on a copy
//   of the mesh's geometry.
// - `CUBICSPLINE` channels on translation, rotation, scale and morph weights
//   (the weights through the `Group`), with unequal key spacing, and a
//   one-key `CUBICSPLINE` channel.
//
// The buffer is embedded as a data URI, so the file stands alone.

import * as fs from 'fs';
import * as path from 'path';
import { fileURLToPath } from 'url';

const root = path.join( path.dirname( fileURLToPath( import.meta.url ) ), '..' );
const output = process.argv[ 2 ] || path.join( root, 'tests/gltf/extensions.gltf' );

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

// A triangle with two morph targets.
const triangle = [ 0, 0, 0, 1, 0, 0, 0, 1, 0 ];
const position = accessor( triangle, 'VEC3', bounds( triangle, 3 ) );
const lift = [ 0, 0, 0.5, 0, 0, 0.25, 0, 0, 0 ];
const target0 = accessor( lift, 'VEC3', bounds( lift, 3 ) );
const spread = [ - 0.25, 0, 0, 0.25, 0, 0, 0, 0.5, 0 ];
const target1 = accessor( spread, 'VEC3', bounds( spread, 3 ) );

// Keys at uneven spacing, so `td` differs per interval.
const times = [ 0, 0.5, 1.25, 2 ];
const input = accessor( times, 'SCALAR', { min: [ 0 ], max: [ 2 ] } );

// CUBICSPLINE output: per key, [ inTangent, vertex, outTangent ].
function cubic( keys ) {

	const out = [];
	for ( const [ a, v, b ] of keys ) out.push( ...a, ...v, ...b );
	return out;

}

function axisAngle( x, y, z, angle ) {

	const l = Math.hypot( x, y, z ), s = Math.sin( angle / 2 ) / l;
	return [ x * s, y * s, z * s, Math.cos( angle / 2 ) ];

}

const translation = accessor( cubic( [
	[ [ 0, 0, 0 ], [ 2, 3, 1 ], [ 1, 0, - 1 ] ],
	[ [ 0.5, 2, 0 ], [ 3, 4, 0.5 ], [ - 1, 1, 2 ] ],
	[ [ 2, - 1, 0.5 ], [ 1, 2.5, 2 ], [ 0, 0.5, - 2 ] ],
	[ [ - 1, 0, 1 ], [ 2, 3, 1 ], [ 0, 0, 0 ] ],
] ), 'VEC3' );

const rotation = accessor( cubic( [
	[ [ 0, 0, 0, 0 ], axisAngle( 0, 1, 0, 0.2 ), [ 0.1, 0.3, 0, - 0.05 ] ],
	[ [ 0.2, 0.1, - 0.1, 0 ], axisAngle( 1, 1, 0, 1.1 ), [ - 0.3, 0.2, 0.1, 0.05 ] ],
	[ [ 0, - 0.2, 0.3, 0.1 ], axisAngle( 0, 0, 1, - 0.7 ), [ 0.25, 0, - 0.2, 0 ] ],
	[ [ 0.1, 0.1, 0.1, - 0.1 ], axisAngle( 1, 0, 1, 2.4 ), [ 0, 0, 0, 0 ] ],
] ), 'VEC4' );

const scale = accessor( cubic( [
	[ [ 0, 0, 0 ], [ 1, 1, 1 ], [ 2, 0, 0 ] ],
	[ [ 0, 1, 0 ], [ 1.5, 0.5, 1 ], [ 0, - 1, 0.5 ] ],
	[ [ - 0.5, 0, 1 ], [ 0.75, 1.25, 2 ], [ 1, 1, - 1 ] ],
	[ [ 0, 0, - 2 ], [ 1, 1, 1 ], [ 0, 0, 0 ] ],
] ), 'VEC3' );

// Morph weights: two targets, so every key carries 3 × 2 values.
const weights = accessor( cubic( [
	[ [ 0, 0 ], [ 0, 1 ], [ 2, - 1 ] ],
	[ [ 1, 1 ], [ 0.75, 0.25 ], [ - 1, 0.5 ] ],
	[ [ 0, - 2 ], [ 0.2, 0.9 ], [ 1.5, 0 ] ],
	[ [ - 0.5, 0.5 ], [ 1, 0 ], [ 0, 0 ] ],
] ), 'SCALAR' );

const singleTime = accessor( [ 0.75 ], 'SCALAR', { min: [ 0.75 ], max: [ 0.75 ] } );
const single = accessor( cubic( [ [ [ 9, 9, 9 ], [ - 1, 2, - 3 ], [ 7, 7, 7 ] ] ] ), 'VEC3' );

// `EXT_mesh_gpu_instancing`: three tufts placed by TRANSLATION alone with a
// `_COLOR_0` each, and two stones turned and scaled with no TRANSLATION (each
// instance keeps the origin).
const tuftAt = accessor( [ - 1, 0, 2, 0, 0, 2.5, 1, 0, 2 ], 'VEC3' );
const tuftColor = accessor( [ 0.2, 0.6, 0.1, 0.3, 0.7, 0.2, 0.25, 0.5, 0.1 ], 'VEC3' );
const stoneTurn = accessor( [ ...axisAngle( 0, 1, 0, 0.7 ), ...axisAngle( 1, 0, 1, - 0.4 ) ], 'VEC4' );
const stoneSize = accessor( [ 1, 0.5, 1, 2, 1, 1.5 ], 'VEC3' );
// Custom instance attributes: a scalar per tuft, a pair per stone.
const tuftId = accessor( [ 7, 3, 11 ], 'SCALAR' );
const stoneWeight = accessor( [ 0.25, 0.75, 1, 0.5 ], 'VEC2' );

const bytes = Buffer.from( new Float32Array( floats ).buffer );

const document = {
	asset: { version: '2.0', generator: 'three-rs tools/gltf_extensions_fixture.mjs' },
	extensionsUsed: [ 'KHR_lights_punctual', 'EXT_mesh_gpu_instancing' ],
	extensions: {
		KHR_lights_punctual: {
			lights: [
				{ name: 'Key', type: 'spot', color: [ 1, 0.9, 0.8 ], intensity: 40, range: 12,
					spot: { innerConeAngle: 0.2, outerConeAngle: 0.5 } },
				{ name: 'Sun', type: 'directional', color: [ 1, 0.95, 0.9 ], intensity: 3 },
				{ type: 'point', intensity: 10, range: 5 },
				{ name: 'Rim', type: 'spot' },
				{ name: 'Shared', type: 'point', color: [ 0.2, 0.4, 1 ], intensity: 6 },
				{ name: 'Twin', type: 'spot', intensity: 5, spot: { outerConeAngle: 0.4 } },
			],
		},
	},
	cameras: [
		{ name: 'Shot', type: 'perspective', perspective: { yfov: 0.6, aspectRatio: 1.5, znear: 0.1, zfar: 50 } },
		{ type: 'perspective', perspective: { yfov: 0.8, znear: 0.05 } },
		{ name: 'Plan', type: 'orthographic', orthographic: { xmag: 2, ymag: 1.5, znear: 0.01, zfar: 20 } },
		{ name: 'Unused', type: 'perspective', perspective: { yfov: 1, znear: 0.5, zfar: 10 } },
	],
	meshes: [ {
		name: 'Leaf',
		primitives: [ { attributes: { POSITION: position }, targets: [ { POSITION: target0 }, { POSITION: target1 } ] } ],
		weights: [ 0.25, 0.5 ],
		extras: { targetNames: [ 'lift', 'spread' ] },
	}, {
		name: 'Blade',
		primitives: [ { attributes: { POSITION: position } } ],
	} ],
	nodes: [
		/* 0 */ { name: 'Camera.Rig', translation: [ 0, 1, 5 ], children: [ 1 ] },
		/* 1 */ { name: 'Lens', camera: 0, rotation: axisAngle( 1, 0, 0, - 0.3 ) },
		/* 2 */ { camera: 1, translation: [ - 2, 1.5, 4 ] },
		/* 3 */ { name: 'Plan', camera: 2, translation: [ 0, 10, 0 ], rotation: axisAngle( 1, 0, 0, - Math.PI / 2 ) },
		/* 4 */ { name: 'KeyLight', translation: [ 2, 4, 3 ], rotation: axisAngle( 1, 0.5, 0, - 0.9 ),
			extensions: { KHR_lights_punctual: { light: 0 } } },
		/* 5 */ { name: 'Sun', rotation: axisAngle( 1, 0, 0.3, - 1.0 ), extensions: { KHR_lights_punctual: { light: 1 } } },
		/* 6 */ { translation: [ - 1, 0.5, 0 ], extensions: { KHR_lights_punctual: { light: 2 } } },
		/* 7 */ { name: 'RimLight', translation: [ - 3, 2, - 2 ], children: [ 8 ],
			extensions: { KHR_lights_punctual: { light: 3 } } },
		/* 8 */ { name: 'RimChild', translation: [ 0, 0, - 1 ] },
		/* 9 */ { name: 'SharedA', translation: [ 1, 1, 1 ], extensions: { KHR_lights_punctual: { light: 4 } } },
		/* 10 */ { name: 'SharedB', translation: [ - 1, 1, 1 ], extensions: { KHR_lights_punctual: { light: 4 } } },
		/* 11 */ { translation: [ 0, 1, - 1 ], extensions: { KHR_lights_punctual: { light: 4 } } },
		/* 12 */ { name: 'Morph', mesh: 0, camera: 1, translation: [ 0, 0.5, 0 ], scale: [ 2, 2, 2 ],
			extensions: { KHR_lights_punctual: { light: 2 } } },
		/* 13 */ { name: 'TwinA', translation: [ 3, 3, 0 ], extensions: { KHR_lights_punctual: { light: 5 } } },
		/* 14 */ { translation: [ - 3, 3, 0 ], extensions: { KHR_lights_punctual: { light: 5 } } },
		/* 15 */ { name: 'Tufts', mesh: 1, translation: [ 0, - 1, 0 ],
			extensions: { EXT_mesh_gpu_instancing: { attributes: { TRANSLATION: tuftAt, _COLOR_0: tuftColor, _ID: tuftId } } } },
		/* 16 */ { mesh: 1, translation: [ 2, 0, - 2 ],
			extensions: { EXT_mesh_gpu_instancing: { attributes: { ROTATION: stoneTurn, SCALE: stoneSize, _FEATURE_WEIGHT: stoneWeight } } } },
	],
	scenes: [ { name: 'Stage', nodes: [ 0, 2, 3, 4, 5, 6, 7, 9, 10, 11, 12, 13, 14, 15, 16 ] } ],
	scene: 0,
	animations: [
		{
			name: 'Move',
			samplers: [
				{ input, output: translation, interpolation: 'CUBICSPLINE' },
				{ input, output: rotation, interpolation: 'CUBICSPLINE' },
				{ input, output: scale, interpolation: 'CUBICSPLINE' },
				{ input, output: weights, interpolation: 'CUBICSPLINE' },
			],
			channels: [
				{ sampler: 0, target: { node: 4, path: 'translation' } },
				{ sampler: 1, target: { node: 1, path: 'rotation' } },
				{ sampler: 2, target: { node: 3, path: 'scale' } },
				{ sampler: 3, target: { node: 12, path: 'weights' } },
			],
		},
		{
			name: 'Single',
			samplers: [ { input: singleTime, output: single, interpolation: 'CUBICSPLINE' } ],
			channels: [ { sampler: 0, target: { node: 5, path: 'translation' } } ],
		},
	],
	accessors,
	bufferViews,
	buffers: [ { byteLength: bytes.length, uri: 'data:application/octet-stream;base64,' + bytes.toString( 'base64' ) } ],
};

fs.writeFileSync( output, JSON.stringify( document, null, '\t' ) + '\n' );
console.log( 'wrote', path.relative( process.cwd(), output ), bytes.length, 'buffer bytes' );

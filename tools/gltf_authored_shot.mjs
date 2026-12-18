// Writes `examples/gltf_authored_shot.gltf`, the scene `examples/gltf_authored_shot.rs`
// draws: a small stage authored the way a DCC exports one, so that everything
// but the meshes comes from the file. Ours (MIT/Apache, like the rest of the
// crate; no third-party data).
//
//   node tools/gltf_authored_shot.mjs [output]
//
// - The shot is a glTF camera (`Shot`), dollied across the stage by eased
//   `CUBICSPLINE` translation and rotation keys, the camera always on the
//   stage's centre.
// - The light is `KHR_lights_punctual`: a warm spot light (`Key`) with both
//   cone angles and a range, an orange point light inside the lantern
//   (`Lantern`) with a range, and a cold directional light (`Moon`).
// - The grass is `EXT_mesh_gpu_instancing`: one tuft mesh drawn 90 times,
//   each instance placed, turned, sized and tinted (`_COLOR_0`) by the file.
// - A cube hops across the front of the stage on `CUBICSPLINE` keys whose
//   tangents make the arcs (two keys a hop; the tangents, not the keys, lift
//   it), turning as it goes.
//
// The clip is 8 s long, the gallery's play span. The buffer is embedded as a
// data URI, so the file stands alone.

import * as fs from 'fs';
import * as path from 'path';
import { fileURLToPath } from 'url';

const root = path.join( path.dirname( fileURLToPath( import.meta.url ) ), '..' );
const output = process.argv[ 2 ] || path.join( root, 'examples/gltf_authored_shot.gltf' );

const bytes = [];
const bufferViews = [];
const accessors = [];

function align4() {

	while ( bytes.length % 4 ) bytes.push( 0 );

}

function view( buffer, target ) {

	align4();
	const byteOffset = bytes.length;
	bytes.push( ...new Uint8Array( buffer ) );
	const v = { buffer: 0, byteOffset, byteLength: buffer.byteLength };
	if ( target ) v.target = target;
	bufferViews.push( v );
	return bufferViews.length - 1;

}

function floatAccessor( values, type, target, withBounds = false ) {

	const size = { SCALAR: 1, VEC3: 3, VEC4: 4 }[ type ];
	const a = {
		bufferView: view( new Float32Array( values ).buffer, target ),
		componentType: 5126,
		count: values.length / size,
		type,
	};
	if ( withBounds ) {

		a.min = [];
		a.max = [];
		for ( let c = 0; c < size; c ++ ) {

			let lo = Infinity, hi = - Infinity;
			for ( let i = c; i < values.length; i += size ) {

				lo = Math.min( lo, Math.fround( values[ i ] ) );
				hi = Math.max( hi, Math.fround( values[ i ] ) );

			}

			a.min.push( lo );
			a.max.push( hi );

		}

	}

	accessors.push( a );
	return accessors.length - 1;

}

function indexAccessor( values ) {

	accessors.push( {
		bufferView: view( new Uint16Array( values ).buffer, 34963 ),
		componentType: 5123,
		count: values.length,
		type: 'SCALAR',
	} );
	return accessors.length - 1;

}

// --- geometry -----------------------------------------------------------

// A box centred on the origin: four vertices a face, so each face keeps its
// own normal.
function box( sx, sy, sz ) {

	const positions = [], normals = [], indices = [];
	const faces = [
		[ [ 1, 0, 0 ], [ 0, 0, - 1 ], [ 0, 1, 0 ] ],
		[ [ - 1, 0, 0 ], [ 0, 0, 1 ], [ 0, 1, 0 ] ],
		[ [ 0, 1, 0 ], [ 1, 0, 0 ], [ 0, 0, - 1 ] ],
		[ [ 0, - 1, 0 ], [ 1, 0, 0 ], [ 0, 0, 1 ] ],
		[ [ 0, 0, 1 ], [ 1, 0, 0 ], [ 0, 1, 0 ] ],
		[ [ 0, 0, - 1 ], [ - 1, 0, 0 ], [ 0, 1, 0 ] ],
	];
	const half = [ sx / 2, sy / 2, sz / 2 ];
	for ( const [ n, u, v ] of faces ) {

		const base = positions.length / 3;
		for ( const [ a, b ] of [ [ - 1, - 1 ], [ 1, - 1 ], [ 1, 1 ], [ - 1, 1 ] ] ) {

			for ( let c = 0; c < 3; c ++ ) positions.push( ( n[ c ] + a * u[ c ] + b * v[ c ] ) * half[ c ] );
			normals.push( ...n );

		}

		indices.push( base, base + 1, base + 2, base, base + 2, base + 3 );

	}

	return { positions, normals, indices };

}

const materials = [];
function material( name, color, roughness, emissive ) {

	const m = {
		name,
		pbrMetallicRoughness: { baseColorFactor: [ ...color, 1 ], metallicFactor: 0, roughnessFactor: roughness },
	};
	if ( emissive ) m.emissiveFactor = emissive;
	materials.push( m );
	return materials.length - 1;

}

const meshes = [];
function mesh( name, geometry, materialIndex ) {

	meshes.push( {
		name,
		primitives: [ {
			attributes: {
				POSITION: floatAccessor( geometry.positions, 'VEC3', 34962, true ),
				NORMAL: floatAccessor( geometry.normals, 'VEC3', 34962 ),
			},
			indices: indexAccessor( geometry.indices ),
			material: materialIndex,
		} ],
	} );
	return meshes.length - 1;

}

// --- orientation --------------------------------------------------------

function normalize( v ) {

	const l = Math.hypot( ...v );
	return v.map( ( x ) => x / l );

}

function cross( a, b ) {

	return [ a[ 1 ] * b[ 2 ] - a[ 2 ] * b[ 1 ], a[ 2 ] * b[ 0 ] - a[ 0 ] * b[ 2 ], a[ 0 ] * b[ 1 ] - a[ 1 ] * b[ 0 ] ];

}

// The rotation that points a node's -Z (where glTF cameras, spot lights and
// directional lights look) from `eye` at `target`, y up.
function lookAt( eye, target ) {

	const z = normalize( eye.map( ( e, i ) => e - target[ i ] ) );
	const x = normalize( cross( [ 0, 1, 0 ], z ) );
	const y = cross( z, x );
	const [ m00, m01, m02 ] = [ x[ 0 ], y[ 0 ], z[ 0 ] ];
	const [ m10, m11, m12 ] = [ x[ 1 ], y[ 1 ], z[ 1 ] ];
	const [ m20, m21, m22 ] = [ x[ 2 ], y[ 2 ], z[ 2 ] ];
	const trace = m00 + m11 + m22;
	let q;
	if ( trace > 0 ) {

		const s = 0.5 / Math.sqrt( trace + 1 );
		q = [ ( m21 - m12 ) * s, ( m02 - m20 ) * s, ( m10 - m01 ) * s, 0.25 / s ];

	} else if ( m00 > m11 && m00 > m22 ) {

		const s = 2 * Math.sqrt( 1 + m00 - m11 - m22 );
		q = [ 0.25 * s, ( m01 + m10 ) / s, ( m02 + m20 ) / s, ( m21 - m12 ) / s ];

	} else if ( m11 > m22 ) {

		const s = 2 * Math.sqrt( 1 + m11 - m00 - m22 );
		q = [ ( m01 + m10 ) / s, 0.25 * s, ( m12 + m21 ) / s, ( m02 - m20 ) / s ];

	} else {

		const s = 2 * Math.sqrt( 1 + m22 - m00 - m11 );
		q = [ ( m02 + m20 ) / s, ( m12 + m21 ) / s, 0.25 * s, ( m10 - m01 ) / s ];

	}

	return q;

}

// --- the stage ----------------------------------------------------------

const ground = mesh( 'Ground', box( 14, 0.2, 10 ), material( 'Moss', [ 0.16, 0.22, 0.14 ], 0.95 ) );
const stone = material( 'Stone', [ 0.55, 0.52, 0.48 ], 0.8 );
const pillar = mesh( 'Pillar', box( 0.7, 2.6, 0.7 ), stone );
const plinth = mesh( 'Plinth', box( 1.6, 0.5, 1.6 ), stone );
const hopper = mesh( 'Hopper', box( 0.6, 0.6, 0.6 ), material( 'Fox', [ 0.85, 0.36, 0.08 ], 0.45 ) );
const tuft = mesh( 'Tuft', box( 0.07, 0.4, 0.07 ), material( 'Blade', [ 1, 1, 1 ], 0.9 ) );
const lantern = mesh( 'Lantern', box( 0.25, 0.4, 0.25 ), material( 'Glow', [ 1, 0.8, 0.5 ], 0.3, [ 1, 0.55, 0.18 ] ) );

const nodes = [];
function node( def ) {

	nodes.push( def );
	return nodes.length - 1;

}

const target = [ 0, 0.9, 0 ];
const keyEye = [ 3.5, 5, 3 ];
const moonEye = [ - 4, 6, - 5 ];

const stage = [
	node( { name: 'Ground', mesh: ground, translation: [ 0, - 0.1, 0 ] } ),
	node( { name: 'Pillar.L', mesh: pillar, translation: [ - 2.6, 1.3, - 1.6 ] } ),
	node( { name: 'Pillar.R', mesh: pillar, translation: [ 2.6, 1.3, - 1.6 ] } ),
	node( { name: 'Plinth', mesh: plinth, translation: [ 0, 0.25, - 0.8 ] } ),
	node( {
		name: 'Lantern',
		mesh: lantern,
		translation: [ 0, 0.7, - 0.8 ],
		children: [ node( { name: 'Lantern.Light', extensions: { KHR_lights_punctual: { light: 1 } } } ) ],
	} ),
	node( { name: 'Key', translation: keyEye, rotation: lookAt( keyEye, target ), extensions: { KHR_lights_punctual: { light: 0 } } } ),
	node( { name: 'Moon', translation: moonEye, rotation: lookAt( moonEye, target ), extensions: { KHR_lights_punctual: { light: 2 } } } ),
];
// The tufts: a fixed scatter (a small LCG, so the file is the same every
// run) over the stage, clear of the plinth and the hopper's path.
let seed = 7;
const random = () => ( seed = ( seed * 16807 ) % 2147483647 ) / 2147483647;
const tuftAt = [], tuftTurn = [], tuftSize = [], tuftTint = [];
while ( tuftAt.length < 90 * 3 ) {

	const x = ( random() - 0.5 ) * 12, z = ( random() - 0.5 ) * 8;
	if ( Math.abs( x ) < 1.2 && Math.abs( z + 0.8 ) < 1.2 ) continue;
	if ( Math.abs( z - 1.6 ) < 0.6 && x > - 3.6 && x < 3.6 ) continue;
	const tall = 0.6 + random() * 0.9;
	tuftAt.push( x, 0.2 * tall, z );
	const a = random() * Math.PI, lean = ( random() - 0.5 ) * 0.5;
	const q = [ Math.sin( lean / 2 ) * Math.cos( a ), Math.sin( a / 2 ) * Math.cos( lean / 2 ), Math.sin( lean / 2 ) * Math.sin( a ), Math.cos( a / 2 ) * Math.cos( lean / 2 ) ];
	const l = Math.hypot( ...q );
	tuftTurn.push( ...q.map( ( c ) => c / l ) );
	tuftSize.push( 1, tall, 1 );
	const g = 0.35 + random() * 0.35;
	tuftTint.push( 0.18 + random() * 0.15, g, 0.08 + random() * 0.08 );

}

const grass = node( {
	name: 'Grass',
	mesh: tuft,
	extensions: { EXT_mesh_gpu_instancing: { attributes: {
		TRANSLATION: floatAccessor( tuftAt, 'VEC3' ),
		ROTATION: floatAccessor( tuftTurn, 'VEC4' ),
		SCALE: floatAccessor( tuftSize, 'VEC3' ),
		_COLOR_0: floatAccessor( tuftTint, 'VEC3' ),
	} } },
} );
stage.push( grass );

const hop = node( { name: 'Hopper', mesh: hopper, translation: [ - 3, 0.3, 1.4 ] } );
const shot = node( { name: 'Shot', camera: 0 } );
stage.push( hop, shot );

// --- the clip -----------------------------------------------------------

const samplers = [];
const channels = [];
// One CUBICSPLINE sampler: `keys` are [ time, inTangent, value, outTangent ].
function cubic( nodeIndex, pathName, keys ) {

	const input = floatAccessor( keys.map( ( k ) => k[ 0 ] ), 'SCALAR', undefined, true );
	const values = keys.flatMap( ( [ , a, v, b ] ) => [ ...a, ...v, ...b ] );
	const output = floatAccessor( values, keys[ 0 ][ 2 ].length === 4 ? 'VEC4' : 'VEC3' );
	samplers.push( { input, output, interpolation: 'CUBICSPLINE' } );
	channels.push( { sampler: samplers.length - 1, target: { node: nodeIndex, path: pathName } } );

}

const still = ( n ) => new Array( n ).fill( 0 );

// The dolly: three stops, eased in and out (zero tangents at the ends, a
// glide through the middle), the camera turned to the stage at each.
const eyes = [ [ - 5.5, 1.5, 5.5 ], [ 0, 2.6, 6.2 ], [ 5.5, 1.4, 5 ] ];
const glide = [ 1.1, 0, - 0.05 ];
cubic( shot, 'translation', [
	[ 0, still( 3 ), eyes[ 0 ], still( 3 ) ],
	[ 4, glide, eyes[ 1 ], glide ],
	[ 8, still( 3 ), eyes[ 2 ], still( 3 ) ],
] );
cubic( shot, 'rotation', eyes.map( ( eye, i ) => [ i * 4, still( 4 ), lookAt( eye, target ), still( 4 ) ] ) );

// The hops: six, each a key on the ground and the next, the outgoing tangent
// lifting it (y +5 m/s) and the incoming one bringing it down (y -5 m/s), so
// the arc is the tangents' alone.
const hopKeys = [];
for ( let i = 0; i <= 6; i ++ ) {

	const t = i * 8 / 6;
	const p = [ - 3 + i, 0.3, 1.4 + ( i % 2 ) * 0.4 ];
	hopKeys.push( [ t, i === 0 ? still( 3 ) : [ 0.75, - 5, 0 ], p, i === 6 ? still( 3 ) : [ 0.75, 5, 0 ] ] );

}

cubic( hop, 'translation', hopKeys );
cubic( hop, 'rotation', [ 0, 1, 2, 3, 4, 5, 6 ].map( ( i ) => {

	const a = i * Math.PI / 4;
	return [ i * 8 / 6, still( 4 ), [ 0, Math.sin( a ), 0, Math.cos( a ) ], still( 4 ) ];

} ) );

// --- the document -------------------------------------------------------

align4();
const gltf = {
	asset: { version: '2.0', generator: 'three-rs tools/gltf_authored_shot.mjs' },
	extensionsUsed: [ 'KHR_lights_punctual', 'EXT_mesh_gpu_instancing' ],
	extensions: {
		KHR_lights_punctual: {
			lights: [
				{ name: 'Key', type: 'spot', color: [ 1, 0.88, 0.72 ], intensity: 160, range: 20, spot: { innerConeAngle: 0.25, outerConeAngle: 0.55 } },
				{ name: 'Lantern', type: 'point', color: [ 1, 0.55, 0.2 ], intensity: 6, range: 8 },
				{ name: 'Moon', type: 'directional', color: [ 0.55, 0.65, 1 ], intensity: 0.6 },
			],
		},
	},
	scene: 0,
	scenes: [ { name: 'Stage', nodes: stage } ],
	nodes,
	cameras: [ { name: 'Shot', type: 'perspective', perspective: { yfov: 0.75, aspectRatio: 1.6, znear: 0.1, zfar: 100 } } ],
	meshes,
	materials,
	animations: [ { name: 'Take', channels, samplers } ],
	accessors,
	bufferViews,
	buffers: [ {
		byteLength: bytes.length,
		uri: 'data:application/octet-stream;base64,' + Buffer.from( bytes ).toString( 'base64' ),
	} ],
};

fs.writeFileSync( output, JSON.stringify( gltf, null, '\t' ) + '\n' );
console.log( `wrote ${ path.relative( root, output ) } (${ bytes.length } buffer bytes)` );

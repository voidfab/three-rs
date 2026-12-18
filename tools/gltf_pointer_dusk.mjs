// Writes `examples/gltf_pointer_dusk.gltf`, the scene `examples/gltf_pointer_dusk.rs`
// draws: a small stage that goes from day to night and back in eight seconds,
// every change of light and colour authored in the file as
// `KHR_animation_pointer` channels. Ours (MIT/Apache, like the rest of the
// crate; no third-party data).
//
//   node tools/gltf_pointer_dusk.mjs [output]
//
// - The sky is an unlit, double-sided box round the stage whose
//   `baseColorFactor` runs day blue, dusk orange, night, dawn rose, day.
// - The sun is a `KHR_lights_punctual` directional light whose colour and
//   intensity fall and rise, its node turned down to the horizon and back up
//   (`/nodes/<i>/rotation`).
// - Two lamps come on at dusk and go off at dawn, one a little after the
//   other: point lights whose `intensity` the file keys, and their glass,
//   whose `KHR_materials_emissive_strength` follows.
// - A striped banner scrolls: its base colour texture's
//   `KHR_texture_transform` offset is keyed.
// - A mist rises at night: a blended plane's `baseColorFactor` alpha, which
//   the plugin also writes to `opacity`.
// - The beacon on the plinth glows (`emissiveFactor`) and turns glossier
//   (`roughnessFactor`) at night.
// - The shot pushes in at night: the camera's `yfov`.
// - Stars come out at night, in two groups, the second twinkling once:
//   `KHR_node_visibility` through `/nodes/<i>/extensions/KHR_node_visibility/visible`,
//   UNSIGNED_BYTE keys on STEP samplers (TRS46).
//
// The clip is 8 s long, the gallery's play span, and its last keys are its
// first, so it loops without a seam. The buffer and the banner's image are
// embedded as data URIs, so the file stands alone.

import * as fs from 'fs';
import * as path from 'path';
import * as zlib from 'zlib';
import { fileURLToPath } from 'url';

const root = path.join( path.dirname( fileURLToPath( import.meta.url ) ), '..' );
const output = process.argv[ 2 ] || path.join( root, 'examples/gltf_pointer_dusk.gltf' );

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

	const size = { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4 }[ type ];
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

function byteAccessor( values ) {

	accessors.push( {
		bufferView: view( new Uint8Array( values ).buffer ),
		componentType: 5121,
		count: values.length,
		type: 'SCALAR',
	} );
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

// --- the banner's image: 8 x 8 diagonal stripes, two colours ---------------

function png( width, height, rgb ) {

	const chunk = ( type, data ) => {

		const out = Buffer.alloc( 12 + data.length );
		out.writeUInt32BE( data.length, 0 );
		out.write( type, 4, 'latin1' );
		data.copy( out, 8 );
		out.writeUInt32BE( zlib.crc32( out.subarray( 4, 8 + data.length ) ), 8 + data.length );
		return out;

	};

	const header = Buffer.alloc( 13 );
	header.writeUInt32BE( width, 0 );
	header.writeUInt32BE( height, 4 );
	header[ 8 ] = 8; // bit depth
	header[ 9 ] = 2; // RGB
	const rows = [];
	for ( let y = 0; y < height; y ++ ) {

		rows.push( 0 );
		for ( let x = 0; x < width; x ++ ) rows.push( ...rgb( x, y ) );

	}

	return Buffer.concat( [
		Buffer.from( [ 0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a ] ),
		chunk( 'IHDR', header ),
		chunk( 'IDAT', zlib.deflateSync( Buffer.from( rows ) ) ),
		chunk( 'IEND', Buffer.alloc( 0 ) ),
	] );

}

const stripes = png( 8, 8, ( x, y ) => ( ( x + y ) % 8 < 4 ? [ 230, 120, 40 ] : [ 245, 235, 215 ] ) );

// --- geometry -----------------------------------------------------------

// A box centred on the origin: four vertices a face, so each face keeps its
// own normal; with uvs, each face 0..1.
function box( sx, sy, sz ) {

	const positions = [], normals = [], uvs = [], indices = [];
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
			uvs.push( ( a + 1 ) / 2, ( 1 - b ) / 2 );

		}

		indices.push( base, base + 1, base + 2, base, base + 2, base + 3 );

	}

	return { positions, normals, uvs, indices };

}

// A quad in the xy plane facing +z, or (`flat`) in the xz plane facing +y.
function quad( w, h, flat = false ) {

	const positions = [], normals = [], uvs = [];
	for ( const [ a, b ] of [ [ - 1, - 1 ], [ 1, - 1 ], [ 1, 1 ], [ - 1, 1 ] ] ) {

		if ( flat ) positions.push( a * w / 2, 0, - b * h / 2 );
		else positions.push( a * w / 2, b * h / 2, 0 );
		normals.push( ...( flat ? [ 0, 1, 0 ] : [ 0, 0, 1 ] ) );
		uvs.push( ( a + 1 ) / 2, ( 1 - b ) / 2 );

	}

	return { positions, normals, uvs, indices: [ 0, 1, 2, 0, 2, 3 ] };

}

const materials = [];
function material( def ) {

	materials.push( def );
	return materials.length - 1;

}

function lit( name, color, roughness, extra = {} ) {

	return material( {
		name,
		pbrMetallicRoughness: { baseColorFactor: [ ...color, 1 ], metallicFactor: 0, roughnessFactor: roughness },
		...extra,
	} );

}

const meshes = [];
function mesh( name, geometry, materialIndex ) {

	meshes.push( {
		name,
		primitives: [ {
			attributes: {
				POSITION: floatAccessor( geometry.positions, 'VEC3', 34962, true ),
				NORMAL: floatAccessor( geometry.normals, 'VEC3', 34962 ),
				TEXCOORD_0: floatAccessor( geometry.uvs, 'VEC2', 34962 ),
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

// The rotation that points a node's -Z (where glTF cameras and directional
// lights look) from `eye` at `target`, y up.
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

const sky = material( {
	name: 'Sky',
	pbrMetallicRoughness: { baseColorFactor: [ 0.45, 0.65, 0.95, 1 ], metallicFactor: 0, roughnessFactor: 1 },
	doubleSided: true,
	extensions: { KHR_materials_unlit: {} },
} );
const moss = lit( 'Moss', [ 0.2, 0.3, 0.16 ], 0.95 );
const stone = lit( 'Stone', [ 0.55, 0.52, 0.48 ], 0.8 );
const iron = lit( 'Iron', [ 0.12, 0.12, 0.13 ], 0.5 );
const glass = lit( 'LampGlass', [ 1, 0.9, 0.7 ], 0.3, {
	emissiveFactor: [ 1, 0.62, 0.25 ],
	extensions: { KHR_materials_emissive_strength: { emissiveStrength: 0 } },
} );
const banner = lit( 'Banner', [ 1, 1, 1 ], 0.85, {
	doubleSided: true,
} );
materials[ banner ].pbrMetallicRoughness.baseColorTexture = {
	index: 0,
	extensions: { KHR_texture_transform: { offset: [ 0, 0 ], scale: [ 2, 1 ] } },
};
const mist = material( {
	name: 'Mist',
	pbrMetallicRoughness: { baseColorFactor: [ 0.7, 0.78, 0.95, 0 ], metallicFactor: 0, roughnessFactor: 1 },
	alphaMode: 'BLEND',
	doubleSided: true,
} );
const beacon = lit( 'Beacon', [ 0.85, 0.36, 0.08 ], 0.7, { emissiveFactor: [ 0, 0, 0 ] } );
const starlight = material( {
	name: 'Star',
	pbrMetallicRoughness: { baseColorFactor: [ 1, 0.95, 0.8, 1 ], metallicFactor: 0, roughnessFactor: 1 },
	extensions: { KHR_materials_unlit: {} },
} );

const nodes = [];
function node( def ) {

	nodes.push( def );
	return nodes.length - 1;

}

const target = [ 0, 1, 0 ];
const sunHigh = lookAt( [ 3, 9, 4 ], [ 0, 0, 0 ] );
const sunLow = lookAt( [ 9, 1.2, 2 ], [ 0, 0, 0 ] );

const lampL = node( { name: 'Lamp.L', translation: [ 0, 0.05, 0 ], extensions: { KHR_lights_punctual: { light: 1 } } } );
const lampR = node( { name: 'Lamp.R', translation: [ 0, 0.05, 0 ], extensions: { KHR_lights_punctual: { light: 2 } } } );
const sun = node( { name: 'Sun', rotation: sunHigh, extensions: { KHR_lights_punctual: { light: 0 } } } );
const shotEye = [ 0.6, 2.2, 7.2 ];
const shot = node( { name: 'Shot', camera: 0, translation: shotEye, rotation: lookAt( shotEye, target ) } );

// The stars: small unlit boxes just inside the sky's far wall, scattered by
// a fixed sequence (no Math.random), in two groups the clip shows and hides.
const starMesh = mesh( 'Star', box( 0.16, 0.16, 0.16 ), starlight );
function stars( name, count, seed ) {

	const children = [];
	let x = seed;
	const next = () => ( x = ( x * 16807 ) % 2147483647 ) / 2147483647;
	for ( let i = 0; i < count; i ++ ) {

		children.push( node( { name: `${ name }.${ i }`, mesh: starMesh, translation: [ - 9 + 18 * next(), 1.2 + 3.2 * next(), - 19.4 ] } ) );

	}

	return node( { name, children } );

}

const starsA = stars( 'Stars.A', 12, 7 );
const starsB = stars( 'Stars.B', 9, 1931 );

const stage = [
	node( { name: 'Sky', mesh: mesh( 'Sky', box( 40, 24, 40 ), sky ), translation: [ 0, 8, 0 ] } ),
	node( { name: 'Ground', mesh: mesh( 'Ground', box( 14, 0.2, 10 ), moss ), translation: [ 0, - 0.1, 0 ] } ),
	node( { name: 'Plinth', mesh: mesh( 'Plinth', box( 1.6, 0.6, 1.6 ), stone ), translation: [ 0, 0.3, - 0.6 ] } ),
	node( { name: 'Beacon', mesh: mesh( 'Beacon', box( 0.7, 0.7, 0.7 ), beacon ), translation: [ 0, 0.95, - 0.6 ], rotation: [ 0, Math.sin( Math.PI / 8 ), 0, Math.cos( Math.PI / 8 ) ] } ),
	node( { name: 'Post.L', mesh: mesh( 'Post', box( 0.14, 2.4, 0.14 ), iron ), translation: [ - 2.4, 1.2, 0.4 ],
		children: [ node( { name: 'Head.L', mesh: mesh( 'Head', box( 0.34, 0.42, 0.34 ), glass ), translation: [ 0, 1.35, 0 ], children: [ lampL ] } ) ] } ),
	node( { name: 'Post.R', mesh: mesh( 'Post', box( 0.14, 2.4, 0.14 ), iron ), translation: [ 2.4, 1.2, 0.4 ],
		children: [ node( { name: 'Head.R', mesh: mesh( 'Head', box( 0.34, 0.42, 0.34 ), glass ), translation: [ 0, 1.35, 0 ], children: [ lampR ] } ) ] } ),
	node( { name: 'Banner', mesh: mesh( 'Banner', quad( 3.2, 1.1 ), banner ), translation: [ 0, 2.35, - 2.2 ] } ),
	node( { name: 'Mist', mesh: mesh( 'Mist', quad( 13, 9, true ), mist ), translation: [ 0, 0.25, 0 ] } ),
	starsA,
	starsB,
	sun,
	shot,
];

// --- the clip -----------------------------------------------------------

const samplers = [];
const channels = [];
// One pointer channel: `keys` are [ time, value ], LINEAR.
function pointer( to, keys, type ) {

	const input = floatAccessor( keys.map( ( k ) => k[ 0 ] ), 'SCALAR', undefined, true );
	const output = floatAccessor( keys.flatMap( ( k ) => [].concat( k[ 1 ] ) ), type );
	samplers.push( { input, output, interpolation: 'LINEAR' } );
	channels.push( { sampler: samplers.length - 1, target: { path: 'pointer', extensions: { KHR_animation_pointer: { pointer: to } } } } );

}

// Day 0 s, dusk 2 s, night 3.2-4.8 s, dawn 6 s, day 8 s.
const day = [ 0.45, 0.65, 0.95, 1 ], dusk = [ 0.95, 0.48, 0.24, 1 ], night = [ 0.03, 0.04, 0.12, 1 ], dawn = [ 0.85, 0.55, 0.6, 1 ];
pointer( `/materials/${ sky }/pbrMetallicRoughness/baseColorFactor`,
	[ [ 0, day ], [ 2, dusk ], [ 3.2, night ], [ 4.8, night ], [ 6, dawn ], [ 8, day ] ], 'VEC4' );

pointer( '/extensions/KHR_lights_punctual/lights/0/color',
	[ [ 0, [ 1, 0.96, 0.9 ] ], [ 2, [ 1, 0.55, 0.3 ] ], [ 3.2, [ 0.3, 0.35, 0.6 ] ], [ 4.8, [ 0.3, 0.35, 0.6 ] ], [ 6, [ 1, 0.7, 0.65 ] ], [ 8, [ 1, 0.96, 0.9 ] ] ], 'VEC3' );
pointer( '/extensions/KHR_lights_punctual/lights/0/intensity',
	[ [ 0, 2.6 ], [ 2, 1.1 ], [ 3.2, 0.06 ], [ 4.8, 0.06 ], [ 6, 1.1 ], [ 8, 2.6 ] ], 'SCALAR' );
pointer( `/nodes/${ sun }/rotation`,
	[ [ 0, sunHigh ], [ 3.2, sunLow ], [ 4.8, sunLow ], [ 8, sunHigh ] ], 'VEC4' );

// The lamps: off by day, on from dusk to dawn, the right one a beat behind.
pointer( '/extensions/KHR_lights_punctual/lights/1/intensity',
	[ [ 0, 0 ], [ 1.9, 0 ], [ 2.3, 9 ], [ 5.8, 9 ], [ 6.2, 0 ], [ 8, 0 ] ], 'SCALAR' );
pointer( '/extensions/KHR_lights_punctual/lights/2/intensity',
	[ [ 0, 0 ], [ 2.3, 0 ], [ 2.7, 9 ], [ 5.4, 9 ], [ 5.8, 0 ], [ 8, 0 ] ], 'SCALAR' );
pointer( `/materials/${ glass }/extensions/KHR_materials_emissive_strength/emissiveStrength`,
	[ [ 0, 0 ], [ 1.9, 0 ], [ 2.5, 4 ], [ 5.6, 4 ], [ 6.2, 0 ], [ 8, 0 ] ], 'SCALAR' );

// The banner scrolls two stripe periods over the clip: the offset's start and
// end show the same picture.
pointer( `/materials/${ banner }/pbrMetallicRoughness/baseColorTexture/extensions/KHR_texture_transform/offset`,
	[ [ 0, [ 0, 0 ] ], [ 8, [ 1, 0 ] ] ], 'VEC2' );

pointer( `/materials/${ mist }/pbrMetallicRoughness/baseColorFactor`,
	[ [ 0, [ 0.7, 0.78, 0.95, 0 ] ], [ 2.4, [ 0.7, 0.78, 0.95, 0 ] ], [ 3.6, [ 0.5, 0.58, 0.85, 0.45 ] ], [ 4.4, [ 0.5, 0.58, 0.85, 0.45 ] ], [ 5.6, [ 0.7, 0.78, 0.95, 0 ] ], [ 8, [ 0.7, 0.78, 0.95, 0 ] ] ], 'VEC4' );

pointer( `/materials/${ beacon }/emissiveFactor`,
	[ [ 0, [ 0, 0, 0 ] ], [ 2.2, [ 0, 0, 0 ] ], [ 3.4, [ 1, 0.45, 0.12 ] ], [ 4.6, [ 1, 0.45, 0.12 ] ], [ 5.8, [ 0, 0, 0 ] ], [ 8, [ 0, 0, 0 ] ] ], 'VEC3' );
pointer( `/materials/${ beacon }/pbrMetallicRoughness/roughnessFactor`,
	[ [ 0, 0.7 ], [ 3.2, 0.25 ], [ 4.8, 0.25 ], [ 8, 0.7 ] ], 'SCALAR' );

// The push-in: 0.8 rad by day, 0.5 at night.
pointer( '/cameras/0/perspective/yfov',
	[ [ 0, 0.8 ], [ 2.4, 0.8 ], [ 3.6, 0.5 ], [ 4.4, 0.5 ], [ 5.6, 0.8 ], [ 8, 0.8 ] ], 'SCALAR' );

// The stars: `KHR_node_visibility` keys, 1 shown and 0 hidden, held (STEP).
// The first group comes out at 3 s and goes at 5 s; the second a little
// later, and it blinks once.
function visibility( nodeIndex, keys ) {

	const input = floatAccessor( keys.map( ( k ) => k[ 0 ] ), 'SCALAR', undefined, true );
	const output = byteAccessor( keys.map( ( k ) => k[ 1 ] ) );
	samplers.push( { input, output, interpolation: 'STEP' } );
	channels.push( { sampler: samplers.length - 1, target: { path: 'pointer', extensions: { KHR_animation_pointer: { pointer: `/nodes/${ nodeIndex }/extensions/KHR_node_visibility/visible` } } } } );

}

visibility( starsA, [ [ 0, 0 ], [ 3, 1 ], [ 5, 0 ], [ 8, 0 ] ] );
visibility( starsB, [ [ 0, 0 ], [ 3.4, 1 ], [ 4, 0 ], [ 4.2, 1 ], [ 4.8, 0 ], [ 8, 0 ] ] );

// --- the document -------------------------------------------------------

align4();
const gltf = {
	asset: { version: '2.0', generator: 'three-rs tools/gltf_pointer_dusk.mjs' },
	extensionsUsed: [ 'KHR_animation_pointer', 'KHR_lights_punctual', 'KHR_materials_unlit', 'KHR_materials_emissive_strength', 'KHR_node_visibility', 'KHR_texture_transform' ],
	extensions: {
		KHR_lights_punctual: {
			lights: [
				{ name: 'Sun', type: 'directional', color: [ 1, 0.96, 0.9 ], intensity: 2.6 },
				{ name: 'Lamp.L', type: 'point', color: [ 1, 0.62, 0.28 ], intensity: 0, range: 9 },
				{ name: 'Lamp.R', type: 'point', color: [ 1, 0.62, 0.28 ], intensity: 0, range: 9 },
			],
		},
	},
	scene: 0,
	scenes: [ { name: 'Stage', nodes: stage } ],
	nodes,
	cameras: [ { name: 'Shot', type: 'perspective', perspective: { yfov: 0.8, aspectRatio: 1.6, znear: 0.1, zfar: 100 } } ],
	meshes,
	materials,
	textures: [ { source: 0, sampler: 0 } ],
	samplers: [ { magFilter: 9728, minFilter: 9728, wrapS: 10497, wrapT: 10497 } ],
	images: [ { name: 'Stripes', mimeType: 'image/png', uri: 'data:image/png;base64,' + stripes.toString( 'base64' ) } ],
	animations: [ { name: 'Dusk', channels, samplers } ],
	accessors,
	bufferViews,
	buffers: [ {
		byteLength: bytes.length,
		uri: 'data:application/octet-stream;base64,' + Buffer.from( bytes ).toString( 'base64' ),
	} ],
};

fs.writeFileSync( output, JSON.stringify( gltf, null, '\t' ) + '\n' );
console.log( `wrote ${ path.relative( root, output ) } (${ bytes.length } buffer bytes)` );

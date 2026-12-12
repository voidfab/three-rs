// Runs three.js' own `PLYLoader` (examples/jsm/loaders/PLYLoader.js) under
// node and writes what it parses into `tests/fixtures/ply_loader.json`, which
// `tests/loaders_ply.rs` replays the Rust port against.
//
//   node tools/ply_reference.mjs [three.js checkout] [output]
//
// The checkout defaults to $THREE_JS_DIR, then ~/src/vendor/three.js, as
// `three_rs::testing::three_js_dir()` does. The output defaults to the
// committed fixture; the Rust test passes a scratch path instead, to check
// the fixture is still what three.js does.
//
// # What is recorded
//
// Every PLY file the checkout ships under `examples/models/ply/` (ASCII,
// binary little- and big-endian; `Lucy100k.ply` is the one the spotlight and
// soft-particles pages load), and a handful of small synthetic files written
// here to reach the branches those files do not: quads, per-face texture
// coordinates and colours (which make the geometry non-indexed), `ushort`
// and `float` colours, a list counted by `uint` with `int` items, a property
// name mapping and a custom attribute mapping. For each geometry: its
// attributes in order, each with its array type, item size, `normalized`,
// count, exact sum and samples (the first 30 values and every 97th after);
// the index the same way; and the bounding sphere.
//
// The module imports from the bare specifier 'three', which node cannot
// resolve out of a checkout, so the file is copied to a temporary one with
// 'three' rewritten to the checkout's ES build. Nothing in the checkout is
// modified.

import * as fs from 'fs';
import * as os from 'os';
import * as path from 'path';
import { fileURLToPath, pathToFileURL } from 'url';

const here = path.dirname( fileURLToPath( import.meta.url ) );
const threeDir = process.argv[ 2 ] || process.env.THREE_JS_DIR || path.join( os.homedir(), 'src/vendor/three.js' );
const fixture = process.argv[ 3 ] || path.join( here, '../tests/fixtures/ply_loader.json' );

const buildUrl = pathToFileURL( path.join( threeDir, 'build/three.module.js' ) ).href;
const THREE = await import( buildUrl );

// The fixture is three.js at the pinned commit (5f610f5); another revision's
// output is not a fixture.
if ( THREE.REVISION !== '187dev' ) throw new Error( `expected three.js r187dev, ${ threeDir } is r${ THREE.REVISION }` );

let source = fs.readFileSync( path.join( threeDir, 'examples/jsm/loaders/PLYLoader.js' ), 'utf8' );
source = source.replace( /from 'three'/g, `from '${ buildUrl }'` );

const temporary = fs.mkdtempSync( path.join( os.tmpdir(), 'three-rs-ply-loader-' ) );
fs.writeFileSync( path.join( temporary, 'PLYLoader.js' ), source );

const { PLYLoader } = await import( pathToFileURL( path.join( temporary, 'PLYLoader.js' ) ).href );
fs.rmSync( temporary, { recursive: true, force: true } );

const HEAD = 30;
const STRIDE = 97;

function sample( array ) {

	const out = [];
	for ( let i = 0; i < array.length; i ++ ) {

		if ( i < HEAD || ( i - HEAD ) % STRIDE === 0 ) out.push( [ i, array[ i ] ] );

	}

	return out;

}

function sum( array ) {

	let s = 0;
	for ( let i = 0; i < array.length; i ++ ) s += array[ i ];
	return s;

}

function describe( geometry ) {

	const attributes = [];
	for ( const name of Object.keys( geometry.attributes ) ) {

		const a = geometry.attributes[ name ];
		attributes.push( {
			name,
			array: a.array.constructor.name,
			itemSize: a.itemSize,
			normalized: a.normalized,
			count: a.count,
			sum: sum( a.array ),
			samples: sample( a.array ),
		} );

	}

	const index = geometry.index === null ? null : {
		array: geometry.index.array.constructor.name,
		count: geometry.index.count,
		sum: sum( geometry.index.array ),
		samples: sample( geometry.index.array ),
	};

	const sphere = geometry.boundingSphere;

	return {
		attributes,
		index,
		boundingSphere: { center: [ sphere.center.x, sphere.center.y, sphere.center.z ], radius: sphere.radius },
	};

}

function arrayBuffer( bytes ) {

	return bytes.buffer.slice( bytes.byteOffset, bytes.byteOffset + bytes.byteLength );

}

// The synthetic files: name -> { text, propertyNameMapping?, customPropertyMapping? }.
const synthetic = {
	quads_texcoords_face_colors: {
		text: [
			'ply', 'format ascii 1.0', 'comment a quad and a triangle',
			'element vertex 5',
			'property float x', 'property float y', 'property float z',
			'element face 2',
			'property list uchar int vertex_indices',
			'property list uchar float texcoord',
			'property uchar red', 'property uchar green', 'property uchar blue',
			'end_header',
			'0 0 0', '1 0 0', '1 1 0', '0 1 0', '0.5 2 0.25',
			'4 0 1 2 3 8 0 0 1 0 1 1 0 1 255 128 0',
			'3 3 2 4 6 0 1 1 1 0.5 0.75 10 20 30',
			''
		].join( '\n' ),
	},
	ushort_colors_normals_uv: {
		text: [
			'ply', 'format ascii 1.0',
			'element vertex 3',
			'property double x', 'property double y', 'property double z',
			'property float nx', 'property float ny', 'property float nz',
			'property float s', 'property float t',
			'property ushort red', 'property ushort green', 'property ushort blue',
			'element face 1',
			'property list uint int vertex_index',
			'end_header',
			'0 0 0 0 0 1 0 0 65535 0 0',
			'2 0 0 0 0 1 1 0 0 32768 0',
			'0 3 0 0 0 1 0 1 0 0 12345',
			'3 0 1 2',
		].join( '\r\n' ) + '\r\n',
	},
	float_colors_mapped_custom: {
		text: [
			'ply', 'format ascii 1.0',
			'element vertex 2',
			'property float px', 'property float py', 'property float pz',
			'property float diffuse_r', 'property float diffuse_g', 'property float diffuse_b',
			'property short weight_a', 'property short weight_b',
			'end_header',
			'1 2 3 0.5 0.25 1 -7 300',
			'4 5 6 0 1 0.125 12 -40000',
		].join( '\n' ) + '\n',
		propertyNameMapping: { diffuse_r: 'red', diffuse_g: 'green', diffuse_b: 'blue' },
		customPropertyMapping: { weights: [ 'weight_a', 'weight_b' ] },
	},
	truncated_ascii: {
		text: [
			'ply', 'format ascii 1.0',
			'element vertex 4',
			'property float x', 'property float y', 'property float z',
			'end_header',
			'0 0 0 1 1 1 2',
		].join( '\n' ) + '\n',
	},
};

// A binary big-endian file built byte by byte (the checkout's binary files are
// not in the repository, so this is the binary reader's half that runs
// everywhere): float32 positions, uchar colours, an int16 custom attribute,
// and a face list with a uchar count and uint32 indices.
function binaryBigEndian() {

	const header = [
		'ply', 'format binary_big_endian 1.0',
		'element vertex 3',
		'property float32 x', 'property float32 y', 'property float32 z',
		'property uchar red', 'property uchar green', 'property uchar blue',
		'property int16 weight',
		'element face 1',
		'property list uchar uint32 vertex_indices',
		'end_header',
	].join( '\n' ) + '\n';
	const vertices = [
		[ 0.5, - 1.25, 2, 255, 0, 64, - 300 ],
		[ 3.75, 0, - 0.125, 0, 200, 10, 7 ],
		[ - 2, 4.5, 1, 128, 128, 255, 32767 ],
	];
	const body = new DataView( new ArrayBuffer( vertices.length * 17 + 1 + 3 * 4 ) );
	let at = 0;
	for ( const [ x, y, z, r, g, b, w ] of vertices ) {

		body.setFloat32( at, x ); body.setFloat32( at + 4, y ); body.setFloat32( at + 8, z );
		body.setUint8( at + 12, r ); body.setUint8( at + 13, g ); body.setUint8( at + 14, b );
		at += 15;
		body.setInt16( at, w ); at += 2;

	}

	body.setUint8( at, 3 ); at += 1;
	for ( const i of [ 2, 0, 1 ] ) {

		body.setUint32( at, i ); at += 4;

	}

	const head = new TextEncoder().encode( header );
	const bytes = new Uint8Array( head.length + at );
	bytes.set( head, 0 );
	bytes.set( new Uint8Array( body.buffer, 0, at ), head.length );
	return bytes;

}

const result = { three: THREE.REVISION, head: HEAD, stride: STRIDE, files: {}, synthetic: {} };

const plyDir = path.join( threeDir, 'examples/models/ply' );
const files = [];
for ( const sub of fs.readdirSync( plyDir ).sort() ) {

	const dir = path.join( plyDir, sub );
	if ( ! fs.statSync( dir ).isDirectory() ) continue;
	for ( const name of fs.readdirSync( dir ).sort() ) {

		if ( name.endsWith( '.ply' ) ) files.push( `${ sub }/${ name }` );

	}

}

for ( const rel of files ) {

	const bytes = fs.readFileSync( path.join( plyDir, rel ) );
	result.files[ rel ] = describe( new PLYLoader().parse( arrayBuffer( bytes ) ) );

}

for ( const [ name, spec ] of Object.entries( synthetic ) ) {

	const loader = new PLYLoader();
	if ( spec.propertyNameMapping ) loader.setPropertyNameMapping( spec.propertyNameMapping );
	if ( spec.customPropertyMapping ) loader.setCustomPropertyNameMapping( spec.customPropertyMapping );
	const bytes = new TextEncoder().encode( spec.text );
	result.synthetic[ name ] = {
		text: spec.text,
		propertyNameMapping: spec.propertyNameMapping || null,
		customPropertyMapping: spec.customPropertyMapping || null,
		geometry: describe( loader.parse( arrayBuffer( bytes ) ) ),
	};

}

{

	const loader = new PLYLoader();
	loader.setCustomPropertyNameMapping( { weight: [ 'weight' ] } );
	const bytes = binaryBigEndian();
	result.synthetic.binary_big_endian = {
		hex: Buffer.from( bytes ).toString( 'hex' ),
		propertyNameMapping: null,
		customPropertyMapping: { weight: [ 'weight' ] },
		geometry: describe( loader.parse( arrayBuffer( bytes ) ) ),
	};

}

fs.writeFileSync( fixture, JSON.stringify( result ) + '\n' );
console.log( `wrote ${ fixture }: ${ files.length } files, ${ Object.keys( result.synthetic ).length } synthetic` );

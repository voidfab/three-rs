// Runs three.js' own `SPZLoader` and `SPLATLoader` (examples/jsm/loaders/)
// under node and writes what they parse into `tests/fixtures/splat_loader.json`,
// which `tests/loaders_splat.rs` replays the Rust port against.
//
//   node tools/splat_reference.mjs [three.js checkout] [output]
//
// The checkout defaults to $THREE_JS_DIR, then ~/src/vendor/three.js, as
// `three_rs::testing::three_js_dir()` does. The output defaults to the
// committed fixture; the Rust test passes a scratch path instead, to check
// the fixture is still what three.js does.
//
// # What is recorded
//
// The three splat files the checkout ships for `webgpu_gaussian_splat`
// (`models/spz/lion.v3.spz`, the page's default, `models/spz/tomatoes.v4.spz`
// and `models/splat/millipede.splat`), and small synthetic files written here
// to reach the branches those do not: SPZ version 1 (half-float centres),
// version 2 (byte quaternions) with spherical harmonics of degree 1, version 3
// with degree 4 stored (one band more than three decodes) and the LOD flag, a
// `.splat` of three rows, and the refusals (an unknown version, a short body).
// For each geometry: its attributes in order, each with its array type, item
// size, `normalized`, count, exact sum and samples (the first 30 values and
// every 997th after), and the bounding sphere `createGaussianSplatGeometry()`
// computes.
//
// The modules import from the bare specifier 'three' and from each other by
// relative path, which node cannot resolve out of a checkout, so the loaders
// and `GaussianSplatUtils.js` are copied to a temporary folder with 'three'
// rewritten to the checkout's ES build and the libraries pointed at the
// checkout's own. Nothing in the checkout is modified.

import * as fs from 'fs';
import * as os from 'os';
import * as path from 'path';
import { fileURLToPath, pathToFileURL } from 'url';

const here = path.dirname( fileURLToPath( import.meta.url ) );
const threeDir = process.argv[ 2 ] || process.env.THREE_JS_DIR || path.join( os.homedir(), 'src/vendor/three.js' );
const fixture = process.argv[ 3 ] || path.join( here, '../tests/fixtures/splat_loader.json' );

const buildUrl = pathToFileURL( path.join( threeDir, 'build/three.module.js' ) ).href;
const THREE = await import( buildUrl );

// The fixture is three.js at the pinned commit (5f610f5); another revision's
// output is not a fixture.
if ( THREE.REVISION !== '187dev' ) throw new Error( `expected three.js r187dev, ${ threeDir } is r${ THREE.REVISION }` );

const jsm = path.join( threeDir, 'examples/jsm' );
const temporary = fs.mkdtempSync( path.join( os.tmpdir(), 'three-rs-splat-loader-' ) );

function copy( rel, name ) {

	let source = fs.readFileSync( path.join( jsm, rel ), 'utf8' );
	source = source.replace( /from 'three'/g, `from '${ buildUrl }'` );
	source = source.replace( /from '\.\.\/libs\/([^']+)'/g, ( _, lib ) => `from '${ pathToFileURL( path.join( jsm, 'libs', lib ) ).href }'` );
	source = source.replace( /from '\.\.\/utils\/GaussianSplatUtils\.js'/g, `from './GaussianSplatUtils.js'` );
	fs.writeFileSync( path.join( temporary, name ), source );

}

copy( 'utils/GaussianSplatUtils.js', 'GaussianSplatUtils.js' );
copy( 'loaders/SPZLoader.js', 'SPZLoader.js' );
copy( 'loaders/SPLATLoader.js', 'SPLATLoader.js' );

const { SPZLoader } = await import( pathToFileURL( path.join( temporary, 'SPZLoader.js' ) ).href );
const { SPLATLoader } = await import( pathToFileURL( path.join( temporary, 'SPLATLoader.js' ) ).href );
const { gzipSync } = await import( pathToFileURL( path.join( jsm, 'libs/fflate.module.js' ) ).href );
fs.rmSync( temporary, { recursive: true, force: true } );

const HEAD = 30;
const STRIDE = 997;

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

	const sphere = geometry.boundingSphere;

	return {
		attributes,
		boundingSphere: { center: [ sphere.center.x, sphere.center.y, sphere.center.z ], radius: sphere.radius },
	};

}

function arrayBuffer( bytes ) {

	return bytes.buffer.slice( bytes.byteOffset, bytes.byteOffset + bytes.byteLength );

}

async function parseSPZ( bytes ) {

	return await new SPZLoader().parse( arrayBuffer( bytes ) );

}

function errorOf( fn ) {

	try {

		fn();

	} catch ( e ) {

		return e.message;

	}

	return null;

}

// A deterministic byte source, so the synthetic files are the same every run.
let seed = 12345;
function nextByte() {

	seed = ( Math.imul( seed, 1103515245 ) + 12345 ) >>> 0;
	return ( seed >>> 16 ) & 0xff;

}

// One raw (pre-gzip) SPZ body: the header, then each section filled from the
// byte source, the centres last overwritten with a valid layout.
function rawSPZ( { version, count, shDegree, fractionalBits = 12, flags = 0 } ) {

	const vectors = [ 0, 3, 8, 15, 24 ][ shDegree ];
	const positionsSize = count * 3 * ( version === 1 ? 2 : 3 );
	const rotationsSize = count * ( version === 3 ? 4 : 3 );
	const shSize = count * vectors * 3;
	const lodSize = ( flags & 0x80 ) !== 0 ? count * 6 : 0;
	const size = 16 + positionsSize + count + count * 3 + count * 3 + rotationsSize + shSize + lodSize;
	const bytes = new Uint8Array( size );
	const view = new DataView( bytes.buffer );
	view.setUint32( 0, 0x5053474e, true );
	view.setUint32( 4, version, true );
	view.setUint32( 8, count, true );
	view.setUint8( 12, shDegree );
	view.setUint8( 13, fractionalBits );
	view.setUint8( 14, flags );
	for ( let i = 16; i < size; i ++ ) bytes[ i ] = nextByte();
	if ( version === 1 ) {

		// half floats in [ -2, 2 ]
		for ( let i = 0; i < count * 3; i ++ ) view.setUint16( 16 + i * 2, THREE.DataUtils.toHalfFloat( ( nextByte() - 128 ) / 64 ), true );

	}

	return bytes;

}

function rawSplat( count ) {

	const bytes = new Uint8Array( count * 32 );
	const view = new DataView( bytes.buffer );
	for ( let i = 0; i < count; i ++ ) {

		const o = i * 32;
		for ( let k = 0; k < 3; k ++ ) view.setFloat32( o + k * 4, ( nextByte() - 128 ) / 32, true );
		for ( let k = 0; k < 3; k ++ ) view.setFloat32( o + 12 + k * 4, nextByte() / 512 + 0.001, true );
		for ( let k = 24; k < 32; k ++ ) bytes[ o + k ] = nextByte();

	}

	return bytes;

}

const result = { three: THREE.REVISION, head: HEAD, stride: STRIDE, files: {}, synthetic: {}, errors: {} };

const files = [ 'spz/lion.v3.spz', 'spz/tomatoes.v4.spz', 'splat/millipede.splat' ];
for ( const rel of files ) {

	const bytes = fs.readFileSync( path.join( threeDir, 'examples/models', rel ) );
	result.files[ rel ] = describe( rel.endsWith( '.spz' ) ? await parseSPZ( bytes ) : new SPLATLoader().parse( arrayBuffer( bytes ) ) );

}

const spzCases = {
	v1_half_floats: { version: 1, count: 5, shDegree: 0 },
	v2_sh1: { version: 2, count: 7, shDegree: 1, fractionalBits: 10 },
	v3_sh4_lod: { version: 3, count: 6, shDegree: 4, flags: 0x80 },
	v3_sh3: { version: 3, count: 9, shDegree: 3 },
};
for ( const [ name, spec ] of Object.entries( spzCases ) ) {

	const gz = gzipSync( rawSPZ( spec ), { mtime: 0 } );
	result.synthetic[ name ] = { kind: 'spz', hex: Buffer.from( gz ).toString( 'hex' ), geometry: describe( await parseSPZ( gz ) ) };

}

{

	const bytes = rawSplat( 3 );
	result.synthetic.splat_rows = { kind: 'splat', hex: Buffer.from( bytes ).toString( 'hex' ), geometry: describe( new SPLATLoader().parse( arrayBuffer( bytes ) ) ) };

}

{

	const loader = new SPZLoader();
	const v9 = rawSPZ( { version: 3, count: 1, shDegree: 0 } );
	new DataView( v9.buffer ).setUint32( 4, 9, true );
	const short = rawSPZ( { version: 2, count: 2, shDegree: 0 } ).subarray( 0, 40 );
	const raw = { version_nine: v9, short_body: short };
	for ( const [ name, bytes ] of Object.entries( raw ) ) {

		result.errors[ name ] = { kind: 'spz-raw', hex: Buffer.from( bytes ).toString( 'hex' ), message: errorOf( () => loader.parseRawSPZ( bytes ) ) };

	}

	const splat = rawSplat( 1 ).subarray( 0, 31 );
	result.errors.splat_length = { kind: 'splat', hex: Buffer.from( splat ).toString( 'hex' ), message: errorOf( () => new SPLATLoader().parse( arrayBuffer( splat ) ) ) };

}

fs.writeFileSync( fixture, JSON.stringify( result ) + '\n' );
console.log( `wrote ${ fixture }: ${ files.length } files, ${ Object.keys( result.synthetic ).length } synthetic, ${ Object.keys( result.errors ).length } refusals` );

// Runs three.js' own `IESLoader` (examples/jsm/loaders/IESLoader.js) under
// node and writes what it parses into `tests/fixtures/ies_loader.json`, which
// `tests/loaders_ies.rs` replays the Rust port against.
//
//   node tools/ies_reference.mjs [three.js checkout] [output]
//
// The checkout defaults to $THREE_JS_DIR, then ~/src/vendor/three.js, as
// `three_rs::testing::three_js_dir()` does. The output defaults to the
// committed fixture; the Rust test passes a scratch path instead, to check
// the fixture is still what three.js does.
//
// # What is recorded
//
// Every IES profile the checkout ships under `examples/ies/` (the four
// `webgpu_lights_ies_spotlight` loads), and small synthetic profiles written
// here to reach the branches those do not: one horizontal angle, a quadrant
// (0-90) and a half (0-180) mirrored round the cycle, an asymmetric range
// that stops short of 360 (the wrap back to the first angle), a range that
// does not start at 0, `TILT=INCLUDE`, commas and runs of blanks between
// numbers, a value array broken over several lines, and a multiplier, ballast
// and ballast-lamp factor other than 1. For each profile and each of the
// loader's three types (`HalfFloatType`, `FloatType`, `UnsignedByteType`):
// the texture's width and height, and its data's length, exact sum and
// samples (the first 30 values and every 97th after).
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
const fixture = process.argv[ 3 ] || path.join( here, '../tests/fixtures/ies_loader.json' );

const buildUrl = pathToFileURL( path.join( threeDir, 'build/three.module.js' ) ).href;
const THREE = await import( buildUrl );

// The fixture is three.js at the pinned commit (5f610f5); another revision's
// output is not a fixture.
if ( THREE.REVISION !== '187dev' ) throw new Error( `expected three.js r187dev, ${ threeDir } is r${ THREE.REVISION }` );

let source = fs.readFileSync( path.join( threeDir, 'examples/jsm/loaders/IESLoader.js' ), 'utf8' );
source = source.replace( /from 'three'/g, `from '${ buildUrl }'` );

const temporary = fs.mkdtempSync( path.join( os.tmpdir(), 'three-rs-ies-loader-' ) );
fs.writeFileSync( path.join( temporary, 'IESLoader.js' ), source );

const { IESLoader } = await import( pathToFileURL( path.join( temporary, 'IESLoader.js' ) ).href );
fs.rmSync( temporary, { recursive: true, force: true } );

const HEAD = 30;
const STRIDE = 97;

const TYPES = {
	HalfFloat: THREE.HalfFloatType,
	Float: THREE.FloatType,
	UnsignedByte: THREE.UnsignedByteType,
};

function describe( text ) {

	const out = {};
	for ( const [ name, type ] of Object.entries( TYPES ) ) {

		const loader = new IESLoader();
		loader.type = type;
		const texture = loader.parse( text );
		const data = texture.image.data;
		let sum = 0;
		const samples = [];
		for ( let i = 0; i < data.length; i ++ ) {

			sum += data[ i ];
			if ( i < HEAD || ( i - HEAD ) % STRIDE === 0 ) samples.push( [ i, data[ i ] ] );

		}

		out[ name ] = {
			width: texture.image.width,
			height: texture.image.height,
			length: data.length,
			sum,
			samples,
			minFilter: texture.minFilter === THREE.LinearFilter ? 'Linear' : String( texture.minFilter ),
			magFilter: texture.magFilter === THREE.LinearFilter ? 'Linear' : String( texture.magFilter ),
			wrapT: texture.wrapT === THREE.RepeatWrapping ? 'Repeat' : String( texture.wrapT ),
		};

	}

	return out;

}

const header = 'IESNA:LM-63-2002\n[TEST] three-rs synthetic\n[MANUFAC] none\n';

const synthetic = {
	one_angle: header + 'TILT=NONE\n1 1000 1 5 1 1 2 0 0 0\n1 1 100\n0 22.5 45 67.5 90\n0\n400 380 200 40 0\n',
	quadrant: header + 'TILT=NONE\n1 1000 1 4 3 1 2 0 0 0\n1 1 100\n0 30 60 90\n0 45 90\n100 80 40 0\n90 70 30 0\n60 50 20 0\n',
	half: header + 'TILT=NONE\n1 1000 1 3 5 1 2 0 0 0\n1 1 100\n0 60 120\n0 45 90 135 180\n10 9 1\n8 7 2\n6 5 3\n4 3 4\n2 1 5\n',
	asymmetric_short: header + 'TILT=NONE\n1 1000 1 3 4 1 2 0 0 0\n1 1 100\n0 90 180\n0 90 180 270\n5 4 0\n3 2 1\n1 1 1\n7 0 0\n',
	full_cycle: header + 'TILT=NONE\n1 1000 1 3 5 1 2 0 0 0\n1 1 100\n0 90 180\n0 90 180 270 360\n5 4 0\n3 2 1\n1 1 1\n7 0 0\n5 4 0\n',
	offset_start: header + 'TILT=NONE\n1 1000 1 3 3 1 2 0 0 0\n1 1 100\n0 45 90\n90 135 180\n3 2 1\n6 3 0\n9 1 0\n',
	tilt_include: header + 'TILT=INCLUDE\n1\n4\n0 30 60 90\n1 0.95 0.9 0.8\n1 1000 1 3 1 1 2 0 0 0\n1 1 100\n0 45 90\n0\n10 5 0\n',
	commas_and_blanks: header + 'TILT=NONE\n1,1000,1,3,1,1,2,0,0,0\n1   1\t 100\n  0 ,  45,90  \n0\n12,  6   3\n',
	broken_lines: header + 'TILT=NONE\n1 1000 1\n6 2 1 2\n0 0 0\n1 1 100\n0 15 30\n45 60\n75\n0 90\n9 8 7\n6 5 4\n4 4\n4 4 4 4\n',
	factors: header + 'TILT=NONE\n1 1000 2.5 3 1 1 2 0 0 0\n0.9 1.1 100\n0 45 90\n0\n10 7 1\n',
};

const result = { three: THREE.REVISION, head: HEAD, stride: STRIDE, files: {}, synthetic: {} };

const iesDir = path.join( threeDir, 'examples/ies' );
const files = fs.readdirSync( iesDir ).filter( ( name ) => name.endsWith( '.ies' ) ).sort();

for ( const name of files ) {

	result.files[ name ] = describe( fs.readFileSync( path.join( iesDir, name ), 'utf8' ) );

}

for ( const [ name, text ] of Object.entries( synthetic ) ) {

	result.synthetic[ name ] = { text, textures: describe( text ) };

}

fs.writeFileSync( fixture, JSON.stringify( result ) + '\n' );
console.log( `wrote ${ fixture }: ${ files.length } files, ${ Object.keys( synthetic ).length } synthetic` );

// Runs three.js' own `createNoise3DTexture( 96 )`, the CPU half of
// `examples/webgpu_postprocessing_fog.html`, under node and writes what it
// builds into `tests/fixtures/postprocessing_fog_noise.json`, which
// `tests/postprocessing_fog_noise.rs` replays the Rust port against.
//
//   node tools/postprocessing_fog_reference.mjs [three.js checkout] [output]
//
// The checkout defaults to $THREE_JS_DIR, then ~/src/vendor/three.js, as
// `three_rs::testing::three_js_dir()` does.
//
// The function lives inside the page's module script, so it is cut out of
// the page's own text (from `function createNoise3DTexture(` to its closing
// brace, found by counting braces) and evaluated against a stand-in `THREE`
// whose `Data3DTexture` keeps the bytes. Nothing in the checkout is modified.
//
// Recorded: the texture's size, its format fields, the byte count, the exact
// byte sum, the 64-bit FNV-1a of every byte, and every 1013th byte.

import * as fs from 'fs';
import * as os from 'os';
import * as path from 'path';
import { fileURLToPath } from 'url';

const here = path.dirname( fileURLToPath( import.meta.url ) );
const threeDir = process.argv[ 2 ] || process.env.THREE_JS_DIR || path.join( os.homedir(), 'src/vendor/three.js' );
const fixture = process.argv[ 3 ] || path.join( here, '../tests/fixtures/postprocessing_fog_noise.json' );

const page = fs.readFileSync( path.join( threeDir, 'examples/webgpu_postprocessing_fog.html' ), 'utf8' );
const start = page.indexOf( 'function createNoise3DTexture(' );
if ( start < 0 ) throw new Error( 'createNoise3DTexture not found in the page' );
let depth = 0, end = - 1;
for ( let i = page.indexOf( '{', start ); i < page.length; i ++ ) {

	if ( page[ i ] === '{' ) depth ++;
	else if ( page[ i ] === '}' && -- depth === 0 ) {

		end = i + 1;
		break;

	}

}
const source = page.slice( start, end );

class Data3DTexture {

	constructor( data, width, height, depth ) {

		this.image = { data, width, height, depth };

	}

}
const THREE = { Data3DTexture, RedFormat: 'RedFormat', UnsignedByteType: 'UnsignedByteType', LinearFilter: 'LinearFilter', RepeatWrapping: 'RepeatWrapping' };

const createNoise3DTexture = new Function( 'THREE', source + '\nreturn createNoise3DTexture;' )( THREE );
const texture = createNoise3DTexture( 96 );
const data = texture.image.data;

let sum = 0;
let hash = 0xcbf29ce484222325n;
for ( const b of data ) {

	sum += b;
	hash ^= BigInt( b );
	hash = ( hash * 0x100000001b3n ) & 0xffffffffffffffffn;

}
const samples = [];
for ( let i = 0; i < data.length; i += 1013 ) samples.push( [ i, data[ i ] ] );

const out = {
	source: 'three.js examples/webgpu_postprocessing_fog.html, createNoise3DTexture( 96 )',
	size: [ texture.image.width, texture.image.height, texture.image.depth ],
	format: texture.format,
	type: texture.type,
	wrap: [ texture.wrapS, texture.wrapT, texture.wrapR ],
	length: data.length,
	sum,
	fnv1a64: hash.toString( 16 ).padStart( 16, '0' ),
	samples
};
fs.writeFileSync( fixture, JSON.stringify( out ) + '\n' );
console.log( `wrote ${fixture}: ${data.length} bytes, sum ${sum}, fnv1a64 ${out.fnv1a64}, ${samples.length} samples` );

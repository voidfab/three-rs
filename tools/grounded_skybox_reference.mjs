// Runs three.js' own `GroundedSkybox` (examples/jsm/objects/GroundedSkybox.js)
// under node and writes the geometry it builds into
// `tests/fixtures/grounded_skybox.json`, which `tests/addons_grounded_skybox.rs`
// replays the Rust port against.
//
//   node tools/grounded_skybox_reference.mjs [three.js checkout] [output]
//
// The checkout defaults to $THREE_JS_DIR, then ~/src/vendor/three.js, as
// `three_rs::testing::three_js_dir()` does. The output defaults to the
// committed fixture; the Rust test passes a scratch path instead, to check
// the fixture is still what three.js does.
//
// # What is recorded
//
// One scenario per `( height, radius, resolution )`: a small skybox whose
// position array is kept whole, and `webgpu_materials_envmaps_groundprojected`'s
// numbers (15, 100) at three's default resolution of 128, of which the counts,
// the exact sum of the position array and every 37th value are kept. The
// constructor's refusals (a zero or negative argument) are recorded as the
// error message three throws.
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
const fixture = process.argv[ 3 ] || path.join( here, '../tests/fixtures/grounded_skybox.json' );

const buildUrl = pathToFileURL( path.join( threeDir, 'build/three.module.js' ) ).href;
const THREE = await import( buildUrl );

// The fixture is three.js at the pinned commit (5f610f5); another revision's
// output is not a fixture.
if ( THREE.REVISION !== '187dev' ) throw new Error( `expected three.js r187dev, ${ threeDir } is r${ THREE.REVISION }` );

let source = fs.readFileSync( path.join( threeDir, 'examples/jsm/objects/GroundedSkybox.js' ), 'utf8' );
source = source.replace( /from 'three'/g, `from '${ buildUrl }'` );

const temporary = fs.mkdtempSync( path.join( os.tmpdir(), 'three-rs-grounded-skybox-' ) );
fs.writeFileSync( path.join( temporary, 'GroundedSkybox.js' ), source );

const { GroundedSkybox } = await import( pathToFileURL( path.join( temporary, 'GroundedSkybox.js' ) ).href );
fs.rmSync( temporary, { recursive: true, force: true } );

const STRIDE = 37;

function scenario( height, radius, resolution, whole ) {

	const skybox = new GroundedSkybox( null, height, radius, resolution );
	const position = skybox.geometry.getAttribute( 'position' ).array;
	let sum = 0;
	for ( let i = 0; i < position.length; i ++ ) sum += position[ i ];
	const out = {
		height, radius, resolution,
		count: skybox.geometry.getAttribute( 'position' ).count,
		indexCount: skybox.geometry.index.count,
		depthWrite: skybox.material.depthWrite,
		positionSum: sum,
	};
	if ( whole ) {

		out.position = Array.from( position );

	} else {

		out.positionSamples = [];
		for ( let i = 0; i < position.length; i += STRIDE ) out.positionSamples.push( position[ i ] );

	}

	return out;

}

function refusal( height, radius, resolution ) {

	try {

		new GroundedSkybox( null, height, radius, resolution );
		return { height, radius, resolution, error: null };

	} catch ( e ) {

		return { height, radius, resolution, error: e.message };

	}

}

const result = {
	three: THREE.REVISION,
	stride: STRIDE,
	scenarios: {
		small: scenario( 2, 10, 6, true ),
		page: scenario( 15, 100, 128, false ),
	},
	refusals: [ refusal( 0, 100, 128 ), refusal( 15, - 1, 128 ), refusal( 15, 100, 0 ) ],
};

fs.writeFileSync( fixture, JSON.stringify( result, null, '\t' ) + '\n' );
console.log( `wrote ${ fixture }` );

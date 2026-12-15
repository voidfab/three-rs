// Runs three.js' own `ClusteredLightsNode` (examples/jsm/tsl/lighting/ClusteredLightsNode.js)
// under node and writes what its CPU half produces into
// `tests/fixtures/clustered_lights.json`, which `tests/addons_clustered_lighting.rs`
// replays the Rust port against.
//
//   node tools/clustered_lights_reference.mjs [three.js checkout] [output]
//
// The checkout defaults to $THREE_JS_DIR, then ~/src/vendor/three.js, as
// `three_rs::testing::three_js_dir()` does. The output defaults to the
// committed fixture; the Rust test passes a scratch path instead, to check
// the fixture is still what three.js does.
//
// # What is recorded
//
// Per scenario, the inputs (every light's type, world position, colour,
// intensity, distance, decay and `castShadow`, and the camera's
// `matrixWorldInverse`, `near` and `far`) and what three's node made of them:
// `setLights()`'s split into the clustered and the material lights (as
// indices into the input), and `updateLightsTexture( camera )`'s two data
// textures, the lights sorted by view depth (positions and distances in row
// 0, colour times intensity and decay in row 1) and the per-Z-slice light
// ranges.
//
// The scenarios: `webgpu_lights_clustered` at time 0 (the graded frame) and at
// 1.3 s from another camera; and a small mixed scene (a spot light, a
// shadow-casting point light, a point light with `distance` 0, which the
// slice ranges treat as reaching the far plane, and two lights at one depth,
// which the stable sort keeps in list order).
//
// # No WebGPU
//
// The module imports from `three/webgpu` and `three/tsl`, which node cannot
// resolve out of a checkout, so it is copied into a temporary folder with both
// rewritten to the checkout's ES builds (`three.webgpu.js` itself imports
// `three.tsl.js`, so there is one copy of every node class). Building the node
// and running its CPU half needs no GPU; nothing calls `create()` or
// `updateBefore()`. Nothing in the checkout is modified.

import * as fs from 'fs';
import * as os from 'os';
import * as path from 'path';
import { fileURLToPath, pathToFileURL } from 'url';

const here = path.dirname( fileURLToPath( import.meta.url ) );
const threeDir = process.argv[ 2 ] || process.env.THREE_JS_DIR || path.join( os.homedir(), 'src/vendor/three.js' );
const fixture = process.argv[ 3 ] || path.join( here, '../tests/fixtures/clustered_lights.json' );

const webgpuUrl = pathToFileURL( path.join( threeDir, 'build/three.webgpu.js' ) ).href;
const tslUrl = pathToFileURL( path.join( threeDir, 'build/three.tsl.js' ) ).href;
const THREE = await import( webgpuUrl );

// The fixture is three.js at the pinned commit (5f610f5); another revision's
// output is not a fixture.
if ( THREE.REVISION !== '187dev' ) throw new Error( `expected three.js r187dev, ${ threeDir } is r${ THREE.REVISION }` );

const rel = 'examples/jsm/tsl/lighting/ClusteredLightsNode.js';
let source = fs.readFileSync( path.join( threeDir, rel ), 'utf8' );
source = source.replace( /from 'three\/webgpu'/g, `from '${ webgpuUrl }'` ).replace( /from 'three\/tsl'/g, `from '${ tslUrl }'` );
if ( /^import[^;]*from 'three/m.test( source ) ) throw new Error( `${ rel }: its imports changed` );

const temporary = fs.mkdtempSync( path.join( os.tmpdir(), 'three-rs-clustered-lights-' ) );
const entry = path.join( temporary, 'ClusteredLightsNode.js' );
fs.writeFileSync( entry, source );
const { default: ClusteredLightsNode } = await import( pathToFileURL( entry ).href );
fs.rmSync( temporary, { recursive: true, force: true } );

// ClusteredLighting's defaults.
const MAX_LIGHTS = 1024;
const TILE_SIZE = 32;
const Z_SLICES = 24;
const MAX_LIGHTS_PER_CLUSTER = 64;

// webgpu_lights_clustered's constants.
const GRID = 30;
const SPACING = 5;
const RADIUS = 0.5;
const WAVE_HEIGHT = 4;
const BIG_RADIUS = 6;
const BASE_POWER = 45;

// The page's lights, as its `init()` makes them and its `animate()` moves them
// at `time` seconds.
function pageLights( time ) {

	const bigPositions = [
		new THREE.Vector3( - 9, BIG_RADIUS, - 9 ),
		new THREE.Vector3( 9, BIG_RADIUS, - 9 ),
		new THREE.Vector3( - 9, BIG_RADIUS, 9 ),
		new THREE.Vector3( 9, BIG_RADIUS, 9 )
	];

	const color = new THREE.Color();
	const span = ( GRID - 1 ) * SPACING;
	const lights = [];

	for ( let ix = 0; ix < GRID; ix ++ ) {

		for ( let iz = 0; iz < GRID; iz ++ ) {

			const x = ix * SPACING - span / 2;
			const z = iz * SPACING - span / 2;

			if ( bigPositions.some( ( position ) => Math.hypot( x - position.x, z - position.z ) < BIG_RADIUS + 1 ) ) continue;

			const phase = ( ix + iz ) * 0.5;

			color.setHSL( ( ix * GRID + iz ) / ( GRID * GRID ), 1.0, 0.5 );

			const light = new THREE.PointLight( color, 1, 9 );
			light.power = BASE_POWER;
			light.position.set( x, RADIUS + ( 0.5 + 0.5 * Math.sin( time * 1.5 + phase ) ) * WAVE_HEIGHT, z );
			lights.push( light );

		}

	}

	return lights;

}

function camera( position, target, aspect = 800 / 500 ) {

	const c = new THREE.PerspectiveCamera( 50, aspect, 1, 200 );
	c.position.copy( position );
	c.lookAt( target );
	c.updateMatrixWorld();
	return c;

}

function record( lights, cam ) {

	for ( const light of lights ) light.updateMatrixWorld();

	const node = new ClusteredLightsNode( MAX_LIGHTS, TILE_SIZE, Z_SLICES, MAX_LIGHTS_PER_CLUSTER );
	node.setLights( lights );
	node.updateLightsTexture( cam );

	const count = node.clusteredLights.length;
	const data = node._lightsTexture.image.data;
	const line = node._lightsTexture.image.width * 4;

	return {
		lights: lights.map( ( light ) => ( {
			type: light.type,
			position: new THREE.Vector3().setFromMatrixPosition( light.matrixWorld ).toArray(),
			color: [ light.color.r, light.color.g, light.color.b ],
			intensity: light.intensity,
			distance: light.distance === undefined ? 0 : light.distance,
			decay: light.decay === undefined ? 2 : light.decay,
			castShadow: light.castShadow
		} ) ),
		camera: {
			matrixWorldInverse: cam.matrixWorldInverse.toArray(),
			near: cam.near,
			far: cam.far
		},
		clustered: node.clusteredLights.map( ( light ) => lights.indexOf( light ) ),
		material: node.materialLights.map( ( light ) => lights.indexOf( light ) ),
		lightsCount: node._lightsCount.value,
		row0: Array.from( data.subarray( 0, count * 4 ) ),
		row1: Array.from( data.subarray( line, line + count * 4 ) ),
		zRanges: Array.from( node._zSliceRangesData )
	};

}

const out = { maxLights: MAX_LIGHTS, zSlices: Z_SLICES, scenarios: {} };

// The graded frame: the camera where OrbitControls' constructor and update()
// leave it (position ( 36, 18, 36 ), looking at the target ( 0, 6, 0 )).
out.scenarios.page = record( pageLights( 0 ), camera( new THREE.Vector3( 36, 18, 36 ), new THREE.Vector3( 0, 6, 0 ) ) );

// Later in the wave, from low on the other side.
out.scenarios.page_later = record( pageLights( 1.3 ), camera( new THREE.Vector3( - 52, 7, 11 ), new THREE.Vector3( 4, 2, - 3 ) ) );

// A mixed list: what setLights() keeps out of the clusters, a light with no
// cutoff, and a tie in view depth.
{

	const lights = [];
	const spot = new THREE.SpotLight( 0xffffff, 3, 20 );
	spot.position.set( 0, 10, 0 );
	lights.push( spot );

	const a = new THREE.PointLight( 0xff8000, 2, 12, 1.5 );
	a.position.set( 3, 1, - 4 );
	lights.push( a );

	const shadow = new THREE.PointLight( 0x00ff00, 5, 30 );
	shadow.castShadow = true;
	shadow.position.set( - 2, 4, 1 );
	lights.push( shadow );

	const endless = new THREE.PointLight( 0x4060ff, 1, 0 );
	endless.position.set( 0, 2, - 30 );
	lights.push( endless );

	// Two lights side by side: the same view depth from a camera on the z axis.
	const left = new THREE.PointLight( 0xffffff, 1, 6 );
	left.position.set( - 5, 0, - 10 );
	lights.push( left );
	const right = new THREE.PointLight( 0xff0000, 1, 6 );
	right.position.set( 5, 0, - 10 );
	lights.push( right );

	const directional = new THREE.DirectionalLight( 0xffffff, 1 );
	lights.push( directional );

	out.scenarios.mixed = record( lights, camera( new THREE.Vector3( 0, 0, 5 ), new THREE.Vector3( 0, 0, 0 ) ) );

}

fs.writeFileSync( fixture, JSON.stringify( out ) + '\n' );

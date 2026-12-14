// Runs three.js' own `SunLight` / `SunLightShadow.updateMatrices()` under node
// and writes the cascade fit into `tests/fixtures/sun_light_shadow.json`, which
// `tests/addons_sun_light.rs` replays the Rust port against.
//
//   node tools/sun_light_shadow_reference.mjs [three.js checkout] [output]
//
// The checkout defaults to $THREE_JS_DIR, then ~/src/vendor/three.js, as
// `three_rs::testing::three_js_dir()` does. The output defaults to the
// committed fixture; the Rust test passes a scratch path instead, to check
// the fixture is still what three.js does.
//
// Each scenario places a view camera and a sun, then records what one
// `shadow.updateMatrices( sun, camera )` leaves: the split depths, the
// `( begin, end, fade start )` cascade data, the atlas viewports, and per
// cascade the orthographic camera's frustum, position and quaternion and the
// shadow matrix (atlas tile baked in). The Rust test hard-codes the same
// scenarios, so a change to one side's script is a change to both.
//
// `WebGPURenderer` renders with `WebGPUCoordinateSystem`: `Renderer.render()`
// switches the view camera to it, and `SunShadowNode.setupShadow()` gives the
// shadow camera the view camera's, which the cascade cameras then copy. The
// cameras here are switched the same way, since three's core build defaults
// to WebGL's.
//
// The addon imports from the bare specifier `'three'`, which node cannot
// resolve out of a checkout, so `SunLight.js` and `SunLightShadow.js` are
// copied to a temporary folder with that specifier rewritten to the
// checkout's own ES build. Nothing in the checkout is modified.

import * as fs from 'fs';
import * as os from 'os';
import * as path from 'path';
import { fileURLToPath, pathToFileURL } from 'url';

const here = path.dirname( fileURLToPath( import.meta.url ) );
const threeDir = process.argv[ 2 ] || process.env.THREE_JS_DIR || path.join( os.homedir(), 'src/vendor/three.js' );
const fixture = process.argv[ 3 ] || path.join( here, '../tests/fixtures/sun_light_shadow.json' );

const buildUrl = pathToFileURL( path.join( threeDir, 'build/three.module.js' ) ).href;
const THREE = await import( buildUrl );

// The fixture is three.js at the pinned commit (5f610f5); another revision's
// output is not a fixture.
if ( THREE.REVISION !== '187dev' ) throw new Error( `expected three.js r187dev, ${ threeDir } is r${ THREE.REVISION }` );

const temporary = fs.mkdtempSync( path.join( os.tmpdir(), 'three-rs-sun-light-' ) );
for ( const file of [ 'SunLight.js', 'SunLightShadow.js' ] ) {

	const source = fs
		.readFileSync( path.join( threeDir, 'examples/jsm/lights', file ), 'utf8' )
		.replace( /from 'three'/g, `from '${ buildUrl }'` );
	fs.writeFileSync( path.join( temporary, file ), source );

}

const { SunLight } = await import( pathToFileURL( path.join( temporary, 'SunLight.js' ) ).href );
fs.rmSync( temporary, { recursive: true, force: true } );

function webgpu( camera ) {

	camera.coordinateSystem = THREE.WebGPUCoordinateSystem;
	camera.updateProjectionMatrix();
	camera.updateMatrixWorld();
	return camera;

}

function fit( camera, sunPosition, { far, mapSize, radius, near } ) {

	const sun = new SunLight();
	if ( sunPosition !== null ) sun.position.copy( sunPosition );
	sun.updateMatrixWorld();

	const shadow = sun.shadow;
	if ( far !== undefined ) shadow.camera.far = far;
	if ( near !== undefined ) shadow.camera.near = near;
	if ( mapSize !== undefined ) shadow.mapSize.set( mapSize[ 0 ], mapSize[ 1 ] );
	if ( radius !== undefined ) shadow.radius = radius;
	shadow.camera.coordinateSystem = camera.coordinateSystem;

	shadow.updateMatrices( sun, camera );

	const cascades = [];
	for ( let i = 0; i < shadow.getViewportCount(); i ++ ) {

		const c = shadow.getCamera( i );
		cascades.push( {
			frustum: [ c.left, c.right, c.top, c.bottom, c.near, c.far ],
			position: c.position.toArray(),
			quaternion: c.quaternion.toArray(),
			matrix: shadow.getMatrix( i ).toArray()
		} );

	}

	return {
		splits: shadow._cascadeSplits.slice(),
		data: shadow._cascadeData.map( ( v ) => v.toArray() ),
		viewports: shadow._viewports.slice( 0, shadow.getViewportCount() ).map( ( v ) => v.toArray() ),
		cascades
	};

}

const scenarios = {};

// 1. The page's own frame: `webgpu_lights_sunlight` at its GUI defaults.
{

	const camera = new THREE.PerspectiveCamera( 60, 800 / 500, 0.5, 5000 );
	camera.position.set( 60, 8, 0 );
	camera.lookAt( - 60, 8, 0 );
	webgpu( camera );
	const sun = new THREE.Vector3().setFromSphericalCoords( 1, THREE.MathUtils.degToRad( 80 ), THREE.MathUtils.degToRad( 135 ) );
	scenarios.page = fit( camera, sun, { far: 1000, mapSize: [ 2048, 2048 ] } );

}

// 2. Down the avenue, turned a little: the snapping lands elsewhere.
{

	const camera = new THREE.PerspectiveCamera( 60, 800 / 500, 0.5, 5000 );
	camera.position.set( 20.25, 8.5, 3.125 );
	camera.lookAt( - 80, 6, 10 );
	webgpu( camera );
	const sun = new THREE.Vector3().setFromSphericalCoords( 1, THREE.MathUtils.degToRad( 55 ), THREE.MathUtils.degToRad( 200 ) );
	scenarios.walked = fit( camera, sun, { far: 700, mapSize: [ 1024, 1024 ] } );

}

// 3. The sun's default, straight overhead, so `up` turns to +z; the view
// camera's far is nearer than the shadow distance; a wide filter radius
// grows the inset; a non-square map.
{

	const camera = new THREE.PerspectiveCamera( 45, 1.25, 1, 300 );
	camera.position.set( 3, 40, 10 );
	camera.lookAt( 0, 0, 0 );
	webgpu( camera );
	scenarios.overhead = fit( camera, null, { far: 500, mapSize: [ 1024, 512 ], radius: 3 } );

}

// 4. An orthographic view camera: the far corners are the near ones pushed
// to `- far`, not scaled; an unnormalised sun position; a shadow near plane
// other than the default.
{

	const camera = new THREE.OrthographicCamera( - 20, 20, 10, - 10, 0.1, 200 );
	camera.position.set( 5, 10, 30 );
	camera.lookAt( 0, 0, 0 );
	webgpu( camera );
	scenarios.orthographic = fit( camera, new THREE.Vector3( - 1, 2, 0.5 ), { far: 100, mapSize: [ 512, 512 ], near: 2 } );

}

// One cascade field per line, so a diff of a regenerated fixture reads field
// by field.
function format( scenarios ) {

	const blocks = Object.entries( scenarios ).map( ( [ name, s ] ) => {

		const fields = [
			`\t\t"splits": ${ JSON.stringify( s.splits ) }`,
			`\t\t"data": ${ JSON.stringify( s.data ) }`,
			`\t\t"viewports": ${ JSON.stringify( s.viewports ) }`,
			`\t\t"cascades": [\n${ s.cascades.map( ( c ) => `\t\t\t${ JSON.stringify( c ) }` ).join( ',\n' ) }\n\t\t]`
		];
		return `\t${ JSON.stringify( name ) }: {\n${ fields.join( ',\n' ) }\n\t}`;

	} );
	return `{\n${ blocks.join( ',\n' ) }\n}\n`;

}

fs.writeFileSync( fixture, format( scenarios ) );
console.log( `wrote ${ fixture }` );

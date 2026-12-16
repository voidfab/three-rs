// Runs three.js' own `DynamicLightsNode` (examples/jsm/tsl/lighting/DynamicLightsNode.js)
// and its five batched data nodes (examples/jsm/tsl/lighting/data/) under node,
// and writes what their CPU half produces into `tests/fixtures/dynamic_lights.json`,
// which `tests/addons_dynamic_lighting.rs` replays the Rust port against.
//
//   node tools/dynamic_lights_reference.mjs [three.js checkout] [output]
//
// The checkout defaults to $THREE_JS_DIR, then ~/src/vendor/three.js, as
// `three_rs::testing::three_js_dir()` does. The output defaults to the
// committed fixture; the Rust test passes a scratch path instead, to check
// the fixture is still what three.js does.
//
// # What is recorded
//
// Per scenario, the inputs (every light's type, world position, target
// position, colour, ground colour, intensity, distance, decay, angle,
// penumbra and `castShadow`, and the camera's `matrixWorldInverse`) and what
// three's node made of them: which lights `setupLightsNode()` batched (as
// indices into the input), the data nodes it returned in order, and each data
// node's `update( { camera } )`: its `countNode` and its uniform arrays, every
// element padded to four floats as `uniformArray()` lays them out (a `Color`
// or a `Vector3` with a 0 in `w`).
//
// The scenarios: `webgpu_lights_dynamic`'s graded frame (its ambient light
// and two point lights, made from the page's seeded `Math.random` in the
// page's order, and the camera where `OrbitControls` leaves it); and a mixed
// list of every type, with the lights each data node must leave to the
// built-in path (a shadow-casting point and directional light, a spot light
// with a `map`, a light probe) and more point lights than the node's maximum.
// For the mixed list, `customCacheKey()` is recorded too: whether it stays put
// when a light of a present type is added and moves when a new type is.
//
// # No WebGPU
//
// The modules import from `three/webgpu` and `three/tsl`, which node cannot
// resolve out of a checkout, so they are copied into a temporary folder with
// both rewritten to the checkout's ES builds (`three.webgpu.js` itself imports
// `three.tsl.js`, so there is one copy of every node class). Building the
// nodes and running their CPU half needs no GPU; nothing calls `setup()`.
// Nothing in the checkout is modified.

import * as fs from 'fs';
import * as os from 'os';
import * as path from 'path';
import { fileURLToPath, pathToFileURL } from 'url';

const here = path.dirname( fileURLToPath( import.meta.url ) );
const threeDir = process.argv[ 2 ] || process.env.THREE_JS_DIR || path.join( os.homedir(), 'src/vendor/three.js' );
const fixture = process.argv[ 3 ] || path.join( here, '../tests/fixtures/dynamic_lights.json' );

const webgpuUrl = pathToFileURL( path.join( threeDir, 'build/three.webgpu.js' ) ).href;
const tslUrl = pathToFileURL( path.join( threeDir, 'build/three.tsl.js' ) ).href;
const THREE = await import( webgpuUrl );

// The fixture is three.js at the pinned commit (5f610f5); another revision's
// output is not a fixture.
if ( THREE.REVISION !== '187dev' ) throw new Error( `expected three.js r187dev, ${ threeDir } is r${ THREE.REVISION }` );

const temporary = fs.mkdtempSync( path.join( os.tmpdir(), 'three-rs-dynamic-lights-' ) );
fs.mkdirSync( path.join( temporary, 'data' ) );
const modules = [
	'DynamicLightsNode.js',
	'data/AmbientLightDataNode.js',
	'data/DirectionalLightDataNode.js',
	'data/PointLightDataNode.js',
	'data/SpotLightDataNode.js',
	'data/HemisphereLightDataNode.js'
];
for ( const name of modules ) {

	const rel = `examples/jsm/tsl/lighting/${ name }`;
	let source = fs.readFileSync( path.join( threeDir, rel ), 'utf8' );
	source = source.replace( /from 'three\/webgpu'/g, `from '${ webgpuUrl }'` ).replace( /from 'three\/tsl'/g, `from '${ tslUrl }'` );
	if ( /^import[^;]*from 'three/m.test( source ) ) throw new Error( `${ rel }: its imports changed` );
	fs.writeFileSync( path.join( temporary, name ), source );

}

const { default: DynamicLightsNode } = await import( pathToFileURL( path.join( temporary, 'DynamicLightsNode.js' ) ).href );
fs.rmSync( temporary, { recursive: true, force: true } );

// three's e2e `Math.random` (test/e2e/deterministic-injection.js).
function seededRandom() {

	let seed = Math.PI / 4;
	return () => {

		const x = Math.sin( seed ++ ) * 10000;
		return x - Math.floor( x );

	};

}

// `webgpu_lights_dynamic`'s lights, as its `init()` makes them (after the 50
// materials' and 100 meshes' draws) and its `animate()` places them at time 0;
// and its camera, where `OrbitControls` leaves it.
function pageScene() {

	const random = seededRandom();
	for ( let i = 0; i < 50 * 4 + 100 * 3; i ++ ) random();

	const lights = [ new THREE.AmbientLight( 0x404040, 0.5 ) ];
	for ( let n = 0; n < 2; n ++ ) {

		const color = new THREE.Color().setHSL( random(), 0.8, 0.5 );
		const light = new THREE.PointLight( color, 1000 );
		const angle = random() * Math.PI * 2;
		const radius = 5 + random() * 20;
		light.position.set( Math.cos( angle ) * radius, 1 + random() * 6, Math.sin( angle ) * radius );
		random(); // speed
		const baseY = light.position.y;

		// `animate()` at time 0.
		const t = angle;
		light.position.x = Math.cos( t ) * radius;
		light.position.z = Math.sin( t ) * radius;
		light.position.y = baseY + Math.sin( t * 2 ) * 0.5;

		lights.push( light );

	}

	const camera = new THREE.PerspectiveCamera( 50, 800 / 500, 0.1, 200 );
	camera.position.set( 0, 15, 30 );
	camera.lookAt( new THREE.Vector3( 0, 2, 0 ) );
	camera.updateMatrixWorld();

	return { lights, camera, options: {} };

}

// A list of every type, with what each data node leaves out.
function mixedScene() {

	const lights = [];

	lights.push( new THREE.AmbientLight( 0x204060, 0.7 ) );
	lights.push( new THREE.AmbientLight( 0x602010, 1.3 ) );

	const sun = new THREE.DirectionalLight( 0xfff0e0, 2.5 );
	sun.position.set( 10, 20, 5 );
	sun.target.position.set( 1, 0, - 2 );
	lights.push( sun );

	const shadowSun = new THREE.DirectionalLight( 0xffffff, 1 );
	shadowSun.castShadow = true;
	shadowSun.position.set( - 4, 8, 3 );
	lights.push( shadowSun );

	const hemi = new THREE.HemisphereLight( 0x88aaff, 0x443322, 0.8 );
	hemi.position.set( 0.3, 1, - 0.2 );
	lights.push( hemi );

	const p1 = new THREE.PointLight( 0xff8000, 40, 12, 1.5 );
	p1.position.set( 3, 1, - 4 );
	lights.push( p1 );

	const shadowPoint = new THREE.PointLight( 0x00ff00, 5, 30 );
	shadowPoint.castShadow = true;
	shadowPoint.position.set( - 2, 4, 1 );
	lights.push( shadowPoint );

	const p2 = new THREE.PointLight( 0x4060ff, 7 );
	p2.position.set( 0, 2, - 30 );
	lights.push( p2 );

	const p3 = new THREE.PointLight( 0xffffff, 3, 6, 2 );
	p3.position.set( - 5, 0.5, - 10 );
	lights.push( p3 );

	const spot = new THREE.SpotLight( 0xffeedd, 60, 25, Math.PI / 5, 0.3, 1.2 );
	spot.position.set( 2, 9, 1 );
	spot.target.position.set( 0, 0, - 1 );
	lights.push( spot );

	const projected = new THREE.SpotLight( 0xffffff, 10 );
	projected.map = new THREE.Texture();
	projected.position.set( 0, 5, 5 );
	lights.push( projected );

	lights.push( new THREE.LightProbe() );

	const camera = new THREE.PerspectiveCamera( 60, 1.5, 0.5, 100 );
	camera.position.set( 6, 7, 12 );
	camera.lookAt( new THREE.Vector3( 0, 1, - 2 ) );
	camera.updateMatrixWorld();

	// Two point lights a node: p3 is past the maximum.
	return { lights, camera, options: { maxPointLights: 2 } };

}

const arrayNames = {
	AmbientLightDataNode: [ [ 'color', '_color' ] ],
	DirectionalLightDataNode: [ [ 'colors', '_colors' ], [ 'directions', '_directions' ] ],
	PointLightDataNode: [ [ 'colors', '_colors' ], [ 'positionsAndCutoff', '_positionsAndCutoff' ], [ 'decays', '_decays' ] ],
	SpotLightDataNode: [ [ 'colors', '_colors' ], [ 'positionsAndCutoff', '_positionsAndCutoff' ], [ 'directionsAndDecay', '_directionsAndDecay' ], [ 'cones', '_cones' ] ],
	HemisphereLightDataNode: [ [ 'skyColors', '_skyColors' ], [ 'groundColors', '_groundColors' ], [ 'directions', '_directions' ] ]
};

// One element as `uniformArray()` pads it: a Color or Vector3 gets a 0 `w`.
function padded( value ) {

	if ( value.isColor ) return [ value.r, value.g, value.b, 0 ];
	if ( value.isVector4 ) return [ value.x, value.y, value.z, value.w ];
	return [ value.x, value.y, value.z, 0 ];

}

function record( { lights, camera, options } ) {

	for ( const light of lights ) {

		light.updateMatrixWorld();
		if ( light.target ) light.target.updateMatrixWorld();

	}

	const node = new DynamicLightsNode( options );
	node.setLights( lights );
	const key = node.customCacheKey();
	const lightNodes = node.setupLightsNode( null );

	const dataNodes = lightNodes.filter( ( n ) => n.constructor.name.endsWith( 'LightDataNode' ) );
	for ( const dataNode of dataNodes ) dataNode.update( { camera } );

	const batched = [];
	for ( const dataNode of dataNodes ) for ( const light of dataNode._lights ) batched.push( lights.indexOf( light ) );
	batched.sort( ( a, b ) => a - b );

	return {
		options: {
			maxDirectionalLights: node.maxDirectionalLights,
			maxPointLights: node.maxPointLights,
			maxSpotLights: node.maxSpotLights,
			maxHemisphereLights: node.maxHemisphereLights
		},
		lights: lights.map( ( light ) => ( {
			type: light.type,
			position: new THREE.Vector3().setFromMatrixPosition( light.matrixWorld ).toArray(),
			target: light.target ? new THREE.Vector3().setFromMatrixPosition( light.target.matrixWorld ).toArray() : null,
			color: [ light.color.r, light.color.g, light.color.b ],
			groundColor: light.groundColor ? [ light.groundColor.r, light.groundColor.g, light.groundColor.b ] : null,
			intensity: light.intensity,
			distance: light.distance === undefined ? 0 : light.distance,
			decay: light.decay === undefined ? 2 : light.decay,
			angle: light.angle === undefined ? null : light.angle,
			penumbra: light.penumbra === undefined ? null : light.penumbra,
			castShadow: light.castShadow,
			map: light.map ? true : false
		} ) ),
		camera: { matrixWorldInverse: camera.matrixWorldInverse.toArray() },
		cacheKey: key,
		batched,
		dataNodes: dataNodes.map( ( dataNode ) => {

			const type = dataNode.constructor.name;
			const arrays = {};
			for ( const [ name, field ] of arrayNames[ type ] ) {

				const value = dataNode[ field ];
				arrays[ name ] = Array.isArray( value ) ? value.flatMap( padded ) : [ value.r, value.g, value.b ];

			}

			return {
				type,
				count: dataNode.countNode ? dataNode.countNode.value : null,
				lights: dataNode._lights.map( ( light ) => lights.indexOf( light ) ),
				arrays
			};

		} )
	};

}

const out = { scenarios: {} };

out.scenarios.page = record( pageScene() );

const mixed = mixedScene();
out.scenarios.mixed = record( mixed );

// `customCacheKey()` across light lists: a point light more leaves it, a new
// type moves it, and a type that has gone keeps its data node in the key.
{

	const node = new DynamicLightsNode( {} );
	const points = [ new THREE.PointLight( 0xffffff, 1 ), new THREE.PointLight( 0xff0000, 2 ) ];
	node.setLights( [ points[ 0 ] ] );
	const one = node.customCacheKey();
	node.setupLightsNode( null );
	node.setLights( points );
	const two = node.customCacheKey();
	node.setupLightsNode( null );
	const spot = new THREE.SpotLight( 0xffffff, 1 );
	node.setLights( [ ...points, spot ] );
	const withSpot = node.customCacheKey();
	node.setupLightsNode( null );
	node.setLights( points );
	const spotGone = node.customCacheKey();
	node.setLights( [] );
	const none = node.customCacheKey();
	out.cacheKeys = {
		onePointTwoPointsSame: one === two,
		addSpotMoves: two !== withSpot,
		spotGoneKeepsKey: spotGone === withSpot,
		noLightsKeepsKey: none === withSpot,
		hasLightsWithNone: node.hasLights
	};

}

fs.writeFileSync( fixture, JSON.stringify( out ) + '\n' );

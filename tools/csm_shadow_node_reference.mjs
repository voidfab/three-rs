// Runs three.js' own `CSMShadowNode` / `CSMFrustum` (`examples/jsm/csm`) under
// node and writes what the cascade fit leaves into
// `tests/fixtures/csm_shadow_node.json`, which `tests/addons_csm.rs` replays
// the Rust port against.
//
//   node tools/csm_shadow_node_reference.mjs [three.js checkout] [output]
//
// The checkout defaults to $THREE_JS_DIR, then ~/src/vendor/three.js, as
// `three_rs::testing::three_js_dir()` does. The output defaults to the
// committed fixture; the Rust test passes a scratch path instead, to check
// the fixture is still what three.js does.
//
// Each scenario places a view camera and a `DirectionalLight` in a scene,
// gives the light a `CSMShadowNode`, then does what `WebGPURenderer`'s first
// frame does to it: `_init()` (the node's first `setup()`: one placeholder
// light per cascade with a clone of the light's shadow, its bias scaled by
// the cascade number, and `updateFrustums()`), `updateBefore()` (each
// placeholder moved to its cascade's light-space box, snapped to the
// texels), and each cascade's `ShadowNode` setup and render
// (`shadow.camera.coordinateSystem` set to the view camera's and
// `updateProjectionMatrix()`, then `shadow.updateMatrices( lwLight )`). It
// records the breaks, the `_cascades` ranges, the main frustum, every cascade
// frustum, and per cascade the shadow's bias, its camera's frustum, the
// placeholder's position and target and the camera's position, quaternion
// and shadow matrix. The Rust test hard-codes the same scenarios, so a change
// to one side's script is a change to both.
//
// `WebGPURenderer` renders with `WebGPUCoordinateSystem`: `Renderer.render()`
// switches the view camera to it before any node is set up, so `_init()`'s
// projection matrix is already the WebGPU one. The cameras here are switched
// the same way, since three's core build defaults to WebGL's.
//
// The addon imports from the bare specifiers `'three'`, `'three/webgpu'` and
// `'three/tsl'`, which node cannot resolve out of a checkout, so
// `CSMShadowNode.js` and `CSMFrustum.js` (and `OrbitControls.js`, which the
// page's camera goes through) are copied to a temporary folder with those
// specifiers rewritten to the checkout's own builds. Nothing in the checkout
// is modified.

import * as fs from 'fs';
import * as os from 'os';
import * as path from 'path';
import { fileURLToPath, pathToFileURL } from 'url';

const here = path.dirname( fileURLToPath( import.meta.url ) );
const threeDir = process.argv[ 2 ] || process.env.THREE_JS_DIR || path.join( os.homedir(), 'src/vendor/three.js' );
const fixture = process.argv[ 3 ] || path.join( here, '../tests/fixtures/csm_shadow_node.json' );

const webgpuUrl = pathToFileURL( path.join( threeDir, 'build/three.webgpu.js' ) ).href;
const tslUrl = pathToFileURL( path.join( threeDir, 'build/three.tsl.js' ) ).href;
const THREE = await import( webgpuUrl );

// The fixture is three.js at the pinned commit (5f610f5); another revision's
// output is not a fixture.
if ( THREE.REVISION !== '187dev' ) throw new Error( `expected three.js r187dev, ${ threeDir } is r${ THREE.REVISION }` );

const temporary = fs.mkdtempSync( path.join( os.tmpdir(), 'three-rs-csm-' ) );
for ( const [ folder, file ] of [ [ 'csm', 'CSMShadowNode.js' ], [ 'csm', 'CSMFrustum.js' ], [ 'controls', 'OrbitControls.js' ] ] ) {

	const source = fs
		.readFileSync( path.join( threeDir, 'examples/jsm', folder, file ), 'utf8' )
		.replace( /from 'three\/webgpu'/g, `from '${ webgpuUrl }'` )
		.replace( /from 'three\/tsl'/g, `from '${ tslUrl }'` )
		.replace( /from 'three'/g, `from '${ webgpuUrl }'` );
	fs.writeFileSync( path.join( temporary, file ), source );

}

const { CSMShadowNode } = await import( pathToFileURL( path.join( temporary, 'CSMShadowNode.js' ) ).href );
const { OrbitControls } = await import( pathToFileURL( path.join( temporary, 'OrbitControls.js' ) ).href );
fs.rmSync( temporary, { recursive: true, force: true } );

function webgpu( camera ) {

	camera.coordinateSystem = THREE.WebGPUCoordinateSystem;
	camera.updateProjectionMatrix();
	camera.updateMatrixWorld();
	return camera;

}

const vertices = ( frustum ) => [ ...frustum.vertices.near, ...frustum.vertices.far ].flatMap( ( v ) => v.toArray() );

// `light` is set up the way the scenario's page sets it up; `data` is the
// node's constructor data plus `fade`, which the node reads from a field.
function fit( camera, light, data, fade ) {

	const scene = new THREE.Scene();
	scene.add( light );
	scene.updateMatrixWorld();

	const csm = new CSMShadowNode( light, data );
	csm.fade = fade === true;
	light.shadow.shadowNode = csm;

	csm._init( { camera, renderer: { coordinateSystem: THREE.WebGPUCoordinateSystem, reversedDepthBuffer: false } } );
	csm.updateBefore();

	const cascades = [];
	for ( let i = 0; i < csm.lights.length; i ++ ) {

		const lwLight = csm.lights[ i ];
		const shadow = lwLight.shadow;
		const c = shadow.camera;

		// `ShadowNode.setupShadow()`, then `ShadowNode.renderShadow()`.
		c.coordinateSystem = camera.coordinateSystem;
		c.updateProjectionMatrix();
		shadow.updateMatrices( lwLight );

		cascades.push( {
			bias: shadow.bias,
			frustum: [ c.left, c.right, c.top, c.bottom, c.near, c.far ],
			light: [ ...lwLight.position.toArray(), ...lwLight.target.position.toArray() ],
			position: c.position.toArray(),
			quaternion: c.quaternion.toArray(),
			matrix: shadow.matrix.toArray()
		} );

	}

	return {
		breaks: csm.breaks.slice(),
		ranges: csm._cascades.flatMap( ( v ) => v.toArray() ),
		main: vertices( csm.mainFrustum ),
		frustums: csm.frustums.map( vertices ),
		cascades
	};

}

function directional( color, intensity, position, settings ) {

	const light = new THREE.DirectionalLight( color, intensity );
	light.castShadow = true;
	const s = light.shadow;
	s.mapSize.width = settings.mapSize[ 0 ];
	s.mapSize.height = settings.mapSize[ 1 ];
	s.camera.near = settings.near;
	s.camera.far = settings.far;
	s.camera.top = settings.extent;
	s.camera.bottom = - settings.extent;
	s.camera.left = - settings.extent;
	s.camera.right = settings.extent;
	if ( settings.bias !== undefined ) s.bias = settings.bias;
	light.position.copy( position );
	return light;

}

const scenarios = {};

// 1. The page's own frame: `webgpu_shadowmap_csm` at its GUI defaults, the
// camera aimed through the page's `OrbitControls` (`maxPolarAngle` PI / 2,
// `update()` once).
{

	const camera = new THREE.PerspectiveCamera( 70, 800 / 500, 0.1, 5000 );
	const controls = new OrbitControls( camera );
	controls.maxPolarAngle = Math.PI / 2;
	camera.position.set( 60, 60, 0 );
	controls.target = new THREE.Vector3( - 100, 10, 0 );
	controls.update();
	webgpu( camera );
	const light = directional( 0xffffff, 3.0, new THREE.Vector3( - 1, - 1, - 1 ).normalize().multiplyScalar( - 200 ), { mapSize: [ 2048, 2048 ], near: 1, far: 2000, extent: 1000 } );
	scenarios.page = fit( camera, light, { cascades: 4, maxFar: 1000, mode: 'practical' } );

}

// 2. Three uniform cascades, a biased shadow (the bias grows per cascade), a
// narrower light margin, a light from another side, `fade` widening the
// shadow bounds, and a view camera whose far is nearer than `maxFar`.
{

	const camera = new THREE.PerspectiveCamera( 50, 1.5, 0.5, 400 );
	camera.position.set( 12.5, 7.25, - 30 );
	camera.lookAt( - 40, 2, 25 );
	webgpu( camera );
	const light = directional( 0xffffff, 1.0, new THREE.Vector3( 0.4, 1.2, - 0.7 ).multiplyScalar( 100 ), { mapSize: [ 1024, 1024 ], near: 0.5, far: 800, extent: 300, bias: - 0.0005 } );
	scenarios.uniform = fit( camera, light, { cascades: 3, maxFar: 600, mode: 'uniform', lightMargin: 50 }, true );

}

// 3. Logarithmic splits through an orthographic view camera (the far corners
// are clamped in z only), a non-square map, the default `maxFar`.
{

	const camera = new THREE.OrthographicCamera( - 40, 40, 25, - 25, 0.1, 300 );
	camera.position.set( 30, 50, 60 );
	camera.lookAt( 0, 0, 0 );
	webgpu( camera );
	const light = directional( 0xffffff, 2.0, new THREE.Vector3( - 30, 80, 10 ), { mapSize: [ 1024, 512 ], near: 1, far: 500, extent: 200 } );
	scenarios.logarithmic = fit( camera, light, { cascades: 5, mode: 'logarithmic' } );

}

// 4. A custom split callback (the same breaks the Rust test's callback
// pushes), two cascades, a light straight overhead (the light-space `up`
// is then parallel to the light, which `Matrix4.lookAt()` nudges).
{

	const camera = new THREE.PerspectiveCamera( 75, 1, 1, 2000 );
	camera.position.set( 0, 25, 40 );
	camera.lookAt( 10, 0, - 10 );
	webgpu( camera );
	const light = directional( 0xffffff, 1.0, new THREE.Vector3( 0, 150, 0 ), { mapSize: [ 512, 512 ], near: 1, far: 400, extent: 100 } );
	const customSplitsCallback = ( amount, near, far, target ) => {

		for ( let i = 1; i < amount; i ++ ) target.push( ( near + ( far - near ) * ( i / amount ) ** 2 ) / far );
		target.push( 1 );

	};

	scenarios.custom = fit( camera, light, { cascades: 2, maxFar: 250, mode: 'custom', customSplitsCallback } );

}

// One field per line, so a diff of a regenerated fixture reads field by field.
function format( scenarios ) {

	const blocks = Object.entries( scenarios ).map( ( [ name, s ] ) => {

		const fields = [
			`\t\t"breaks": ${ JSON.stringify( s.breaks ) }`,
			`\t\t"ranges": ${ JSON.stringify( s.ranges ) }`,
			`\t\t"main": ${ JSON.stringify( s.main ) }`,
			`\t\t"frustums": [\n${ s.frustums.map( ( f ) => `\t\t\t${ JSON.stringify( f ) }` ).join( ',\n' ) }\n\t\t]`,
			`\t\t"cascades": [\n${ s.cascades.map( ( c ) => `\t\t\t${ JSON.stringify( c ) }` ).join( ',\n' ) }\n\t\t]`
		];
		return `\t${ JSON.stringify( name ) }: {\n${ fields.join( ',\n' ) }\n\t}`;

	} );
	return `{\n${ blocks.join( ',\n' ) }\n}\n`;

}

fs.writeFileSync( fixture, format( scenarios ) );
console.log( `wrote ${ fixture }` );

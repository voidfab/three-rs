// Runs three.js' own `TextureHelper` (examples/jsm/helpers/TextureHelperGPU.js)
// under node and writes what it builds into
// `tests/fixtures/texture_helper.json`, which `tests/addons_texture_helper.rs`
// replays the Rust port against.
//
//   node tools/texture_helper_reference.mjs [three.js checkout] [output]
//
// The checkout defaults to $THREE_JS_DIR, then ~/src/vendor/three.js, as
// `three_rs::testing::three_js_dir()` does. The output defaults to the
// committed fixture; the Rust test passes a scratch path instead, to check
// the fixture is still what three.js does.
//
// # What is recorded
//
// One scenario per texture class the helper branches on, each the merged
// geometry's arrays in full (`position`, `normal`, `uvw`, the index), its
// draw groups, and the material's `side`, `transparent` and alpha:
//
// - `array`: a 4 x 2 `DataArrayTexture` of 3 layers in a 10 x 10 x 5.45 box
//   (`webgpu_rendertarget_2d-array_3d`'s helper size, 109 / 20 deep): three
//   slices, each `w` its layer index;
// - `volume`: a 4 x 2 `Data3DTexture` of 3 slices in the same box: each `w`
//   its slice's place in `0..1`;
// - `array_flip`: the array texture with `flipY` set, so `v` is not flipped;
// - `deep`: a 109-layer array texture, the page's, whose alpha is
//   `max( 1 / 109, 0.25 )`;
// - `plain`: a 2D `DataTexture`, one slice at `w` 1 and alpha 1;
// - `cube`: a `CubeTexture`, a box whose `uvw` is each corner's direction.
//
// The Rust side builds the same textures from the same literals, so the two
// must stay in step: change one, change the other.
//
// # Imports
//
// TextureHelperGPU.js imports `three/webgpu`, `three/tsl` and
// `../utils/BufferGeometryUtils.js`; node cannot resolve the bare specifiers
// out of a checkout, so the helper and BufferGeometryUtils are copied to a
// temporary folder with the specifiers rewritten to the checkout's builds.
// Nothing in the checkout is modified.

import * as fs from 'fs';
import * as os from 'os';
import * as path from 'path';
import { fileURLToPath, pathToFileURL } from 'url';

const here = path.dirname( fileURLToPath( import.meta.url ) );
const threeDir = process.argv[ 2 ] || process.env.THREE_JS_DIR || path.join( os.homedir(), 'src/vendor/three.js' );
const fixture = process.argv[ 3 ] || path.join( here, '../tests/fixtures/texture_helper.json' );

const webgpuUrl = pathToFileURL( path.join( threeDir, 'build/three.webgpu.js' ) ).href;
const tslUrl = pathToFileURL( path.join( threeDir, 'build/three.tsl.js' ) ).href;
const THREE = await import( webgpuUrl );

// The fixture is three.js at the pinned commit (5f610f5); another revision's
// output is not a fixture.
if ( THREE.REVISION !== '187dev' ) throw new Error( `expected three.js r187dev, ${ threeDir } is r${ THREE.REVISION }` );

const temporary = fs.mkdtempSync( path.join( os.tmpdir(), 'three-rs-texture-helper-' ) );
fs.mkdirSync( path.join( temporary, 'helpers' ) );
fs.mkdirSync( path.join( temporary, 'utils' ) );
let utils = fs.readFileSync( path.join( threeDir, 'examples/jsm/utils/BufferGeometryUtils.js' ), 'utf8' );
utils = utils.replace( /from 'three'/g, `from '${ webgpuUrl }'` );
fs.writeFileSync( path.join( temporary, 'utils/BufferGeometryUtils.js' ), utils );
let helper = fs.readFileSync( path.join( threeDir, 'examples/jsm/helpers/TextureHelperGPU.js' ), 'utf8' );
helper = helper.replace( /from 'three\/webgpu'/g, `from '${ webgpuUrl }'` ).replace( /from 'three\/tsl'/g, `from '${ tslUrl }'` );
fs.writeFileSync( path.join( temporary, 'helpers/TextureHelperGPU.js' ), helper );

const { TextureHelper } = await import( pathToFileURL( path.join( temporary, 'helpers/TextureHelperGPU.js' ) ).href );
fs.rmSync( temporary, { recursive: true, force: true } );

const array = ( layers, flipY = false ) => {

	const texture = new THREE.DataArrayTexture( new Uint8Array( 4 * 2 * layers ), 4, 2, layers );
	texture.flipY = flipY;
	return texture;

};

const scenarios = {
	array: [ array( 3 ), 10, 10, 109 / 20 ],
	volume: [ new THREE.Data3DTexture( new Uint8Array( 4 * 2 * 3 ), 4, 2, 3 ), 10, 10, 109 / 20 ],
	array_flip: [ array( 3, true ), 10, 10, 109 / 20 ],
	deep: [ array( 109 ), 10, 10, 109 / 20 ],
	plain: [ new THREE.DataTexture( new Uint8Array( 4 * 2 * 4 ), 4, 2 ), 2, 3, 1 ],
	cube: [ new THREE.CubeTexture(), 2, 3, 4 ],
};

// `material.colorNode = vec4( colorNode.rgb, alphaNode )`: a `JoinNode`
// (under the intent `VarNode` TSL wraps a constructor's result in) whose last
// part is `float( getAlpha( texture ) )`, a `ConstNode`.
const alphaOf = ( node ) => {

	while ( node.isVarNode ) node = node.node;
	const parts = node.nodes;
	if ( ! Array.isArray( parts ) ) throw new Error( 'the helper\'s colorNode is not a vec4 join' );
	let alpha = parts[ parts.length - 1 ];
	while ( alpha.isVarNode || alpha.isConvertNode ) alpha = alpha.node;
	const value = alpha.value;
	if ( typeof value !== 'number' ) throw new Error( 'the helper\'s alpha is not a constant' );
	return value;

};

const out = {};
for ( const [ name, [ texture, width, height, depth ] ] of Object.entries( scenarios ) ) {

	const mesh = new TextureHelper( texture, width, height, depth );
	const geometry = mesh.geometry;
	const attributes = {};
	for ( const [ key, attribute ] of Object.entries( geometry.attributes ) ) {

		attributes[ key ] = { itemSize: attribute.itemSize, array: Array.from( attribute.array ) };

	}

	out[ name ] = {
		attributes,
		index: geometry.index ? Array.from( geometry.index.array ) : null,
		groups: geometry.groups,
		side: mesh.material.side,
		transparent: mesh.material.transparent,
		name: mesh.material.name,
		type: mesh.type,
		alpha: alphaOf( mesh.material.colorNode ),
	};

}

fs.writeFileSync( fixture, JSON.stringify( out ) + '\n' );
console.log( `wrote ${ Object.keys( out ).length } scenarios to ${ fixture }` );

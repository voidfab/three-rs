// Runs three.js' own `TreeGenerator` (examples/jsm/generators/TreeGenerator.js)
// and `MathUtils.seededRandom` under node and writes what they produce into
// `tests/fixtures/tree_generator.json`, which `tests/addons_tree_generator.rs`
// replays the Rust port against.
//
//   node tools/tree_generator_reference.mjs [three.js checkout] [output]
//
// The checkout defaults to $THREE_JS_DIR, then ~/src/vendor/three.js, as
// `three_rs::testing::three_js_dir()` does. The output defaults to the
// committed fixture; the Rust test passes a scratch path instead, to check
// the fixture is still what three.js does.
//
// # What is recorded
//
// One scenario per generator configuration: three.js' defaults, and the ten
// trees `webgpu_custom_fog_scattering` grows (the page's builder chain, with
// `seed`, `trunkLength`, `trunkRadius`, `children` and `trunkClear` changed
// per tree on the same generator, as the page does). A tree's geometry is
// thousands of vertices, so each scenario keeps the counts, the index array's
// type, exact sums of the index array and of both float arrays, the first 60
// values of each array and every 37th value after that. Any change to the
// skeleton (a branch more or less, a ring moved) moves the counts or the sums;
// the samples say where.
//
// `seededRandom` is recorded as the page calls it: `seededRandom( 25 )` once,
// then 200 calls with no argument.
//
// # No WebGPU
//
// The generator's module imports `MeshStandardNodeMaterial` from
// `three/webgpu` and five TSL functions from `three/tsl` for
// `createTreeMaterial()`, which the geometry does not touch. Node cannot
// resolve the bare specifiers out of a checkout, so the file is copied to a
// temporary one with `'three'` rewritten to the checkout's ES build and the
// two material imports replaced by stubs; every generator here is given a
// material, so the stubs are never called. Nothing in the checkout is
// modified.

import * as fs from 'fs';
import * as os from 'os';
import * as path from 'path';
import { fileURLToPath, pathToFileURL } from 'url';

const here = path.dirname( fileURLToPath( import.meta.url ) );
const threeDir = process.argv[ 2 ] || process.env.THREE_JS_DIR || path.join( os.homedir(), 'src/vendor/three.js' );
const fixture = process.argv[ 3 ] || path.join( here, '../tests/fixtures/tree_generator.json' );

const buildUrl = pathToFileURL( path.join( threeDir, 'build/three.module.js' ) ).href;
const THREE = await import( buildUrl );

// The fixture is three.js at the pinned commit (5f610f5); another revision's
// output is not a fixture.
if ( THREE.REVISION !== '187dev' ) throw new Error( `expected three.js r187dev, ${ threeDir } is r${ THREE.REVISION }` );

const stubs = [
	'const MeshStandardNodeMaterial = class { constructor() { throw new Error( "stub" ); } };',
	'const color = null, float = null, mx_fractal_noise_float = null, positionLocal = null, vec3 = null;'
].join( '\n' );

let source = fs.readFileSync( path.join( threeDir, 'examples/jsm/generators/TreeGenerator.js' ), 'utf8' );
source = source
	.replace( /import \{ MeshStandardNodeMaterial \} from 'three\/webgpu';/, '' )
	.replace( /import \{[^}]*\} from 'three\/tsl';/, stubs )
	.replace( /from 'three'/g, `from '${ buildUrl }'` );
if ( source.includes( 'three/webgpu' ) || source.includes( 'three/tsl' ) ) throw new Error( 'TreeGenerator.js imports changed' );

const temporary = fs.mkdtempSync( path.join( os.tmpdir(), 'three-rs-tree-generator-' ) );
fs.writeFileSync( path.join( temporary, 'TreeGenerator.js' ), source );

const { TreeGenerator } = await import( pathToFileURL( path.join( temporary, 'TreeGenerator.js' ) ).href );
fs.rmSync( temporary, { recursive: true, force: true } );

const HEAD = 60;
const STRIDE = 37;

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

function record( mesh ) {

	const geometry = mesh.geometry;
	const position = geometry.getAttribute( 'position' ).array;
	const normal = geometry.getAttribute( 'normal' ).array;
	const index = geometry.index.array;

	return {
		name: mesh.name,
		vertexCount: position.length / 3,
		indexCount: index.length,
		indexType: index.constructor.name,
		indexSum: sum( index ),
		positionSum: sum( position ),
		normalSum: sum( normal ),
		position: sample( position ),
		normal: sample( normal ),
		index: sample( index )
	};

}

const material = { isMaterial: true };
const out = {};

out.defaults = record( new TreeGenerator( material ).build() );

// webgpu_custom_fog_scattering's generator, verbatim.
const generator = new TreeGenerator( material )
	.setTaper( 0.94 )
	.setTaperCurve( 0.85 )
	.setLevels( 5 )
	.setBranchAngle( [ 62, 46, 38, 32 ] )
	.setAngleVariance( 24 )
	.setLengthRatio( 0.62 )
	.setLengthVariance( 0.3 )
	.setBranchLengthFalloff( 0.45 )
	.setMinLength( 0.04 )
	.setDroop( 0.08 )
	.setUpPull( 0.18 )
	.setGnarl( [ 0.045, 0.13, 0.2, 0.26, 0.3 ] )
	.setSectionLength( 0.26 )
	.setRadialSegments( 7 )
	.setRadiusExponent( 2 )
	.setMinRadius( 0.0007 )
	.setRootFlare( 0.5 )
	.setFlareFrac( 0.12 )
	.setChildStart( 0.22 );

for ( let v = 0; v < 10; v ++ ) {

	const mesh = generator
		.setSeed( v + 1 )
		.setTrunkLength( 3.4 + v * 0.16 )
		.setTrunkRadius( 0.065 + v * 0.004 )
		.setChildren( [ 7 + v % 3, 4, 3, 1 ] )
		.setTrunkClear( 0.38 + ( v % 4 ) * 0.05 )
		.build();

	out[ `page_v${ v }` ] = record( mesh );

}

const random = [ THREE.MathUtils.seededRandom( 25 ) ];
for ( let i = 0; i < 200; i ++ ) random.push( THREE.MathUtils.seededRandom() );
out.seededRandom = random;

fs.writeFileSync( fixture, JSON.stringify( out ) + '\n' );
console.log( `wrote ${ fixture }` );

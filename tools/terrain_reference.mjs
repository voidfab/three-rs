// Runs three.js' own `TerrainGenerator` and `ForestGenerator`
// (examples/jsm/generators/) under node and writes what they produce into
// `tests/fixtures/terrain_generator.json`, which
// `tests/addons_terrain_generator.rs` replays the Rust port against.
//
//   node tools/terrain_reference.mjs [three.js checkout] [output]
//
// The checkout defaults to $THREE_JS_DIR, then ~/src/vendor/three.js, as
// `three_rs::testing::three_js_dir()` does. The output defaults to the
// committed fixture; the Rust test passes a scratch path instead, to check
// the fixture is still what three.js does.
//
// # What is recorded
//
// Three scenarios: a small terrain (`segments: 48`) with a small forest on
// it, for every value of the bake; three's defaults (`segments: 192`); and
// `webgpu_custom_fog`'s terrain (`size: 900`, `segments: 512`) with its
// forest of 500 000 trees. Each array keeps its length, an exact sum, the
// first 60 values and about 400 evenly strided values after that, so the
// half-million-tree forest stays small (the test reads the sampled indices
// from the fixture). The terrain also keeps `minY` and `maxY`, the forest its
// `mesh.count` and its blob geometry, and each scenario 64 `sampleHeight` /
// `sampleSlope` probes.
//
// # No WebGPU
//
// The generators import `MeshStandardNodeMaterial` from `three/webgpu` and
// their TSL from `three/tsl` for the materials, which the bake does not
// read. Node cannot resolve the bare specifiers out of a checkout, so the
// files are copied to a temporary folder with `'three'` rewritten to the
// checkout's ES build and the two material imports replaced by one inert
// stub that accepts any call, construction or property. Nothing in the
// checkout is modified.

import * as fs from 'fs';
import * as os from 'os';
import * as path from 'path';
import { fileURLToPath, pathToFileURL } from 'url';

const here = path.dirname( fileURLToPath( import.meta.url ) );
const threeDir = process.argv[ 2 ] || process.env.THREE_JS_DIR || path.join( os.homedir(), 'src/vendor/three.js' );
const fixture = process.argv[ 3 ] || path.join( here, '../tests/fixtures/terrain_generator.json' );

const buildUrl = pathToFileURL( path.join( threeDir, 'build/three.module.js' ) ).href;
const THREE = await import( buildUrl );

// The fixture is three.js at the pinned commit (5f610f5); another revision's
// output is not a fixture.
if ( THREE.REVISION !== '187dev' ) throw new Error( `expected three.js r187dev, ${ threeDir } is r${ THREE.REVISION }` );

// Every name the two files import from `three/webgpu` and `three/tsl`, bound
// to a stub that answers any use with itself.
const stub = [
	'const __stub = new Proxy( function () {}, {',
	'	get: ( target, key ) => key === Symbol.toPrimitive ? () => 0 : __stub,',
	'	set: () => true,',
	'	apply: () => __stub,',
	'	construct: () => __stub',
	'} );'
].join( '\n' );

function stubbed( names ) {

	return names.split( ',' ).map( ( n ) => n.trim() ).filter( ( n ) => n ).map( ( n ) => `const ${ n } = __stub;` ).join( '\n' );

}

const temporary = fs.mkdtempSync( path.join( os.tmpdir(), 'three-rs-terrain-generator-' ) );
fs.mkdirSync( path.join( temporary, 'generators' ) );
fs.mkdirSync( path.join( temporary, 'math' ) );
fs.mkdirSync( path.join( temporary, 'utils' ) );

function copy( relative, generator ) {

	let source = fs.readFileSync( path.join( threeDir, 'examples/jsm', relative ), 'utf8' );
	if ( generator ) {

		let tsl = '';
		source = source
			.replace( /import \{ MeshStandardNodeMaterial \} from 'three\/webgpu';/, '' )
			.replace( /import \{([^}]*)\} from 'three\/tsl';/, ( _, names ) => {

				tsl = names;
				return '';

			} );
		source = stub + '\nconst MeshStandardNodeMaterial = __stub;\n' + stubbed( tsl ) + '\n' + source;

	}

	source = source.replace( /from 'three'/g, `from '${ buildUrl }'` );
	if ( source.includes( 'three/webgpu' ) || source.includes( 'three/tsl' ) ) throw new Error( `${ relative } imports changed` );
	fs.writeFileSync( path.join( temporary, relative ), source );

}

copy( 'generators/TerrainGenerator.js', true );
copy( 'generators/ForestGenerator.js', true );
copy( 'math/ImprovedNoise.js', false );
copy( 'utils/BufferGeometryUtils.js', false );

const { TerrainGenerator } = await import( pathToFileURL( path.join( temporary, 'generators/TerrainGenerator.js' ) ).href );
const { ForestGenerator } = await import( pathToFileURL( path.join( temporary, 'generators/ForestGenerator.js' ) ).href );
fs.rmSync( temporary, { recursive: true, force: true } );

const HEAD = 60;

function sample( array, stride ) {

	const out = [];
	for ( let i = 0; i < array.length; i ++ ) {

		if ( i < HEAD || ( i - HEAD ) % stride === 0 ) out.push( [ i, array[ i ] ] );

	}

	return out;

}

function sum( array ) {

	let s = 0;
	for ( let i = 0; i < array.length; i ++ ) s += array[ i ];
	return s;

}

function summary( array ) {

	// about 400 samples past the head, however long the array
	const stride = Math.max( 37, Math.ceil( array.length / 400 ) );
	return { length: array.length, sum: sum( array ), samples: sample( array, stride ) };

}

function recordTerrain( terrain, group ) {

	const geometry = group.children[ 0 ].geometry;
	const size = terrain.parameters.size;
	const probes = [];
	for ( let i = 0; i < 64; i ++ ) {

		// a fixed spiral over the patch, out past its edge to exercise the clamp
		const r = ( i / 63 ) * size * 0.56;
		const x = Math.cos( i * 2.39996 ) * r;
		const z = Math.sin( i * 2.39996 ) * r;
		probes.push( [ x, z, terrain.sampleHeight( x, z ), terrain.sampleSlope( x, z ) ] );

	}

	return {
		name: group.name,
		meshName: group.children[ 0 ].name,
		castShadow: group.children[ 0 ].castShadow,
		receiveShadow: group.children[ 0 ].receiveShadow,
		gridSize: terrain.gridSize,
		minY: terrain.minY,
		maxY: terrain.maxY,
		heights: summary( terrain.heights ),
		position: summary( geometry.getAttribute( 'position' ).array ),
		normal: summary( geometry.getAttribute( 'normal' ).array ),
		indexType: geometry.index.array.constructor.name,
		index: summary( geometry.index.array ),
		probes
	};

}

function recordForest( forest, group ) {

	const mesh = group.children[ 0 ];
	const geometry = mesh.geometry;
	return {
		name: group.name,
		instances: mesh.instanceMatrix.count,
		count: mesh.count,
		castShadow: mesh.castShadow,
		receiveShadow: mesh.receiveShadow,
		matrices: summary( mesh.instanceMatrix.array.subarray( 0, mesh.count * 16 ) ),
		cull: summary( geometry.getAttribute( 'cull' ).array ),
		region: summary( geometry.getAttribute( 'region' ).array ),
		blob: {
			position: summary( geometry.getAttribute( 'position' ).array ),
			normal: summary( geometry.getAttribute( 'normal' ).array ),
			ao: summary( geometry.getAttribute( 'ao' ).array ),
			indexType: geometry.index.array.constructor.name,
			index: summary( geometry.index.array )
		}
	};

}

const out = {};

{

	const terrain = new TerrainGenerator( { seed: 7, size: 120, segments: 48 } );
	const group = terrain.build();
	out.small = recordTerrain( terrain, group );
	const forest = new ForestGenerator( { seed: 3, count: 400, detail: 1 } );
	out.smallForest = recordForest( forest, forest.build( terrain ) );

}

{

	const terrain = new TerrainGenerator();
	out.defaults = recordTerrain( terrain, terrain.build() );

}

{

	// webgpu_custom_fog's terrain and forest, verbatim.
	const terrain = new TerrainGenerator( {
		seed: 1,
		size: 900,
		segments: 512,
		frequency: 0.0065,
		heightScale: 150,
		erosion: 0.7,
		valleyBias: 1.2
	} );
	out.page = recordTerrain( terrain, terrain.build() );
	const forest = new ForestGenerator( { count: 500000, castShadow: true } );
	out.pageForest = recordForest( forest, forest.build( terrain ) );

}

fs.writeFileSync( fixture, JSON.stringify( out ) + '\n' );
console.log( `wrote ${ fixture }` );

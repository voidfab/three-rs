// Runs three.js' own `SkyscraperGenerator` (examples/jsm/generators/city/SkyscraperGenerator.js)
// and `pickBuildingColor` under node and writes what they produce into
// `tests/fixtures/skyscraper_generator.json`, which
// `tests/addons_skyscraper_generator.rs` replays the Rust port against.
//
//   node tools/skyscraper_generator_reference.mjs [three.js checkout] [output]
//
// The checkout defaults to $THREE_JS_DIR, then ~/src/vendor/three.js, as
// `three_rs::testing::three_js_dir()` does. The output defaults to the
// committed fixture; the Rust test passes a scratch path instead, to check
// the fixture is still what three.js does.
//
// # What is recorded
//
// One scenario per tower: `webgpu_generator_building`'s (seed 7 and the page's
// eight parameters), three.js' defaults (seed 35), the first seeds from 1 up
// whose seeded style takes the grand arcade rather than storefronts (so the
// arched base, its swept reveals and the dark plane behind them are covered),
// and a handful of plain seeds over three.js' other defaults. A tower is
// hundreds of thousands of vertices, so each keeps its vertex count, the exact
// sum of each of its six attributes (`position`, `normal`, `uv`, `partId`,
// `roomCenter`, `roomSize`), the first 60 values of each and every 1999th
// after that, the vertex count of each `partId`, and the bounding sphere the
// bake computes. Any change to the layout (a bay, a floor, a pier more or
// less) moves the counts or the sums; the samples say where.
//
// `pickBuildingColor` is recorded for seeds 0 to 100, the page's slider.
//
// # No WebGPU
//
// The module imports `MeshStandardNodeMaterial` from `three/webgpu` and
// twenty-eight TSL functions from `three/tsl` for `createSkyscraperMaterial()`
// and its interior shaders, which the geometry does not touch; its
// `CityGeneratorUtils.js` imports two more for `bumpNormal()`. Node cannot
// resolve the bare specifiers out of a checkout, so both files and the
// `BufferGeometryUtils.js` they import are copied into a temporary tree of the
// same shape with `'three'` rewritten to the checkout's ES build and the TSL
// imports replaced by stubs (`Fn()` returns an object whose `setLayout()`
// returns itself, since three module-level shaders are wrapped at import);
// every generator here is given a material, so nothing else is called.
// Nothing in the checkout is modified.

import * as fs from 'fs';
import * as os from 'os';
import * as path from 'path';
import { fileURLToPath, pathToFileURL } from 'url';

const here = path.dirname( fileURLToPath( import.meta.url ) );
const threeDir = process.argv[ 2 ] || process.env.THREE_JS_DIR || path.join( os.homedir(), 'src/vendor/three.js' );
const fixture = process.argv[ 3 ] || path.join( here, '../tests/fixtures/skyscraper_generator.json' );

const buildUrl = pathToFileURL( path.join( threeDir, 'build/three.module.js' ) ).href;
const THREE = await import( buildUrl );

// The fixture is three.js at the pinned commit (5f610f5); another revision's
// output is not a fixture.
if ( THREE.REVISION !== '187dev' ) throw new Error( `expected three.js r187dev, ${ threeDir } is r${ THREE.REVISION }` );

// `import { a, b as c } from 'three/tsl';` becomes `const a = null, c = null;`,
// with `Fn` a stub whose result takes `.setLayout()`.
function stubTsl( source, file ) {

	return source.replace( /import \{([^}]*)\} from 'three\/tsl';/, ( _, names ) => {

		const locals = names.split( ',' ).map( ( n ) => n.trim() ).filter( Boolean ).map( ( n ) => n.split( /\s+as\s+/ ).pop() );
		if ( locals.length === 0 ) throw new Error( `${ file }: empty three/tsl import` );
		const lines = locals.map( ( n ) => n === 'Fn'
			? 'const Fn = () => ( { setLayout() { return this; } } );'
			: `const ${ n } = null;` );
		return lines.join( '\n' );

	} );

}

function copy( rel, out, edit = ( s ) => s ) {

	let source = fs.readFileSync( path.join( threeDir, 'examples/jsm', rel ), 'utf8' );
	source = edit( source ).replace( /from 'three'/g, `from '${ buildUrl }'` );
	if ( source.includes( 'three/webgpu' ) || source.includes( 'three/tsl' ) ) throw new Error( `${ rel }: its imports changed` );
	const dst = path.join( out, rel );
	fs.mkdirSync( path.dirname( dst ), { recursive: true } );
	fs.writeFileSync( dst, source );
	return dst;

}

const temporary = fs.mkdtempSync( path.join( os.tmpdir(), 'three-rs-skyscraper-generator-' ) );

copy( 'utils/BufferGeometryUtils.js', temporary );
copy( 'generators/city/CityGeneratorUtils.js', temporary, ( s ) => stubTsl( s, 'CityGeneratorUtils.js' ) );
const entry = copy( 'generators/city/SkyscraperGenerator.js', temporary, ( s ) => stubTsl(
	s.replace( /import \{ MeshStandardNodeMaterial \} from 'three\/webgpu';/, 'const MeshStandardNodeMaterial = class { constructor() { throw new Error( "stub" ); } };' ),
	'SkyscraperGenerator.js'
) );

const { SkyscraperGenerator, pickBuildingColor, buildingPalette } = await import( pathToFileURL( entry ).href );
fs.rmSync( temporary, { recursive: true, force: true } );

const HEAD = 60;
const STRIDE = 1999;
const ATTRIBUTES = [ 'position', 'normal', 'uv', 'partId', 'roomCenter', 'roomSize' ];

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
	const out = {
		name: mesh.name,
		indexed: geometry.index !== null,
		vertexCount: geometry.getAttribute( 'position' ).count,
		attributes: {},
		partCounts: {},
		boundingSphere: {
			center: geometry.boundingSphere.center.toArray(),
			radius: geometry.boundingSphere.radius
		}
	};

	for ( const name of ATTRIBUTES ) {

		const attribute = geometry.getAttribute( name );
		out.attributes[ name ] = {
			itemSize: attribute.itemSize,
			length: attribute.array.length,
			sum: sum( attribute.array ),
			samples: sample( attribute.array )
		};

	}

	for ( const id of geometry.getAttribute( 'partId' ).array ) out.partCounts[ id ] = ( out.partCounts[ id ] || 0 ) + 1;

	return out;

}

const material = { isMaterial: true };
const out = { towers: {} };

// webgpu_generator_building's generate(), with the page's parameters.
out.towers.page = record( new SkyscraperGenerator( {
	seed: 7,
	totalHeight: 100,
	footprint: { width: 34, depth: 28 },
	floorHeight: 4,
	bayWidth: 2.6,
	chamferWidth: 5,
	setbackDepth: 1.5
}, material ).build() );

out.towers.defaults = record( new SkyscraperGenerator( {}, material ).build() );

// The arcade replaces every storefront, so an arcade tower has no shop glass
// (partId 6). Two of them, from the lowest seeds that take it.
let arcades = 0;
for ( let seed = 1; seed < 200 && arcades < 2; seed ++ ) {

	const mesh = new SkyscraperGenerator( { seed }, material ).build();
	const ids = mesh.geometry.getAttribute( 'partId' ).array;
	if ( ids.includes( 6 ) ) continue;
	out.towers[ `arcade_seed${ seed }` ] = record( mesh );
	arcades ++;

}

if ( arcades < 2 ) throw new Error( 'no arcade tower below seed 200' );

for ( const seed of [ 1, 2, 3 ] ) {

	if ( out.towers[ `arcade_seed${ seed }` ] ) continue;
	out.towers[ `seed${ seed }` ] = record( new SkyscraperGenerator( { seed }, material ).build() );

}

out.palette = buildingPalette.slice();
out.pickBuildingColor = [];
for ( let seed = 0; seed <= 100; seed ++ ) out.pickBuildingColor.push( pickBuildingColor( seed ) );

fs.writeFileSync( fixture, JSON.stringify( out ) + '\n' );
console.log( `wrote ${ fixture }` );

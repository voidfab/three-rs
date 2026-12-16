// Runs three.js' own `LoftGeometry` (examples/jsm/geometries/LoftGeometry.js)
// under node and writes what it builds into `tests/fixtures/loft_geometry.json`,
// which `tests/addons_loft_geometry.rs` replays the Rust port against.
//
//   node tools/loft_geometry_reference.mjs [three.js checkout] [output]
//
// The checkout defaults to $THREE_JS_DIR, then ~/src/vendor/three.js, as
// `three_rs::testing::three_js_dir()` does. The output defaults to the
// committed fixture; the Rust test passes a scratch path instead, to check
// the fixture is still what three.js does.
//
// # What is recorded
//
// One scenario per input, each geometry's arrays in full (`position`,
// `normal`, `uv`, the index and its type) and its `parameters` flags:
//
// - `doc`: the class's own JSDoc example, eleven 32-point rings of a varying
//   radius, both ends capped;
// - `ribbon`: an open strip of two-point sections (`closed: false`) that
//   twists along a half circle;
// - `star`: ten-point stars that turn and shrink along the loft, capped (the
//   page's twisted star in kind);
// - `xaxis`: rings in the y-z plane stepping along x, wound clockwise, capped,
//   so the caps take the `Math.abs( normal.x ) > 0.9` tangent and reverse the
//   contour;
// - `flat`: two identical rings, so the loft's length is 0 and `u` falls back
//   to `i / ( rows - 1 )`;
// - `point`: a section that is one point repeated, so its length is 0 and `v`
//   falls back to `j / ( pointsPerRow - 1 )`;
// - `one`, `ragged`: fewer than two sections, and sections of two lengths,
//   which three refuses with an empty geometry.
//
// Every scenario is rebuilt from the same literal formulas on the Rust side,
// so the two must stay in step: change one, change the other.
//
// # Imports
//
// LoftGeometry.js imports `three`; node cannot resolve the bare specifier out
// of a checkout, so the file is copied to a temporary one with `'three'`
// rewritten to the checkout's ES build. Nothing in the checkout is modified.

import * as fs from 'fs';
import * as os from 'os';
import * as path from 'path';
import { fileURLToPath, pathToFileURL } from 'url';

const here = path.dirname( fileURLToPath( import.meta.url ) );
const threeDir = process.argv[ 2 ] || process.env.THREE_JS_DIR || path.join( os.homedir(), 'src/vendor/three.js' );
const fixture = process.argv[ 3 ] || path.join( here, '../tests/fixtures/loft_geometry.json' );

const buildUrl = pathToFileURL( path.join( threeDir, 'build/three.module.js' ) ).href;
const THREE = await import( buildUrl );

// The fixture is three.js at the pinned commit (5f610f5); another revision's
// output is not a fixture.
if ( THREE.REVISION !== '187dev' ) throw new Error( `expected three.js r187dev, ${ threeDir } is r${ THREE.REVISION }` );

let source = fs.readFileSync( path.join( threeDir, 'examples/jsm/geometries/LoftGeometry.js' ), 'utf8' );
source = source.replace( /from 'three'/g, `from '${ buildUrl }'` );

const temporary = fs.mkdtempSync( path.join( os.tmpdir(), 'three-rs-loft-geometry-' ) );
fs.writeFileSync( path.join( temporary, 'LoftGeometry.js' ), source );

const { LoftGeometry } = await import( pathToFileURL( path.join( temporary, 'LoftGeometry.js' ) ).href );
fs.rmSync( temporary, { recursive: true, force: true } );

const V = ( x, y, z ) => new THREE.Vector3( x, y, z );

function doc() {

	const sections = [];
	for ( let i = 0; i <= 10; i ++ ) {

		const points = [];
		const radius = 2 + Math.sin( i * 0.8 );
		for ( let j = 0; j < 32; j ++ ) {

			const angle = j / 32 * Math.PI * 2;
			points.push( V( Math.sin( angle ) * radius, i, Math.cos( angle ) * radius ) );

		}

		sections.push( points );

	}

	return new LoftGeometry( sections, { capStart: true, capEnd: true } );

}

function ribbon() {

	const sections = [];
	for ( let i = 0; i < 24; i ++ ) {

		const t = i / 23;
		const twist = t * Math.PI * 2;
		const cx = Math.cos( t * Math.PI ) * 3, cy = t * 4, cz = Math.sin( t * Math.PI ) * 3;
		const dx = Math.cos( twist ) * 0.5, dz = Math.sin( twist ) * 0.5;
		sections.push( [ V( cx - dx, cy, cz - dz ), V( cx + dx, cy, cz + dz ) ] );

	}

	return new LoftGeometry( sections, { closed: false } );

}

function star() {

	const sections = [];
	for ( let i = 0; i < 16; i ++ ) {

		const turn = i * 0.08;
		const scale = 1 - i / 30;
		const points = [];
		for ( let j = 0; j < 10; j ++ ) {

			const angle = j / 10 * Math.PI * 2 + turn;
			const radius = ( j % 2 === 0 ? 1 : 0.45 ) * scale;
			points.push( V( Math.sin( angle ) * radius, i * 0.25, Math.cos( angle ) * radius ) );

		}

		sections.push( points );

	}

	return new LoftGeometry( sections, { capStart: true, capEnd: true } );

}

function xaxis() {

	const sections = [];
	for ( let i = 0; i < 3; i ++ ) {

		const points = [];
		for ( let j = 0; j < 6; j ++ ) {

			const angle = - j / 6 * Math.PI * 2;
			points.push( V( i * 1.5, Math.cos( angle ) * ( 1 + i * 0.2 ), Math.sin( angle ) * ( 1 + i * 0.2 ) ) );

		}

		sections.push( points );

	}

	return new LoftGeometry( sections, { capStart: true, capEnd: true } );

}

function ring( y ) {

	const points = [];
	for ( let j = 0; j < 8; j ++ ) {

		const angle = j / 8 * Math.PI * 2;
		points.push( V( Math.sin( angle ), y, Math.cos( angle ) ) );

	}

	return points;

}

function flat() {

	return new LoftGeometry( [ ring( 0 ), ring( 0 ) ] );

}

function point() {

	const collapsed = [];
	for ( let j = 0; j < 8; j ++ ) collapsed.push( V( 0, 2, 0 ) );
	return new LoftGeometry( [ ring( 0 ), ring( 1 ), collapsed ] );

}

function one() {

	return new LoftGeometry( [ ring( 0 ) ] );

}

function ragged() {

	return new LoftGeometry( [ ring( 0 ), ring( 1 ).slice( 0, 5 ) ] );

}

function record( geometry ) {

	const attribute = ( name ) => {

		const a = geometry.getAttribute( name );
		return a === undefined ? null : Array.from( a.array );

	};

	return {
		type: geometry.type,
		closed: geometry.parameters.closed,
		capStart: geometry.parameters.capStart,
		capEnd: geometry.parameters.capEnd,
		sections: geometry.parameters.sections.length,
		position: attribute( 'position' ),
		normal: attribute( 'normal' ),
		uv: attribute( 'uv' ),
		index: geometry.index === null ? null : Array.from( geometry.index.array ),
		indexType: geometry.index === null ? null : geometry.index.array.constructor.name
	};

}

// The refused inputs print three's own `console.error`; keep them off the
// script's output.
const error = console.error;
console.error = () => {};

const out = {};
for ( const [ name, build ] of Object.entries( { doc, ribbon, star, xaxis, flat, point, one, ragged } ) ) {

	out[ name ] = record( build() );

}

console.error = error;

fs.writeFileSync( fixture, JSON.stringify( out ) + '\n' );
console.log( `wrote ${ fixture }` );

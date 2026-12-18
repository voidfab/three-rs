// Runs three.js' own `MaterialXLoader` (examples/jsm/loaders/MaterialXLoader.js
// and examples/jsm/loaders/materialx/) under node over every document of
// three's `examples/materialx/` and writes what it builds into
// `tests/fixtures/materialx_loader.json`, which `tests/materialx_loader.rs`
// replays the Rust port against.
//
//   node tools/materialx_reference.mjs [three.js checkout] [output]
//
// The checkout defaults to $THREE_JS_DIR, then ~/src/vendor/three.js, as
// `three_rs::testing::three_js_dir()` does. The output defaults to the
// committed fixture; the Rust test passes a scratch path instead, to check
// the fixture is still what three.js does.
//
// # What is recorded
//
// Per document, parsed as `webgpu_loader_materialx` parses it (`uvSpace:
// 'top-left'`, `throwOnErrors: false`, no interface validator): the log at the
// moment `parse()` returns, as `[ code, nodeName ]`, and per material its
// name, `transparent`, `side`, `thickness`, `alphaTest` and every node slot
// the surface mappings write, each as `null`, the number three's
// `getConstNumber()` finds under it, a constant vector's components, or
// `"node"` for anything else.
//
// Textures: node has no `createImageBitmap`, so three's texture loads fail
// after `parse()` returns and their `texture-load-failed` entries are not in
// the recorded log; the Rust test leaves that code out on its side too.
//
// # Imports
//
// The loader imports `three/webgpu` and `three/tsl`; node cannot resolve the
// bare specifiers out of a checkout, so the loader's files are copied to a
// temporary folder with the specifiers rewritten to the checkout's builds.
// node has no `DOMParser` either: a minimal one (elements and attributes, all
// a MaterialX document holds) is installed on `globalThis`. Nothing in the
// checkout is modified.

import * as fs from 'fs';
import * as os from 'os';
import * as path from 'path';
import { fileURLToPath, pathToFileURL } from 'url';

const here = path.dirname( fileURLToPath( import.meta.url ) );
const threeDir = process.argv[ 2 ] || process.env.THREE_JS_DIR || path.join( os.homedir(), 'src/vendor/three.js' );
const fixture = process.argv[ 3 ] || path.join( here, '../tests/fixtures/materialx_loader.json' );

const webgpuUrl = pathToFileURL( path.join( threeDir, 'build/three.webgpu.js' ) ).href;
const tslUrl = pathToFileURL( path.join( threeDir, 'build/three.tsl.js' ) ).href;
const THREE = await import( webgpuUrl );
if ( THREE.REVISION !== '187dev' ) throw new Error( `expected three.js r187dev, ${ threeDir } is r${ THREE.REVISION }` );

// --- a DOMParser for MaterialX ---------------------------------------------

class Element {

	constructor( nodeName, attributes ) {

		this.nodeName = nodeName;
		this.attributes = attributes;
		this.children = [];

	}

	getAttribute( name ) {

		return Object.prototype.hasOwnProperty.call( this.attributes, name ) ? this.attributes[ name ] : null;

	}

}

const decode = ( s ) => s.replace( /&(lt|gt|amp|quot|apos|#x[0-9a-fA-F]+|#[0-9]+);/g, ( _, e ) => {

	if ( e === 'lt' ) return '<';
	if ( e === 'gt' ) return '>';
	if ( e === 'amp' ) return '&';
	if ( e === 'quot' ) return '"';
	if ( e === 'apos' ) return '\'';
	return String.fromCodePoint( e[ 1 ] === 'x' ? parseInt( e.slice( 2 ), 16 ) : parseInt( e.slice( 1 ), 10 ) );

} );

globalThis.DOMParser = class {

	parseFromString( text ) {

		const stripped = text.replace( /<!--[\s\S]*?-->/g, '' ).replace( /<\?[\s\S]*?\?>/g, '' ).replace( /<!DOCTYPE[^>]*>/gi, '' );
		const tag = /<(\/?)([A-Za-z_][\w:.-]*)((?:\s+[\w:.-]+\s*=\s*(?:"[^"]*"|'[^']*'))*)\s*(\/?)>/g;
		const stack = [];
		let root = null;
		for ( const m of stripped.matchAll( tag ) ) {

			const [ , closing, name, attrText, selfClosing ] = m;
			if ( closing ) {

				stack.pop();
				continue;

			}

			const attributes = {};
			for ( const a of attrText.matchAll( /([\w:.-]+)\s*=\s*(?:"([^"]*)"|'([^']*)')/g ) ) {

				attributes[ a[ 1 ] ] = decode( a[ 2 ] ?? a[ 3 ] );

			}

			const element = new Element( name, attributes );
			if ( stack.length ) stack[ stack.length - 1 ].children.push( element );
			else root = element;
			if ( ! selfClosing ) stack.push( element );

		}

		return { documentElement: root };

	}

};

// --- the loader, its specifiers rewritten ----------------------------------

const temporary = fs.mkdtempSync( path.join( os.tmpdir(), 'three-rs-materialx-' ) );
const source = path.join( threeDir, 'examples/jsm/loaders' );
const copy = ( relative ) => {

	const from = path.join( source, relative );
	const to = path.join( temporary, 'loaders', relative );
	if ( fs.statSync( from ).isDirectory() ) {

		fs.mkdirSync( to, { recursive: true } );
		for ( const entry of fs.readdirSync( from ) ) copy( path.join( relative, entry ) );
		return;

	}

	let text = fs.readFileSync( from, 'utf8' );
	text = text.replace( /from 'three\/webgpu'/g, `from '${ webgpuUrl }'` ).replace( /from 'three\/tsl'/g, `from '${ tslUrl }'` );
	fs.writeFileSync( to, text );

};

fs.mkdirSync( path.join( temporary, 'loaders' ), { recursive: true } );
copy( 'MaterialXLoader.js' );
copy( 'materialx' );
// `MaterialXArchive.js` imports `../../libs/fflate.module.js`, which imports nothing.
fs.mkdirSync( path.join( temporary, 'libs' ) );
fs.copyFileSync( path.join( threeDir, 'examples/jsm/libs/fflate.module.js' ), path.join( temporary, 'libs/fflate.module.js' ) );
const { MaterialXLoader } = await import( pathToFileURL( path.join( temporary, 'loaders/MaterialXLoader.js' ) ).href );
fs.rmSync( temporary, { recursive: true, force: true } );

// --- what is recorded -------------------------------------------------------

const SLOTS = [
	'colorNode', 'opacityNode', 'roughnessNode', 'metalnessNode', 'normalNode', 'emissiveNode', 'positionNode',
	'specularIntensityNode', 'specularColorNode', 'iorNode', 'transmissionNode', 'thicknessNode',
	'iridescenceNode', 'iridescenceIORNode', 'iridescenceThicknessNode', 'sheenNode', 'sheenRoughnessNode',
	'clearcoatNode', 'clearcoatRoughnessNode', 'clearcoatNormalNode', 'anisotropyNode', 'dispersionNode',
	'attenuationDistanceNode', 'attenuationColorNode', 'aoNode', 'alphaTestNode',
];

// `getConstNumber()` (MaterialXSurfaceMappings.js), or a constant vector.
const describe = ( node ) => {

	if ( node === null || node === undefined ) return null;
	if ( typeof node === 'number' ) return node;
	let cursor = node;
	const seen = new Set();
	while ( cursor && typeof cursor === 'object' && ! seen.has( cursor ) ) {

		seen.add( cursor );
		const value = cursor.value;
		if ( typeof value === 'number' ) return value;
		if ( value && typeof value === 'object' && typeof value.toArray === 'function' && cursor.isConstNode ) return value.toArray();
		cursor = cursor.node;

	}

	return 'node';

};

const folder = path.join( threeDir, 'examples/materialx' );
const out = {};
for ( const file of fs.readdirSync( folder ).filter( ( f ) => f.endsWith( '.mtlx' ) ).sort() ) {

	const text = fs.readFileSync( path.join( folder, file ), 'utf8' );
	const result = new MaterialXLoader().parse( text, { path: folder + '/', uvSpace: 'top-left', throwOnErrors: false } );
	const materials = Object.entries( result.materials ).map( ( [ name, material ] ) => {

		const slots = {};
		for ( const slot of SLOTS ) slots[ slot ] = describe( material[ slot ] );
		return {
			name,
			type: material.type,
			transparent: material.transparent,
			side: material.side,
			thickness: material.thickness ?? null,
			alphaTest: material.alphaTest,
			slots,
		};

	} );
	out[ file ] = {
		log: result.log.map( ( entry ) => [ entry.code, entry.nodeName ?? null ] ),
		materials,
	};

}

fs.mkdirSync( path.dirname( fixture ), { recursive: true } );
fs.writeFileSync( fixture, JSON.stringify( out, null, '\t' ) + '\n' );
console.log( `wrote ${ Object.keys( out ).length } documents to ${ fixture }` );

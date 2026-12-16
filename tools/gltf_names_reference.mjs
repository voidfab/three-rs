// Runs three.js' own `GLTFLoader` under node over glTF JSON documents and
// prints the names it gives the scene graph, so that `tests/gltf_loader.rs`
// can assert the port's `createUniqueName` order, counters, mesh names and
// `_getNodeRef` instance names are three's.
//
//   node tools/gltf_names_reference.mjs <three.js checkout> < documents.json
//
// stdin is a JSON array of glTF documents (no buffers: every accessor has no
// bufferView, which three fills with zeros). stdout is one JSON array, one
// entry per document:
//
//   { "scenes": [ [ <name>, … ], … ],   every scene's `traverse()` order
//     "nodes": [ <name>, … ] }          `parser.getDependency( 'node', i )`
//
// `nodes` is read after the parse, one index at a time, so a node the parse
// already built is returned from three's cache as it is.
//
// `GLTFLoader` imports from the bare specifier 'three', which node cannot
// resolve out of a checkout, so it (and the two utils it imports) are copied
// to a temporary directory with that specifier rewritten to the checkout's ES
// build, as tools/meshopt_reference.mjs does. Nothing in the checkout is
// modified.

import * as fs from 'fs';
import * as os from 'os';
import * as path from 'path';
import { pathToFileURL } from 'url';

const threeDir = process.argv[ 2 ];
if ( ! threeDir ) {

	console.error( 'usage: gltf_names_reference.mjs <three.js checkout> < documents.json' );
	process.exit( 2 );

}

const buildUrl = pathToFileURL( path.join( threeDir, 'build/three.module.js' ) ).href;

const temporary = fs.mkdtempSync( path.join( os.tmpdir(), 'three-rs-gltf-names-' ) );
for ( const file of [ 'loaders/GLTFLoader.js', 'utils/BufferGeometryUtils.js', 'utils/SkeletonUtils.js' ] ) {

	const source = fs
		.readFileSync( path.join( threeDir, 'examples/jsm', file ), 'utf8' )
		.replace( /from 'three'/g, `from '${ buildUrl }'` );
	fs.mkdirSync( path.join( temporary, path.dirname( file ) ), { recursive: true } );
	fs.writeFileSync( path.join( temporary, file ), source );

}

const { GLTFLoader } = await import( pathToFileURL( path.join( temporary, 'loaders/GLTFLoader.js' ) ).href );
fs.rmSync( temporary, { recursive: true, force: true } );

// Silence the loader's warnings (a skin with no skinning attributes, …): they
// are not what is compared, and stdout carries the JSON.
console.warn = () => {};

const documents = JSON.parse( fs.readFileSync( 0, 'utf8' ) );
const out = [];

for ( const document of documents ) {

	const loader = new GLTFLoader();
	const gltf = await new Promise( ( resolve, reject ) => loader.parse( JSON.stringify( document ), '', resolve, reject ) );

	const scenes = gltf.scenes.map( ( scene ) => {

		const names = [];
		scene.traverse( ( object ) => names.push( object.name ) );
		return names;

	} );

	const nodes = [];
	for ( let i = 0; i < ( document.nodes || [] ).length; i ++ ) {

		nodes.push( ( await gltf.parser.getDependency( 'node', i ) ).name );

	}

	out.push( { scenes, nodes } );

}

process.stdout.write( JSON.stringify( out ), () => process.exit( 0 ) );
await new Promise( () => {} );

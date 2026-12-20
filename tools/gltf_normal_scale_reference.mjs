// Runs three.js' own `GLTFLoader` under node over the DamagedHelmet files of a
// three.js checkout, the plain one and the `EXT_mesh_gpu_instancing` one
// `webgl_loader_gltf_instancing` loads, and prints, as JSON, the
// `normalScale` of every mesh's material by object type and name.
// `tests/gltf_normal_scale.rs` holds the port's loader to it (TRS58).
//
//   node tools/gltf_normal_scale_reference.mjs [three.js checkout]
//
// The checkout defaults to $THREE_JS_DIR, then ~/src/vendor/three.js. Node's
// `fetch` reads no `file:` URL, so each file's external buffers are inlined as
// data URIs before `parse()`; its images are left as they are and fail to
// load, which three's loader survives (the material is built without the
// texture) and which no number here depends on. The loader's import of the
// bare specifier 'three' is rewritten into a temporary copy, as
// tools/gltf_extensions_reference.mjs does; nothing in the checkout changes.

import * as fs from 'fs';
import * as os from 'os';
import * as path from 'path';
import { pathToFileURL } from 'url';

const threeDir = process.argv[ 2 ] || process.env.THREE_JS_DIR || path.join( os.homedir(), 'src/vendor/three.js' );

export const FILES = [
	'examples/models/gltf/DamagedHelmet/glTF/DamagedHelmet.gltf',
	'examples/models/gltf/DamagedHelmet/glTF-instancing/DamagedHelmetGpuInstancing.gltf',
];

const buildUrl = pathToFileURL( path.join( threeDir, 'build/three.module.js' ) ).href;

const temporary = fs.mkdtempSync( path.join( os.tmpdir(), 'three-rs-gltf-normal-scale-' ) );
for ( const file of [ 'loaders/GLTFLoader.js', 'utils/BufferGeometryUtils.js', 'utils/SkeletonUtils.js' ] ) {

	const source = fs
		.readFileSync( path.join( threeDir, 'examples/jsm', file ), 'utf8' )
		.replace( /from 'three'/g, `from '${ buildUrl }'` );
	fs.mkdirSync( path.join( temporary, path.dirname( file ) ), { recursive: true } );
	fs.writeFileSync( path.join( temporary, file ), source );

}

const { GLTFLoader } = await import( pathToFileURL( path.join( temporary, 'loaders/GLTFLoader.js' ) ).href );
fs.rmSync( temporary, { recursive: true, force: true } );

console.warn = () => {};
console.error = () => {};
globalThis.ProgressEvent ??= class ProgressEvent {

	constructor( type, init = {} ) {

		this.type = type;
		Object.assign( this, init );

	}

};
globalThis.self ??= globalThis;

const result = {};
for ( const file of FILES ) {

	const full = path.join( threeDir, file );
	const json = JSON.parse( fs.readFileSync( full, 'utf8' ) );
	for ( const buffer of json.buffers ) {

		const bytes = fs.readFileSync( path.join( path.dirname( full ), buffer.uri ) );
		buffer.uri = 'data:application/octet-stream;base64,' + bytes.toString( 'base64' );

	}

	const gltf = await new Promise( ( resolve, reject ) => new GLTFLoader().parse( JSON.stringify( json ), '', resolve, reject ) );
	const meshes = [];
	gltf.scene.traverse( ( object ) => {

		if ( ! object.isMesh ) return;
		meshes.push( { type: object.type, name: object.name, normalScale: object.material.normalScale.toArray() } );

	} );
	result[ file ] = meshes;

}

console.log( JSON.stringify( result ) );

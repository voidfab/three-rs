// Runs three.js' own `EXRLoader` under node over one `.exr` file and writes
// what its `parse()` returns, so that `tests/exr_loader.rs` can assert the
// Rust loader produces the same texture data, byte for byte.
//
//   node tools/exr_reference.mjs <three.js checkout> <file.exr> <out dir> <half|float>
//
// The last argument is the loader's data type: `half` is the default
// `HalfFloatType` (what `webgpu_materials_matcap` loads its matcap as),
// `float` is `setDataType( FloatType )`.
//
// It writes `<out dir>/texture.json`:
//
//   { "compression": "ZIP_COMPRESSION" | …,
//     "channels": [ { "name": "A", "pixelType": 2 }, … ],
//     "width": w, "height": h,
//     "format": <three.js format constant>, "type": <three.js type constant>,
//     "colorSpace": "srgb-linear", "minFilter": <constant>,
//     "magFilter": <constant>, "generateMipmaps": bool, "flipY": bool,
//     "data": "data.bin" }
//
// and `<out dir>/data.bin`, the returned typed array's raw little-endian
// bytes (`Uint16Array` half floats or `Float32Array` floats).
//
// When `parse()` throws (a compression or layout three's loader does not
// read, or one the port has not taken), `texture.json` is
// `{ "compression": …, "error": <message> }` and there is no `data.bin`: the
// header is read again here, by the same attribute walk, to name the
// compression.
//
// The loader module imports the bare specifier `'three'`, which node cannot
// resolve out of a checkout, so it and fflate are copied to a temporary
// directory with that specifier rewritten to the checkout's ES build.
// Nothing in the checkout is modified.

import * as fs from 'fs';
import * as os from 'os';
import * as path from 'path';
import { pathToFileURL } from 'url';

const [ threeDir, filePath, outDir, kind ] = process.argv.slice( 2 );

if ( ! threeDir || ! filePath || ! outDir || ! [ 'half', 'float' ].includes( kind ) ) {

	console.error( 'usage: exr_reference.mjs <three.js checkout> <file.exr> <out dir> <half|float>' );
	process.exit( 2 );

}

const buildUrl = pathToFileURL( path.join( threeDir, 'build/three.module.js' ) ).href;

const temporary = fs.mkdtempSync( path.join( os.tmpdir(), 'three-rs-exr-' ) );
for ( const file of [ 'loaders/EXRLoader.js', 'libs/fflate.module.js' ] ) {

	const source = fs
		.readFileSync( path.join( threeDir, 'examples/jsm', file ), 'utf8' )
		.replace( /from 'three'/g, `from '${ buildUrl }'` );
	fs.mkdirSync( path.join( temporary, path.dirname( file ) ), { recursive: true } );
	fs.writeFileSync( path.join( temporary, file ), source );

}

let EXRLoader, THREE;
try {

	( { EXRLoader } = await import( pathToFileURL( path.join( temporary, 'loaders/EXRLoader.js' ) ).href ) );
	THREE = await import( buildUrl );

} finally {

	fs.rmSync( temporary, { recursive: true, force: true } );

}

// The compression attribute, read the way `parsePartHeader()` walks the
// attributes: name, type, size, value.
function compressionOf( bytes ) {

	const names = [ 'NO_COMPRESSION', 'RLE_COMPRESSION', 'ZIPS_COMPRESSION', 'ZIP_COMPRESSION',
		'PIZ_COMPRESSION', 'PXR24_COMPRESSION', 'B44_COMPRESSION', 'B44A_COMPRESSION',
		'DWAA_COMPRESSION', 'DWAB_COMPRESSION' ];
	const view = new DataView( bytes.buffer, bytes.byteOffset, bytes.byteLength );
	let offset = 8;
	const cstring = () => {

		let end = offset;
		while ( bytes[ end ] !== 0 ) end ++;
		const s = Buffer.from( bytes.subarray( offset, end ) ).toString( 'latin1' );
		offset = end + 1;
		return s;

	};

	while ( offset < bytes.length ) {

		const name = cstring();
		if ( name === '' ) break;
		const type = cstring();
		const size = view.getUint32( offset, true );
		offset += 4;
		if ( type === 'compression' ) return names[ bytes[ offset ] ];
		offset += size;

	}

	return null;

}

const bytes = fs.readFileSync( filePath );
const buffer = bytes.buffer.slice( bytes.byteOffset, bytes.byteOffset + bytes.byteLength );

const loader = new EXRLoader();
loader.setDataType( kind === 'half' ? THREE.HalfFloatType : THREE.FloatType );

fs.mkdirSync( outDir, { recursive: true } );

let texData;
try {

	texData = loader.parse( buffer );

} catch ( error ) {

	const json = { compression: compressionOf( bytes ), error: String( error && error.message || error ) };
	fs.writeFileSync( path.join( outDir, 'texture.json' ), JSON.stringify( json, null, '\t' ) + '\n' );
	process.exit( 0 );

}

const data = texData.data;
fs.writeFileSync( path.join( outDir, 'data.bin' ), Buffer.from( data.buffer, data.byteOffset, data.byteLength ) );

const json = {
	compression: texData.header.compression,
	channels: texData.header.channels.map( ( c ) => ( { name: c.name, pixelType: c.pixelType } ) ),
	width: texData.width,
	height: texData.height,
	format: texData.format,
	type: texData.type,
	colorSpace: texData.colorSpace,
	minFilter: texData.minFilter,
	magFilter: texData.magFilter,
	generateMipmaps: texData.generateMipmaps,
	flipY: texData.flipY,
	data: 'data.bin',
};

fs.writeFileSync( path.join( outDir, 'texture.json' ), JSON.stringify( json, null, '\t' ) + '\n' );

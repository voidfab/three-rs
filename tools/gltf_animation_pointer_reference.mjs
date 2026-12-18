// Runs three.js' own `GLTFLoader` with the `KHR_animation_pointer` plugin
// three's `webgl_loader_gltf_animation_pointer` page registers
// (`@needle-tools/three-animation-pointer` 1.0.7, MIT, vendored unmodified in
// tools/vendor/three-animation-pointer/) under node over the glTF files
// `tests/gltf_animation_pointer.rs` loads, and writes what it builds into
// `tests/fixtures/gltf_animation_pointer.json`: every clip's tracks (the name
// the plugin gives a pointer, the track type, its values sampled through its
// interpolant) and, through an `AnimationMixer`, what each clip does to the
// nodes, lights and cameras it names and to every mesh's material.
//
//   node tools/gltf_animation_pointer_reference.mjs [three.js checkout] [output]
//
// The checkout defaults to $THREE_JS_DIR, then ~/src/vendor/three.js, as
// `three_rs::testing::three_js_dir()` does. The output defaults to the
// committed fixture; the Rust test passes a scratch path instead.
//
// `GLTFLoader`, its two utils and the plugin import the bare specifier
// 'three', which node cannot resolve out of a checkout, so they are copied to
// a temporary directory with that specifier rewritten to the checkout's ES
// build, as tools/gltf_extensions_reference.mjs does. Nothing in the checkout
// is modified. node has no image decoder, so `createImageBitmap` is stood in
// for by a 1x1 bitmap: textures then exist, as in a browser, which the
// texture-transform pointers (`map.offset`) need. No number here depends on a
// texel.
//
// A boolean track (`KHR_node_visibility`, TRS46) is sampled as numbers, 1 and
// 0, and an object's `visible` is written as it is. The plugin makes its
// boolean values with `Uint8Array.map( v => v > 0 )`, which keeps the array a
// `Uint8Array`, so the track holds 1 and 0 and the mixer sets `visible` to
// those numbers; three's renderers hide an object only when `visible ===
// false`, so in three the animated node never hides. The Rust test reads a
// number here as the boolean the plugin meant (`tests/gltf_animation_pointer.rs`).

import * as fs from 'fs';
import * as os from 'os';
import * as path from 'path';
import { fileURLToPath, pathToFileURL } from 'url';

const root = path.join( path.dirname( fileURLToPath( import.meta.url ) ), '..' );
const threeDir = process.argv[ 2 ] || process.env.THREE_JS_DIR || path.join( os.homedir(), 'src/vendor/three.js' );
const output = process.argv[ 3 ] || path.join( root, 'tests/fixtures/gltf_animation_pointer.json' );

// The files, relative to the crate root. The Rust test loads the same list.
export const FILES = [
	'tests/gltf/animation_pointer.gltf',
	'tests/gltf/khronos/PotOfCoalsAnimationPointer-animation.gltf',
	'examples/gltf_pointer_dusk.gltf',
];

const buildUrl = pathToFileURL( path.join( threeDir, 'build/three.module.js' ) ).href;
const THREE = await import( buildUrl );

const temporary = fs.mkdtempSync( path.join( os.tmpdir(), 'three-rs-gltf-animation-pointer-' ) );
const sources = [
	[ path.join( threeDir, 'examples/jsm/loaders/GLTFLoader.js' ), 'loaders/GLTFLoader.js' ],
	[ path.join( threeDir, 'examples/jsm/utils/BufferGeometryUtils.js' ), 'utils/BufferGeometryUtils.js' ],
	[ path.join( threeDir, 'examples/jsm/utils/SkeletonUtils.js' ), 'utils/SkeletonUtils.js' ],
	[ path.join( root, 'tools/vendor/three-animation-pointer/GLTFLoaderAnimationPointer.js' ), 'GLTFLoaderAnimationPointer.js' ],
];
for ( const [ from, to ] of sources ) {

	const source = fs.readFileSync( from, 'utf8' ).replace( /from 'three'/g, `from '${ buildUrl }'` );
	fs.mkdirSync( path.join( temporary, path.dirname( to ) ), { recursive: true } );
	fs.writeFileSync( path.join( temporary, to ), source );

}

const { GLTFLoader } = await import( pathToFileURL( path.join( temporary, 'loaders/GLTFLoader.js' ) ).href );
const { GLTFAnimationPointerExtension } = await import( pathToFileURL( path.join( temporary, 'GLTFLoaderAnimationPointer.js' ) ).href );
fs.rmSync( temporary, { recursive: true, force: true } );

// The loader's and the plugin's warnings (an unbound pointer is one) are not
// what is compared, and stdout is left to the summary line.
console.warn = () => {};
console.error = () => {};

globalThis.ProgressEvent ??= class ProgressEvent {

	constructor( type, init = {} ) {

		this.type = type;
		Object.assign( this, init );

	}

};
globalThis.self ??= globalThis;
globalThis.createImageBitmap = async () => ( { width: 1, height: 1, close() {} } );

const array = ( v ) => Array.from( v.toArray ? v.toArray() : v );
const rgb = ( c ) => [ c.r, c.g, c.b ];

function describe( object ) {

	const out = {
		name: object.name,
		type: object.type,
		position: array( object.position ),
		quaternion: array( object.quaternion ),
		scale: array( object.scale ),
		visible: object.visible,
	};

	if ( object.isPerspectiveCamera ) {

		Object.assign( out, { fov: object.fov, aspect: object.aspect, near: object.near, far: object.far, zoom: object.zoom } );

	} else if ( object.isOrthographicCamera ) {

		Object.assign( out, {
			left: object.left, right: object.right, top: object.top, bottom: object.bottom,
			near: object.near, far: object.far, zoom: object.zoom,
		} );

	} else if ( object.isLight ) {

		out.color = rgb( object.color );
		out.intensity = object.intensity;
		if ( object.isPointLight || object.isSpotLight ) {

			out.distance = object.distance;
			out.decay = object.decay;

		}

		if ( object.isSpotLight ) {

			out.angle = object.angle;
			out.penumbra = object.penumbra;

		}

	} else if ( object.isMesh && object.morphTargetInfluences ) {

		out.morphTargetInfluences = Array.from( object.morphTargetInfluences );

	}

	return out;

}

const transform = ( texture ) => texture ? { offset: array( texture.offset ), repeat: array( texture.repeat ) } : null;

function describeMaterial( material ) {

	const out = {
		name: material.name,
		type: material.type,
		color: rgb( material.color ),
		opacity: material.opacity,
		alphaTest: material.alphaTest,
		aoMapIntensity: material.aoMapIntensity,
		map: transform( material.map ),
	};

	// An unlit material (`KHR_materials_unlit`) is a `MeshBasicMaterial`:
	// none of what follows.
	if ( material.isMeshStandardMaterial ) {

		Object.assign( out, {
			roughness: material.roughness,
			metalness: material.metalness,
			emissive: rgb( material.emissive ),
			emissiveIntensity: material.emissiveIntensity,
			emissiveMap: transform( material.emissiveMap ),
		} );

	}

	if ( material.isMeshPhysicalMaterial ) {

		Object.assign( out, {
			transmission: material.transmission,
			ior: material.ior,
			thickness: material.thickness,
			attenuationColor: rgb( material.attenuationColor ),
			attenuationDistance: material.attenuationDistance,
			iridescence: material.iridescence,
			iridescenceIOR: material.iridescenceIOR,
			iridescenceThicknessRange: Array.from( material.iridescenceThicknessRange ),
			clearcoat: material.clearcoat,
			clearcoatRoughness: material.clearcoatRoughness,
			sheenColor: rgb( material.sheenColor ),
			sheenRoughness: material.sheenRoughness,
			specularIntensity: material.specularIntensity,
			specularColor: rgb( material.specularColor ),
		} );

	}

	return out;

}

// Every mesh with a glTF material, in traversal order, and its material.
function materials( scene ) {

	const out = [];
	scene.traverse( ( object ) => {

		if ( object.isMesh && object.material && object.material.name !== '' ) out.push( [ object.name, describeMaterial( object.material ) ] );

	} );
	return out;

}

// Times to sample a track at: before the first key, every key, the quarter
// points of every interval, and after the last.
function sampleTimes( times ) {

	const out = [ times[ 0 ] - 0.25 ];
	for ( let i = 0; i < times.length; i ++ ) {

		out.push( times[ i ] );
		if ( i + 1 < times.length ) {

			const t0 = times[ i ], t1 = times[ i + 1 ];
			out.push( t0 + ( t1 - t0 ) * 0.25, t0 + ( t1 - t0 ) * 0.5, t0 + ( t1 - t0 ) * 0.75 );

		}

	}

	out.push( times[ times.length - 1 ] + 0.3 );
	return out;

}

// The scene-graph objects a clip's tracks name, in first-use order: a
// pointer's third section (`.lights.<name>.intensity`), a plain track's node.
// Material tracks are left to `materials()`.
function trackTargets( clip ) {

	const names = [];
	for ( const track of clip.tracks ) {

		let name;
		const sections = track.name.split( '.' );
		if ( sections[ 1 ] === 'materials' ) continue;
		if ( [ 'nodes', 'lights', 'cameras' ].includes( sections[ 1 ] ) ) name = sections[ 2 ];
		else name = track.name.slice( 0, track.name.lastIndexOf( '.' ) );
		if ( ! names.includes( name ) ) names.push( name );

	}

	return names;

}

async function load( file ) {

	const bytes = fs.readFileSync( path.join( root, file ) );
	const data = file.endsWith( '.glb' ) ? bytes.buffer.slice( bytes.byteOffset, bytes.byteOffset + bytes.byteLength ) : bytes.toString( 'utf8' );
	const loader = new GLTFLoader();
	loader.register( ( parser ) => new GLTFAnimationPointerExtension( parser ) );
	return new Promise( ( resolve, reject ) => loader.parse( data, '', resolve, reject ) );

}

const result = {};

for ( const file of FILES ) {

	const gltf = await load( file );

	const animations = gltf.animations.map( ( clip ) => {

		const tracks = clip.tracks.map( ( track ) => {

			const interpolant = track.createInterpolant();
			const times = sampleTimes( Array.from( track.times ) );
			return {
				name: track.name,
				type: track.ValueTypeName,
				valueSize: track.getValueSize(),
				times: Array.from( track.times ),
				samples: times.map( ( t ) => [ t, Array.from( interpolant.evaluate( t ), Number ) ] ),
			};

		} );

		const mixer = new THREE.AnimationMixer( gltf.scene );
		mixer.clipAction( clip ).play();
		const targets = trackTargets( clip );
		const mixed = sampleTimes( Array.from( clip.tracks[ 0 ].times ) )
			.filter( ( t ) => t >= 0 )
			.map( ( t ) => {

				mixer.setTime( t );
				return {
					time: t,
					objects: targets.map( ( name ) => describe( gltf.scene.getObjectByName( name ) ) ),
					materials: materials( gltf.scene ),
				};

			} );
		mixer.stopAllAction();
		mixer.uncacheRoot( gltf.scene );

		return { name: clip.name, duration: clip.duration, tracks, mixed };

	} );

	// Every named object's `visible` once loaded: a node's own
	// `KHR_node_visibility` is read by neither three's loader nor the plugin.
	const visible = [];
	gltf.scene.traverse( ( object ) => {

		if ( object.name !== '' ) visible.push( [ object.name, object.visible ] );

	} );

	result[ file ] = { materials: materials( gltf.scene ), visible, animations };

}

fs.writeFileSync( output, JSON.stringify( result, null, '\t' ) + '\n' );
console.log( 'wrote', path.relative( process.cwd(), output ), Object.keys( result ).length, 'files' );

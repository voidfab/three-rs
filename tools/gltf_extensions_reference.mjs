// Runs three.js' own `GLTFLoader` under node over the glTF files
// `tests/gltf_extensions.rs` loads, and writes what it builds into
// `tests/fixtures/gltf_extensions.json`: the cameras (`loadCamera`), the
// `KHR_lights_punctual` lights (`GLTFLightsExtension`), the scene graph the
// nodes become (a node with one camera or light *is* that object; with more
// than one thing, a `Group`), and every animation track sampled through its
// own interpolant (`GLTFCubicSplineInterpolant` for `CUBICSPLINE`) and
// through an `AnimationMixer`.
//
//   node tools/gltf_extensions_reference.mjs [three.js checkout] [output]
//
// The checkout defaults to $THREE_JS_DIR, then ~/src/vendor/three.js, as
// `three_rs::testing::three_js_dir()` does. The output defaults to the
// committed fixture; the Rust test passes a scratch path instead, to check
// the fixture is still what three.js does.
//
// `GLTFLoader` imports the bare specifier 'three', which node cannot resolve
// out of a checkout, so it and the two utils it imports are copied to a
// temporary directory with that specifier rewritten to the checkout's ES
// build, as tools/gltf_names_reference.mjs does. Nothing in the checkout is
// modified. node has no `document`, so the one embedded image (in
// InterpolationTest.glb) fails to decode and three's loader carries on
// without it, as it does in a browser for a broken image; no number here
// depends on a texture.

import * as fs from 'fs';
import * as os from 'os';
import * as path from 'path';
import { fileURLToPath, pathToFileURL } from 'url';

const root = path.join( path.dirname( fileURLToPath( import.meta.url ) ), '..' );
const threeDir = process.argv[ 2 ] || process.env.THREE_JS_DIR || path.join( os.homedir(), 'src/vendor/three.js' );
const output = process.argv[ 3 ] || path.join( root, 'tests/fixtures/gltf_extensions.json' );

// The files, relative to the crate root. The Rust test loads the same list.
export const FILES = [
	'tests/gltf/extensions.gltf',
	'tests/gltf/khronos/Cameras.gltf',
	'tests/gltf/khronos/LightsPunctualLamp-lights.gltf',
	'tests/gltf/khronos/InterpolationTest.glb',
	'examples/gltf_authored_shot.gltf',
	'tests/gltf/khronos/SimpleInstancing.glb',
];

const buildUrl = pathToFileURL( path.join( threeDir, 'build/three.module.js' ) ).href;
const THREE = await import( buildUrl );

const temporary = fs.mkdtempSync( path.join( os.tmpdir(), 'three-rs-gltf-extensions-' ) );
for ( const file of [ 'loaders/GLTFLoader.js', 'utils/BufferGeometryUtils.js', 'utils/SkeletonUtils.js' ] ) {

	const source = fs
		.readFileSync( path.join( threeDir, 'examples/jsm', file ), 'utf8' )
		.replace( /from 'three'/g, `from '${ buildUrl }'` );
	fs.mkdirSync( path.join( temporary, path.dirname( file ) ), { recursive: true } );
	fs.writeFileSync( path.join( temporary, file ), source );

}

const { GLTFLoader } = await import( pathToFileURL( path.join( temporary, 'loaders/GLTFLoader.js' ) ).href );
fs.rmSync( temporary, { recursive: true, force: true } );

// The loader's warnings and the failed image decode are not what is compared,
// and stdout is left to the summary line.
console.warn = () => {};
console.error = () => {};

// `FileLoader` reads the embedded buffers' data URIs through `fetch` and
// reports progress with a DOM `ProgressEvent`, which node lacks; the events
// are only counted, never read here.
globalThis.ProgressEvent ??= class ProgressEvent {

	constructor( type, init = {} ) {

		this.type = type;
		Object.assign( this, init );

	}

};

// `loadImageSource` reads `self.URL` for the embedded image's blob URL.
globalThis.self ??= globalThis;

const array = ( v ) => Array.from( v.toArray ? v.toArray() : v );

function describe( object ) {

	const out = {
		name: object.name,
		type: object.type,
		position: array( object.position ),
		quaternion: array( object.quaternion ),
		scale: array( object.scale ),
		children: object.children.map( ( child ) => child.name ),
	};

	if ( object.isPerspectiveCamera ) {

		Object.assign( out, { fov: object.fov, aspect: object.aspect, near: object.near, far: object.far, zoom: object.zoom } );

	} else if ( object.isOrthographicCamera ) {

		Object.assign( out, {
			left: object.left, right: object.right, top: object.top, bottom: object.bottom,
			near: object.near, far: object.far, zoom: object.zoom,
		} );

	} else if ( object.isLight ) {

		out.color = [ object.color.r, object.color.g, object.color.b ];
		out.intensity = object.intensity;
		if ( object.isPointLight || object.isSpotLight ) {

			out.distance = object.distance;
			out.decay = object.decay;

		}

		if ( object.isSpotLight ) {

			out.angle = object.angle;
			out.penumbra = object.penumbra;

		}

		if ( object.target ) {

			out.target = {
				position: array( object.target.position ),
				childOfLight: object.target.parent === object,
			};

		}

	} else if ( object.isInstancedMesh ) {

		out.count = object.count;
		out.instanceMatrix = Array.from( object.instanceMatrix.array );
		out.instanceColor = object.instanceColor ? Array.from( object.instanceColor.array ) : null;
		// The custom instance attributes `GLTFMeshGpuInstancing` sets on its
		// copy of the geometry, by name: item size and every component.
		out.instanceAttributes = {};
		for ( const [ name, attribute ] of Object.entries( object.geometry.attributes ) ) {

			if ( ! attribute.isInstancedBufferAttribute ) continue;
			const values = [];
			for ( let i = 0; i < attribute.count; i ++ ) {

				for ( let c = 0; c < attribute.itemSize; c ++ ) values.push( attribute.getComponent( i, c ) );

			}

			out.instanceAttributes[ name ] = { itemSize: attribute.itemSize, values };

		}


	} else if ( object.isMesh && object.morphTargetInfluences ) {

		out.morphTargetInfluences = Array.from( object.morphTargetInfluences );

	}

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

// The objects a clip's tracks name, in first-use order.
function trackTargets( clip ) {

	const names = [];
	for ( const track of clip.tracks ) {

		const name = track.name.slice( 0, track.name.lastIndexOf( '.' ) );
		if ( ! names.includes( name ) ) names.push( name );

	}

	return names;

}

async function load( file ) {

	const bytes = fs.readFileSync( path.join( root, file ) );
	const data = file.endsWith( '.glb' ) ? bytes.buffer.slice( bytes.byteOffset, bytes.byteOffset + bytes.byteLength ) : bytes.toString( 'utf8' );
	const loader = new GLTFLoader();
	return new Promise( ( resolve, reject ) => loader.parse( data, '', resolve, reject ) );

}

const result = {};

for ( const file of FILES ) {

	const gltf = await load( file );

	const scenes = gltf.scenes.map( ( scene ) => {

		const objects = [];
		scene.traverse( ( object ) => objects.push( describe( object ) ) );
		return objects;

	} );

	const animations = gltf.animations.map( ( clip ) => {

		const tracks = clip.tracks.map( ( track ) => {

			const interpolant = track.createInterpolant();
			const times = sampleTimes( Array.from( track.times ) );
			return {
				name: track.name,
				type: track.ValueTypeName,
				valueSize: track.getValueSize(),
				cubicSpline: track.createInterpolant.isInterpolantFactoryMethodGLTFCubicSpline === true,
				times: Array.from( track.times ),
				samples: times.map( ( t ) => [ t, Array.from( interpolant.evaluate( t ) ) ] ),
			};

		} );

		// The same clip through the mixer: every node it targets, at the
		// times of its first track.
		const mixer = new THREE.AnimationMixer( gltf.scene );
		mixer.clipAction( clip ).play();
		const targets = trackTargets( clip );
		const mixed = sampleTimes( Array.from( clip.tracks[ 0 ].times ) )
			.filter( ( t ) => t >= 0 )
			.map( ( t ) => {

				mixer.setTime( t );
				return [ t, targets.map( ( name ) => describe( gltf.scene.getObjectByName( name ) ) ) ];

			} );
		mixer.stopAllAction();
		mixer.uncacheRoot( gltf.scene );

		return { name: clip.name, duration: clip.duration, tracks, mixed };

	} );

	result[ file ] = {
		cameras: gltf.cameras.map( describe ),
		scenes,
		animations,
	};

}

fs.writeFileSync( output, JSON.stringify( result, null, '\t' ) + '\n' );
console.log( 'wrote', path.relative( process.cwd(), output ), Object.keys( result ).length, 'files' );

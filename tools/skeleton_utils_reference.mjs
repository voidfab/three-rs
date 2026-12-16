// Runs three.js' own `SkeletonUtils` (examples/jsm/utils/SkeletonUtils.js)
// under node over the models `webgpu_animation_retargeting_readyplayer` reads,
// and prints, as JSON, what it builds. `tests/skeleton_utils.rs` loads the same
// models through the port, makes the same calls and compares the two value by
// value.
//
//   node tools/skeleton_utils_reference.mjs [three.js checkout]
//
// The checkout defaults to $THREE_JS_DIR, then ~/src/vendor/three.js, as
// `three_rs::testing::three_js_dir()` does. Nothing is written: the test reads
// stdout, so the comparison is always against the pinned three.js itself.
//
// # The cases
//
// - `page`: the page's own calls in its order. `mixamo.fbx` (the source,
//   moved left and scaled to 0.01) and `readyplayer.me.glb` (the target, moved
//   right), the source's skeleton taken from a `SkeletonHelper` over the FBX
//   group, its clip played by a mixer on the group, then
//   `retargetClip( targetSkin, skeleton, clip, { hip, scale, getBoneName } )`
//   and a mixer on the target skin playing the result. Recorded: the helper's
//   bone list, the retargeted clip (every track's times and values), both
//   skeletons' bones after the call, then after both mixers' `update( 0 )` and
//   the scene's `updateMatrixWorld()` (the graded frame), and after a further
//   `update( 0.5 )`.
// - `options`: the same pair through every other `retargetClip` option: a
//   `names` map (with two target bones left out, which `retargetClip` then
//   looks up by their own name), `hipInfluence`, `useFirstFramePosition`,
//   `fps` and `trim`, with the source given as the FBX's skinned mesh (an
//   `Object3D` with a skeleton) instead of a skeleton.
// - `retarget`: `SkeletonUtils.retarget()` itself, once onto the target skin
//   with `preserveBonePositions: false`, a local offset and a hip position,
//   and once skeleton to skeleton (which turns on `useTargetMatrix`).
// - `pose`: `Skeleton.pose()`, which `retarget()` calls first, on the target
//   skin's skeleton once the scene's world matrices are current, so the root
//   bone's parent (the armature, not a bone) has the target's +0.9 in its
//   world matrix: three's `pose()` takes such a bone's world matrix as its
//   local matrix, and reads a parent's world matrix only for a bone parent.
// - `gltfPage`: `webgpu_animation_retargeting`'s calls, glTF to glTF
//   (`Michelle.glb` to `Soldier.glb`), with a `names` map and the page's
//   `localOffsets`; recorded as `page` is.
// - `clone`: `SkeletonUtils.clone()` of the Soldier, the copy moved, turned
//   and animated on its own; both trees' skeletons recorded.
//
// The loaders and SkeletonUtils import from the bare specifier 'three', which
// node cannot resolve out of a checkout, so they and the modules they import
// are copied to a temporary tree with 'three' rewritten to the checkout's ES
// build. Images are not decoded: the FBX loader gets a texture stub for every
// URL and the glTF loader a plugin that answers every texture with an empty
// `Texture`; no number recorded here reads a texture. Nothing in the checkout
// is modified.

import * as fs from 'fs';
import * as os from 'os';
import * as path from 'path';
import { pathToFileURL } from 'url';

const threeDir = process.argv[ 2 ] || process.env.THREE_JS_DIR || path.join( os.homedir(), 'src/vendor/three.js' );

const buildUrl = pathToFileURL( path.join( threeDir, 'build/three.module.js' ) ).href;
const THREE = await import( buildUrl );

if ( THREE.REVISION !== '187dev' ) throw new Error( `expected three.js r187dev, ${ threeDir } is r${ THREE.REVISION }` );

globalThis.window = { innerWidth: 1, innerHeight: 1 };
if ( globalThis.navigator === undefined ) globalThis.navigator = { userAgent: 'node' };

const temporary = fs.mkdtempSync( path.join( os.tmpdir(), 'three-rs-skeleton-utils-' ) );
for ( const relative of [
	'loaders/FBXLoader.js', 'loaders/GLTFLoader.js', 'utils/BufferGeometryUtils.js', 'utils/SkeletonUtils.js',
	'curves/NURBSCurve.js', 'curves/NURBSUtils.js', 'libs/fflate.module.js',
] ) {

	let source = fs.readFileSync( path.join( threeDir, 'examples/jsm', relative ), 'utf8' );
	source = source.replace( /from 'three'/g, `from '${ buildUrl }'` );
	fs.mkdirSync( path.join( temporary, path.dirname( relative ) ), { recursive: true } );
	fs.writeFileSync( path.join( temporary, relative ), source );

}

const { FBXLoader } = await import( pathToFileURL( path.join( temporary, 'loaders/FBXLoader.js' ) ).href );
const { GLTFLoader } = await import( pathToFileURL( path.join( temporary, 'loaders/GLTFLoader.js' ) ).href );
const SkeletonUtils = await import( pathToFileURL( path.join( temporary, 'utils/SkeletonUtils.js' ) ).href );
fs.rmSync( temporary, { recursive: true, force: true } );

const models = path.join( threeDir, 'examples/models' );

function loadFbx() {

	const file = path.join( models, 'fbx/mixamo.fbx' );
	const manager = new THREE.LoadingManager();
	manager.addHandler( /./, {
		setPath() {

			return this;

		},
		load() {

			return new THREE.Texture();

		},
	} );
	const bytes = fs.readFileSync( file );
	const buffer = bytes.buffer.slice( bytes.byteOffset, bytes.byteOffset + bytes.byteLength );
	return new FBXLoader( manager ).parse( buffer, path.dirname( file ) + '/' );

}

function loadGltf( relative = 'gltf/readyplayer.me.glb' ) {

	const file = path.join( models, relative );
	const bytes = fs.readFileSync( file );
	const buffer = bytes.buffer.slice( bytes.byteOffset, bytes.byteOffset + bytes.byteLength );
	const loader = new GLTFLoader();
	loader.register( () => ( {
		name: 'three-rs-texture-stub',
		loadTexture: () => Promise.resolve( new THREE.Texture() ),
	} ) );
	return new Promise( ( resolve, reject ) => loader.parse( buffer, path.dirname( file ) + '/', resolve, reject ) );

}

// Recording ------------------------------------------------------------------

const list = ( v ) => Array.from( v );

function bones( skeleton ) {

	return skeleton.bones.map( ( bone ) => ( {
		name: bone.name,
		position: bone.position.toArray(),
		quaternion: bone.quaternion.toArray(),
		scale: bone.scale.toArray(),
		matrixWorld: list( bone.matrixWorld.elements ),
	} ) );

}

function clip( c ) {

	return {
		name: c.name,
		duration: c.duration,
		tracks: c.tracks.map( ( track ) => ( {
			name: track.name,
			type: track.ValueTypeName,
			times: list( track.times ),
			values: list( track.values ),
		} ) ),
	};

}

function firstSkinnedMesh( root ) {

	let found = null;
	root.traverse( ( node ) => {

		if ( found === null && node.isSkinnedMesh ) found = node;

	} );
	return found;

}

// The page's setup up to the retarget: both models loaded, placed and scaled
// as the page places them, in a scene.
async function setup() {

	const sourceModel = loadFbx();
	const targetModel = await loadGltf();

	const scene = new THREE.Scene();
	scene.add( sourceModel );
	scene.add( targetModel.scene );

	sourceModel.position.x -= .9;
	targetModel.scene.position.x += .9;
	sourceModel.scale.setScalar( .01 );

	const targetSkin = targetModel.scene.children[ 0 ].children[ 1 ];

	return { scene, sourceModel, targetModel, targetSkin };

}

const cases = {};

cases.page = await ( async () => {

	const { scene, sourceModel, targetSkin } = await setup();

	// getSource( sourceModel )
	const sourceClip = sourceModel.animations[ 0 ];
	const helper = new THREE.SkeletonHelper( sourceModel );
	const skeleton = new THREE.Skeleton( helper.bones );
	const sourceMixer = new THREE.AnimationMixer( sourceModel );
	sourceMixer.clipAction( sourceModel.animations[ 0 ] ).play();

	// retargetModel( source, targetModel )
	const retargeted = SkeletonUtils.retargetClip( targetSkin, skeleton, sourceClip, {
		hip: 'mixamorigHips',
		scale: .01,
		getBoneName: ( bone ) => 'mixamorig' + bone.name,
	} );
	const afterRetarget = { target: bones( targetSkin.skeleton ), source: bones( skeleton ) };

	const mixer = new THREE.AnimationMixer( targetSkin );
	mixer.clipAction( retargeted ).play();

	// animate(), the graded frame: the timer's first delta is 0.
	sourceMixer.update( 0 );
	mixer.update( 0 );
	scene.updateMatrixWorld();
	const graded = { target: bones( targetSkin.skeleton ), source: bones( skeleton ) };

	sourceMixer.update( 0.5 );
	mixer.update( 0.5 );
	scene.updateMatrixWorld();
	const later = { target: bones( targetSkin.skeleton ), source: bones( skeleton ) };

	return {
		targetSkin: { name: targetSkin.name, type: targetSkin.type },
		sourceClip: { name: sourceClip.name, duration: sourceClip.duration, tracks: sourceClip.tracks.length },
		helperBones: helper.bones.map( ( bone ) => bone.name ),
		clip: clip( retargeted ),
		afterRetarget,
		graded,
		later,
	};

} )();

cases.options = await ( async () => {

	const { sourceModel, targetSkin } = await setup();

	const sourceSkin = firstSkinnedMesh( sourceModel );
	const names = {};
	for ( const bone of targetSkin.skeleton.bones ) {

		if ( bone.name !== 'LeftHand' && bone.name !== 'Neck' ) names[ bone.name ] = 'mixamorig' + bone.name;

	}

	const retargeted = SkeletonUtils.retargetClip( targetSkin, sourceSkin, sourceModel.animations[ 0 ], {
		hip: 'mixamorigHips',
		scale: .01,
		names,
		hipInfluence: new THREE.Vector3( 0, 1, 0 ),
		useFirstFramePosition: true,
		fps: 12,
		trim: [ 0.25, 1.0 ],
	} );

	return {
		sourceSkin: { name: sourceSkin.name, bones: sourceSkin.skeleton.bones.length },
		clip: clip( retargeted ),
		afterRetarget: { target: bones( targetSkin.skeleton ), source: bones( sourceSkin.skeleton ) },
	};

} )();

cases.retarget = await ( async () => {

	const { scene, sourceModel, targetSkin } = await setup();

	const sourceSkin = firstSkinnedMesh( sourceModel );
	const sourceMixer = new THREE.AnimationMixer( sourceModel );
	sourceMixer.clipAction( sourceModel.animations[ 0 ] ).play();
	sourceMixer.update( 0.5 );
	scene.updateMatrixWorld();

	const offset = new THREE.Matrix4().makeRotationFromEuler( new THREE.Euler( 0.3, - 0.2, 0.1 ) );
	SkeletonUtils.retarget( targetSkin, sourceSkin, {
		hip: 'mixamorigHips',
		scale: .01,
		getBoneName: ( bone ) => 'mixamorig' + bone.name,
		preserveBonePositions: false,
		localOffsets: { Spine: offset },
		hipPosition: new THREE.Vector3( 0, 10, 0 ),
	} );
	const onto = bones( targetSkin.skeleton );

	sourceMixer.update( 0.25 );
	scene.updateMatrixWorld();

	const options = {
		hip: 'mixamorigHips',
		getBoneName: ( bone ) => 'mixamorig' + bone.name,
	};
	SkeletonUtils.retarget( targetSkin.skeleton, sourceSkin.skeleton, options );

	return {
		onto,
		skeletonToSkeleton: bones( targetSkin.skeleton ),
		optionsAfter: { useTargetMatrix: options.useTargetMatrix, preserveBoneMatrix: options.preserveBoneMatrix },
	};

} )();

cases.pose = await ( async () => {

	const { scene, targetSkin } = await setup();

	targetSkin.skeleton.bones[ 0 ].parent.rotation.y = 0.4;
	scene.updateMatrixWorld();
	targetSkin.skeleton.pose();

	return {
		rootParent: targetSkin.skeleton.bones[ 0 ].parent.name,
		rootParentIsBone: targetSkin.skeleton.bones[ 0 ].parent.isBone === true,
		bones: bones( targetSkin.skeleton ),
	};

} )();

// `webgpu_animation_retargeting`'s calls in its order: Michelle (the source,
// moved left and turned a quarter left) and the Soldier (the target, moved
// right and back, scaled to 0.01 and turned a quarter right), the source's
// skeleton from a `SkeletonHelper` over Michelle's scene, then
// `retargetClip( targetSkin, skeleton, clip, { hip, scale, localOffsets, names } )`
// with the page's sixteen offsets and twenty names (the rest of the Soldier's
// bones have no name in the map, so `retargetClip` leaves them as they are).
cases.gltfPage = await ( async () => {

	const sourceModel = await loadGltf( 'gltf/Michelle.glb' );
	const targetModel = await loadGltf( 'gltf/Soldier.glb' );

	const scene = new THREE.Scene();
	scene.add( sourceModel.scene );
	scene.add( targetModel.scene );

	sourceModel.scene.position.x -= .8;
	targetModel.scene.position.x += .7;
	targetModel.scene.position.z -= .1;
	targetModel.scene.scale.setScalar( .01 );
	sourceModel.scene.rotation.y = Math.PI / 2;
	targetModel.scene.rotation.y = - Math.PI / 2;

	// getSource( sourceModel )
	const sourceClip = sourceModel.animations[ 0 ];
	const helper = new THREE.SkeletonHelper( sourceModel.scene );
	const skeleton = new THREE.Skeleton( helper.bones );
	const sourceMixer = new THREE.AnimationMixer( sourceModel.scene );
	sourceMixer.clipAction( sourceModel.animations[ 0 ] ).play();

	// retargetModel( source, targetModel )
	const targetSkin = targetModel.scene.children[ 0 ].children[ 0 ];
	const rotateCW45 = new THREE.Matrix4().makeRotationY( THREE.MathUtils.degToRad( 45 ) );
	const rotateCCW180 = new THREE.Matrix4().makeRotationY( THREE.MathUtils.degToRad( - 180 ) );
	const rotateCW180 = new THREE.Matrix4().makeRotationY( THREE.MathUtils.degToRad( 180 ) );
	const rotateFoot = new THREE.Matrix4().makeRotationFromEuler( new THREE.Euler( THREE.MathUtils.degToRad( 45 ), THREE.MathUtils.degToRad( 180 ), THREE.MathUtils.degToRad( 0 ) ) );
	const localOffsets = {
		mixamorigLeftShoulder: rotateCW45, mixamorigRightShoulder: rotateCCW180,
		mixamorigLeftArm: rotateCW45, mixamorigRightArm: rotateCCW180,
		mixamorigLeftForeArm: rotateCW45, mixamorigRightForeArm: rotateCCW180,
		mixamorigLeftHand: rotateCW45, mixamorigRightHand: rotateCCW180,
		mixamorigLeftUpLeg: rotateCW180, mixamorigRightUpLeg: rotateCW180,
		mixamorigLeftLeg: rotateCW180, mixamorigRightLeg: rotateCW180,
		mixamorigLeftFoot: rotateFoot, mixamorigRightFoot: rotateFoot,
		mixamorigLeftToeBase: rotateCW180, mixamorigRightToeBase: rotateCW180,
	};
	const names = {};
	for ( const name of [ 'Hips', 'Spine', 'Spine2', 'Head', 'LeftShoulder', 'RightShoulder', 'LeftArm', 'RightArm',
		'LeftForeArm', 'RightForeArm', 'LeftHand', 'RightHand', 'LeftUpLeg', 'RightUpLeg', 'LeftLeg', 'RightLeg',
		'LeftFoot', 'RightFoot', 'LeftToeBase', 'RightToeBase' ] ) names[ 'mixamorig' + name ] = 'mixamorig' + name;

	const retargeted = SkeletonUtils.retargetClip( targetSkin, skeleton, sourceClip, {
		hip: 'mixamorigHips',
		scale: 1 / targetModel.scene.scale.y,
		localOffsets,
		names,
	} );
	const afterRetarget = { target: bones( targetSkin.skeleton ), source: bones( skeleton ) };

	const mixer = new THREE.AnimationMixer( targetSkin );
	mixer.clipAction( retargeted ).play();

	// animate(), the graded frame: the timer's first delta is 0.
	sourceMixer.update( 0 );
	mixer.update( 0 );
	scene.updateMatrixWorld();
	const graded = { target: bones( targetSkin.skeleton ), source: bones( skeleton ) };

	sourceMixer.update( 0.5 );
	mixer.update( 0.5 );
	scene.updateMatrixWorld();
	const later = { target: bones( targetSkin.skeleton ), source: bones( skeleton ) };

	return {
		targetSkin: { name: targetSkin.name, type: targetSkin.type },
		sourceClip: { name: sourceClip.name, duration: sourceClip.duration, tracks: sourceClip.tracks.length },
		helperBones: helper.bones.map( ( bone ) => bone.name ),
		clip: clip( retargeted ),
		afterRetarget,
		graded,
		later,
	};

} )();

// `SkeletonUtils.clone()`: the Soldier cloned, the copy moved and turned and
// played half a second into a clip by a mixer on the copy alone, then every
// skeleton updated. Recorded: the copy's tree, and for each skinned mesh of
// the source and of the copy its skeleton's bones (by name, and whether each
// is under the copy), the bind matrices, the inverses and `boneMatrices`.
cases.clone = await ( async () => {

	const model = await loadGltf( 'gltf/Soldier.glb' );
	const scene = new THREE.Scene();
	scene.add( model.scene );
	model.scene.position.x -= .5;

	const copy = SkeletonUtils.clone( model.scene );
	scene.add( copy );
	copy.position.x += 1;
	copy.rotation.y = .6;

	const mixer = new THREE.AnimationMixer( copy );
	mixer.clipAction( model.animations[ 1 ] ).play();
	mixer.update( .5 );
	scene.updateMatrixWorld();

	const skins = ( root ) => {

		const found = [];
		root.traverse( ( node ) => {

			if ( node.isSkinnedMesh ) found.push( node );

		} );
		return found;

	};

	const record = ( mesh, source ) => {

		mesh.skeleton.update();
		return {
			name: mesh.name,
			sharesSourceSkeleton: source !== undefined && mesh.skeleton === source.skeleton,
			sharesSourceGeometry: source !== undefined && mesh.geometry === source.geometry,
			bones: mesh.skeleton.bones.map( ( bone ) => bone.name ),
			bonesUnderCopy: mesh.skeleton.bones.map( ( bone ) => copy.getObjectById( bone.id ) !== undefined ),
			bindMatrix: list( mesh.bindMatrix.elements ),
			bindMatrixInverse: list( mesh.bindMatrixInverse.elements ),
			boneInverses: mesh.skeleton.boneInverses.flatMap( ( m ) => list( m.elements ) ),
			boneMatrices: list( mesh.skeleton.boneMatrices ),
		};

	};

	const names = [];
	copy.traverse( ( node ) => names.push( node.name ) );
	const sourceSkins = skins( model.scene );
	const copySkins = skins( copy );

	return {
		clip: model.animations[ 1 ].name,
		names,
		source: sourceSkins.map( ( mesh ) => record( mesh ) ),
		copy: copySkins.map( ( mesh, i ) => record( mesh, sourceSkins[ i ] ) ),
	};

} )();

process.stdout.write( JSON.stringify( cases ) + '\n' );

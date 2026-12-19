// Runs three.js' own `Object3D` under node through scripted writes to
// `rotation` and `quaternion` and records what each leaves behind, into
// `tests/fixtures/object3d_rotation_sync.json`, which
// `tests/core_object3d_rotation_sync.rs` replays the Rust port against.
//
//   node tools/object3d_rotation_reference.mjs [three.js checkout] [output]
//
// The checkout defaults to $THREE_JS_DIR, then ~/src/vendor/three.js, as
// `three_rs::testing::three_js_dir()` does. The output defaults to the
// committed fixture; the Rust test passes a scratch path instead, to check
// the fixture is still what three.js does.
//
// In three.js `Object3D.rotation` and `Object3D.quaternion` keep each other
// in step through their `_onChange` callbacks (`onRotationChange`,
// `onQuaternionChange` in `Object3D.js`): `rotation.set()`, a write to
// `rotation.x`, `rotation.copy()` or `rotation.order` refreshes the
// quaternion `updateMatrix()` composes from, and a quaternion write refreshes
// the Euler. Every scenario builds root > parent > child, the parent moved
// and turned by a field write of its own (`parent.rotation.y = 0.7`), runs
// one script on the child, calls `root.updateMatrixWorld()` and records the
// child's world matrix, quaternion and Euler.
//
// The fixture is one JSON object, `{ "<scenario>": [ step, step, … ] }`. The
// Rust test hard-codes the same scripts, so a change to one side's script is
// a change to both.

import * as fs from 'fs';
import * as os from 'os';
import * as path from 'path';
import { fileURLToPath, pathToFileURL } from 'url';

const here = path.dirname( fileURLToPath( import.meta.url ) );
const threeDir = process.argv[ 2 ] || process.env.THREE_JS_DIR || path.join( os.homedir(), 'src/vendor/three.js' );
const fixture = process.argv[ 3 ] || path.join( here, '../tests/fixtures/object3d_rotation_sync.json' );

const THREE = await import( pathToFileURL( path.join( threeDir, 'build/three.module.js' ) ).href );

// The fixture is three.js at the pinned commit (5f610f5); another revision's
// output is not a fixture.
if ( THREE.REVISION !== '187dev' ) throw new Error( `expected three.js r187dev, ${ threeDir } is r${ THREE.REVISION }` );

function tree() {

	const root = new THREE.Object3D();
	const parent = new THREE.Object3D();
	const child = new THREE.Object3D();
	root.add( parent );
	parent.add( child );
	parent.position.set( 0.5, - 1, 2 );
	parent.rotation.y = 0.7;
	child.position.set( 1, 2, 3 );
	return { root, parent, child };

}

function record( { root, child } ) {

	root.updateMatrixWorld();
	return {
		matrixWorld: child.matrixWorld.elements.slice(),
		quaternion: child.quaternion.toArray(),
		rotation: [ child.rotation.x, child.rotation.y, child.rotation.z ],
		order: child.rotation.order
	};

}

const scenarios = {

	set( t ) {

		t.child.rotation.set( 0.5, 0.6, 0.0 );
		return [ record( t ) ];

	},

	fields( t ) {

		t.child.rotation.x = 0.3;
		t.child.rotation.y = - 1.1;
		t.child.rotation.z = 2.4;
		return [ record( t ) ];

	},

	accumulate( t ) {

		const steps = [];
		for ( let i = 0; i < 3; i ++ ) {

			t.child.rotation.y += 0.25;
			t.child.rotation.x -= 0.1;
			steps.push( record( t ) );

		}

		return steps;

	},

	copy( t ) {

		t.child.rotation.copy( new THREE.Euler( 0.2, 0.4, 0.6, 'ZYX' ) );
		return [ record( t ) ];

	},

	order( t ) {

		t.child.rotation.set( 0.5, 0.6, 0.7 );
		const before = record( t );
		t.child.rotation.order = 'YXZ';
		return [ before, record( t ) ];

	},

	quaternion( t ) {

		t.child.quaternion.set( 0.1, 0.2, 0.3, 0.9 ).normalize();
		return [ record( t ) ];

	},

	quaternion_axis_angle( t ) {

		t.child.rotation.set( 1, 1, 1 );
		t.child.quaternion.setFromAxisAngle( new THREE.Vector3( 0, 0.6, 0.8 ), 1.2 );
		return [ record( t ) ];

	},

	look_at( t ) {

		t.child.rotation.set( 1, 1, 1 );
		t.child.lookAt( 4, - 2, 7 );
		return [ record( t ) ];

	},

	rotate_after_field( t ) {

		t.child.rotation.x = 0.4;
		t.child.rotateY( 0.3 );
		return [ record( t ) ];

	},

	translate_after_field( t ) {

		t.child.rotation.y = Math.PI / 2;
		t.child.translateZ( 2 );
		return [ record( t ) ];

	}

};

const out = {};
for ( const [ name, run ] of Object.entries( scenarios ) ) out[ name ] = run( tree() );

fs.writeFileSync( fixture, JSON.stringify( out, null, '\t' ) + '\n' );

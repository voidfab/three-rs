// Runs three.js' own `EdgesGeometry` under node and prints what it builds, so
// that `tests/geometries_edges_oracle.rs` can assert the Rust port builds the
// same segments, in the same order, to the bit.
//
//   node tools/edges_geometry_reference.mjs <three.js checkout> > tests/fixtures/edges_geometry.json
//
// Each scenario carries its input (the source geometry's `position` array and
// its index, or null) as well as the output, so the Rust side builds
// `EdgesGeometry` from exactly these numbers and does not depend on its own
// geometry ports matching three's. The arrays are `Float32Array` values
// printed as JSON numbers, which round-trip to the same `f32`.
//
// It imports the checkout's `src/Three.js` rather than a build, as
// tools/geometry_reference.mjs does. Nothing in the checkout is modified.

import * as path from 'path';
import { pathToFileURL } from 'url';

const threeDir = process.argv[ 2 ];
if ( ! threeDir ) {

	console.error( 'usage: edges_geometry_reference.mjs <three.js checkout>' );
	process.exit( 2 );

}

const THREE = await import( pathToFileURL( path.join( threeDir, 'src/Three.js' ) ).href );

// A strip of four triangles with one degenerate (two equal corners), one
// pair folded by 0.5 degrees (under the default threshold) and one by 45,
// and an edge only one triangle has.
function strip() {

	const g = new THREE.BufferGeometry();
	const fold = ( deg ) => Math.sin( deg * Math.PI / 180 );
	g.setAttribute( 'position', new THREE.Float32BufferAttribute( [
		0, 0, 0, 1, 0, 0, 0, 1, 0,
		1, 0, 0, 1, 1, fold( 0.5 ), 0, 1, 0,
		1, 0, 0, 2, 0, 0, 1, 1, fold( 0.5 ),
		2, 0, 0, 2, 1, 1, 1, 1, fold( 0.5 ),
		2, 0, 0, 2, 0, 0, 2, 1, 1,
	], 3 ) );
	return g;

}

// Three triangles on one edge, a fin: the second matches the first's edge
// and sets it to null, which keeps its key in the map, so the third's same
// edge is not added again.
function fin() {

	const g = new THREE.BufferGeometry();
	g.setAttribute( 'position', new THREE.Float32BufferAttribute( [
		0, 0, 0, 1, 0, 0, 0.5, 1, 0,
		1, 0, 0, 0, 0, 0, 0.5, - 1, 0.2,
		0, 0, 0, 1, 0, 0, 0.5, 0.3, 1,
	], 3 ) );
	return g;

}

const scenarios = [
	[ 'box', new THREE.BoxGeometry( 1, 1, 1 ), 1 ],
	[ 'box_segments', new THREE.BoxGeometry( 2, 1, 1, 2, 1, 3 ), 1 ],
	[ 'sphere', new THREE.SphereGeometry( 1, 8, 6 ), 1 ],
	[ 'sphere_30', new THREE.SphereGeometry( 1, 8, 6 ), 30 ],
	[ 'cylinder_15', new THREE.CylinderGeometry( 1, 0.5, 2, 12, 2 ), 15 ],
	[ 'torus_knot_20', new THREE.TorusKnotGeometry( 1, 0.3, 32, 6 ), 20 ],
	[ 'icosahedron', new THREE.IcosahedronGeometry( 1, 1 ), 1 ],
	[ 'plane', new THREE.PlaneGeometry( 2, 1, 3, 2 ), 1 ],
	[ 'strip', strip(), 1 ],
	[ 'fin', fin(), 1 ],
];

const out = {};
for ( const [ name, geometry, thresholdAngle ] of scenarios ) {

	const edges = new THREE.EdgesGeometry( geometry, thresholdAngle );
	out[ name ] = {
		thresholdAngle,
		position: Array.from( geometry.getAttribute( 'position' ).array ),
		index: geometry.index === null ? null : Array.from( geometry.index.array ),
		edges: Array.from( edges.getAttribute( 'position' ).array ),
	};

}

console.log( JSON.stringify( out ) );

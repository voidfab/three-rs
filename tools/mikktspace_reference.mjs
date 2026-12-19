// Runs three.js' own MikkTSpace (`examples/jsm/libs/mikktspace.module.js`,
// three's JavaScript port of the reference) under node, the way
// `BufferGeometryUtils.computeMikkTSpaceTangents( geometry, MikkTSpace )`
// calls it (a `toNonIndexed()` copy of an indexed geometry, then the sign
// negated), and writes the tangents into `tests/fixtures/mikktspace.json`,
// which `tests/addons_mikktspace.rs` holds the port's
// `compute_mikk_tspace_tangents()` to (TRS49).
//
//   node tools/mikktspace_reference.mjs [three.js checkout] [output]
//
// The checkout defaults to $THREE_JS_DIR, then ~/src/vendor/three.js, as
// `three_rs::testing::three_js_dir()` does. `BufferGeometryUtils.js` itself
// imports the bare specifier `three`, which node cannot resolve in a
// checkout, so its eleven lines are repeated here; they are the function's
// whole body.
//
// - `sphere`: `new SphereGeometry( 1, 6, 4 )`, indexed: pole triangles with
//   coincident positions after `toNonIndexed()`, and the uv seam;
// - `knot`: `new TorusKnotGeometry( 1, 0.3, 8, 3 )`, a twisted frame;
// - `box`: `new BoxGeometry( 1, 2, 3, 2, 1, 1 )`, hard edges where the welded
//   normals differ;
// - `crafted`: a non-indexed quad whose second triangle mirrors its uv
//   (orientation groups), a triangle with two coincident corners (the
//   degenerate copy) and one whose uv has no area (GROUP_WITH_ANY).
//
// The Rust side builds the same geometries from the same literals.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const three = process.argv[2] || process.env.THREE_JS_DIR || path.join(os.homedir(), 'src/vendor/three.js');
const output = process.argv[3] || 'tests/fixtures/mikktspace.json';
const { BoxGeometry, BufferAttribute, BufferGeometry, SphereGeometry, TorusKnotGeometry } = await import(
	pathToFileURL(path.join(three, 'src/Three.Core.js')).href
);
const MikkTSpace = await import(pathToFileURL(path.join(three, 'examples/jsm/libs/mikktspace.module.js')).href);

function crafted() {
	const geometry = new BufferGeometry();
	geometry.setAttribute('position', new BufferAttribute(new Float32Array([
		0, 0, 0, 1, 0, 0, 1, 1, 0,
		0, 0, 0, 1, 1, 0, 0, 1, 0.25,
		2, 0, 0, 2, 0, 0, 3, 1, 0,
		0, 0, 1, 1, 0, 1, 0, 1, 1,
	]), 3));
	geometry.setAttribute('normal', new BufferAttribute(new Float32Array([
		0, 0, 1, 0, 0, 1, 0, 0, 1,
		0, 0, 1, 0, 0, 1, 0, 0.2425356, 0.9701425,
		0, 0, 1, 0, 0, 1, 0, 0, 1,
		0, 0, 1, 0, 0, 1, 0, 0, 1,
	]), 3));
	geometry.setAttribute('uv', new BufferAttribute(new Float32Array([
		0, 0, 1, 0, 1, 1,
		0, 0, 1, 1, 1, 0.5,
		0, 0, 0, 0, 1, 1,
		0.5, 0.5, 0.5, 0.5, 0.5, 0.5,
	]), 2));
	return geometry;
}

// `computeMikkTSpaceTangents( geometry, MikkTSpace, negateSign = true )`.
function computeMikkTSpaceTangents(geometry) {
	const array = (attribute) => attribute.array instanceof Float32Array ? attribute.array : new Float32Array(attribute.array);
	const _geometry = geometry.index ? geometry.toNonIndexed() : geometry;
	const tangents = MikkTSpace.generateTangents(
		array(_geometry.attributes.position),
		array(_geometry.attributes.normal),
		array(_geometry.attributes.uv),
	);
	for (let i = 3; i < tangents.length; i += 4) tangents[i] *= -1;
	return tangents;
}

const record = {};
for (const [name, geometry] of [
	['sphere', new SphereGeometry(1, 6, 4)],
	['knot', new TorusKnotGeometry(1, 0.3, 8, 3)],
	['box', new BoxGeometry(1, 2, 3, 2, 1, 1)],
	['crafted', crafted()],
]) {
	record[name] = Array.from(computeMikkTSpaceTangents(geometry));
}
fs.writeFileSync(output, JSON.stringify(record, null, '\t') + '\n');
console.log('wrote', Object.keys(record).length, 'geometries to', output);

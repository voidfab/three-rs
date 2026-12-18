// Runs three.js' own `BufferGeometry.computeTangents()` under node over two
// generated geometries and writes the tangents into
// `tests/fixtures/compute_tangents.json`, which `tests/core_buffer_geometry.rs`
// holds the port's `compute_tangents()` to (TRS47).
//
//   node tools/compute_tangents_reference.mjs [three.js checkout] [output]
//
// The checkout defaults to $THREE_JS_DIR, then ~/src/vendor/three.js, as
// `three_rs::testing::three_js_dir()` does.
//
// - `sphere`: `new SphereGeometry( 1, 6, 4 )`, whose poles carry uv triangles
//   the sum must survive and whose seam repeats a column of vertices;
// - `knot`: `new TorusKnotGeometry( 1, 0.3, 8, 3 )`, a twisted frame where the
//   handedness test matters.
//
// The Rust side builds the same geometries from the same literals.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const three = process.argv[2] || process.env.THREE_JS_DIR || path.join(os.homedir(), 'src/vendor/three.js');
const output = process.argv[3] || 'tests/fixtures/compute_tangents.json';
const { SphereGeometry, TorusKnotGeometry } = await import(pathToFileURL(path.join(three, 'src/Three.Core.js')).href);

const record = {};
for (const [name, geometry] of [
	['sphere', new SphereGeometry(1, 6, 4)],
	['knot', new TorusKnotGeometry(1, 0.3, 8, 3)],
]) {
	geometry.computeTangents();
	record[name] = Array.from(geometry.getAttribute('tangent').array);
}
fs.writeFileSync(output, JSON.stringify(record, null, '\t') + '\n');
console.log('wrote', Object.keys(record).length, 'geometries to', output);

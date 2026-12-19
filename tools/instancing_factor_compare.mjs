#!/usr/bin/env node
// TRS58: webgl_loader_gltf_instancing's gap split by factor. For each variant of
// tools/dump-pages/webgl_instancing_factors.html (WebGLRenderer) and
// instancing_factors_webgpu.html (WebGPURenderer), and of the port's frame of the same
// variant when there is one, prints how far apart the frames are: three's own grade
// (test/e2e/image.js compare() at threshold 0.1 on the frames scaled to 400 x 250, the
// count the 584 and 509 of 100000 are in) and, at full size, the pixels apart by more
// than 2 RGB steps and the mean absolute step.
//
// usage: node tools/instancing_factor_compare.mjs <three.js dir> <dir> <variant>...
//   <dir>/webgl/<variant>/actual_full.png    tools/dump-webgpu.mjs webgl_instancing_factors__<variant> --webgl
//   <dir>/webgpu/<variant>/actual_full.png   tools/dump-webgpu.mjs instancing_factors_webgpu__<variant>
//   <dir>/port/<variant>.png                 the port's frame (optional)
// and, for the variant `base`, three's reference examples/screenshots/webgl_loader_gltf_instancing.jpg.
import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';
import { pathToFileURL } from 'node:url';

const [three, dir, ...variants] = process.argv.slice(2);
if (!three || !dir || variants.length === 0) {
	console.error('usage: node tools/instancing_factor_compare.mjs <three.js dir> <dir> <variant>...');
	process.exit(64);
}
const { Image } = await import(pathToFileURL(path.join(three, 'test/e2e/image.js')).href);

function readPng(file) {
	const b = fs.readFileSync(file); let o = 8, w, h, ct; const idat = [];
	while (o < b.length) {
		const len = b.readUInt32BE(o), type = b.toString('ascii', o + 4, o + 8), d = b.subarray(o + 8, o + 8 + len);
		if (type === 'IHDR') { w = d.readUInt32BE(0); h = d.readUInt32BE(4); if (d[8] !== 8 || d[12] !== 0) throw new Error(file + ': 8-bit non-interlaced only'); ct = d[9]; }
		if (type === 'IDAT') idat.push(d);
		o += 12 + len;
	}
	const bpp = ct === 6 ? 4 : ct === 2 ? 3 : (() => { throw new Error(file + ': colour type ' + ct); })();
	const raw = zlib.inflateSync(Buffer.concat(idat)), stride = w * bpp, out = Buffer.alloc(w * h * 4);
	let prev = Buffer.alloc(stride);
	for (let y = 0; y < h; y++) {
		const f = raw[y * (stride + 1)], line = Buffer.from(raw.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1)));
		for (let i = 0; i < stride; i++) {
			const a = i >= bpp ? line[i - bpp] : 0, up = prev[i], c = i >= bpp ? prev[i - bpp] : 0;
			let p = 0;
			if (f === 1) p = a; else if (f === 2) p = up; else if (f === 3) p = (a + up) >> 1;
			else if (f === 4) { const q = a + up - c, pa = Math.abs(q - a), pb = Math.abs(q - up), pc = Math.abs(q - c); p = pa <= pb && pa <= pc ? a : pb <= pc ? up : c; }
			line[i] = (line[i] + p) & 255;
		}
		for (let x = 0; x < w; x++) for (let k = 0; k < 3; k++) out[(y * w + x) * 4 + k] = line[x * bpp + k];
		prev = line;
	}
	return { w, h, d: out };
}

function steps(a, b) {
	const A = readPng(a), B = readPng(b);
	if (A.w !== B.w || A.h !== B.h) throw new Error(`${a} ${A.w}x${A.h} against ${b} ${B.w}x${B.h}`);
	let over = 0, sum = 0, max = 0;
	for (let i = 0; i < A.w * A.h * 4; i += 4) {
		let d = 0;
		for (let k = 0; k < 3; k++) { const e = Math.abs(A.d[i + k] - B.d[i + k]); d = Math.max(d, e); sum += e; }
		if (d > 2) over++;
		max = Math.max(max, d);
	}
	return { over, meanAbs: sum / (3 * A.w * A.h), max };
}

async function grade(a, b) {
	// Three's own Image.compare, as tools/metal-parity.mjs calls it.
	const scaled = async (file) => {
		const frame = await Image.read(file);
		return frame.width === 400 ? frame : frame.scale(0.5);
	};
	const A = await scaled(a), B = await scaled(b);
	return A.compare(B, B.clone(), 0.1);
}

const exists = (file) => fs.existsSync(file);
const reference = path.join(three, 'examples/screenshots/webgl_loader_gltf_instancing.jpg');
console.log('variant'.padEnd(24) + 'pair'.padEnd(16) + 'grade/100000'.padStart(13) + '  >2 steps (of 400000)'.padStart(23) + '  meanAbs  max');
for (const v of variants) {
	const frames = {
		webgl: path.join(dir, 'webgl', v, 'actual_full.png'),
		webgpu: path.join(dir, 'webgpu', v, 'actual_full.png'),
		port: path.join(dir, 'port', v + '.png'),
	};
	const pairs = [['webgl', 'webgpu'], ['port', 'webgl'], ['port', 'webgpu']];
	for (const [x, y] of pairs) {
		if (!exists(frames[x]) || !exists(frames[y])) continue;
		const g = await grade(frames[x], frames[y]);
		const s = steps(frames[x], frames[y]);
		console.log(v.padEnd(24) + `${x}-${y}`.padEnd(16) + String(g).padStart(13) + String(s.over).padStart(23) + s.meanAbs.toFixed(3).padStart(9) + String(s.max).padStart(5));
	}
	if (v === 'base') {
		for (const x of ['webgl', 'webgpu', 'port']) {
			if (!exists(frames[x])) continue;
			// scale() works in place.
			const ref = await Image.read(reference);
			const f = (await Image.read(frames[x])).scale(0.5);
			const g = ref.compare(f, f.clone(), 0.1);
			console.log(v.padEnd(24) + `${x}-reference`.padEnd(16) + String(g).padStart(13));
		}
	}
}

#!/usr/bin/env node
// TRS54: three's WebGL frame against its WebGPU frame of the PMREM roughness ladder, inside each sphere only.
// WebGPURenderer leaves the canvas clear transparent (the page's white body shows), WebGL clears black, so the
// background is masked: each sphere's circle is fitted from the WebGL frame's non-black pixels in its column,
// and only pixels at least 2 px inside it are compared. No dependencies (PNG decoded with node's zlib).
// usage: node tools/pmrem_ladder_compare.mjs <webgl actual_full.png> <webgpu actual_full.png>
// The two frames come from tools/dump-webgpu.mjs on tools/dump-pages/webgl_pmrem_roughness.html (--webgl) and
// tools/dump-pages/pmrem_roughness_webgpu.html (docs/parity.md, round fifty-four).
import fs from 'node:fs';
import zlib from 'node:zlib';
function readPng(file) {
	const b = fs.readFileSync(file); let o = 8, w, h, ct, idat = [];
	while (o < b.length) { const len = b.readUInt32BE(o), type = b.toString('ascii', o + 4, o + 8), d = b.subarray(o + 8, o + 8 + len);
		if (type === 'IHDR') { w = d.readUInt32BE(0); h = d.readUInt32BE(4); if (d[8] !== 8 || d[12] !== 0) throw new Error('8-bit non-interlaced only'); ct = d[9]; }
		if (type === 'IDAT') idat.push(d); o += 12 + len; }
	const bpp = ct === 6 ? 4 : ct === 2 ? 3 : (() => { throw new Error('colour type ' + ct); })();
	const raw = zlib.inflateSync(Buffer.concat(idat)), stride = w * bpp, out = Buffer.alloc(w * h * 4); let prev = Buffer.alloc(stride);
	for (let y = 0; y < h; y++) { const f = raw[y * (stride + 1)], line = Buffer.from(raw.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1)));
		for (let i = 0; i < stride; i++) { const a = i >= bpp ? line[i - bpp] : 0, up = prev[i], c = i >= bpp ? prev[i - bpp] : 0;
			let p = f === 1 ? a : f === 2 ? up : f === 3 ? (a + up) >> 1 : f === 4 ? (() => { const q = a + up - c, pa = Math.abs(q - a), pb = Math.abs(q - up), pc = Math.abs(q - c); return pa <= pb && pa <= pc ? a : pb <= pc ? up : c; })() : 0;
			line[i] = (line[i] + p) & 255; }
		for (let x = 0; x < w; x++) for (let k = 0; k < 3; k++) out[(y * w + x) * 4 + k] = line[x * bpp + k];
		prev = line; }
	return { w, h, d: out };
}
const [a, b] = process.argv.slice(2), A = readPng(a), B = readPng(b);
if (A.w !== B.w || A.h !== B.h) throw new Error('sizes differ');
const { w: W, h: H } = A, labels = ['metal r0', 'metal r0.2', 'metal r0.4', 'metal r0.6', 'metal r0.8', 'metal r1', 'dielectric r1'];
// a sphere pixel: lit in the WebGL frame (black clear) and not the page's white in the WebGPU frame (transparent clear);
// the page body's 8 px margin is white in both.
const nonBlack = (x, y) => { const i = (y * W + x) * 4; return A.d[i] + A.d[i + 1] + A.d[i + 2] > 0 && B.d[i] + B.d[i + 1] + B.d[i + 2] < 765; };
// columns: split the lit x-range of the WebGL frame into seven runs of lit columns.
const litCol = []; for (let x = 0; x < W; x++) { let any = false; for (let y = 0; y < H && !any; y++) any = nonBlack(x, y); litCol.push(any); }
const runs = []; for (let x = 0; x < W; x++) if (litCol[x] && (x === 0 || !litCol[x - 1])) { let e = x; while (e + 1 < W && litCol[e + 1]) e++; runs.push([x, e]); }
console.log(`frame ${W}x${H}, ${runs.length} sphere runs`);
let tn = 0, tover = 0;
runs.slice(0, 7).forEach(([x0, x1], c) => {
	let y0 = H, y1 = 0; for (let y = 0; y < H; y++) for (let x = x0; x <= x1; x++) if (nonBlack(x, y)) { y0 = Math.min(y0, y); y1 = Math.max(y1, y); }
	const cx = (x0 + x1 + 1) / 2, cy = (y0 + y1 + 1) / 2, r = Math.min(x1 - x0 + 1, y1 - y0 + 1) / 2 - 2;
	let n = 0, over = 0, sum = 0, max = 0; const sa = [0, 0, 0], sb = [0, 0, 0];
	for (let y = y0; y <= y1; y++) for (let x = x0; x <= x1; x++) { if ((x + 0.5 - cx) ** 2 + (y + 0.5 - cy) ** 2 > r * r) continue;
		const i = (y * W + x) * 4; n++; let d = 0;
		for (let k = 0; k < 3; k++) { const e = Math.abs(A.d[i + k] - B.d[i + k]); d = Math.max(d, e); sum += e; sa[k] += A.d[i + k]; sb[k] += B.d[i + k]; }
		max = Math.max(max, d); if (d > 2) over++; }
	tn += n; tover += over; const m = (s) => s.map((v) => (v / n).toFixed(1)).join(',');
	console.log(`${(labels[c] ?? '?').padEnd(14)} r ${r.toFixed(1)} px ${String(n).padStart(6)}  >2: ${String(over).padStart(5)} (${(100 * over / n).toFixed(2)}%)  meanAbs ${(sum / (3 * n)).toFixed(3)}  max ${max}  meanRGB webgl ${m(sa)} webgpu ${m(sb)}`);
});
console.log(`inside the spheres: ${tn} px, ${tover} differ by more than 2 (${(100 * tover / tn).toFixed(2)}%)`);

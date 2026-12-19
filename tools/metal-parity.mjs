// Compare two freshly rendered Metal frames as well as each against Three's
// reference. Keep the official e2e result, even if both renderers agree.
//
// `--local` grades pages whose reference three's own frame misses on this Mac
// (docs/grader.md, "Locally graded on Metal"): three's frame is captured
// first, with the page's `(dynamic-range: high)` query answered as this
// Mac's display answers it (tools/dump-webgpu.mjs --hdr-display), then the
// page's `local_rung!` runs with THREE_RS_THREE_FRAMES naming it, and its
// LOCAL-GRADE line must agree with the numbers computed here. A local row
// passes when jsVsReference fails and rustVsJs passes; the official grade is
// still reported and never replaced.
//
// A `local_rung!( page, canvas_only )` (docs/grader.md, "Locally graded on
// Metal, canvas only") also has three's canvas captured alone, the page's
// other elements hidden by visibility (tools/dump-webgpu.mjs --canvas-only),
// into <page>/canvas/; its CANVAS-GRADE line must agree with rustVsCanvas
// here. Such a row passes when jsVsReference fails, rustVsJs fails (the full
// frame's difference is the page's DOM; a page whose full frame passes is an
// ordinary local row) and rustVsCanvas passes, at the same threshold and
// limit.
//
// A `local_rung!( page, held_timers )` (docs/grader.md, "Locally graded on
// Metal, timers held") has three's frame captured with the page's own timers
// held to three's frozen clock (tools/dump-webgpu.mjs --hold-timers), so the
// frame shows the page at time 0 rather than after however many timer steps
// the browser ran; the comparison, threshold and limit are the column's.
//
// A `local_rung!( page, video_frame_held )` (docs/grader.md, "Locally graded
// on Metal, video frame held"; TRS50) has three's frame captured with the
// page's WebCodecs decoder held at 3 s of stream time
// (tools/dump-webgpu.mjs --video-frame-at 3): frames after it are closed
// unseen and the page's flush never settles, so its texture holds the frame
// at 3 s rather than an emptied canvas; the comparison, threshold and limit
// are the column's.
//
// `--webgl` (TRS46, docs/grader.md, "WebGL pages graded on Metal") takes
// `webgl_*` pages, the three.js pages that have no WebGPU version: three's
// frame is drawn by its `WebGLRenderer` (tools/dump-webgpu.mjs --webgl, ANGLE
// on Metal), the port's by the page's `webgl_rung!`. The row's numbers and
// verdict are an ordinary row's (both frames pass the reference and each
// other); its column is its own, never the headline.
//
// `--webgl --calibrate` captures three's WebGL frames only, no port: one
// calibration row per page (jsVsReference on this Mac, the renderer, whether
// the page drew from an animation loop or waited out the render timeout),
// what rung0/METAL-WEBGL.md records. A page that errors gets a row with its
// error, and the run goes on.
import { execFileSync, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const root = fileURLToPath(new URL('../', import.meta.url));
const three = path.resolve(process.env.THREE_JS_DIR || path.join(os.homedir(), 'src/vendor/three.js'));
const env = { ...process.env, THREE_JS_DIR: three };
const defaults = ['webgpu_layers', 'webgpu_lines_fat_raycasting', 'webgpu_materials_texture_manualmipmap'];

// The arguments after the page of `name`'s `local_rung!` in `tests/e2e/main.rs`:
// `local_rung!( name, … )`, or `local_rung!( "name-with-hyphen", module, … )` for a
// page whose three.js name a Rust module cannot spell (TRS44).
function rungArgs(name) {
	const e2e = fs.readFileSync(path.join(root, 'tests/e2e/main.rs'), 'utf8');
	// rustfmt breaks a call too long for a line over several: join them first.
	const calls = e2e.replace(/^\s*local_rung!\(\n([^;]*?)^\s*\);/gm, (_, args) => 'local_rung!(' + args.split('\n').map(a => a.trim()).join('') + ');');
	for (const line of calls.split('\n')) {
		const rest = line.trim().match(/^local_rung!\((.*)\);?$/)?.[1];
		if (!rest) continue;
		const args = rest.split(',').map(arg => arg.trim().replace(/^"|"$/g, '')).filter(Boolean);
		if (args[0] === name || args[0] === name.replaceAll('-', '_')) return args.slice(1);
	}
	return [];
}

// Whether `tests/e2e/main.rs` grades `name` with `local_rung!( name, canvas_only )`.
function canvasOnlyRung(name) {
	return rungArgs(name).includes('canvas_only');
}

// Whether `tests/e2e/main.rs` grades `name` with `local_rung!( name, held_timers )`.
function heldTimersRung(name) {
	return rungArgs(name).includes('held_timers');
}
// The stream time a `local_rung!( name, video_frame_held )` holds three's decoder at, s.
const VIDEO_FRAME_HELD_AT = 3;
// Whether `tests/e2e/main.rs` grades `name` with `local_rung!( name, video_frame_held )`.
function videoFrameHeldRung(name) {
	return rungArgs(name).includes('video_frame_held');
}

function renderRust(name, out, local = null, canvasOnly = false) {
	const testName = (name === 'webgpu_clipping' || name === 'webgpu_clipping_stencil')
		? 'clipping::' + name : name.replaceAll('-', '_');
	const file = path.join(root, 'target/e2e', name, 'actual.png');
	const previous = fs.statSync(file, { bigint: true, throwIfNoEntry: false });
	const start = BigInt(Date.now());
	const run = spawnSync('cargo', [
		'test', '--locked', '-p', 'three-rs', '--test', 'e2e', '--',
		'--exact', testName, '--include-ignored', '--test-threads=1', '--nocapture',
	], { cwd: root, env: local ? { ...env, THREE_RS_THREE_FRAMES: local } : env, encoding: 'utf8' });
	if (run.error) throw run.error;
	const log = path.join(out, 'rust.log');
	fs.writeFileSync(log, run.stdout + run.stderr);
	const fail = reason => { throw new Error(name + ' ' + reason + ' (see ' + log + ')'); };
	if (!run.stdout.includes('test ' + testName + ' ... ')) fail('the exact e2e test did not run');
	const current = fs.statSync(file, { bigint: true, throwIfNoEntry: false });
	if (!current?.isFile() || current.mtimeMs < start || current.mtimeNs === previous?.mtimeNs) {
		fail('missing or stale Rust frame, expected a fresh ' + file);
	}
	const adapter = run.stdout.match(/adapter: AdapterInfo \{ name: "(Apple [^"]+)", .*backend: Metal,/);
	if (!adapter) fail('expected Apple hardware and the Metal backend');
	const result = run.stdout.match(/compare: Comparison \{ .*num_different_pixels: (\d+), .*pass: (true|false) \}/);
	if (!result) fail('no official comparison');
	const pass = result[2] === 'true';
	let grade = null;
	if (local) {
		const line = run.stdout.match(/LOCAL-GRADE \S+ rustVsReference (\d+) jsVsReference (\d+) rustVsJs (\d+) anyRgbDelta (\d+) (pass|fail)/);
		if (!line) fail('no LOCAL-GRADE line: is the page a local_rung!?');
		grade = {
			rustVsReference: Number(line[1]), jsVsReference: Number(line[2]),
			rustVsJs: Number(line[3]), anyRgbDelta: Number(line[4]), pass: line[5] === 'pass',
		};
		if (canvasOnly) {
			const canvas = run.stdout.match(/CANVAS-GRADE \S+ rustVsCanvas (\d+) anyRgbDelta (\d+) (pass|fail)/);
			if (!canvas) fail('no CANVAS-GRADE line: is the page a local_rung!( page, canvas_only )?');
			grade.rustVsCanvas = Number(canvas[1]);
			grade.canvasAnyRgbDelta = Number(canvas[2]);
			grade.pass = canvas[3] === 'pass';
		}
		const localMiss = run.status === 101
			&& /local frame wrong in |three's own frame passes its reference|canvas wrong in |the port's full frame passes three's/.test(run.stderr);
		if (grade.pass ? run.status !== 0 : !localMiss) fail('unexpected cargo test result');
	} else {
		const referenceMiss = run.status === 101 && run.stderr.includes('diff wrong in ');
		if (pass ? run.status !== 0 : !referenceMiss) {
			fail('unexpected cargo test result');
		}
	}
	const png = path.join(out, 'rust.png');
	fs.copyFileSync(file, png);
	return { png, adapter: adapter[1], pixels: Number(result[1]), pass, grade };
}

// The renderer string of a WebGL context drawn on this Mac's GPU through
// ANGLE's Metal back end, never a software one.
const isMetalWebgl = c => /\bApple\b/.test(c.renderer) && /\bMetal\b/.test(c.renderer) && !/SwiftShader|llvmpipe|Software/i.test(c.renderer);

function renderThree(name, out, local = false, canvasOnly = false, holdTimers = false, webgl = false, timeout = undefined, videoFrameHeld = false) {
	execFileSync(process.execPath, ['tools/dump-webgpu.mjs', name, '--out', out, ...(local ? ['--hdr-display'] : []),
		...(canvasOnly ? ['--canvas-only'] : []), ...(holdTimers ? ['--hold-timers'] : []), ...(webgl ? ['--webgl'] : []),
		...(videoFrameHeld ? ['--video-frame-at', String(VIDEO_FRAME_HELD_AT)] : [])],
		{ cwd: root, env, stdio: 'inherit', timeout });
	const dump = JSON.parse(fs.readFileSync(path.join(out, 'dump.json'), 'utf8'));
	if (webgl) {
		if (dump.errors.length) throw new Error(name + ' reported errors (see ' + out + '/dump.json)');
		if (!dump.webgl?.contexts?.length || !dump.webgl.contexts.every(isMetalWebgl)) {
			throw new Error('Expected WebGL on Apple Metal hardware in Chrome, got ' + JSON.stringify(dump.webgl));
		}
		return {
			png: path.join(out, 'actual_full.png'), browser: dump.browser, adapter: dump.webgl.contexts[0].renderer,
			hdrDisplay: dump.hdrDisplay, renderTimeout: dump.renderTimeout, webglContexts: dump.webgl.contexts,
		};
	}
	if (dump.errors.length || !dump.passes.some(p => p.kind === 'render' && p.cmds.length)) {
		throw new Error(name + ' failed to render cleanly (see ' + out + '/dump.json)');
	}
	if (canvasOnly && !(dump.canvasOnly?.requested && dump.canvasOnly.webgpuCanvases?.length)) {
		throw new Error(name + ' was not captured canvas-only (see ' + out + '/dump.json)');
	}
	if (holdTimers && !dump.holdTimers?.requested) {
		throw new Error(name + ' was not captured with its timers held (see ' + out + '/dump.json)');
	}
	if (videoFrameHeld && !(dump.videoFrameAt?.requested && dump.videoFrameAt.seconds === VIDEO_FRAME_HELD_AT
		&& dump.videoFrameAt.delivered > 0 && dump.videoFrameAt.dropped > 0)) {
		throw new Error(name + ' was not captured with its video decoder held at ' + VIDEO_FRAME_HELD_AT + ' s (see ' + out + '/dump.json)');
	}
	const isMetal = a => a?.vendor === 'apple' && /^metal-/.test(a.architecture) && a.isFallbackAdapter === false;
	if (!dump.adapters.length || !dump.adapters.every(isMetal)) {
		throw new Error('Expected Apple Metal hardware in Chrome, got ' + JSON.stringify(dump.adapters));
	}
	return {
		png: path.join(out, 'actual_full.png'), browser: dump.browser, adapter: dump.adapters[0],
		hdrDisplay: dump.hdrDisplay,
	};
}

async function measure(name, out, Image, local, webgl = false) {
	// Locally, three's frame first: the Rust test grades against it.
	const canvasOnly = local && canvasOnlyRung(name);
	const holdTimers = local && heldTimersRung(name);
	const videoFrameHeld = local && videoFrameHeldRung(name);
	const js = local ? renderThree(name, out, true, false, holdTimers, false, undefined, videoFrameHeld) : null;
	const jsCanvas = canvasOnly ? renderThree(name, path.join(out, 'canvas'), true, true, holdTimers) : null;
	const rust = renderRust(name, out, local ? path.dirname(out) : null, canvasOnly);
	const browserFrame = js ?? renderThree(name, out, false, false, false, webgl);
	const read = async (file, w, h) => {
		const frame = await Image.read(file);
		if (frame.width !== w || frame.height !== h) {
			throw new Error(file + ' expected ' + w + 'x' + h + ', got ' + frame.width + 'x' + frame.height);
		}
		return frame;
	};
	const reference = await read(path.join(three, 'examples/screenshots', name + '.jpg'), 400, 250);
	const native = (await read(rust.png, 800, 500)).scale(0.5);
	const browser = (await read(browserFrame.png, 800, 500)).scale(0.5);
	// Three's own Image.compare, exactly as in src/testing/compare.mjs.
	const compare = (a, b, threshold = 0.1) => a.compare(b, b.clone(), threshold);
	const passes = n => n / (reference.width * reference.height) * 100 < 0.1;
	const rustVsReference = compare(reference, native);
	if (rustVsReference !== rust.pixels || passes(rustVsReference) !== rust.pass) {
		throw new Error(name + ' Rust frame disagrees with its official test result');
	}
	const jsVsReference = compare(reference, browser);
	const rustVsJs = compare(browser, native);
	const anyRgbDelta = compare(browser, native, 0);
	if (local && (rust.grade.rustVsReference !== rustVsReference || rust.grade.jsVsReference !== jsVsReference
		|| rust.grade.rustVsJs !== rustVsJs || rust.grade.anyRgbDelta !== anyRgbDelta)) {
		throw new Error(name + ' the local rung\'s LOCAL-GRADE line disagrees with this script: '
			+ JSON.stringify(rust.grade));
	}
	const row = {
		name, local, canvasOnly, webgl, rustAdapter: rust.adapter, jsAdapter: browserFrame.adapter, browser: browserFrame.browser,
		hdrDisplay: browserFrame.hdrDisplay,
		rustVsReference, jsVsReference, rustVsJs, anyRgbDelta,
		rustPass: rust.pass, jsPass: passes(jsVsReference), localPass: passes(rustVsJs),
	};
	if (canvasOnly) {
		const canvas = await read(jsCanvas.png, 800, 500).then(frame => frame.scale(0.5));
		row.rustVsCanvas = compare(canvas, native);
		row.canvasAnyRgbDelta = compare(canvas, native, 0);
		row.canvasPass = passes(row.rustVsCanvas);
		if (rust.grade.rustVsCanvas !== row.rustVsCanvas || rust.grade.canvasAnyRgbDelta !== row.canvasAnyRgbDelta) {
			throw new Error(name + ' the canvas rung\'s CANVAS-GRADE line disagrees with this script: '
				+ JSON.stringify(rust.grade));
		}
	}
	return row;
}

// A row's verdict: the official one (both frames pass the reference and each
// other), or, locally, three missing its reference while the port matches it;
// canvas only, three missing its reference, the full frames apart and the
// port matching three's canvas.
const passed = row => row.canvasOnly
	? !row.jsPass && !row.localPass && row.canvasPass
	: row.local
		? !row.jsPass && row.localPass
		: row.rustPass && row.jsPass && row.localPass;

// `--webgl --calibrate`: three's WebGL frame against its reference on this
// Mac, one row per page; no port is rendered.
async function calibrate(name, out, Image) {
	const read = async (file, w, h) => {
		const frame = await Image.read(file);
		if (frame.width !== w || frame.height !== h) {
			throw new Error(file + ' expected ' + w + 'x' + h + ', got ' + frame.width + 'x' + frame.height);
		}
		return frame;
	};
	try {
		const three = renderThree(name, out, false, false, false, true, 4 * 60 * 1000);
		const reference = await read(path.join(env.THREE_JS_DIR, 'examples/screenshots', name + '.jpg'), 400, 250);
		const browser = (await read(three.png, 800, 500)).scale(0.5);
		const jsVsReference = reference.compare(browser, browser.clone(), 0.1);
		return {
			name, webgl: true, calibrate: true, jsAdapter: three.adapter, browser: three.browser,
			renderTimeout: three.renderTimeout, jsVsReference, jsPass: jsVsReference / (reference.width * reference.height) * 100 < 0.1,
		};
	} catch (error) {
		return { name, webgl: true, calibrate: true, error: String(error.message || error).split('\n')[0] };
	}
}

async function main() {
	const args = process.argv.slice(2);
	const local = args.includes('--local');
	const webgl = args.includes('--webgl');
	const calibrating = args.includes('--calibrate');
	const given = args.filter(a => !['--local', '--webgl', '--calibrate'].includes(a));
	const names = given.length ? given : defaults;
	const prefix = webgl ? /^webgl_[a-zA-Z0-9_-]+$/ : /^webgpu_[a-zA-Z0-9_-]+$/;
	if (!names.every(n => prefix.test(n)) || new Set(names).size !== names.length
		|| (local && !given.length) || (webgl && (local || !given.length)) || (calibrating && !webgl)) {
		throw new Error('usage: node tools/metal-parity.mjs [--local] [webgpu_example ...] | --webgl [--calibrate] webgl_example ...'
			+ ' (unique names; --local and --webgl name their pages)');
	}
	if (process.platform !== 'darwin') throw new Error('Requires an Apple Silicon Mac');
	const git = (...args) => execFileSync('git', ['-C', three, ...args], { encoding: 'utf8' }).trim();
	const revision = git('rev-parse', 'HEAD');
	if (revision !== '5f610f516730eb11e0166d9fc21dfc34538dcdeb') {
		throw new Error('Expected three.js at 5f610f5, got ' + revision);
	}
	if (git('status', '--porcelain')) {
		throw new Error('Use a clean three.js checkout at ' + three);
	}
	const { Image } = await import(pathToFileURL(path.join(three, 'test/e2e/image.js')).href);
	fs.mkdirSync(path.join(root, 'target'), { recursive: true });
	const dir = fs.mkdtempSync(path.join(root, 'target/metal-parity-'));
	console.log('three.js', revision, 'evidence', dir);
	const rows = [];
	for (const name of names) {
		const out = path.join(dir, name);
		fs.mkdirSync(out);
		rows.push(calibrating ? await calibrate(name, out, Image) : await measure(name, out, Image, local, webgl));
		if (calibrating) console.log('CALIBRATE ' + JSON.stringify(rows.at(-1)));
	}
	fs.writeFileSync(path.join(dir, 'report.json'), JSON.stringify({ revision, local, webgl, calibrate: calibrating, rows }, null, 2) + '\n');
	if (calibrating) {
		console.table(rows, ['name', 'jsVsReference', 'jsPass', 'renderTimeout', 'error']);
		return;
	}
	console.table(rows, ['name', 'rustVsReference', 'jsVsReference', 'rustVsJs', 'anyRgbDelta', 'rustPass', 'jsPass', 'localPass',
		...(rows.some(row => row.canvasOnly) ? ['rustVsCanvas', 'canvasAnyRgbDelta', 'canvasPass'] : [])]);
	if (!rows.every(passed)) process.exitCode = 1;
}

main().catch(error => {
	console.error(error.message);
	process.exitCode = 2;
});

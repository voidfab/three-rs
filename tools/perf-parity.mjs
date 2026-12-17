// The performance column beside the parity grade (EP1): for the same page,
// three.js under Chrome (WebGPU, Dawn on Metal) and three-rs native (the
// viewer, wgpu on Metal), on the same Mac, at the same frame rate and size.
//
//   node tools/perf-parity.mjs [--seconds S] [--pace HZ] [--viewer PATH]
//                              [--out DIR] [--headed] webgpu_page ...
//
// For each page, each side runs S seconds (default 20) paced at HZ (default
// 60: the browser's requestAnimationFrame under a 60 Hz display, the viewer's
// `--pace`), after a warm-up, at 800x500, and reports:
//
//   frame_ms     each frame from its start to the GPU done with it
//                (browser: the rAF callback's start to the queue's
//                onSubmittedWorkDone(); native: animate() to device idle):
//                median and p95.
//   cpu_ms       the CPU half (browser: the rAF callback; native: animate()).
//   gpu_wait_ms  frame minus CPU: the only GPU figure either side reads here
//                (three-rs records no timestamp queries; three's
//                trackTimestamp is a renderer option the page sets, not us).
//   fps          frames drawn per second (a frame is drawn when it submits).
//   still        whether two screenshots 1 s apart are identical (the browser
//                side), and the frames each side drew per second meanwhile:
//                neither the page nor the viewer stops drawing a still scene.
//   power        `top`'s POWER column (Activity Monitor's energy impact),
//                summed over the side's processes (Chrome: the browser and
//                every helper it started; native: the viewer), median of
//                one-second samples, the first sample dropped (no sudo, no
//                powermetrics).
//   cost_ms      native only: the same frames unpaced, back to back (the
//                viewer's --headless default), the cost with no vsync wait.
//
// The browser's adapter is read in the page (`requestAdapter()` wrapped) and
// the run refuses anything but Apple hardware on Metal that is not a fallback
// adapter: headless Chrome on a Mac with no GPU would otherwise fall back to
// SwiftShader and the column would compare against software.
//
// Reads Chrome and puppeteer-core from $THREE_JS_DIR/node_modules as
// tools/dump-webgpu.mjs does, and serves that checkout untouched (no
// deterministic injection: the page runs as a visitor sees it). Writes
// DIR/<page>/{browser,native-paced,native-cost}.json and DIR/perf.json, and
// prints a table.
import { execFileSync, spawn } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const root = fileURLToPath(new URL('../', import.meta.url));
const three = path.resolve(process.env.THREE_JS_DIR || path.join(os.homedir(), 'src/vendor/three.js'));
const WIDTH = 800;
const HEIGHT = 500;
const WARMUP_S = 3;

function usage(msg) {
	if (msg) console.error(msg);
	console.error('usage: node tools/perf-parity.mjs [--seconds S] [--pace HZ] [--viewer PATH] [--out DIR] [--headed] webgpu_page ...');
	process.exit(64);
}

function parse(argv) {
	const o = { seconds: 20, pace: 60, viewer: path.join(root, 'target/release/viewer'), out: path.join(root, 'target/perf'), headed: false, pages: [] };
	for (let i = 0; i < argv.length; i++) {
		const a = argv[i];
		const value = () => argv[++i] ?? usage(a + ' needs a value');
		if (a === '--seconds') o.seconds = Number(value());
		else if (a === '--pace') o.pace = Number(value());
		else if (a === '--viewer') o.viewer = path.resolve(value());
		else if (a === '--out') o.out = path.resolve(value());
		else if (a === '--headed') o.headed = true;
		else if (/^webgpu_[a-zA-Z0-9_-]+$/.test(a)) o.pages.push(a);
		else usage('unrecognised argument: ' + a);
	}
	if (!o.pages.length || !(o.seconds > 0) || !(o.pace > 0)) usage();
	return o;
}

// Nearest rank, the same rule as src/bin/viewer_perf.rs.
export function percentile(values, p) {
	if (!values.length) return 0;
	const sorted = [...values].sort((a, b) => a - b);
	return sorted[Math.round((sorted.length - 1) * Math.min(Math.max(p, 0), 1))];
}

const stats = values => ({ median: percentile(values, 0.5), p95: percentile(values, 0.95), max: percentile(values, 1) });

// `top -l` text to {pid: [power per sample]}; the first sample is dropped by
// the caller (top's first POWER column is not a delta).
export function parseTop(text) {
	const samples = [];
	let current = null;
	for (const line of text.split('\n')) {
		if (/^\s*PID\s+POWER/.test(line)) {
			current = new Map();
			samples.push(current);
			continue;
		}
		const m = line.match(/^\s*(\d+)\s+([\d.]+)\s+([\d.]+)\s/);
		if (m && current) current.set(Number(m[1]), { power: Number(m[2]), cpu: Number(m[3]) });
	}
	return samples;
}

// The pids under `pid`, itself included, from one `ps` read.
function tree(pid) {
	const rows = execFileSync('ps', ['-A', '-o', 'pid=,ppid='], { encoding: 'utf8' })
		.trim().split('\n').map(l => l.trim().split(/\s+/).map(Number));
	const out = new Set([pid]);
	let grew = true;
	while (grew) {
		grew = false;
		for (const [p, pp] of rows) if (out.has(pp) && !out.has(p)) { out.add(p); grew = true; }
	}
	return out;
}

// Samples every process for `seconds` and sums POWER and %CPU over the pids
// `pids()` names at the end (Chrome starts helpers late).
function sampleEnergy(seconds) {
	const top = spawn('top', ['-l', String(seconds + 1), '-s', '1', '-stats', 'pid,power,cpu,command'], { stdio: ['ignore', 'pipe', 'ignore'] });
	let text = '';
	top.stdout.on('data', d => { text += d; });
	const done = new Promise(resolve => top.on('close', () => resolve()));
	return async pids => {
		await done;
		const set = pids();
		const samples = parseTop(text).slice(1);
		const power = samples.map(s => [...s].filter(([p]) => set.has(p)).reduce((a, [, v]) => a + v.power, 0));
		const cpu = samples.map(s => [...s].filter(([p]) => set.has(p)).reduce((a, [, v]) => a + v.cpu, 0));
		return { samples: power.length, power: stats(power), cpu_percent: stats(cpu), processes: set.size };
	};
}

// --------------------------------------------------------------- the browser

const SPY = `(() => {
	const P = window.__perf = { frames: [], adapters: [], queue: null, current: null };
	if (navigator.gpu) {
		const request = navigator.gpu.requestAdapter.bind(navigator.gpu);
		navigator.gpu.requestAdapter = async (options) => {
			const adapter = await request(options);
			if (adapter) {
				const i = adapter.info || {};
				P.adapters.push({ vendor: i.vendor, architecture: i.architecture, description: i.description,
					isFallbackAdapter: i.isFallbackAdapter ?? adapter.isFallbackAdapter ?? null });
			}
			return adapter;
		};
	}
	if (window.GPUQueue) {
		const submit = GPUQueue.prototype.submit;
		GPUQueue.prototype.submit = function (buffers) {
			P.queue = this;
			if (P.current) P.current.submits++;
			return submit.call(this, buffers);
		};
	}
	const raf = window.requestAnimationFrame.bind(window);
	window.requestAnimationFrame = (callback) => raf((ts) => {
		const start = performance.now();
		const record = { start, cpu: 0, total: null, submits: 0 };
		P.current = record;
		try {
			callback(ts);
		} finally {
			P.current = null;
			record.cpu = performance.now() - start;
			if (P.recording) {
				P.frames.push(record);
				if (record.submits && P.queue) {
					P.queue.onSubmittedWorkDone().then(() => { record.total = performance.now() - start; });
				}
			}
		}
	});
})();`;

async function importFromVendor(pkg, rel) {
	return import(pathToFileURL(path.join(three, 'node_modules', pkg, rel)).href);
}

async function runBrowser(page, o, dir) {
	const { default: puppeteerFull } = await importFromVendor('puppeteer', 'lib/puppeteer/puppeteer.js');
	const { default: puppeteer } = await importFromVendor('puppeteer-core', 'lib/puppeteer/puppeteer-core.js');
	const serverMod = await import(pathToFileURL(path.join(three, 'utils/server.js')).href);
	const server = serverMod.createServer({ root: three });
	const port = await new Promise((resolve, reject) => {
		server.once('error', reject);
		server.listen(0, '127.0.0.1', () => resolve(server.address().port));
	});
	const browser = await puppeteer.launch({
		executablePath: process.env.CHROME || await puppeteerFull.executablePath(),
		headless: o.headed ? false : 'new',
		args: ['--hide-scrollbars', '--enable-unsafe-webgpu'],
		defaultViewport: { width: WIDTH, height: HEIGHT, deviceScaleFactor: 1 },
		protocolTimeout: 0,
		userDataDir: path.join(root, 'target', '.perf-parity-profile'),
	});
	try {
		const tab = await browser.newPage();
		await tab.setCacheEnabled(false);
		await tab.evaluateOnNewDocument(SPY);
		const errors = [];
		tab.on('pageerror', e => errors.push(String(e.message || e)));
		await tab.goto(`http://localhost:${port}/examples/${page}.html`, { waitUntil: 'networkidle0', timeout: 300000 });
		await tab.waitForNetworkIdle({ timeout: 300000, idleTime: 1000 });
		await new Promise(r => setTimeout(r, WARMUP_S * 1000));
		const adapters = await tab.evaluate(() => window.__perf.adapters);
		const metal = a => a?.vendor === 'apple' && /^metal-/.test(a.architecture || '') && a.isFallbackAdapter !== true;
		if (!adapters.length || !adapters.every(metal)) {
			throw new Error(page + ': expected Apple Metal hardware in Chrome (not a fallback adapter), got ' + JSON.stringify(adapters));
		}
		// Still: two screenshots a second apart, before the recorded run.
		const a = await tab.screenshot({ type: 'png' });
		await new Promise(r => setTimeout(r, 1000));
		const b = await tab.screenshot({ type: 'png' });
		const still = Buffer.compare(a, b) === 0;
		const pid = browser.process().pid;
		const energy = sampleEnergy(o.seconds);
		await tab.evaluate(() => { window.__perf.recording = true; });
		await new Promise(r => setTimeout(r, o.seconds * 1000));
		await tab.evaluate(() => { window.__perf.recording = false; });
		await new Promise(r => setTimeout(r, 500));
		const frames = await tab.evaluate(() => window.__perf.frames);
		const power = await energy(() => tree(pid));
		const drawn = frames.filter(f => f.submits > 0);
		const done = drawn.filter(f => f.total !== null);
		const intervals = drawn.slice(1).map((f, i) => f.start - drawn[i].start);
		const span = drawn.length > 1 ? (drawn[drawn.length - 1].start - drawn[0].start) / 1000 : 0;
		const result = {
			page, side: 'browser', browser: await browser.version(), adapter: adapters[0], errors,
			width: WIDTH, height: HEIGHT, seconds: o.seconds,
			callbacks: frames.length, frames: drawn.length, fps: span ? (drawn.length - 1) / span : 0,
			frame_ms: stats(done.map(f => f.total)), cpu_ms: stats(drawn.map(f => f.cpu)),
			gpu_wait_ms: stats(done.map(f => f.total - f.cpu)), interval_ms: stats(intervals),
			still, ...power,
		};
		fs.writeFileSync(path.join(dir, 'browser.json'), JSON.stringify(result, null, 2));
		return result;
	} finally {
		await browser.close();
		server.close();
	}
}

// ------------------------------------------------------------------ native

function runViewer(page, o, dir, paced) {
	const file = path.join(dir, paced ? 'native-paced.json' : 'native-cost.json');
	const frames = paced ? Math.round((o.seconds + WARMUP_S) * o.pace) : 300 + 10;
	const args = [page, '--headless', '--width', String(WIDTH), '--height', String(HEIGHT), '--frames', String(frames), '--perf', file];
	if (paced) args.push('--pace', String(o.pace));
	const child = spawn(o.viewer, args, { cwd: root, env: { ...process.env, THREE_JS_DIR: three }, stdio: ['ignore', 'pipe', 'pipe'] });
	let log = '';
	child.stdout.on('data', d => { log += d; });
	child.stderr.on('data', d => { log += d; });
	// The paced run's energy: sampled once the warm-up has gone by.
	const energy = paced ? new Promise(resolve => setTimeout(() => resolve(sampleEnergy(o.seconds)), WARMUP_S * 1000)) : null;
	return new Promise((resolve, reject) => {
		child.on('close', async code => {
			fs.writeFileSync(file.replace(/\.json$/, '.log'), log);
			if (code !== 0) return reject(new Error(page + ': viewer exited ' + code + ' (see ' + file.replace(/\.json$/, '.log') + ')'));
			const result = { side: 'native', ...JSON.parse(fs.readFileSync(file, 'utf8')) };
			delete result.samples;
			if (energy) Object.assign(result, await (await energy)(() => new Set([child.pid])));
			resolve(result);
		});
	});
}

// ------------------------------------------------------------------- table

const f = (n, d = 2) => (n === undefined || n === null ? '-' : Number(n).toFixed(d));

async function main() {
	const o = parse(process.argv.slice(2));
	if (process.platform !== 'darwin') throw new Error('Requires an Apple Silicon Mac');
	if (!fs.existsSync(o.viewer)) throw new Error('no viewer at ' + o.viewer + ': cargo build --release --bin viewer');
	fs.mkdirSync(o.out, { recursive: true });
	const host = execFileSync('sysctl', ['-n', 'machdep.cpu.brand_string'], { encoding: 'utf8' }).trim();
	// A copied checkout (a host with no git clone of three.js) names its revision in THREE_JS_REV.
	let rev = process.env.THREE_JS_REV || 'unknown';
	try {
		rev = execFileSync('git', ['-C', three, 'rev-parse', '--short', 'HEAD'], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim();
	} catch {}
	const rows = [];
	const report = { host, three: rev, seconds: o.seconds, pace: o.pace, width: WIDTH, height: HEIGHT, rows };
	for (const page of o.pages) {
		const dir = path.join(o.out, page);
		fs.mkdirSync(dir, { recursive: true });
		const load = os.loadavg()[0];
		const browser = await runBrowser(page, o, dir);
		const paced = await runViewer(page, o, dir, true);
		const cost = await runViewer(page, o, dir, false);
		rows.push({ page, load, browser, native: paced, cost: cost.frame_ms });
		// written after every page, so a run cut short keeps the pages it measured
		fs.writeFileSync(path.join(o.out, 'perf.json'), JSON.stringify(report, null, 2));
		console.log(page + ' done');
	}
	console.log(`\n${host}, three ${report.three}, ${WIDTH}x${HEIGHT}, ${o.seconds} s paced at ${o.pace} Hz`);
	console.log('page | side | frame ms median / p95 | cpu ms median / p95 | gpu wait ms median | fps | still | power median | cpu % median');
	for (const r of rows) {
		for (const [side, s] of [['three.js/Chrome', r.browser], ['three-rs native', r.native]]) {
			console.log([r.page, side, f(s.frame_ms.median) + ' / ' + f(s.frame_ms.p95), f(s.cpu_ms.median) + ' / ' + f(s.cpu_ms.p95),
				f(s.gpu_wait_ms.median), f(s.fps, 1), side.startsWith('three.js') ? String(s.still) : '-', f(s.power?.median, 1),
				f(s.cpu_percent?.median, 1)].join(' | '));
		}
		console.log([r.page, 'native unpaced cost', f(r.cost.median) + ' / ' + f(r.cost.p95), '', '', '', '', '', ''].join(' | '));
	}
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) {
	main().catch(err => {
		console.error(err);
		process.exit(1);
	});
}

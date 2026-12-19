#!/usr/bin/env node
// Dump the WGSL and GPU descriptors Three's WebGPURenderer hands the driver
// for one example, the same way every rung's scout has done it by hand with
// a throwaway puppeteer script in the vendor tree. This is that script, kept.
//
// Usage:
//   node tools/dump-webgpu.mjs <example_name> [--out DIR] [--html FILE] [--hdr-display] [--first-frame] [--canvas-only] [--hold-timers] [--video-frame-at S] [--webgl]
//
// `--html FILE` serves FILE in place of the checkout's
// `examples/<example_name>.html`, for a page that is not a three.js example
// (tools/dump-pages/, e.g. one fogged material in isolation). It is served at
// that same URL, so the page's import map and relative asset paths resolve
// against the checkout exactly as an example's do.
//
// `--hdr-display` answers the page's `matchMedia( '(dynamic-range: high)' )`
// as a high-dynamic-range display would: `matches` is true. Headless Chrome
// has no display and answers `standard`, which is not the Mac's built-in XDR
// panel, and its media emulation (`Emulation.setEmulatedMedia`) does not take
// `dynamic-range` (tried on the M2 Max, TRS31), so the query itself is
// answered, in the page before its scripts run; every other query is the
// browser's. A page that branches on it (`webgpu_hdr` shows a DOM warning
// box over its canvas when it does not match) then takes its HDR-display
// branch. Nothing the renderer draws changes. dump.json's `hdrDisplay`
// records the request and what the page's `matchMedia()` answers.
// `tools/metal-parity.mjs --local` passes it.
//
// The frame waits for the page's textures. Three's e2e harness lets the page
// draw exactly one frame and grabs it; a texture whose load begins while that
// frame builds its shaders (`bayer16()` in `Bayer.js` starts an
// `ImageBitmapLoader` on its embedded PNG the first time a material calls it)
// has no image yet, so three draws with a placeholder the frame never shows
// in a browser that keeps animating. When a load (`fetch`, a body read,
// `createImageBitmap` or an `<img>`'s `src`) begins during the frame, the tool
// waits until every load has settled, then hands the animation loop the one
// callback the deterministic `requestAnimationFrame` dropped after the frame,
// with the same frozen clock, and grabs that frame instead (again, up to four
// times, while each frame begins another load). A page that starts no load
// while it draws is grabbed as before, from its first and only frame.
// dump.json's `settle` records the loads and the frames drawn.
// `--first-frame` keeps three's own timing: the first frame, loads or not.
//
// `--canvas-only` grabs three's WebGPU canvas alone: every element of the
// page but the canvases the page asked for a `webgpu` context is hidden by
// `visibility` (a style the page gets after three's clean-page.js), so the
// layout, every rectangle the page reads from its DOM and the canvas itself
// are unchanged, and the page's headings, captions and card shadows are not
// in the screenshot. The body's own background stays, as it does behind the
// canvas in three's frame. dump.json's `canvasOnly` records the request, the
// WebGPU canvases found and their rectangles; a page with none is refused.
// `tools/metal-parity.mjs --local` passes it for a `local_rung!( page,
// canvas_only )` (docs/grader.md, "Locally graded on Metal, canvas only").
//
// `--hold-timers` keeps the page's own timers to three's frozen clock.
// Three's deterministic-injection.js pins `performance.now()` and
// `Date.now()` at 0 and draws one frame, but leaves `setTimeout` and
// `setInterval` on the wall clock, so a page that steps itself on a timer
// (`webgpu_compute_sort_bitonic`'s `setTimeout( stepAnimation, 100 )`,
// `webgpu_rendertarget_2d-array_3d`'s `setInterval( loop, 50 )`) is grabbed
// after however many steps the browser ran before the frame: three's e2e
// harness lists both under "Timing issues?". With the clock at 0 no timer
// with a positive delay is due, so the flag holds every such timer the
// page's own code (a script under `examples/`, the direct caller) sets, and
// the frame shows the page at time 0: everything it ran up to its first
// timer. A delay of 0 runs as before, and so do the harness's own timers
// (the deterministic `requestAnimationFrame`'s `setInterval`, whose caller
// is the injection). dump.json's `holdTimers` records the request and the
// timers held. `tools/metal-parity.mjs --local` passes it for a
// `local_rung!( page, held_timers )` (docs/grader.md, "Locally graded on
// Metal, timers held").
//
// `--video-frame-at S` holds a page's WebCodecs decoder at stream time S
// seconds (TRS50, docs/grader.md, "Locally graded on Metal, video frame
// held"). `webgpu_video_frame` decodes a whole file as fast as the decoder
// runs, hands each `VideoFrame` to its texture, and once the file is read
// flushes the decoder and removes its mesh, so by the time three's grader
// draws its one frame the canvas is empty, whatever the video. The flag
// wraps `VideoDecoder` before the page runs: a frame whose timestamp is at
// or before S reaches the page's `output` callback as before, every later
// one is closed unseen, and `flush()` returns a promise that never settles,
// so the page keeps the frame showing at S on its mesh. The tool waits until
// the decoder has produced a frame past S (so the one at S has reached the
// page) before it draws. dump.json's `videoFrameAt` records the request, S,
// the frames delivered and dropped, the last timestamp delivered (µs) and
// the flushes held. `tools/metal-parity.mjs --local` passes it, at 3 s, for
// a `local_rung!( page, video_frame_held )`. It is a change to which frame
// three's texture holds when its frame is taken, never to the comparison.
//
// `--webgl` grabs a `webgl_*` page, drawn by three's `WebGLRenderer` (TRS46,
// docs/grader.md, "WebGL pages graded on Metal"). Nothing of WebGPU is
// recorded (the page asks for no adapter); instead every WebGL context the
// page creates is recorded with the renderer the browser reports for it
// (`WEBGL_debug_renderer_info`, e.g. ANGLE's Metal renderer on the M2 Max),
// in dump.json's `webgl`, and a page that creates none is refused. A WebGL
// page without an animation loop draws from its loaders' callbacks and never
// calls `requestAnimationFrame`, so three's runner waits out its render
// timeout (5 s) and screenshots what the page drew (`test/e2e/puppeteer.js`
// swallows that timeout); this mode does the same, records `renderTimeout`,
// and grabs the frame then. Only in this mode: a WebGPU page whose frame
// times out is still an error.
//
// Reads the three.js checkout at $THREE_JS_DIR (default ~/src/vendor/three.js,
// matching src/testing.rs::vendor_dir) and Chrome + puppeteer-core from that
// checkout's node_modules — nothing is installed or written there. Writes,
// under `--out` (default target/dumps/<example>/):
//
//   dump.json        modules, pipelines, layouts, bind groups, buffers,
//                     textures, samplers, passes and a flat chronological
//                     `order` log of every create/pass/submit call, exactly
//                     as the driver received them, with Three's own labels.
//   mNN_<stage>_<label>.wgsl   one file per shader module, creation order.
//   actual_full.png   the raw 800x500 frame.
//   actual.jpg         scaled preview. Grade the PNG before JPEG encoding.
//
// See docs/dumping.md for what a rung does with this.

import path from 'node:path';
import fs from 'node:fs/promises';
import { fileURLToPath, pathToFileURL } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, '..');

function usage(msg) {
	if (msg) console.error(msg);
	console.error('usage: node tools/dump-webgpu.mjs <example_name> [--out DIR] [--html FILE] [--hdr-display] [--first-frame] [--canvas-only] [--hold-timers] [--video-frame-at S] [--webgl]');
	process.exit(1);
}

function parseArgs(argv) {
	const args = argv.slice(2);
	if (args.length === 0 || args[0].startsWith('-')) usage();
	const example = args[0];
	let out = null;
	let html = null;
	let hdrDisplay = false;
	let firstFrame = false;
	let canvasOnly = false;
	let holdTimers = false;
	let webgl = false;
	let videoFrameAt = null;
	for (let i = 1; i < args.length; i++) {
		if (args[i] === '--out') {
			out = args[++i];
			if (!out) usage('--out needs a DIR');
		} else if (args[i] === '--html') {
			html = args[++i];
			if (!html) usage('--html needs a FILE');
		} else if (args[i] === '--hdr-display') {
			hdrDisplay = true;
		} else if (args[i] === '--first-frame') {
			firstFrame = true;
		} else if (args[i] === '--canvas-only') {
			canvasOnly = true;
		} else if (args[i] === '--hold-timers') {
			holdTimers = true;
		} else if (args[i] === '--webgl') {
			webgl = true;
		} else if (args[i] === '--video-frame-at') {
			videoFrameAt = Number(args[++i]);
			if (!Number.isFinite(videoFrameAt) || videoFrameAt < 0) usage('--video-frame-at needs a time in seconds');
		} else {
			usage(`unrecognised argument: ${args[i]}`);
		}
	}
	if (webgl && canvasOnly) usage('--webgl and --canvas-only do not combine');
	if (webgl !== example.startsWith('webgl_')) usage('--webgl is for webgl_* pages, and every webgl_* page needs it');
	return { example, out, html, hdrDisplay, firstFrame, canvasOnly, holdTimers, webgl, videoFrameAt };
}

const { example, out, html, hdrDisplay, firstFrame, canvasOnly, holdTimers, webgl, videoFrameAt } = parseArgs(process.argv);

const vendorDir = process.env.THREE_JS_DIR
	|| path.join(process.env.HOME, 'src/vendor/three.js');

const outDir = out ? path.resolve(out) : path.join(repoRoot, 'target/dumps', example);
const profileDir = path.join(repoRoot, 'target', '.dump-webgpu-profile');

async function importFromVendor(pkg, rel) {
	const p = path.join(vendorDir, 'node_modules', pkg, rel);
	try {
		await fs.access(p);
	} catch {
		throw new Error(
			`${pkg} not found under ${vendorDir}/node_modules — ` +
			`run "npm ci" in the vendor checkout first (see README.md)`
		);
	}
	return import(pathToFileURL(p).href);
}

// ---------------------------------------------------------------------------
// `--hdr-display`: the page's `(dynamic-range: high)` query matches. The list
// is the browser's own, with only `matches` answered, so its listeners and
// `media` are untouched.
const HDR_DISPLAY_SCRIPT = `(() => {
	const matchMedia = window.matchMedia.bind(window);
	window.matchMedia = (query) => {
		const list = matchMedia(query);
		if (!/\\(\\s*dynamic-range\\s*:\\s*high\\s*\\)/.test(query)) return list;
		return new Proxy(list, {
			get(target, prop) {
				if (prop === 'matches') return true;
				const value = Reflect.get(target, prop);
				return typeof value === 'function' ? value.bind(target) : value;
			},
		});
	};
})();`;

// `--canvas-only`: marks every canvas the page asks for a `webgpu` context, so
// the style below can leave those visible and hide the rest of the page.
const CANVAS_ONLY_MARK = 'data-dump-webgpu-canvas';
const CANVAS_ONLY_SCRIPT = `(() => {
	const getContext = HTMLCanvasElement.prototype.getContext;
	HTMLCanvasElement.prototype.getContext = function (type, ...rest) {
		const context = getContext.call(this, type, ...rest);
		if (type === 'webgpu' && context) this.setAttribute('${CANVAS_ONLY_MARK}', '');
		return context;
	};
})();`;
// `--webgl`: keeps every WebGL context the page creates, so the renderer the
// browser drew it with can be read back once the frame is grabbed.
const WEBGL_SCRIPT = `(() => {
	if (typeof window === 'undefined' || window.__webglContexts) return;
	const contexts = [];
	window.__webglContexts = contexts;
	const getContext = HTMLCanvasElement.prototype.getContext;
	HTMLCanvasElement.prototype.getContext = function (type, ...rest) {
		const context = getContext.call(this, type, ...rest);
		if (/^(webgl2?|experimental-webgl)$/.test(type) && context && !contexts.some((c) => c.context === context)) {
			contexts.push({ type, context });
		}
		return context;
	};
})();`;
const CANVAS_ONLY_STYLE = `body *:not([${CANVAS_ONLY_MARK}]) { visibility: hidden !important; }
[${CANVAS_ONLY_MARK}] { visibility: visible !important; }`;

// `--hold-timers`: a timer with a positive delay set directly by the page's
// own code (its direct caller's script is under `examples/`) is held, never
// scheduled, since three's clock never reaches it. Stack line 0 is `Error`,
// line 1 this wrapper, line 2 its caller.
const HOLD_TIMERS_SCRIPT = `(() => {
	if (typeof window === 'undefined' || window.__heldTimers) return;
	const held = [];
	window.__heldTimers = held;
	for (const name of ['setTimeout', 'setInterval']) {
		const real = window[name];
		window[name] = function (callback, delay, ...rest) {
			const caller = (new Error().stack || '').split('\\n')[2] || '';
			if (Number(delay) > 0 && /\\/examples\\//.test(caller)) {
				held.push({ timer: name, delay: Number(delay), caller: caller.trim() });
				return 0;
			}
			return real.call(window, callback, delay, ...rest);
		};
	}
})();`;

// `--video-frame-at S` (see above): the page's VideoDecoder, its output held
// at S seconds of stream time and its flush never settling.
const videoFrameAtScript = (seconds) => `(() => {
	if (typeof window === 'undefined' || window.__videoFrameAt || !window.VideoDecoder) return;
	const limit = ${seconds} * 1e6;
	const record = { requested: true, seconds: ${seconds}, delivered: 0, dropped: 0, lastTimestamp: null, flushesHeld: 0 };
	window.__videoFrameAt = record;
	const Native = window.VideoDecoder;
	window.VideoDecoder = class extends Native {
		constructor(init) {
			super({ ...init, output(frame) {
				if (frame.timestamp <= limit) {
					record.delivered++;
					record.lastTimestamp = frame.timestamp;
					init.output(frame);
				} else {
					record.dropped++;
					frame.close();
				}
			} });
		}
		flush() {
			record.flushesHeld++;
			super.flush().catch(() => {});
			return new Promise(() => {});
		}
	};
})();`;

// The frame's loads (see "The frame waits for the page's textures" above).
// Counts every load the page begins and keeps the requestAnimationFrame
// callbacks the deterministic one drops once its frame is done, so the tool
// can hand them one more frame. Installed after deterministic-injection.js,
// whose requestAnimationFrame it wraps.
const SETTLE_SCRIPT = `(() => {
	if (typeof window === 'undefined' || window.__settle) return;
	const settle = { begun: 0, pending: 0, dropped: [] };
	window.__settle = settle;
	const track = (promise) => {
		settle.begun++;
		settle.pending++;
		const done = () => { settle.pending--; };
		promise.then(done, done);
		return promise;
	};
	const fetch = window.fetch;
	window.fetch = function (...args) { return track(fetch.apply(this, args)); };
	for (const name of ['arrayBuffer', 'blob', 'json', 'text']) {
		const read = Response.prototype[name];
		Response.prototype[name] = function (...args) { return track(read.apply(this, args)); };
	}
	const createImageBitmap = window.createImageBitmap;
	window.createImageBitmap = function (...args) { return track(createImageBitmap.apply(this, args)); };
	const src = Object.getOwnPropertyDescriptor(HTMLImageElement.prototype, 'src');
	Object.defineProperty(HTMLImageElement.prototype, 'src', {
		...src,
		set(value) {
			track(new Promise((resolve) => {
				this.addEventListener('load', resolve, { once: true });
				this.addEventListener('error', resolve, { once: true });
			}));
			src.set.call(this, value);
		},
	});
	const requestAnimationFrame = window.requestAnimationFrame;
	window.requestAnimationFrame = function (callback) {
		if (window._renderFinished === true) {
			if (!settle.dropped.includes(callback)) settle.dropped.push(callback);
			return 0;
		}
		return requestAnimationFrame.call(this, callback);
	};
})();`;

// The in-page spy. Runs inside Chrome via evaluateOnNewDocument, so it has no
// access to anything in this file's scope — it is a self-contained string.
// Mirrors the wrapping described in the rung10/rung12 scout plans: every
// GPUDevice/GPUCommandEncoder/GPU*PassEncoder/GPUQueue/GPUAdapter method that
// hands the driver something durable is wrapped, and the wrapper records the
// call before delegating to the original.
// ---------------------------------------------------------------------------
const SPY_SCRIPT = String.raw`
(function () {

	if (globalThis.__dumpInjected === true) return;
	globalThis.__dumpInjected = true;

	const dump = {
		modules: [],
		bindGroupLayouts: [],
		pipelineLayouts: [],
		renderPipelines: [],
		computePipelines: [],
		buffers: [],
		textures: [],
		textureViews: [],
		samplers: [],
		bindGroups: [],
		passes: [],
		order: [],
		adapters: [],
		requestedLimits: null,
		grantedLimits: null,
	};
	globalThis.__dump = dump;

	let nextId = 0;
	const idOf = new WeakMap();
	const labelOf = new WeakMap();
	const viewSource = new WeakMap();

	function assignId(obj, label) {
		const id = nextId++;
		idOf.set(obj, id);
		labelOf.set(obj, label ?? null);
		return id;
	}

	function refId(obj) {
		if (obj == null) return null;
		if (!idOf.has(obj)) return { unknown: true, label: obj.label ?? null };
		return idOf.get(obj);
	}

	function refLabel(obj) {
		if (obj == null) return null;
		return labelOf.get(obj) ?? obj.label ?? null;
	}

	function logOrder(op, detail) {
		dump.order.push(Object.assign({ n: dump.order.length, op }, detail));
	}

	// GPUExtent3D can be either an array [width, height, depthOrArrayLayers]
	// or a dict {width, height, depthOrArrayLayers}; height/depth default to 1.
	function normalizeExtent(size) {
		if (Array.isArray(size)) {
			return { width: size[0] ?? 0, height: size[1] ?? 1, depthOrArrayLayers: size[2] ?? 1 };
		}
		return {
			width: (size && size.width) ?? 0,
			height: (size && size.height) ?? 1,
			depthOrArrayLayers: (size && size.depthOrArrayLayers) ?? 1,
		};
	}

	function decodeBufferUsage(usage) {
		const flags = {
			MAP_READ: 0x0001, MAP_WRITE: 0x0002, COPY_SRC: 0x0004, COPY_DST: 0x0008,
			INDEX: 0x0010, VERTEX: 0x0020, UNIFORM: 0x0040, STORAGE: 0x0080,
			INDIRECT: 0x0100, QUERY_RESOLVE: 0x0200,
		};
		return Object.keys(flags).filter((k) => (usage & flags[k]) !== 0);
	}

	// A descriptor argument belongs to its caller, and callers are free to keep
	// mutating it after the call returns: Three's WebGPUTextureUtils.createSampler
	// resets and reuses ONE descriptor object for every sampler it creates, so a
	// reference held until serialisation reads back the last reset state (every
	// sampler nearest/nearest/nearest, lodMaxClamp 32, no label) rather than what
	// the driver was actually asked for. Snapshot the values at call time.
	function snapshotDescriptor(descriptor) {
		if (descriptor == null || typeof descriptor !== 'object') return {};
		const out = {};
		for (const key of Object.keys(descriptor)) {
			const value = descriptor[key];
			out[key] = Array.isArray(value) ? value.slice() : value;
		}
		return out;
	}

	function decodeTextureUsage(usage) {
		const flags = {
			COPY_SRC: 0x01, COPY_DST: 0x02, TEXTURE_BINDING: 0x04,
			STORAGE_BINDING: 0x08, RENDER_ATTACHMENT: 0x10,
		};
		return Object.keys(flags).filter((k) => (usage & flags[k]) !== 0);
	}

	function decodeShaderStageVisibility(vis) {
		const flags = { VERTEX: 0x1, FRAGMENT: 0x2, COMPUTE: 0x4 };
		return Object.keys(flags).filter((k) => (vis & flags[k]) !== 0);
	}

	// Bind-group-layout entries and bind-group entries carry plain data plus,
	// for a buffer/sampler/texture-view resource, a live GPU object — resolve
	// those back to the id of the object that created them.
	function describeResource(resource) {
		if (resource == null) return null;
		if (resource instanceof GPUSampler) {
			return { sampler: refId(resource), label: refLabel(resource) };
		}
		if (resource instanceof GPUTextureView) {
			const tex = viewSource.get(resource);
			return { textureView: refId(resource), texture: tex ? refId(tex) : null, label: refLabel(resource) };
		}
		if (resource && typeof resource === 'object' && 'buffer' in resource) {
			return {
				buffer: refId(resource.buffer),
				bufferLabel: refLabel(resource.buffer),
				offset: resource.offset ?? 0,
				size: resource.size ?? null,
			};
		}
		return { unknown: String(resource) };
	}

	function describeBglEntries(entries) {
		return (entries || []).map((e) => {
			const out = { binding: e.binding, visibility: e.visibility, visibilityFlags: decodeShaderStageVisibility(e.visibility) };
			if (e.buffer) out.buffer = e.buffer;
			if (e.sampler) out.sampler = e.sampler;
			if (e.texture) out.texture = e.texture;
			if (e.storageTexture) out.storageTexture = e.storageTexture;
			if (e.externalTexture) out.externalTexture = e.externalTexture;
			return out;
		});
	}

	function describeAttachment(a) {
		if (!a) return null;
		const out = Object.assign({}, a);
		if (a.view) {
			const tex = viewSource.get(a.view);
			out.view = { textureView: refId(a.view), texture: tex ? refId(tex) : null, label: refLabel(a.view) };
		}
		if (a.resolveTarget) {
			const tex = viewSource.get(a.resolveTarget);
			out.resolveTarget = { textureView: refId(a.resolveTarget), texture: tex ? refId(tex) : null };
		}
		return out;
	}

	function describeRenderPassDesc(desc) {
		return {
			label: desc.label ?? null,
			colorAttachments: (desc.colorAttachments || []).map(describeAttachment),
			depthStencilAttachment: describeAttachment(desc.depthStencilAttachment),
		};
	}

	function describeComputePassDesc(desc) {
		return { label: (desc && desc.label) ?? null };
	}

	function shaderStageOf(code) {
		if (/@vertex/.test(code) && /@fragment/.test(code)) return 'vertex_fragment';
		if (/@vertex/.test(code)) return 'vertex';
		if (/@fragment/.test(code)) return 'fragment';
		if (/@compute/.test(code)) return 'compute';
		return 'unknown';
	}

	// ---- GPUTexture / GPUCanvasContext ------------------------------------
	//
	// Wrapped once at the prototype level, not per created texture, so a
	// swap-chain texture from context.getCurrentTexture() (never passed
	// through device.createTexture) still gets an id the first time
	// something views it.

	if (typeof GPUTexture !== 'undefined' && !GPUTexture.prototype.__dumpWrapped) {
		const origCreateView = GPUTexture.prototype.createView;
		GPUTexture.prototype.createView = function (descriptor) {
			const view = origCreateView.call(this, descriptor);
			if (!idOf.has(this)) assignId(this, this.label || null);
			viewSource.set(view, this);
			const id = assignId(view, (descriptor && descriptor.label) ?? null);
			dump.textureViews.push({ id, label: (descriptor && descriptor.label) ?? null, texture: refId(this), desc: descriptor || {} });
			return view;
		};
		GPUTexture.prototype.__dumpWrapped = true;
	}

	if (typeof GPUCanvasContext !== 'undefined' && !GPUCanvasContext.prototype.__dumpWrapped) {
		const origGetCurrentTexture = GPUCanvasContext.prototype.getCurrentTexture;
		GPUCanvasContext.prototype.getCurrentTexture = function () {
			const texture = origGetCurrentTexture.call(this);
			if (!idOf.has(texture)) assignId(texture, '<canvas>');
			return texture;
		};
		GPUCanvasContext.prototype.__dumpWrapped = true;
	}

	// ---- GPUAdapter -----------------------------------------------------

	const origRequestDevice = GPUAdapter.prototype.requestDevice;
	GPUAdapter.prototype.requestDevice = async function (descriptor) {
		if (descriptor && descriptor.requiredLimits) {
			dump.requestedLimits = descriptor.requiredLimits;
		}
		const device = await origRequestDevice.call(this, descriptor);
		// Record the adapter Three actually used. A second requestAdapter()
		// after rendering could pick a different GPU.
		const info = this.info;
		dump.adapters.push(info ? {
			vendor: info.vendor, architecture: info.architecture,
			isFallbackAdapter: info.isFallbackAdapter,
		} : null);
		try {
			const limits = {};
			for (const k in device.limits) limits[k] = device.limits[k];
			dump.grantedLimits = limits;
		} catch (e) { /* ignore */ }
		instrumentDevice(device);
		return device;
	};

	// ---- GPUDevice --------------------------------------------------------

	function instrumentDevice(device) {

		if (device.__dumpInstrumented) return;
		device.__dumpInstrumented = true;

		const origCreateShaderModule = device.createShaderModule.bind(device);
		device.createShaderModule = function (descriptor) {
			const module = origCreateShaderModule(descriptor);
			const id = assignId(module, descriptor.label ?? null);
			dump.modules.push({
				id,
				label: descriptor.label ?? null,
				stage: shaderStageOf(descriptor.code || ''),
				code: descriptor.code || '',
			});
			logOrder('createShaderModule', { id, label: descriptor.label ?? null });
			return module;
		};

		const origCreateBindGroupLayout = device.createBindGroupLayout.bind(device);
		device.createBindGroupLayout = function (descriptor) {
			const bgl = origCreateBindGroupLayout(descriptor);
			const id = assignId(bgl, descriptor.label ?? null);
			dump.bindGroupLayouts.push({ id, label: descriptor.label ?? null, entries: describeBglEntries(descriptor.entries) });
			logOrder('createBindGroupLayout', { id, label: descriptor.label ?? null });
			return bgl;
		};

		const origCreatePipelineLayout = device.createPipelineLayout.bind(device);
		device.createPipelineLayout = function (descriptor) {
			const layout = origCreatePipelineLayout(descriptor);
			const id = assignId(layout, descriptor.label ?? null);
			dump.pipelineLayouts.push({
				id,
				label: descriptor.label ?? null,
				bindGroupLayouts: (descriptor.bindGroupLayouts || []).map(refId),
			});
			logOrder('createPipelineLayout', { id, label: descriptor.label ?? null });
			return layout;
		};

		function sanitizeRenderDescriptor(descriptor) {
			const out = JSON.parse(JSON.stringify(descriptor, (k, v) => (k === 'module' ? undefined : v)));
			out.vertex.module = refLabel(descriptor.vertex.module);
			if (descriptor.fragment) out.fragment.module = refLabel(descriptor.fragment.module);
			out.layout = descriptor.layout === 'auto' ? 'auto' : refId(descriptor.layout);
			return out;
		}

		function sanitizeComputeDescriptor(descriptor) {
			const out = JSON.parse(JSON.stringify(descriptor, (k, v) => (k === 'module' ? undefined : v)));
			out.compute.module = refLabel(descriptor.compute.module);
			out.layout = descriptor.layout === 'auto' ? 'auto' : refId(descriptor.layout);
			return out;
		}

		function wrapCreateRenderPipeline(name, async) {
			const orig = device[name].bind(device);
			device[name] = function (descriptor) {
				// Read the descriptor before handing it on: three reuses one descriptor
				// and resets it as soon as the create call returns, so a read
				// in the promise's callback finds its stages gone and fails the pipeline.
				const label = descriptor.label ?? null;
				const desc = sanitizeRenderDescriptor(descriptor);
				const result = orig(descriptor);
				const record = (pipeline) => {
					const id = assignId(pipeline, label);
					dump.renderPipelines.push({ id, label, async, desc });
					logOrder(name, { id, label });
					return pipeline;
				};
				return async ? result.then(record) : record(result);
			};
		}
		wrapCreateRenderPipeline('createRenderPipeline', false);
		wrapCreateRenderPipeline('createRenderPipelineAsync', true);

		function wrapCreateComputePipeline(name, async) {
			const orig = device[name].bind(device);
			device[name] = function (descriptor) {
				// Read the descriptor before handing it on: three reuses one descriptor
				// and resets it as soon as the create call returns, so a read
				// in the promise's callback finds its stages gone and fails the pipeline.
				const label = descriptor.label ?? null;
				const desc = sanitizeComputeDescriptor(descriptor);
				const result = orig(descriptor);
				const record = (pipeline) => {
					const id = assignId(pipeline, label);
					dump.computePipelines.push({ id, label, async, desc });
					logOrder(name, { id, label });
					return pipeline;
				};
				return async ? result.then(record) : record(result);
			};
		}
		wrapCreateComputePipeline('createComputePipeline', false);
		wrapCreateComputePipeline('createComputePipelineAsync', true);

		const origCreateBuffer = device.createBuffer.bind(device);
		device.createBuffer = function (descriptor) {
			const buffer = origCreateBuffer(descriptor);
			const id = assignId(buffer, descriptor.label ?? null);
			dump.buffers.push({
				id,
				label: descriptor.label ?? null,
				size: descriptor.size,
				usage: descriptor.usage,
				usageFlags: decodeBufferUsage(descriptor.usage),
				mappedAtCreation: !!descriptor.mappedAtCreation,
			});
			logOrder('createBuffer', { id, label: descriptor.label ?? null, size: descriptor.size });
			return buffer;
		};

		const origCreateTexture = device.createTexture.bind(device);
		device.createTexture = function (descriptor) {
			const texture = origCreateTexture(descriptor);
			const id = assignId(texture, descriptor.label ?? null);
			dump.textures.push({
				id,
				label: descriptor.label ?? null,
				desc: {
					size: descriptor.size,
					mipLevelCount: descriptor.mipLevelCount ?? 1,
					sampleCount: descriptor.sampleCount ?? 1,
					dimension: descriptor.dimension ?? '2d',
					format: descriptor.format,
					usage: descriptor.usage,
					usageFlags: decodeTextureUsage(descriptor.usage),
					viewFormats: descriptor.viewFormats ?? [],
				},
			});
			logOrder('createTexture', { id, label: descriptor.label ?? null, format: descriptor.format });
			return texture;
		};

		const origCreateSampler = device.createSampler.bind(device);
		device.createSampler = function (descriptor) {
			const sampler = origCreateSampler(descriptor || {});
			const desc = snapshotDescriptor(descriptor);
			const id = assignId(sampler, desc.label ?? null);
			dump.samplers.push({ id, label: desc.label ?? null, desc });
			logOrder('createSampler', { id, label: desc.label ?? null });
			return sampler;
		};

		const origCreateBindGroup = device.createBindGroup.bind(device);
		device.createBindGroup = function (descriptor) {
			const bindGroup = origCreateBindGroup(descriptor);
			const id = assignId(bindGroup, descriptor.label ?? null);
			dump.bindGroups.push({
				id,
				label: descriptor.label ?? null,
				layout: refId(descriptor.layout),
				entries: (descriptor.entries || []).map((e) => ({ binding: e.binding, resource: describeResource(e.resource) })),
			});
			logOrder('createBindGroup', { id, label: descriptor.label ?? null });
			return bindGroup;
		};

		const origCreateCommandEncoder = device.createCommandEncoder.bind(device);
		device.createCommandEncoder = function (descriptor) {
			const encoder = origCreateCommandEncoder(descriptor);
			instrumentCommandEncoder(encoder, (descriptor && descriptor.label) ?? null);
			return encoder;
		};

		instrumentQueue(device.queue);
	}

	function instrumentPassEncoder(encoder, passRecord) {
		const cmd = (op, detail) => {
			const entry = Object.assign({ op }, detail);
			passRecord.cmds.push(entry);
			logOrder(op, Object.assign({ pass: passRecord.id }, detail));
		};

		if (encoder.setPipeline) {
			const orig = encoder.setPipeline.bind(encoder);
			encoder.setPipeline = function (pipeline) {
				cmd('setPipeline', { pipeline: refId(pipeline), label: refLabel(pipeline) });
				return orig(pipeline);
			};
		}
		if (encoder.setBindGroup) {
			const orig = encoder.setBindGroup.bind(encoder);
			encoder.setBindGroup = function (index, bindGroup, ...rest) {
				cmd('setBindGroup', { index, bindGroup: refId(bindGroup), label: refLabel(bindGroup) });
				return orig(index, bindGroup, ...rest);
			};
		}
		if (encoder.setVertexBuffer) {
			const orig = encoder.setVertexBuffer.bind(encoder);
			encoder.setVertexBuffer = function (slot, buffer, ...rest) {
				cmd('setVertexBuffer', { slot, buffer: refId(buffer), label: refLabel(buffer) });
				return orig(slot, buffer, ...rest);
			};
		}
		if (encoder.setIndexBuffer) {
			const orig = encoder.setIndexBuffer.bind(encoder);
			encoder.setIndexBuffer = function (buffer, format, ...rest) {
				cmd('setIndexBuffer', { buffer: refId(buffer), label: refLabel(buffer), format });
				return orig(buffer, format, ...rest);
			};
		}
		if (encoder.setViewport) {
			const orig = encoder.setViewport.bind(encoder);
			encoder.setViewport = function (x, y, width, height, minDepth, maxDepth) {
				cmd('setViewport', { x, y, width, height, minDepth, maxDepth });
				return orig(x, y, width, height, minDepth, maxDepth);
			};
		}
		if (encoder.setScissorRect) {
			const orig = encoder.setScissorRect.bind(encoder);
			encoder.setScissorRect = function (x, y, width, height) {
				cmd('setScissorRect', { x, y, width, height });
				return orig(x, y, width, height);
			};
		}
		if (encoder.setBlendConstant) {
			const orig = encoder.setBlendConstant.bind(encoder);
			encoder.setBlendConstant = function (color) {
				cmd('setBlendConstant', { color });
				return orig(color);
			};
		}
		if (encoder.setStencilReference) {
			const orig = encoder.setStencilReference.bind(encoder);
			encoder.setStencilReference = function (reference) {
				cmd('setStencilReference', { reference });
				return orig(reference);
			};
		}
		if (encoder.draw) {
			const orig = encoder.draw.bind(encoder);
			encoder.draw = function (vertexCount, instanceCount, firstVertex, firstInstance) {
				cmd('draw', { vertexCount, instanceCount: instanceCount ?? 1, firstVertex: firstVertex ?? 0, firstInstance: firstInstance ?? 0 });
				return orig(vertexCount, instanceCount, firstVertex, firstInstance);
			};
		}
		if (encoder.drawIndexed) {
			const orig = encoder.drawIndexed.bind(encoder);
			encoder.drawIndexed = function (indexCount, instanceCount, firstIndex, baseVertex, firstInstance) {
				cmd('drawIndexed', {
					indexCount, instanceCount: instanceCount ?? 1, firstIndex: firstIndex ?? 0,
					baseVertex: baseVertex ?? 0, firstInstance: firstInstance ?? 0,
				});
				return orig(indexCount, instanceCount, firstIndex, baseVertex, firstInstance);
			};
		}
		// The indirect forms (issue #167): the arguments live in a GPU buffer,
		// so the log names the buffer and the offset, not the counts.
		for (const name of ['drawIndirect', 'drawIndexedIndirect', 'dispatchWorkgroupsIndirect']) {
			if (encoder[name]) {
				const orig = encoder[name].bind(encoder);
				encoder[name] = function (buffer, offset) {
					cmd(name, { buffer: refId(buffer), label: refLabel(buffer), offset });
					return orig(buffer, offset);
				};
			}
		}
		if (encoder.dispatchWorkgroups) {
			const orig = encoder.dispatchWorkgroups.bind(encoder);
			encoder.dispatchWorkgroups = function (x, y, z) {
				cmd('dispatchWorkgroups', { x, y: y ?? 1, z: z ?? 1 });
				return orig(x, y, z);
			};
		}
		const origEnd = encoder.end.bind(encoder);
		encoder.end = function () {
			cmd('end', {});
			return origEnd();
		};
	}

	function instrumentCommandEncoder(encoder, label) {
		const origBeginRenderPass = encoder.beginRenderPass.bind(encoder);
		encoder.beginRenderPass = function (descriptor) {
			const pass = origBeginRenderPass(descriptor);
			const passRecord = { id: dump.passes.length, kind: 'render', encoderLabel: label, desc: describeRenderPassDesc(descriptor), cmds: [] };
			dump.passes.push(passRecord);
			logOrder('beginRenderPass', { pass: passRecord.id, label: descriptor.label ?? null });
			instrumentPassEncoder(pass, passRecord);
			return pass;
		};

		const origBeginComputePass = encoder.beginComputePass.bind(encoder);
		encoder.beginComputePass = function (descriptor) {
			const pass = origBeginComputePass(descriptor);
			const passRecord = { id: dump.passes.length, kind: 'compute', encoderLabel: label, desc: describeComputePassDesc(descriptor), cmds: [] };
			dump.passes.push(passRecord);
			logOrder('beginComputePass', { pass: passRecord.id, label: (descriptor && descriptor.label) ?? null });
			instrumentPassEncoder(pass, passRecord);
			return pass;
		};

		const origFinish = encoder.finish.bind(encoder);
		encoder.finish = function (descriptor) {
			const buf = origFinish(descriptor);
			logOrder('commandEncoder.finish', { encoderLabel: label });
			return buf;
		};
	}

	function instrumentQueue(queue) {
		if (queue.__dumpInstrumented) return;
		queue.__dumpInstrumented = true;
		globalThis.__dumpQueue = queue;

		const origSubmit = queue.submit.bind(queue);
		queue.submit = function (commandBuffers) {
			logOrder('queue.submit', { count: commandBuffers.length });
			return origSubmit(commandBuffers);
		};

		const origWriteBuffer = queue.writeBuffer.bind(queue);
		queue.writeBuffer = function (buffer, bufferOffset, data, dataOffset, size) {
			logOrder('queue.writeBuffer', {
				buffer: refId(buffer), label: refLabel(buffer), bufferOffset,
				byteLength: (data && data.byteLength) ?? null,
			});
			return origWriteBuffer(buffer, bufferOffset, data, dataOffset, size);
		};

		const origWriteTexture = queue.writeTexture.bind(queue);
		queue.writeTexture = function (destination, data, dataLayout, size) {
			logOrder('queue.writeTexture', {
				texture: refId(destination.texture), label: refLabel(destination.texture), size: normalizeExtent(size),
			});
			return origWriteTexture(destination, data, dataLayout, size);
		};
	}

}());
`;

// ---------------------------------------------------------------------------

async function main() {
	const { default: puppeteerFull } = await importFromVendor('puppeteer', 'lib/puppeteer/puppeteer.js');
	const { default: puppeteer } = await importFromVendor('puppeteer-core', 'lib/puppeteer/puppeteer-core.js');

	await fs.mkdir(outDir, { recursive: true });
	await fs.mkdir(path.dirname(profileDir), { recursive: true });

	const executablePath = process.env.CHROME || await puppeteerFull.executablePath();

	// Serve the vendor checkout exactly as test/e2e/puppeteer.js does, but on
	// our own port so a concurrent grader run never collides with us.
	const serverMod = await import(pathToFileURL(path.join(vendorDir, 'utils/server.js')).href);
	const server = serverMod.createServer({ root: vendorDir });
	const port = await new Promise((resolve, reject) => {
		server.once('error', reject);
		server.listen(0, '127.0.0.1', () => resolve(server.address().port));
	});

	const cleanPage = await fs.readFile(path.join(vendorDir, 'test/e2e/clean-page.js'), 'utf8');
	const deterministicInjection = await fs.readFile(path.join(vendorDir, 'test/e2e/deterministic-injection.js'), 'utf8');

	// Same rewrite `test/e2e/puppeteer.js` applies to every build file: route
	// Math.random through the seeded one deterministic-injection.js installs,
	// and disable timestamp queries (they crash the software Vulkan path).
	const buildInjection = (code) => (deterministicInjection + '\n' + SPY_SCRIPT + '\n' + code)
		.replace(/Math\.random\(\) \* 0xffffffff/g, 'Math._random() * 0xffffffff')
		.replace(
			/this\.trackTimestamp\s*=\s*\(\s*parameters\.trackTimestamp\s*===\s*true\s*\);/,
			"Object.defineProperty(this, 'trackTimestamp', { get: () => false, set: () => {} });"
		);

	const buildNames = ['three.core.js', 'three.module.js', 'three.webgpu.js'];
	const builds = {};
	for (const name of buildNames) {
		builds[name] = buildInjection(await fs.readFile(path.join(vendorDir, 'build', name), 'utf8'));
	}

	// On macOS forcing ANGLE through Vulkan can select software rendering.
	// Leave Chrome on its default Metal path and keep its sandbox enabled.
	const flags = process.platform === 'darwin' ? [
		'--hide-scrollbars',
		'--enable-unsafe-webgpu',
	] : [
		'--hide-scrollbars',
		'--enable-unsafe-webgpu',
		'--enable-features=Vulkan',
		'--use-angle=vulkan', // grader-flags.patch: no --disable-vulkan-surface
		'--ignore-gpu-blocklist',
		'--disable-gpu-driver-bug-workarounds',
		'--disable-gpu-watchdog',
		'--no-sandbox',
	];

	const width = 400;
	const height = 250;
	const viewScale = 2;

	const browser = await puppeteer.launch({
		executablePath,
		headless: process.env.VISIBLE ? false : 'new',
		env: { ...process.env },
		args: flags,
		defaultViewport: { width: width * viewScale, height: height * viewScale },
		handleSIGINT: false,
		protocolTimeout: 0,
		userDataDir: profileDir,
	});

	try {
		const page = await browser.newPage();
		await page.setCacheEnabled(false);
		const client = await page.createCDPSession();
		await client.send('Input.setIgnoreInputEvents', { ignore: true });
		if (hdrDisplay) await page.evaluateOnNewDocument(HDR_DISPLAY_SCRIPT);
		if (canvasOnly) await page.evaluateOnNewDocument(CANVAS_ONLY_SCRIPT);
		if (holdTimers) await page.evaluateOnNewDocument(HOLD_TIMERS_SCRIPT);
		if (videoFrameAt !== null) await page.evaluateOnNewDocument(videoFrameAtScript(videoFrameAt));
		if (webgl) await page.evaluateOnNewDocument(WEBGL_SCRIPT);

		await page.evaluateOnNewDocument(deterministicInjection + '\n' + SPY_SCRIPT + '\n' + SETTLE_SCRIPT);
		await page.setRequestInterception(true);

		const errors = [];
		page.on('pageerror', (error) => errors.push(String(error.message || error)));
		page.on('console', (msg) => {
			if (msg.type() === 'error') errors.push(msg.text());
		});

		const pageBody = html ? await fs.readFile(path.resolve(html), 'utf8') : null;

		page.on('request', async (request) => {
			const url = request.url();
			if (url === `http://localhost:${port}/favicon.ico`) {
				await request.respond({ status: 204 });
				return;
			}
			if (pageBody !== null && url === `http://localhost:${port}/examples/${example}.html`) {
				await request.respond({ status: 200, contentType: 'text/html; charset=utf-8', body: pageBody });
				return;
			}
			for (const build in builds) {
				if (url === `http://localhost:${port}/build/${build}`) {
					await request.respond({ status: 200, contentType: 'application/javascript; charset=utf-8', body: builds[build] });
					return;
				}
			}
			await request.continue();
		});

		await page.goto(`http://localhost:${port}/examples/${example}.html`, {
			waitUntil: 'networkidle0',
			timeout: 5 * 60 * 1000,
		});

		await page.evaluate(cleanPage);
		if (canvasOnly) await page.addStyleTag({ content: CANVAS_ONLY_STYLE });

		await page.waitForNetworkIdle({ timeout: 5 * 60 * 1000, idleTime: 2000 });
		await page.waitForFunction(() => window._videosReady(), { polling: 100, timeout: 5000 });
		if (videoFrameAt !== null) {
			// The frame at S has reached the page once the decoder has made one past it.
			await page.waitForFunction(() => window.__videoFrameAt && window.__videoFrameAt.dropped > 0, { polling: 100, timeout: 60 * 1000 });
		}

		// Same handshake as checkFile(): flip _renderStarted, wait for the
		// (deterministic, single) RAF to fire and _renderFinished to flip back.
		const begunBeforeFrame = await page.evaluate(() => window.__settle.begun);
		const renderTimeout = await page.evaluate(async (webgl) => {
			window._renderStarted = true;
			return await new Promise((resolve, reject) => {
				const start = performance._now();
				const loop = setInterval(() => {
					if (performance._now() - start > 5000) {
						clearInterval(loop);
						// A WebGL page with no animation loop: three's runner
						// waits this long and screenshots what the page drew.
						if (webgl) resolve(true);
						else reject(new Error('render timeout exceeded'));
					} else if (window._renderFinished) {
						clearInterval(loop);
						resolve(false);
					}
				}, 100);
			});
		}, webgl);

		if (errors.length) {
			console.error(`${example}: page reported error(s):\n${errors.join('\n')}`);
		}

		// The frame's loads: while the last frame began one, wait for every load
		// to settle and draw the next frame from the callbacks it dropped.
		const settle = { loadsDuringFrames: [], frames: renderTimeout ? 0 : 1, firstFrame };
		let begun = begunBeforeFrame;
		// A page that never asked for a frame has none to settle.
		while (!firstFrame && !renderTimeout) {
			const now = await page.evaluate(() => window.__settle.begun);
			settle.loadsDuringFrames.push(now - begun);
			if (now === begun) break;
			if (settle.frames === 5) throw new Error(`${example}: still loading after ${settle.frames} frames`);
			await page.waitForFunction(() => window.__settle.pending === 0, { polling: 50, timeout: 60 * 1000 });
			// Quiet for 300 ms: a load that settles may begin the next (a body read).
			for (let quiet = 0; quiet < 6;) {
				await new Promise((resolve) => setTimeout(resolve, 50));
				quiet = await page.evaluate(() => window.__settle.pending) === 0 ? quiet + 1 : 0;
			}
			begun = await page.evaluate(() => window.__settle.begun);
			const callbacks = await page.evaluate(async () => {
				const dropped = window.__settle.dropped.splice(0);
				for (const callback of dropped) callback(performance.now());
				if (globalThis.__dumpQueue) await globalThis.__dumpQueue.onSubmittedWorkDone();
				return dropped.length;
			});
			if (callbacks === 0) throw new Error(`${example}: a load began during the frame and no callback is left to draw the next`);
			settle.frames++;
		}

		// One more RAF's worth of settling so the frame the dump describes and
		// the frame the screenshot shows are the same one.
		await new Promise((resolve) => setTimeout(resolve, 50));

		const pngBuffer = await page.screenshot({ type: 'png' });
		await fs.writeFile(path.join(outDir, 'actual_full.png'), pngBuffer);

		// Save a JPEG preview. The grader compares the scaled pixels before
		// this lossy encode.
		const { Image } = await import(pathToFileURL(path.join(vendorDir, 'test/e2e/image.js')).href);
		const scaled = (await Image.read(pngBuffer)).scale(1 / viewScale);
		await scaled.write(path.join(outDir, 'actual.jpg'), 95);

		const dump = await page.evaluate(() => window.__dump);
		dump.browser = await browser.version();
		dump.errors = errors;
		dump.settle = settle;
		dump.canvasOnly = { requested: canvasOnly };
		dump.holdTimers = {
			requested: holdTimers,
			held: holdTimers ? await page.evaluate(() => window.__heldTimers) : [],
		};
		if (canvasOnly) {
			dump.canvasOnly.webgpuCanvases = await page.evaluate((mark) => [...document.querySelectorAll(`canvas[${mark}]`)]
				.map((canvas) => { const r = canvas.getBoundingClientRect(); return [r.left, r.top, r.width, r.height]; }), CANVAS_ONLY_MARK);
			if (!dump.canvasOnly.webgpuCanvases.length) {
				throw new Error(`${example}: --canvas-only found no canvas with a webgpu context`);
			}
		}
		dump.videoFrameAt = videoFrameAt === null
			? { requested: false }
			: await page.evaluate(() => window.__videoFrameAt || { requested: true, missing: 'no VideoDecoder' });
		dump.renderTimeout = renderTimeout;
		dump.webgl = { requested: webgl };
		if (webgl) {
			dump.webgl.contexts = await page.evaluate(() => window.__webglContexts.map(({ type, context }) => {
				const info = context.getExtension('WEBGL_debug_renderer_info');
				const attributes = context.getContextAttributes() || {};
				return {
					type,
					renderer: info ? context.getParameter(info.UNMASKED_RENDERER_WEBGL) : context.getParameter(context.RENDERER),
					vendor: info ? context.getParameter(info.UNMASKED_VENDOR_WEBGL) : context.getParameter(context.VENDOR),
					version: context.getParameter(context.VERSION),
					antialias: attributes.antialias ?? null,
					width: context.drawingBufferWidth,
					height: context.drawingBufferHeight,
				};
			}));
			if (!dump.webgl.contexts.length) {
				throw new Error(`${example}: --webgl found no WebGL context on the page`);
			}
		}
		dump.hdrDisplay = {
			requested: hdrDisplay,
			matches: await page.evaluate(() => window.matchMedia('(dynamic-range: high)').matches),
		};
		if (hdrDisplay && !dump.hdrDisplay.matches) {
			throw new Error(`${example}: --hdr-display asked for (dynamic-range: high) and the page does not match it`);
		}

		// Split the modules out to their own files, named by creation order,
		// detected stage and Three's own label; keep only ids/labels in dump.json.
		const digits = String(dump.modules.length - 1).length;
		const moduleFiles = [];
		for (let i = 0; i < dump.modules.length; i++) {
			const m = dump.modules[i];
			const idx = String(i).padStart(Math.max(2, digits), '0');
			const label = (m.label || 'unlabelled').replace(/[^A-Za-z0-9_.-]+/g, '_');
			const file = `m${idx}_${m.stage}_${label}.wgsl`;
			await fs.writeFile(path.join(outDir, file), m.code);
			moduleFiles.push({ id: m.id, label: m.label, stage: m.stage, file });
		}
		dump.modules = dump.modules.map((m, i) => ({ id: m.id, label: m.label, stage: m.stage, file: moduleFiles[i].file }));

		await fs.writeFile(path.join(outDir, 'dump.json'), JSON.stringify(dump, null, 2));

		console.log(`${example}: wrote ${dump.modules.length} module(s), ` +
			`${dump.renderPipelines.length} render + ${dump.computePipelines.length} compute pipeline(s), ` +
			`${dump.passes.length} pass(es) to ${outDir}`);
	} finally {
		await browser.close();
		server.close();
	}
}

main().catch((err) => {
	console.error(err);
	process.exit(1);
});

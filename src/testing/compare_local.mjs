// The local-frame grade (`docs/grader.md`, "Locally graded on Metal"): the
// port's frame against three's own frame captured on the same Mac, with three's
// comparator unchanged, beside both frames against three's reference.
//
// The numbers are `tools/metal-parity.mjs`' own, computed the same way:
//
//   const reference = await read( 'examples/screenshots/<page>.jpg', 400, 250 );
//   const native = ( await read( rust.png, 800, 500 ) ).scale( 0.5 );
//   const browser = ( await read( js.png, 800, 500 ) ).scale( 0.5 );
//   const compare = ( a, b, threshold = 0.1 ) => a.compare( b, b.clone(), threshold );
//   rustVsReference = compare( reference, native );
//   jsVsReference = compare( reference, browser );
//   rustVsJs = compare( browser, native );
//
// `browser` is the dumper's `actual_full.png` (`page.screenshot()`, a PNG,
// the same capture three's runner grades); `native` is the port's PNG. Both are
// 800 × 500 and go through `image.js`' own `scale()`, as the grader's
// screenshot does. Writes the scaled frames and the port-against-three diff
// into the output folder for a look.

import * as path from 'path';

const [ threeDir, actualPath, threePath, referencePath, outDir ] = process.argv.slice( 2 );

const { Image } = await import( path.join( threeDir, 'test/e2e/image.js' ) );

const viewScale = 2;
const pixelThreshold = 0.1;
const maxDifferentPixels = 0.1;
const jpgQuality = 95;

async function read( file, width, height ) {

	const frame = await Image.read( file );
	if ( frame.width !== width || frame.height !== height ) {

		throw new Error( `${ file }: expected ${ width }x${ height }, got ${ frame.width }x${ frame.height }` );

	}

	return frame;

}

const reference = await read( referencePath, 400, 250 );
const native = ( await read( actualPath, 400 * viewScale, 250 * viewScale ) ).scale( 1 / viewScale );
const browser = ( await read( threePath, 400 * viewScale, 250 * viewScale ) ).scale( 1 / viewScale );

const compare = ( a, b, threshold = pixelThreshold ) => a.compare( b, b.clone(), threshold );
const passes = n => n / ( reference.width * reference.height ) * 100 < maxDifferentPixels;

const rustVsReference = compare( reference, native );
const jsVsReference = compare( reference, browser );
const diff = native.clone();
const rustVsJs = browser.compare( native, diff, pixelThreshold );
const anyRgbDelta = compare( browser, native, 0 );

await native.write( path.join( outDir, 'actual.jpg' ), jpgQuality );
await browser.write( path.join( outDir, 'three.jpg' ), jpgQuality );
await diff.write( path.join( outDir, 'diff.jpg' ), jpgQuality );

console.log( JSON.stringify( {
	width: reference.width,
	height: reference.height,
	rustVsReference,
	jsVsReference,
	rustVsJs,
	anyRgbDelta,
	rustPass: passes( rustVsReference ),
	jsPass: passes( jsVsReference ),
	localPass: passes( rustVsJs ),
} ) );

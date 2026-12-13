// Runs three.js' own `FBXLoader` (examples/jsm/loaders/FBXLoader.js) under
// node and writes what it builds into `tests/fixtures/fbx_loader.json`, which
// `tests/loaders_fbx.rs` replays the Rust port against.
//
//   node tools/fbx_reference.mjs [three.js checkout] [output]
//
// The checkout defaults to $THREE_JS_DIR, then ~/src/vendor/three.js, as
// `three_rs::testing::three_js_dir()` does. The output defaults to the
// committed fixture; the Rust test passes a scratch path instead, to check
// the fixture is still what three.js does.
//
// # What is recorded
//
// Every FBX file the checkout ships under `examples/models/fbx/` (binary and
// ASCII; `nurbs.fbx` is recorded as refused, its NURBS curve not being in the
// port), and a small synthetic ASCII file written here to reach what those do
// not (an n-gon, `IndexToDirect` UVs, per-polygon materials, a spot light, a
// camera with an aspect, a rotation curve that steps past 180 degrees). For
// each load: the returned group's tree depth first (type, name, the original
// name, position, quaternion, scale, matrixWorld), each mesh's geometry
// (attributes with array type, item size, count, sum and samples; groups;
// morph attributes) and materials (type and every parameter the loader
// sets, the maps by slot with their file, wrap, repeat and offset), each
// skinned mesh's skeleton (bone names, inverse sums, bind matrix), each
// light's and camera's parameters, and every clip (name, duration, and per
// track its name, value type, times and values as count, sum and samples).
//
// The module imports from the bare specifier 'three', which node cannot
// resolve out of a checkout, so it and the modules it imports (the NURBS
// curve and fflate) are copied to a temporary tree with 'three' rewritten to
// the checkout's ES build. Images are not decoded: a texture loader stub is
// registered for every extension, so a texture records the URL it was asked
// for. `window` is defined as 1 x 1, so a camera with no aspect in its file
// gets 1, which is what the port gives it. Nothing in the checkout is
// modified.

import * as fs from 'fs';
import * as os from 'os';
import * as path from 'path';
import { fileURLToPath, pathToFileURL } from 'url';

const here = path.dirname( fileURLToPath( import.meta.url ) );
const threeDir = process.argv[ 2 ] || process.env.THREE_JS_DIR || path.join( os.homedir(), 'src/vendor/three.js' );
const fixture = process.argv[ 3 ] || path.join( here, '../tests/fixtures/fbx_loader.json' );

const buildUrl = pathToFileURL( path.join( threeDir, 'build/three.module.js' ) ).href;
const THREE = await import( buildUrl );

if ( THREE.REVISION !== '187dev' ) throw new Error( `expected three.js r187dev, ${ threeDir } is r${ THREE.REVISION }` );

globalThis.window = { innerWidth: 1, innerHeight: 1 };

const temporary = fs.mkdtempSync( path.join( os.tmpdir(), 'three-rs-fbx-loader-' ) );
for ( const relative of [ 'loaders/FBXLoader.js', 'curves/NURBSCurve.js', 'curves/NURBSUtils.js', 'libs/fflate.module.js' ] ) {

	let source = fs.readFileSync( path.join( threeDir, 'examples/jsm', relative ), 'utf8' );
	source = source.replace( /from 'three'/g, `from '${ buildUrl }'` );
	fs.mkdirSync( path.join( temporary, path.dirname( relative ) ), { recursive: true } );
	fs.writeFileSync( path.join( temporary, relative ), source );

}

const { FBXLoader } = await import( pathToFileURL( path.join( temporary, 'loaders/FBXLoader.js' ) ).href );
fs.rmSync( temporary, { recursive: true, force: true } );

const HEAD = 6;
const STRIDE = 1499;

function sample( array ) {

	const out = [];
	for ( let i = 0; i < array.length; i ++ ) {

		if ( i < HEAD || ( i - HEAD ) % STRIDE === 0 ) out.push( [ i, array[ i ] ] );

	}

	return out;

}

function sum( array ) {

	let s = 0;
	for ( let i = 0; i < array.length; i ++ ) s += array[ i ];
	return s;

}

function numbers( array ) {

	return { count: array.length, sum: sum( array ), samples: sample( array ) };

}

function attribute( a ) {

	return { name: a.name, array: a.array.constructor.name, itemSize: a.itemSize, ...numbers( a.array ) };

}

function geometry( g ) {

	const attributes = [];
	for ( const name of Object.keys( g.attributes ) ) attributes.push( { key: name, ...attribute( g.attributes[ name ] ) } );
	const morph = [];
	for ( const name of Object.keys( g.morphAttributes ) ) morph.push( { key: name, targets: g.morphAttributes[ name ].map( attribute ) } );
	return {
		attributes,
		index: g.index === null ? null : numbers( g.index.array ),
		groups: g.groups.map( ( group ) => [ group.start, group.count, group.materialIndex ] ),
		morphAttributes: morph,
		morphTargetsRelative: g.morphTargetsRelative,
	};

}

function color( c ) {

	return [ c.r, c.g, c.b ];

}

const MAPS = [ 'map', 'bumpMap', 'aoMap', 'displacementMap', 'emissiveMap', 'normalMap', 'specularMap', 'alphaMap', 'envMap' ];

function texture( t ) {

	const url = t.userData.url;
	return {
		file: url === undefined ? null : ( url.startsWith( 'data:' ) || url.startsWith( 'blob:' ) ? 'embedded' : url ),
		repeatWrap: [ t.wrapS === THREE.RepeatWrapping, t.wrapT === THREE.RepeatWrapping ],
		repeat: [ t.repeat.x, t.repeat.y ],
		offset: [ t.offset.x, t.offset.y ],
		colorSpace: t.colorSpace,
	};

}

function material( m ) {

	const out = {
		type: m.type,
		color: color( m.color ),
		emissive: color( m.emissive ),
		emissiveIntensity: m.emissiveIntensity,
		opacity: m.opacity,
		transparent: m.transparent,
		vertexColors: m.vertexColors,
		bumpScale: m.bumpScale,
		displacementScale: m.displacementScale,
		reflectivity: m.reflectivity,
		maps: {},
	};
	if ( m.specular !== undefined ) out.specular = color( m.specular );
	if ( m.shininess !== undefined ) out.shininess = m.shininess;
	for ( const slot of MAPS ) if ( m[ slot ] ) out.maps[ slot ] = texture( m[ slot ] );
	return out;

}

function object( o ) {

	const out = {
		type: o.type,
		name: o.name,
		originalName: o.userData.originalName === undefined ? null : o.userData.originalName,
		position: o.position.toArray(),
		quaternion: o.quaternion.toArray(),
		scale: o.scale.toArray(),
		matrixWorld: o.matrixWorld.toArray(),
	};
	if ( o.isMesh ) {

		out.geometry = geometry( o.geometry );
		out.materials = ( Array.isArray( o.material ) ? o.material : [ o.material ] ).map( material );
		out.materialArray = Array.isArray( o.material );
		out.morphTargetInfluences = o.morphTargetInfluences === undefined ? null : o.morphTargetInfluences.length;

	}

	if ( o.isSkinnedMesh ) {

		out.skeleton = {
			bones: o.skeleton.bones.map( ( b ) => b.name ),
			boneInverses: o.skeleton.boneInverses.map( ( m ) => m.toArray() ),
		};
		out.bindMatrix = o.bindMatrix.toArray();

	}

	if ( o.isLight ) {

		out.light = { color: color( o.color ), intensity: o.intensity, castShadow: o.castShadow };
		if ( o.distance !== undefined ) out.light.distance = o.distance;
		if ( o.decay !== undefined ) out.light.decay = o.decay;
		if ( o.angle !== undefined ) out.light.angle = o.angle;
		if ( o.penumbra !== undefined ) out.light.penumbra = o.penumbra;
		if ( o.target !== undefined ) out.light.target = o.target.position.toArray();

	}

	if ( o.isPerspectiveCamera ) out.camera = { fov: o.fov, aspect: o.aspect, near: o.near, far: o.far, focalLength: o.getFocalLength() };

	out.children = o.children.map( object );
	return out;

}

function clip( c ) {

	return {
		name: c.name,
		duration: c.duration,
		tracks: c.tracks.map( ( t ) => ( {
			name: t.name,
			valueTypeName: t.ValueTypeName,
			times: numbers( t.times ),
			values: numbers( t.values ),
		} ) ),
	};

}

function load( buffer, resourcePath ) {

	const manager = new THREE.LoadingManager();
	manager.addHandler( /./, {
		path: '',
		setPath( p ) {

			this.path = p;
			return this;

		},
		load( url ) {

			const t = new THREE.Texture();
			t.userData.url = url;
			return t;

		},
	} );
	const loader = new FBXLoader( manager );
	try {

		const group = loader.parse( buffer, resourcePath );
		group.updateMatrixWorld( true );
		return {
			tree: object( group ),
			unitScaleFactor: group.userData.unitScaleFactor === undefined ? null : group.userData.unitScaleFactor,
			animations: group.animations.map( clip ),
		};

	} catch ( error ) {

		return { error: String( error && error.message || error ) };

	}

}

function arrayBuffer( bytes ) {

	return bytes.buffer.slice( bytes.byteOffset, bytes.byteOffset + bytes.byteLength );

}

// The synthetic ASCII file: a pentagon and a triangle with per-polygon
// materials and indexed UVs, a spot light with a look-at target, a camera
// with an aspect, and a rotation curve with a step past 180 degrees.
const syntheticText = [
	'; FBX 7.4.0 project file',
	'FBXHeaderExtension:  {',
	'\tFBXHeaderVersion: 1003',
	'\tFBXVersion: 7400',
	'}',
	'GlobalSettings:  {',
	'\tVersion: 1000',
	'\tProperties70:  {',
	'\t\tP: "UpAxis", "int", "Integer", "",1',
	'\t\tP: "UnitScaleFactor", "double", "Number", "",2.54',
	'\t\tP: "AmbientColor", "ColorRGB", "Color", "",0.2,0.1,0.05',
	'\t}',
	'}',
	'Objects:  {',
	'\tGeometry: 1001, "Geometry::Shape", "Mesh" {',
	'\t\tVertices: *18 {',
	'\t\t\ta: 0,0,0,2,0,0,2.5,1.5,0,1,2.5,0,-0.5,1.5,0,1,-2,0',
	'\t\t}',
	'\t\tPolygonVertexIndex: *8 {',
	'\t\t\ta: 0,1,2,3,-5,0,5,-2',
	'\t\t}',
	'\t\tLayerElementNormal: 0 {',
	'\t\t\tMappingInformationType: "ByVertice"',
	'\t\t\tReferenceInformationType: "Direct"',
	'\t\t\tNormals: *18 {',
	'\t\t\t\ta: 0,0,1,0,0,1,0,0,1,0,0,1,0,0,1,0,0,1',
	'\t\t\t}',
	'\t\t}',
	'\t\tLayerElementUV: 0 {',
	'\t\t\tMappingInformationType: "ByPolygonVertex"',
	'\t\t\tReferenceInformationType: "IndexToDirect"',
	'\t\t\tUV: *8 {',
	'\t\t\t\ta: 0,0,1,0,1,1,0,1',
	'\t\t\t}',
	'\t\t\tUVIndex: *8 {',
	'\t\t\t\ta: 0,1,2,3,3,0,2,1',
	'\t\t\t}',
	'\t\t}',
	'\t\tLayerElementMaterial: 0 {',
	'\t\t\tMappingInformationType: "ByPolygon"',
	'\t\t\tReferenceInformationType: "IndexToDirect"',
	'\t\t\tMaterials: *2 {',
	'\t\t\t\ta: 1,0',
	'\t\t\t}',
	'\t\t}',
	'\t}',
	'\tModel: 2001, "Model::Shape", "Mesh" {',
	'\t\tProperties70:  {',
	'\t\t\tP: "RotationOrder", "enum", "", "",4',
	'\t\t\tP: "PreRotation", "Vector3D", "Vector", "",10,0,0',
	'\t\t\tP: "Lcl Translation", "Lcl Translation", "", "A",1,2,3',
	'\t\t\tP: "Lcl Rotation", "Lcl Rotation", "", "A",0,30,0',
	'\t\t\tP: "Lcl Scaling", "Lcl Scaling", "", "A",1,2,1',
	'\t\t}',
	'\t}',
	'\tModel: 2002, "Model::Spot", "Light" {',
	'\t\tProperties70:  {',
	'\t\t\tP: "Lcl Translation", "Lcl Translation", "", "A",0,5,0',
	'\t\t}',
	'\t\tLookAtProperty: 1',
	'\t}',
	'\tModel: 2003, "Model::Target", "Null" {',
	'\t\tProperties70:  {',
	'\t\t\tP: "Lcl Translation", "Lcl Translation", "", "A",1,0,-1',
	'\t\t}',
	'\t}',
	'\tModel: 2004, "Model::Eye", "Camera" {',
	'\t\tProperties70:  {',
	'\t\t\tP: "Lcl Translation", "Lcl Translation", "", "A",0,1,10',
	'\t\t}',
	'\t}',
	'\tNodeAttribute: 3001, "NodeAttribute::", "Light" {',
	'\t\tProperties70:  {',
	'\t\t\tP: "LightType", "enum", "", "",2',
	'\t\t\tP: "Color", "Color", "", "A",1,0.5,0.25',
	'\t\t\tP: "Intensity", "Number", "", "A",150',
	'\t\t\tP: "OuterAngle", "Number", "", "A",40',
	'\t\t\tP: "InnerAngle", "Number", "", "A",30',
	'\t\t\tP: "CastShadows", "bool", "", "",1',
	'\t\t}',
	'\t}',
	'\tNodeAttribute: 3002, "NodeAttribute::", "Camera" {',
	'\t\tProperties70:  {',
	'\t\t\tP: "AspectWidth", "double", "Number", "",1920',
	'\t\t\tP: "AspectHeight", "double", "Number", "",1080',
	'\t\t\tP: "FieldOfView", "FieldOfView", "", "A",50',
	'\t\t\tP: "NearPlane", "double", "Number", "",10',
	'\t\t\tP: "FarPlane", "double", "Number", "",40000',
	'\t\t}',
	'\t}',
	'\tMaterial: 4001, "Material::Red", "" {',
	'\t\tShadingModel: "phong"',
	'\t\tProperties70:  {',
	'\t\t\tP: "Diffuse", "Vector3D", "Vector", "",0.8,0.1,0.1',
	'\t\t\tP: "Specular", "Vector3D", "Vector", "",0.5,0.5,0.5',
	'\t\t\tP: "Shininess", "double", "Number", "",40',
	'\t\t\tP: "TransparencyFactor", "Number", "", "A",0.25',
	'\t\t}',
	'\t}',
	'\tMaterial: 4002, "Material::Matte", "" {',
	'\t\tShadingModel: "lambert"',
	'\t\tProperties70:  {',
	'\t\t\tP: "DiffuseColor", "Color", "", "A",0.2,0.6,0.3',
	'\t\t\tP: "EmissiveColor", "Color", "", "A",0.1,0.1,0',
	'\t\t\tP: "EmissiveFactor", "Number", "", "A",0.5',
	'\t\t\tP: "Shininess", "double", "Number", "",99',
	'\t\t}',
	'\t}',
	'\tTexture: 5001, "Texture::Checker", "" {',
	'\t\tType: "TextureVideoClip"',
	'\t\tFileName: "C:\\\\maps\\\\checker.png"',
	'\t\tRelativeFilename: "maps\\\\checker.png"',
	'\t\tProperties70:  {',
	'\t\t\tP: "Scaling", "Vector", "", "A",2,3,1',
	'\t\t\tP: "Translation", "Vector", "", "A",0.25,0.5,0',
	'\t\t\tP: "WrapModeU", "enum", "", "",1',
	'\t\t}',
	'\t}',
	'\tVideo: 6001, "Video::Checker", "Clip" {',
	'\t\tType: "Clip"',
	'\t\tRelativeFilename: "maps\\\\checker.png"',
	'\t}',
	'\tAnimationStack: 7001, "AnimStack::Turn", "" {',
	'\t\tProperties70:  {',
	'\t\t\tP: "LocalStop", "KTime", "Time", "",92372316000',
	'\t\t}',
	'\t}',
	'\tAnimationLayer: 7002, "AnimLayer::Base", "" {',
	'\t}',
	'\tAnimationCurveNode: 7003, "AnimCurveNode::R", "" {',
	'\t}',
	'\tAnimationCurveNode: 7004, "AnimCurveNode::T", "" {',
	'\t}',
	'\tAnimationCurve: 7005, "AnimCurve::", "" {',
	'\t\tKeyTime: *3 {',
	'\t\t\ta: 0,46186158000,92372316000',
	'\t\t}',
	'\t\tKeyValueFloat: *3 {',
	'\t\t\ta: 0,250,300',
	'\t\t}',
	'\t}',
	'\tAnimationCurve: 7006, "AnimCurve::", "" {',
	'\t\tKeyTime: *2 {',
	'\t\t\ta: 0,92372316000',
	'\t\t}',
	'\t\tKeyValueFloat: *2 {',
	'\t\t\ta: 1,4',
	'\t\t}',
	'\t}',
	'\tAnimationCurve: 7007, "AnimCurve::", "" {',
	'\t\tKeyTime: *2 {',
	'\t\t\ta: 23093079000,46186158000',
	'\t\t}',
	'\t\tKeyValueFloat: *2 {',
	'\t\t\ta: 3,-3',
	'\t\t}',
	'\t}',
	'}',
	'Connections:  {',
	'\tC: "OO",2001,0',
	'\tC: "OO",2002,0',
	'\tC: "OO",2003,0',
	'\tC: "OO",2004,2001',
	'\tC: "OO",1001,2001',
	'\tC: "OO",4001,2001',
	'\tC: "OO",4002,2001',
	'\tC: "OO",3001,2002',
	'\tC: "OO",3002,2004',
	'\tC: "OP",2003,2002, "LookAtProperty"',
	'\tC: "OP",5001,4001, "DiffuseColor"',
	'\tC: "OO",6001,5001',
	'\tC: "OO",7002,7001',
	'\tC: "OO",7003,7002',
	'\tC: "OO",7004,7002',
	'\tC: "OP",7003,2001, "Lcl Rotation"',
	'\tC: "OP",7004,2001, "Lcl Translation"',
	'\tC: "OP",7005,7003, "d|Y"',
	'\tC: "OP",7006,7004, "d|X"',
	'\tC: "OP",7007,7004, "d|Z"',
	'}',
	'',
].join( '\n' );

const out = { revision: THREE.REVISION, synthetic: { text: syntheticText, ...load( arrayBuffer( Buffer.from( syntheticText, 'utf8' ) ), '' ) }, files: {} };

function walk( dir, base ) {

	const found = [];
	for ( const entry of fs.readdirSync( dir, { withFileTypes: true } ) ) {

		const full = path.join( dir, entry.name );
		const relative = path.join( base, entry.name );
		if ( entry.isDirectory() ) found.push( ...walk( full, relative ) );
		else if ( entry.name.toLowerCase().endsWith( '.fbx' ) ) found.push( relative );

	}

	return found.sort();

}

const fbxDir = path.join( threeDir, 'examples/models/fbx' );
for ( const relative of walk( fbxDir, '' ) ) {

	const bytes = fs.readFileSync( path.join( fbxDir, relative ) );
	out.files[ relative ] = load( arrayBuffer( bytes ), path.dirname( relative ) === '.' ? '' : path.dirname( relative ) + '/' );

}

fs.mkdirSync( path.dirname( fixture ), { recursive: true } );
fs.writeFileSync( fixture, JSON.stringify( out ) + '\n' );
console.log( `wrote ${ fixture }: the synthetic file and ${ Object.keys( out.files ).length } checkout files` );

// Three.js r187dev - Node System

// global
diagnostic( off, derivative_uniformity );


// directives


// structs

struct OutputStruct {
	@location( 0 ) color: vec4<f32>
};
var<private> output : OutputStruct;

// uniforms

struct objectStruct {
	nodeUniform0 : mat4x4<f32>,
	nodeUniform4 : mat4x4<f32>,
	nodeUniform6 : f32,
	nodeUniform8 : f32,
	nodeUniform9 : vec3<f32>,
	nodeUniform10 : f32,
	nodeUniform11 : f32,
	nodeUniform12 : f32
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	cameraWorldMatrix : mat4x4<f32>,
	cameraProjectionMatrixInverse : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	cameraProjectionMatrix : mat4x4<f32>,
	nodeUniform7 : vec4<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> dashSize : f32;
var<private> gapSize : f32;
var<private> alpha : f32;
var<private> nodeVar9 : f32;
var<private> Output : vec4<f32>;

// codes
fn tsl_mod_float( x : f32, y : f32 ) -> f32 { return x - y * floor( x / y ); }
fn fn3 ( p1 : vec3<f32>, p2 : vec3<f32>, p3 : vec3<f32>, p4 : vec3<f32> ) -> vec2<f32> {

	

	let nodeConst0 = ( p1 - p3 );
	let nodeConst1 = ( p4 - p3 );
	let nodeConst2 = dot( nodeConst0, nodeConst1 );
	let nodeConst3 = ( p2 - p1 );
	let nodeConst4 = dot( nodeConst1, nodeConst3 );
	let nodeConst5 = dot( nodeConst1, nodeConst1 );
	let nodeConst6 = clamp( ( ( ( nodeConst2 * nodeConst4 ) - ( dot( nodeConst0, nodeConst3 ) * nodeConst5 ) ) / ( ( dot( nodeConst3, nodeConst3 ) * nodeConst5 ) - ( nodeConst4 * nodeConst4 ) ) ), 0.0, 1.0 );

	return vec2<f32>( nodeConst6, clamp( ( ( nodeConst2 + ( nodeConst4 * nodeConst6 ) ) / nodeConst5 ), 0.0, 1.0 ) );

}




@fragment
fn main( @location( 0 ) worldStart : vec3<f32>,
	@location( 1 ) worldEnd : vec3<f32>,
	@location( 2 ) lineDistance : f32,
	@location( 3 ) worldPos : vec4<f32>,
	@location( 4 ) nodeVarying8 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	DiffuseColor = vec4<f32>( object.nodeUniform9, 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform10 );
	dashSize = object.nodeUniform11;
	gapSize = object.nodeUniform12;

	if ( ( ( nodeVarying8.y < -1.0 ) || ( nodeVarying8.y > 1.0 ) ) ) {

		discard;
		

	}


	if ( ( tsl_mod_float( lineDistance, ( dashSize + gapSize ) ) > dashSize ) ) {

		discard;
		

	}

	alpha = 1.0;
	nodeVar9 = 0.0;
	let nodeConst8 = ( render.cameraProjectionMatrix[ 2u ][ 3u ] != -1.0 );

	if ( nodeConst8 ) {

		let nodeConst9 = ( worldEnd.xy - worldStart.xy );
		nodeVar9 = length( ( ( worldStart.xy + ( nodeConst9 * vec2<f32>( clamp( ( dot( ( worldPos.xy - worldStart.xy ), nodeConst9 ) / dot( nodeConst9, nodeConst9 ) ), 0.0, 1.0 ) ) ) ) - worldPos.xy ) );
		

	} else {

		let nodeConst10 = ( normalize( worldPos.xyz ) * vec3<f32>( 100000.0 ) );
		let nodeConst11 = fn3( worldStart, worldEnd, vec3<f32>( 0.0, 0.0, 0.0 ), nodeConst10 );
		nodeVar9 = length( ( ( worldStart + ( ( worldEnd - worldStart ) * vec3<f32>( nodeConst11.x ) ) ) - ( nodeConst10 * vec3<f32>( nodeConst11.y ) ) ) );
		

	}

	DiffuseColor.w = ( DiffuseColor.w * alpha );
	let nodeConst12 = max( vec4<f32>( DiffuseColor.xyz, DiffuseColor.w ), vec4<f32>( 0.0 ) );
	Output = nodeConst12;

	// result

	output.color = nodeConst12;

	return output;

}

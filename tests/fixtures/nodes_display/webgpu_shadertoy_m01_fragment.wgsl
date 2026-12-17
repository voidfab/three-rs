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

struct renderStruct {
	nodeUniform0 : f32,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	nodeUniform1 : vec2<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

struct objectStruct {
	nodeUniform2 : f32,
	nodeUniform5 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar3 : vec4<f32>;
var<private> Output : vec4<f32>;

// codes
fn fn4 ( x : f32 ) -> f32 {

	


	return fract( ( sin( x ) * 10000.0 ) );

}


fn fn6 ( p : vec2<f32> ) -> vec2<f32> {

	


	return vec2<f32>( floor( p.x ), floor( p.y ) );

}


fn fn5 ( p : vec2<f32> ) -> f32 {

	


	return fn4( ( p.x + ( p.y * 10000.0 ) ) );

}


fn fn7 ( p : vec2<f32> ) -> vec2<f32> {

	


	return vec2<f32>( ceil( p.x ), floor( p.y ) );

}


fn fn8 ( p : vec2<f32> ) -> vec2<f32> {

	


	return vec2<f32>( floor( p.x ), ceil( p.y ) );

}


fn fn9 ( p : vec2<f32> ) -> vec2<f32> {

	


	return vec2<f32>( ceil( p.x ), ceil( p.y ) );

}


fn fn10 ( p : vec2<f32> ) -> f32 {

	

	let nodeConst0 = smoothstep( vec2<f32>( 0.0 ), vec2<f32>( 1.0 ), fract( p ) );

	return mix( mix( fn5( fn6( p ) ), fn5( fn7( p ) ), nodeConst0.x ), mix( fn5( fn8( p ) ), fn5( fn9( p ) ), nodeConst0.x ), nodeConst0.y );

}


fn fn11 ( p : vec2<f32> ) -> f32 {

	

	var nodeVar0 : f32 = 0.0;
	nodeVar0 = ( nodeVar0 + fn10( p ) );
	nodeVar0 = ( nodeVar0 + ( fn10( ( p * vec2<f32>( 2.0 ) ) ) / 2.0 ) );
	nodeVar0 = ( nodeVar0 + ( fn10( ( p * vec2<f32>( 4.0 ) ) ) / 4.0 ) );
	nodeVar0 = ( nodeVar0 + ( fn10( ( p * vec2<f32>( 8.0 ) ) ) / 8.0 ) );
	nodeVar0 = ( nodeVar0 + ( fn10( ( p * vec2<f32>( 16.0 ) ) ) / 16.0 ) );
	nodeVar0 = ( nodeVar0 / 1.9375 );

	return nodeVar0;

}


fn fn12 ( p : vec2<f32> ) -> f32 {

	


	return fn11( ( p + vec2<f32>( fn11( ( p + vec2<f32>( render.nodeUniform0 ) ) ), fn11( ( p - vec2<f32>( render.nodeUniform0 ) ) ) ) ) );

}


fn fn14 ( co : vec2<f32> ) -> f32 {

	


	return fract( ( sin( dot( co, vec2<f32>( 12.9898, 78.233 ) ) ) * 43758.5453 ) );

}


fn fn15 ( t : f32 ) -> f32 {

	


	return ( ( t * t ) * ( 3.0 - ( 2.0 * t ) ) );

}


fn fn16 ( co : vec2<f32>, frequency : f32 ) -> f32 {

	

	let nodeConst0 = vec2<f32>( ( co.x * frequency ), ( co.y * frequency ) );
	let nodeConst1 = floor( nodeConst0.x );
	let nodeConst2 = floor( nodeConst0.y );
	let nodeConst3 = floor( ( nodeConst0.x + 1.0 ) );
	let nodeConst4 = fn15( fract( nodeConst0.x ) );
	let nodeConst5 = floor( ( nodeConst0.y + 1.0 ) );

	return mix( mix( fn14( vec2<f32>( nodeConst1, nodeConst2 ) ), fn14( vec2<f32>( nodeConst3, nodeConst2 ) ), nodeConst4 ), mix( fn14( vec2<f32>( nodeConst1, nodeConst5 ) ), fn14( vec2<f32>( nodeConst3, nodeConst5 ) ), nodeConst4 ), fn15( fract( nodeConst0.y ) ) );

}


fn fn13 ( p : vec2<f32> ) -> f32 {

	


	return fn12( ( p + vec2<f32>( fn12( p ), fn12( ( p + vec2<f32>( 100.0 ) ) ) ) ) );

}


fn fn17 ( co : vec2<f32>, freq : f32, steps : i32, persistence : f32 ) -> f32 {

	var nodeVar0 : f32;

	nodeVar0 = freq;
	var nodeVar1 : f32 = 0.0;
	var nodeVar2 : f32 = 1.0;
	var nodeVar3 : f32 = 0.0;

	for ( var i : i32 = 0; i < steps; i ++ ) {

		nodeVar3 = ( nodeVar3 + nodeVar2 );
		nodeVar1 = ( nodeVar1 + ( fn16( co, nodeVar0 ) * nodeVar2 ) );
		nodeVar0 = ( nodeVar0 * 2.0 );
		nodeVar2 = ( nodeVar2 * persistence );

	}


	return ( nodeVar1 / nodeVar3 );

}




@fragment
fn main( @builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = vec4<f32>( mix( vec3<f32>( 0.4, 0.6, 1.0 ), vec3<f32>( 0.1, 0.2, 1.0 ), fn13( ( ( vec3<f32>( fragCoord.xy.x, ( render.nodeUniform1.y - fragCoord.xy.y ), vec3<f32>( fragCoord.xy, 0.0 ).z ).xy / render.nodeUniform1 ) * vec2<f32>( 6.0 ) ) ) ), 1.0 );
	var nodeVar1 : vec2<f32> = ( vec3<f32>( fragCoord.xy.x, ( render.nodeUniform1.y - fragCoord.xy.y ), vec3<f32>( fragCoord.xy, 0.0 ).z ).xy / vec2<f32>( render.nodeUniform1.x ) );
	nodeVar1.y = ( nodeVar1.y - ( render.nodeUniform0 * 0.3125 ) );
	let nodeConst0 = fn17( nodeVar1, 10.0, 5, 0.5 );
	let nodeConst1 = ( 1.0 - ( vec3<f32>( fragCoord.xy.x, ( render.nodeUniform1.y - fragCoord.xy.y ), vec3<f32>( fragCoord.xy, 0.0 ).z ).xy / render.nodeUniform1 ).y );
	let nodeConst2 = smoothstep( 0.0, nodeConst0, nodeConst1 );
	let nodeConst3 = smoothstep( 0.0, nodeConst0, ( nodeConst1 - 0.2 ) );
	var nodeVar2 : vec4<f32> = mix( vec4<f32>( 1.0, 0.65, 0.1, 0.25 ), vec4<f32>( 1.0, 0.0, 0.15, 0.0625 ), ( nodeConst2 - nodeConst3 ) );
	nodeVar2 = mix( nodeVar2, mix( vec4<f32>( 1.0, 0.65, 0.1, 0.25 ), vec4<f32>( 1.0, 0.0, 0.15, 0.0625 ), 0.5 ), ( nodeConst3 - smoothstep( 0.0, nodeConst0, ( nodeConst1 - 0.4 ) ) ) );
	nodeVar2 = mix( vec4<f32>( 0.0, 0.0, 0.0, 0.0 ), nodeVar2, nodeConst2 );
	nodeVar3 = nodeVar2;
	DiffuseColor = mix( nodeVar0, nodeVar3, ( ( sin( ( ( ( render.nodeUniform0 * 0.3 ) + 0.75 ) * 6.283185307179586 ) ) * 0.5 ) + 0.5 ) );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform2 );
	DiffuseColor.w = 1.0;
	let nodeConst4 = max( vec4<f32>( DiffuseColor.xyz, DiffuseColor.w ), vec4<f32>( 0.0 ) );
	Output = nodeConst4;

	// result

	output.color = nodeConst4;

	return output;

}

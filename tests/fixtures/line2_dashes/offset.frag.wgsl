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
	nodeUniform7 : f32,
	nodeUniform9 : f32,
	nodeUniform11 : vec3<f32>,
	nodeUniform12 : f32,
	nodeUniform13 : f32,
	nodeUniform14 : f32
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> dashSize : f32;
var<private> gapSize : f32;
var<private> alpha : f32;
var<private> nodeVar5 : f32;
var<private> Output : vec4<f32>;

// codes
fn tsl_mod_float( x : f32, y : f32 ) -> f32 { return x - y * floor( x / y ); }


@fragment
fn main( @location( 0 ) lineDistance : f32,
	@location( 1 ) nodeVarying5 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	DiffuseColor = vec4<f32>( object.nodeUniform11, 1.0 );
	DiffuseColor.w = ( DiffuseColor.w * object.nodeUniform12 );
	dashSize = object.nodeUniform13;
	gapSize = object.nodeUniform14;

	if ( ( ( nodeVarying5.y < -1.0 ) || ( nodeVarying5.y > 1.0 ) ) ) {

		discard;
		

	}


	if ( ( tsl_mod_float( lineDistance, ( dashSize + gapSize ) ) > dashSize ) ) {

		discard;
		

	}

	alpha = 1.0;

	if ( ( abs( nodeVarying5.y ) > 1.0 ) ) {


		if ( ( nodeVarying5.y > 0.0 ) ) {

			nodeVar5 = ( nodeVarying5.y - 1.0 );

		} else {

			nodeVar5 = ( nodeVarying5.y + 1.0 );

		}


		if ( ( ( ( nodeVarying5.x * nodeVarying5.x ) + ( nodeVar5 * nodeVar5 ) ) > 1.0 ) ) {

			discard;
			

		}

		

	}

	DiffuseColor.w = ( DiffuseColor.w * alpha );
	let nodeConst6 = max( vec4<f32>( DiffuseColor.xyz, DiffuseColor.w ), vec4<f32>( 0.0 ) );
	Output = nodeConst6;

	// result

	output.color = nodeConst6;

	return output;

}

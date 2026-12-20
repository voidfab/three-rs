// Three.js r187dev - Node System

// directives


// structs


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

// varyings

struct VaryingsStruct {
	@location( 0 ) worldStart : vec3<f32>,
	@location( 1 ) worldEnd : vec3<f32>,
	@location( 2 ) lineDistance : f32,
	@location( 3 ) worldPos : vec4<f32>,
	@location( 4 ) nodeVarying8 : vec2<f32>,
	@builtin( position ) builtinClipSpace : vec4<f32>
};
var<private> varyings : VaryingsStruct;

// vars
var<private> modelViewMatrix : mat4x4<f32>;
var<private> start : vec4<f32>;
var<private> end : vec4<f32>;
var<private> distanceStart : f32;
var<private> distanceEnd : f32;
var<private> nodeVar0 : f32;
var<private> nodeVar1 : vec2<f32>;
var<private> nodeVar2 : vec4<f32>;
var<private> nodeVar3 : vec4<f32>;
var<private> nodeVar4 : vec3<f32>;
var<private> nodeVar5 : vec3<f32>;
var<private> nodeVar6 : vec3<f32>;
var<private> nodeVar7 : vec3<f32>;
var<private> nodeVar8 : vec3<f32>;
var<private> positionLocal : vec3<f32>;
var<private> v_modelViewProjection : vec4<f32>;
var<private> v_positionView : vec3<f32>;
var<private> VERTEX_v_modelViewProjection : vec4<f32>;

// codes
fn fn2 ( start : vec4<f32>, end : vec4<f32> ) -> f32 {

	var nodeVar0 : f32;


	if ( ( render.cameraProjectionMatrix[ 2u ][ 2u ] > 0.0 ) ) {

		nodeVar0 = ( ( - render.cameraProjectionMatrix[ 3u ][ 2u ] ) / ( render.cameraProjectionMatrix[ 2u ][ 2u ] + 1.0 ) );

	} else {

		nodeVar0 = ( ( render.cameraProjectionMatrix[ 3u ][ 2u ] * -0.5 ) / render.cameraProjectionMatrix[ 2u ][ 2u ] );

	}


	return ( ( nodeVar0 - start.z ) / ( end.z - start.z ) );

}




@vertex
fn main( @location( 0 ) position : vec3<f32>,
	@location( 1 ) instanceStart : vec3<f32>,
	@location( 2 ) instanceEnd : vec3<f32>,
	@location( 3 ) instanceDistanceStart : f32,
	@location( 4 ) instanceDistanceEnd : f32,
	@location( 5 ) uv : vec2<f32> ) -> VaryingsStruct {

	// flow
	// code

	positionLocal = position;
	modelViewMatrix = ( render.cameraViewMatrix * object.nodeUniform4 );
	start = ( modelViewMatrix * vec4<f32>( instanceStart, 1.0 ) );
	end = ( modelViewMatrix * vec4<f32>( instanceEnd, 1.0 ) );
	distanceStart = instanceDistanceStart;
	distanceEnd = instanceDistanceEnd;
	varyings.worldStart = start.xyz;
	varyings.worldEnd = end.xyz;
	let nodeConst0 = ( render.cameraProjectionMatrix[ 2u ][ 3u ] == -1.0 );

	if ( nodeConst0 ) {


		if ( ( ( start.z < 0.0 ) && ( end.z > 0.0 ) ) ) {

			let nodeConst1 = fn2( start, end );
			end = vec4<f32>( mix( start.xyz, end.xyz, nodeConst1 ), end.w );
			distanceEnd = mix( distanceStart, distanceEnd, nodeConst1 );
			

		} else {


			if ( ( ( end.z < 0.0 ) && ( start.z >= 0.0 ) ) ) {

				let nodeConst2 = fn2( end, start );
				start = vec4<f32>( mix( end.xyz, start.xyz, nodeConst2 ), start.w );
				distanceStart = mix( distanceEnd, distanceStart, nodeConst2 );
				

			}

			

		}

		

	}


	if ( ( position.y < 0.5 ) ) {

		nodeVar0 = ( object.nodeUniform6 * distanceStart );

	} else {

		nodeVar0 = ( object.nodeUniform6 * distanceEnd );

	}

	varyings.lineDistance = ( nodeVar0 + 0.0 );
	let nodeConst3 = ( render.cameraProjectionMatrix * end );
	let nodeConst4 = ( nodeConst3.xyz / vec3<f32>( nodeConst3.w ) );
	let nodeConst5 = ( render.cameraProjectionMatrix * start );
	let nodeConst6 = ( nodeConst5.xyz / vec3<f32>( nodeConst5.w ) );
	nodeVar1 = ( nodeConst4.xy - nodeConst6.xy );
	nodeVar1.x = ( nodeVar1.x * ( render.nodeUniform7.z / render.nodeUniform7.w ) );
	nodeVar1 = normalize( nodeVar1 );
	nodeVar2 = vec4<f32>( 0.0, 0.0, 0.0, 1.0 );

	if ( ( position.y < 0.5 ) ) {

		nodeVar3 = start;

	} else {

		nodeVar3 = end;

	}

	varyings.worldPos = nodeVar3;

	if ( ( position.x < 0.0 ) ) {


		if ( nodeConst0 ) {

			nodeVar5 = normalize( mix( start.xyz, end.xyz, 0.5 ) );

		} else {

			nodeVar5 = vec3<f32>( 0.0, 0.0, -1.0 );

		}

		nodeVar4 = ( normalize( cross( normalize( ( end.xyz - start.xyz ) ), nodeVar5 ) ) * vec3<f32>( ( object.nodeUniform8 * 0.5 ) ) );

	} else {


		if ( nodeConst0 ) {

			nodeVar6 = normalize( mix( start.xyz, end.xyz, 0.5 ) );

		} else {

			nodeVar6 = vec3<f32>( 0.0, 0.0, -1.0 );

		}

		nodeVar4 = ( - ( normalize( cross( normalize( ( end.xyz - start.xyz ) ), nodeVar6 ) ) * vec3<f32>( ( object.nodeUniform8 * 0.5 ) ) ) );

	}

	varyings.worldPos = ( varyings.worldPos + vec4<f32>( nodeVar4, 0.0 ) );
	nodeVar2 = ( render.cameraProjectionMatrix * varyings.worldPos );
	nodeVar7 = vec3<f32>( 0.0, 0.0, 0.0 );

	if ( ( position.y < 0.5 ) ) {

		nodeVar8 = nodeConst6;

	} else {

		nodeVar8 = nodeConst4;

	}

	nodeVar7 = nodeVar8;
	nodeVar2.z = ( nodeVar7.z * nodeVar2.w );
	let nodeConst7 = ( ( ( object.nodeUniform0 * render.cameraWorldMatrix ) * render.cameraProjectionMatrixInverse ) * nodeVar2 );
	positionLocal = ( nodeConst7.xyz / vec3<f32>( nodeConst7.w ) );
	varyings.nodeVarying8 = uv;
	v_positionView = ( modelViewMatrix * vec4<f32>( positionLocal, 1.0 ) ).xyz;
	let VERTEX_nodeConst13 = ( render.cameraProjectionMatrix * vec4<f32>( v_positionView, 1.0 ) );
	VERTEX_v_modelViewProjection = VERTEX_nodeConst13;

	// result

	varyings.builtinClipSpace = VERTEX_v_modelViewProjection;

	return varyings;

}

// Three.js r187dev - Node System

// directives
enable subgroups;

// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms
@binding( 3 ) @group( 1 ) var nodeUniform4 : texture_2d<f32>;

struct NodeBuffer_897Struct {
	value : array< vec3<f32> >
};
@binding( 0 ) @group( 1 )
var<storage, read_write> NodeBuffer_897 : NodeBuffer_897Struct;

struct NodeBuffer_898Struct {
	value : array< vec3<f32> >
};
@binding( 1 ) @group( 1 )
var<storage, read_write> NodeBuffer_898 : NodeBuffer_898Struct;

struct NodeBuffer_900Struct {
	value : array< vec3<f32> >
};
@binding( 2 ) @group( 1 )
var<storage, read_write> NodeBuffer_900 : NodeBuffer_900Struct;

struct NodeBuffer_899Struct {
	value : array< vec3<f32> >
};
@binding( 4 ) @group( 1 )
var<storage, read_write> NodeBuffer_899 : NodeBuffer_899Struct;

struct renderStruct {
	nodeUniform6 : f32,
	nodeUniform3 : f32
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

struct objectStruct {
	nodeUniform7 : u32
};
@binding( 5 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : vec2<u32>;
var<private> nodeVar2 : vec2<f32>;
var<private> nodeVar3 : vec4<f32>;

// codes
fn tsl_clampWrapping_float( coord: f32 ) -> f32 { return clamp( coord, 0.0, 1.0 ); }
fn tsl_coord_clampS_clampT_2d( coord : vec2f ) -> vec2f {

	return vec2f(
		tsl_clampWrapping_float( coord.x ),
		tsl_clampWrapping_float( coord.y )
	);

}



@compute @workgroup_size( 64, 1, 1 )
fn main( @builtin( global_invocation_id ) globalId : vec3<u32>,
	@builtin( workgroup_id ) workgroupId : vec3<u32>,
	@builtin( local_invocation_id ) localId : vec3<u32>,
	@builtin( num_workgroups ) numWorkgroups : vec3<u32>,
	@builtin( subgroup_size ) subgroupSize : u32 ) {

	// local vars
	

	// system
	instanceIndex = globalId.x
		+ globalId.y * ( 64 * numWorkgroups.x )
		+ globalId.z * ( 64 * numWorkgroups.x ) * ( 1 * numWorkgroups.y );

	// flow
	// code


	// flow -> Particles
	if ( instanceIndex >= object.nodeUniform7 ) { return; }

	NodeBuffer_897.value[ instanceIndex ] = ( NodeBuffer_897.value[ instanceIndex ] + NodeBuffer_898.value[ instanceIndex ] );
	NodeBuffer_900.value[ instanceIndex ].x = ( NodeBuffer_900.value[ instanceIndex ].x + ( render.nodeUniform3 * 4.0 ) );
	nodeVar1 = textureDimensions( nodeUniform4, u32( 0 ) );
	nodeVar0 = textureLoad( nodeUniform4, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( ( ( NodeBuffer_897.value[ instanceIndex ].xz + vec2<f32>( 50.0 ) ) / vec2<f32>( 100.0 ) ) ) * vec2<f32>( nodeVar1 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar1 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );
	let nodeConst0 = ( nodeVar0.y + 0.05 );

	if ( ( ( NodeBuffer_897.value[ instanceIndex ].y + -0.9 ) < nodeConst0 ) ) {

		NodeBuffer_897.value[ instanceIndex ].y = 25.0;
		nodeVar2 = NodeBuffer_897.value[ instanceIndex ].xz;
		NodeBuffer_899.value[ instanceIndex ].x = nodeVar2[ 0 ];
		NodeBuffer_899.value[ instanceIndex ].z = nodeVar2[ 1 ];
		NodeBuffer_899.value[ instanceIndex ].y = nodeConst0;
		NodeBuffer_900.value[ instanceIndex ].x = 1.0;
		let nodeConst1 = ( ( ( instanceIndex + u32( render.nodeUniform6 ) ) * 747796405u ) + 2891336453u );
		let nodeConst2 = ( ( ( nodeConst1 >> ( ( nodeConst1 >> 28u ) + 4u ) ) ^ nodeConst1 ) * 277803737u );
		NodeBuffer_897.value[ instanceIndex ].x = ( ( ( f32( ( ( nodeConst2 >> 22u ) ^ nodeConst2 ) ) * 2.3283064365386963e-10 ) * 100.0 ) + -50.0 );
		let nodeConst3 = ( ( ( instanceIndex + u32( ( render.nodeUniform6 + 8233502.267606809 ) ) ) * 747796405u ) + 2891336453u );
		let nodeConst4 = ( ( ( nodeConst3 >> ( ( nodeConst3 >> 28u ) + 4u ) ) ^ nodeConst3 ) * 277803737u );
		NodeBuffer_897.value[ instanceIndex ].z = ( ( ( f32( ( ( nodeConst4 >> 22u ) ^ nodeConst4 ) ) * 2.3283064365386963e-10 ) * 100.0 ) + -50.0 );
		

	}

	nodeVar3 = textureLoad( nodeUniform4, vec2<u32>( clamp( floor( tsl_coord_clampS_clampT_2d( ( ( NodeBuffer_899.value[ instanceIndex ].xz + vec2<f32>( 50.0 ) ) / vec2<f32>( 100.0 ) ) ) * vec2<f32>( nodeVar1 ) ), vec2<f32>( 0 ), vec2<f32>( nodeVar1 - vec2<u32>( 1, 1 ) ) ) ), u32( 0 ) );

	if ( ( NodeBuffer_899.value[ instanceIndex ].y > ( nodeVar3.y + 0.05 ) ) ) {

		NodeBuffer_900.value[ instanceIndex ].x = 1000.0;
		

	}


	

}

// Three.js r187dev - Node System

// directives
enable subgroups;

// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms

struct NodeBuffer_897Struct {
	value : array< vec3<f32> >
};
@binding( 0 ) @group( 0 )
var<storage, read_write> NodeBuffer_897 : NodeBuffer_897Struct;

struct NodeBuffer_898Struct {
	value : array< vec3<f32> >
};
@binding( 1 ) @group( 0 )
var<storage, read_write> NodeBuffer_898 : NodeBuffer_898Struct;

struct NodeBuffer_899Struct {
	value : array< vec3<f32> >
};
@binding( 2 ) @group( 0 )
var<storage, read_write> NodeBuffer_899 : NodeBuffer_899Struct;

struct NodeBuffer_900Struct {
	value : array< vec3<f32> >
};
@binding( 3 ) @group( 0 )
var<storage, read_write> NodeBuffer_900 : NodeBuffer_900Struct;

struct objectStruct {
	nodeUniform4 : u32
};
@binding( 4 ) @group( 0 )
var<uniform> object : objectStruct;

// vars


// codes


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

	if ( instanceIndex >= object.nodeUniform4 ) { return; }

	let nodeConst0 = ( ( instanceIndex * 747796405u ) + 2891336453u );
	let nodeConst1 = ( ( ( nodeConst0 >> ( ( nodeConst0 >> 28u ) + 4u ) ) ^ nodeConst0 ) * 277803737u );
	let nodeConst2 = ( f32( ( ( nodeConst1 >> 22u ) ^ nodeConst1 ) ) * 2.3283064365386963e-10 );
	NodeBuffer_897.value[ instanceIndex ].x = ( ( nodeConst2 * 100.0 ) + -50.0 );
	let nodeConst3 = ( ( ( instanceIndex + 2952395u ) * 747796405u ) + 2891336453u );
	let nodeConst4 = ( ( ( nodeConst3 >> ( ( nodeConst3 >> 28u ) + 4u ) ) ^ nodeConst3 ) * 277803737u );
	let nodeConst5 = ( f32( ( ( nodeConst4 >> 22u ) ^ nodeConst4 ) ) * 2.3283064365386963e-10 );
	NodeBuffer_897.value[ instanceIndex ].y = ( nodeConst5 * 25.0 );
	let nodeConst6 = ( ( ( instanceIndex + 11127864u ) * 747796405u ) + 2891336453u );
	let nodeConst7 = ( ( ( nodeConst6 >> ( ( nodeConst6 >> 28u ) + 4u ) ) ^ nodeConst6 ) * 277803737u );
	let nodeConst8 = ( f32( ( ( nodeConst7 >> 22u ) ^ nodeConst7 ) ) * 2.3283064365386963e-10 );
	NodeBuffer_897.value[ instanceIndex ].z = ( ( nodeConst8 * 100.0 ) + -50.0 );
	NodeBuffer_898.value[ instanceIndex ].y = ( ( nodeConst2 * -0.04 ) + -0.2 );
	NodeBuffer_899.value[ instanceIndex ].x = ( ( nodeConst8 * 100.0 ) + -50.0 );
	NodeBuffer_899.value[ instanceIndex ].y = -1.0;
	NodeBuffer_899.value[ instanceIndex ].z = ( ( nodeConst5 * 100.0 ) + -50.0 );
	NodeBuffer_900.value[ instanceIndex ].x = 1000.0;

	

}

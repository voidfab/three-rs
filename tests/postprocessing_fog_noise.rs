//! `webgpu_postprocessing_fog`'s 96³ tri-noise volume, byte for byte against
//! three's own `createNoise3DTexture( 96 )`.
//!
//! `tools/postprocessing_fog_reference.mjs` cuts the function out of three's
//! page and runs it under node; `tests/fixtures/postprocessing_fog_noise.json`
//! is what it wrote. The port computes the same f64 arithmetic (JavaScript's
//! `%` is Rust's, the sign of the dividend), so every byte must match: the
//! count, the exact sum, a 64-bit FNV-1a over all of them, and every 1013th
//! byte by position.

#[path = "../examples/webgpu_postprocessing_fog.rs"]
#[allow(dead_code)]
mod webgpu_postprocessing_fog;

fn fixture() -> serde_json::Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/postprocessing_fog_noise.json");
    serde_json::from_str(&std::fs::read_to_string(path).expect("the fog noise fixture"))
        .expect("the fog noise fixture is JSON")
}

#[test]
fn the_noise_volume_is_three_s() {
    let want = fixture();
    let size = webgpu_postprocessing_fog::NOISE_SIZE;
    assert_eq!(want["size"], serde_json::json!([size, size, size]));
    assert_eq!(want["format"], "RedFormat");
    assert_eq!(want["type"], "UnsignedByteType");
    assert_eq!(
        want["wrap"],
        serde_json::json!(["RepeatWrapping", "RepeatWrapping", "RepeatWrapping"])
    );

    let data = webgpu_postprocessing_fog::noise_3d_data(size);
    assert_eq!(data.len() as u64, want["length"].as_u64().unwrap());

    let sum: u64 = data.iter().map(|&b| u64::from(b)).sum();
    assert_eq!(sum, want["sum"].as_u64().unwrap(), "byte sum");

    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in &data {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    assert_eq!(
        format!("{hash:016x}"),
        want["fnv1a64"].as_str().unwrap(),
        "FNV-1a"
    );

    for pair in want["samples"].as_array().unwrap() {
        let index = pair[0].as_u64().unwrap() as usize;
        assert_eq!(
            u64::from(data[index]),
            pair[1].as_u64().unwrap(),
            "byte {index}"
        );
    }
}

use pkg::package::artifact::{Artifact, ArtifactIntegrity};

const MANIFEST: &[u8] = br#"schema_version = "1.0.0"
[package]
name = "demo"
version = "1.0.0"
[exports]
this = "A"
[metadata]
description = "Example"
license = "MIT"
"#;

#[test]
fn deterministic_round_trip() {
    let artifact =
        Artifact::build_bytes(MANIFEST, b"LBL A\r\nRTN\r\n", b"readme", b"license").unwrap();
    let other =
        Artifact::build_bytes(MANIFEST, b"LBL A\r\nRTN\r\n", b"readme", b"license").unwrap();
    assert_eq!(artifact.bytes(), other.bytes());
    assert_eq!(artifact.filename(), "demo_1.0.0.tar.gz");
    let contents = artifact.inspect();
    let decoded = Artifact::read_verified(
        artifact.bytes(),
        &contents.package.spec.coordinate,
        artifact.integrity(),
    )
    .unwrap();
    assert_eq!(decoded.inspect().package.manifest.as_bytes(), MANIFEST);
    assert_eq!(decoded.inspect().package.source, "LBL A\r\nRTN\r\n");
    assert_eq!(decoded.inspect().readme, b"readme");
    assert_eq!(decoded.inspect().license, b"license");
    let mut wrong = artifact.integrity().clone();
    wrong.sha256[0] ^= 1;
    assert!(
        Artifact::read_verified(artifact.bytes(), &contents.package.spec.coordinate, &wrong)
            .is_err()
    );
    assert!(Artifact::read(&artifact.bytes()[..artifact.bytes().len() - 1]).is_err());
}

#[test]
fn sha256_known_vector() {
    let digest = ArtifactIntegrity::calculate(b"abc");
    assert_eq!(digest.size, 3);
    assert_eq!(
        digest.sha256,
        [
            0xba, 0x78, 0x16, 0xbf, 0x8f, 0x01, 0xcf, 0xea, 0x41, 0x41, 0x40, 0xde, 0x5d, 0xae,
            0x22, 0x23, 0xb0, 0x03, 0x61, 0xa3, 0x96, 0x17, 0x7a, 0x9c, 0xb4, 0x10, 0xff, 0x61,
            0xf2, 0x00, 0x15, 0xad
        ]
    );
}

#[test]
fn rejects_missing_manifest_fields_and_large_files() {
    assert!(Artifact::build_bytes(b"", b"", b"", b"").is_err());
    assert!(Artifact::build_bytes(MANIFEST, &vec![0; 4 * 1024 * 1024 + 1], b"", b"").is_err());
}

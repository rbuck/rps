use pkg::Package;

#[test]
fn retains_authored_source_without_instruction_validation() {
    let source = "; comment\r\nnot a native instruction\r\n";
    let package = Package::parse("schema_version = '1.0.0'\n[package]\nname = 'demo'\nversion = '1.0.0'\n[exports]\nthis = 'A'\n[metadata]\ndescription = 'Test'\nlicense = 'MIT'", source).unwrap();
    assert_eq!(package.source, source);
    assert_eq!(package.spec.coordinate.id.0, "demo");
}

#[test]
fn still_rejects_invalid_manifest() {
    assert!(Package::parse("invalid", "RTN").is_err());
}

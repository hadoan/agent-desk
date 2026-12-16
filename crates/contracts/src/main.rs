fn main() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../apps/desktop/src/generated.ts"
    );
    let content = contracts::bindings();
    if std::env::args().any(|a| a == "--check") {
        assert_eq!(
            std::fs::read_to_string(path).unwrap().replace("\r\n", "\n"),
            content
        )
    } else {
        std::fs::write(path, content).unwrap()
    }
}

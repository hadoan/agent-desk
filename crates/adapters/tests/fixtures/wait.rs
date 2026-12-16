//! Child for the forced-exit integration test. Never performs external I/O.
fn main() {
    let mut line = String::new();
    if std::io::stdin().read_line(&mut line).is_ok() {
        std::thread::sleep(std::time::Duration::from_secs(30));
    }
}

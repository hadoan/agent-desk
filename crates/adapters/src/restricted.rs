//! Closed WebAssembly ABI. Never link WASI, filesystem, network or host functions.
//! The caller supplies immutable bytes, a reviewed digest and a single draft input.
use sha2::{Digest, Sha256};
use std::time::{Duration, Instant};
use wasmi::{
    Config, EnforcedLimits, Engine, ExternType, Linker, Module, Store, StoreLimitsBuilder,
    TypedResumableCall, ValType,
};

const SLICE: u64 = 100_000;
pub const MAX_BYTES: usize = 60 * 1024;
const PAGE: usize = 65536;
type Result<T> = std::result::Result<T, String>;

pub struct Restricted {
    engine: Engine,
    module: Module,
}
impl Restricted {
    /// Validate only. No guest code runs during preflight.
    pub fn verify(hex: &str, expected: &str) -> Result<Self> {
        if hex.is_empty()
            || hex.len() > MAX_BYTES * 2
            || !hex.len().is_multiple_of(2)
            || !hex.is_ascii()
        {
            return Err("invalid module size or encoding".into());
        }
        let bytes = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).map_err(|_| "invalid module encoding"))
            .collect::<std::result::Result<Vec<_>, _>>()?;
        if format!("{:x}", Sha256::digest(&bytes)) != expected {
            return Err("module digest mismatch".into());
        }
        let mut config = Config::default();
        config
            .consume_fuel(true)
            .enforced_limits(EnforcedLimits::strict());
        let engine = Engine::new(&config);
        let module = Module::new(&engine, &bytes[..]).map_err(|_| "invalid module")?;
        if module.imports().next().is_some() {
            return Err("guest imports forbidden".into());
        }
        if !matches!(module.get_export("memory"), Some(ExternType::Memory(_)))
            || !matches!(module.get_export("draft_v1"),Some(ExternType::Func(f)) if f.params()==[ValType::I32] && f.results()==[ValType::I32])
        {
            return Err("unsupported draft ABI".into());
        }
        Ok(Self { engine, module })
    }
    pub fn draft(self, input: &str, mut cancelled: impl FnMut() -> bool) -> Result<String> {
        let start = Instant::now();
        let mut check = || -> Result<()> {
            if cancelled() {
                return Err("cancelled".into());
            }
            if start.elapsed() >= Duration::from_secs(3) {
                return Err("deadline".into());
            }
            Ok(())
        };
        check()?;
        let input = crate::runtime::import(input)?;
        let limits = StoreLimitsBuilder::new()
            .memory_size(32 * PAGE)
            .memories(1)
            .instances(1)
            .tables(1)
            .table_elements(1024)
            .trap_on_grow_failure(true)
            .build();
        let mut store = Store::new(&self.engine, limits);
        store.limiter(|s| s);
        store.set_fuel(SLICE).map_err(|_| "metering")?;
        let instance = Linker::new(&self.engine)
            .instantiate_and_start(&mut store, &self.module)
            .map_err(|_| "guest initialization refused")?;
        let mem = instance
            .get_memory(&store, "memory")
            .ok_or("missing guest memory")?;
        mem.write(&mut store, 0, input.as_bytes())
            .map_err(|_| "input bounds")?;
        let entry = instance
            .get_typed_func::<i32, i32>(&store, "draft_v1")
            .map_err(|_| "unsupported draft ABI")?;
        let mut call = entry.call_resumable(&mut store, input.len() as i32);
        for slice in 0..100 {
            check()?;
            match call.map_err(|_| "guest trapped")? {
                TypedResumableCall::Finished(n) if (1..=65536).contains(&n) => {
                    let mut buf = vec![0; n as usize];
                    mem.read(&store, PAGE, &mut buf)
                        .map_err(|_| "output bounds")?;
                    return crate::runtime::import(
                        std::str::from_utf8(&buf).map_err(|_| "output encoding")?,
                    );
                }
                TypedResumableCall::OutOfFuel(_) if slice == 99 => {
                    return Err("execution limit".into());
                }
                TypedResumableCall::OutOfFuel(next) if next.required_fuel() <= SLICE => {
                    store.set_fuel(SLICE).map_err(|_| "metering")?;
                    call = next.resume(&mut store);
                }
                _ => return Err("guest refused or invalid draft length".into()),
            }
        }
        Err("execution limit".into())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn encode(wat: &str) -> (String, String) {
        let bytes = wat::parse_str(wat).unwrap();
        (
            bytes.iter().map(|b| format!("{b:02x}")).collect(),
            format!("{:x}", Sha256::digest(&bytes)),
        )
    }
    fn guest(body: &str) -> Restricted {
        let (bytes, hash) = encode(&format!(
            r#"(module (memory (export "memory") 2) (func (export "draft_v1") (param i32) (result i32) {body}))"#
        ));
        Restricted::verify(&bytes, &hash).unwrap()
    }
    #[test]
    fn denies_files_network_environment_process_and_unknown_imports() {
        for name in [
            "path_open",
            "fd_read",
            "fd_write",
            "sock_connect",
            "sock_send",
            "environ_get",
            "proc_spawn",
            "anything",
        ] {
            let (bytes, hash) = encode(&format!(
                r#"(module (import "wasi_snapshot_preview1" "{name}" (func)))"#
            ));
            assert_eq!(
                Restricted::verify(&bytes, &hash).err().unwrap(),
                "guest imports forbidden"
            );
        }
    }
    #[test]
    fn checks_digest_abi_and_reviewed_text() {
        let (bytes, hash) = encode("(module)");
        assert!(Restricted::verify(&bytes, &hash).is_err());
        assert!(Restricted::verify(&bytes, "wrong").is_err());
        let input = "Reviewed ✓";
        assert_eq!(
            guest("i32.const 65536 i32.const 0 local.get 0 memory.copy local.get 0")
                .draft(input, || false)
                .unwrap(),
            input
        );
    }
    #[test]
    fn rejects_resource_abuse_and_bad_output() {
        for body in [
            "unreachable",
            "i32.const 65537",
            "i32.const -1",
            "i32.const 1",
            "i32.const 35 memory.grow",
            "(loop br 0) unreachable",
            "i32.const 65536 i32.const 255 i32.store8 i32.const 1",
        ] {
            assert!(guest(body).draft("ok", || false).is_err(), "{body}");
        }
    }
    #[test]
    fn interrupt_during_run() {
        let mut checks = 0;
        assert_eq!(
            guest("(loop br 0) unreachable")
                .draft("ok", || {
                    checks += 1;
                    checks > 2
                })
                .unwrap_err(),
            "cancelled"
        );
    }
}

//! Loads the built `.wasm` with wasmi under the host's documented limits
//! (16 MiB memory, 100 M fuel for commands) and drives the command hook.
//!
//! Build first: `cargo build --release --target wasm32-unknown-unknown`.
//! Skipped when the module is missing, unless `FERROCORD_EXPECT_PLUGINS=1`.

use std::path::PathBuf;

use ferrocord_plugin_sdk::abi::{self, CommandInput, TextReq, op};
use wasmi::{Caller, Engine, Linker, Module, Store, StoreLimits, StoreLimitsBuilder};

struct Env {
    limits: StoreLimits,
    pending: Vec<u8>,
    calls: Vec<(i32, Vec<u8>)>,
}

fn wasm() -> Option<Vec<u8>> {
    let dir = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target"));
    let p = dir.join("wasm32-unknown-unknown/release/calc.wasm");
    match std::fs::read(&p) {
        Ok(b) => Some(b),
        Err(_) => {
            assert!(
                std::env::var_os("FERROCORD_EXPECT_PLUGINS").is_none(),
                "{} is not built",
                p.display()
            );
            eprintln!("skipping: {} not built", p.display());
            None
        }
    }
}

fn run_command(name: &str, args: &str) -> Vec<(i32, Vec<u8>)> {
    let bytes = wasm().expect("wasm");
    assert!(bytes.len() < 8 * 1024 * 1024);
    let mut cfg = wasmi::Config::default();
    cfg.consume_fuel(true);
    let engine = Engine::new(&cfg);
    let module = Module::new(&engine, &bytes[..]).unwrap();
    let limits = StoreLimitsBuilder::new()
        .memory_size(16 << 20)
        .memories(1)
        .instances(1)
        .build();
    let mut store = Store::new(
        &engine,
        Env {
            limits,
            pending: vec![],
            calls: vec![],
        },
    );
    store.limiter(|e| &mut e.limits);
    store.set_fuel(50_000_000).unwrap();
    let mut l = Linker::<Env>::new(&engine);
    l.func_wrap(
        "ferrocord",
        "host_call",
        |mut c: Caller<'_, Env>, op: i32, ptr: i32, len: i32| -> i32 {
            let mem = c
                .get_export("memory")
                .and_then(|e| e.into_memory())
                .unwrap();
            let (data, env) = mem.data_and_store_mut(&mut c);
            let input = data[ptr as usize..(ptr + len) as usize].to_vec();
            env.calls.push((op, input));
            env.pending = if op == op::GET_SETTING {
                abi::encode(&()).unwrap()
            } else {
                vec![]
            };
            env.pending.len() as i32
        },
    )
    .unwrap();
    l.func_wrap(
        "ferrocord",
        "host_take",
        |mut c: Caller<'_, Env>, ptr: i32, len: i32| -> i32 {
            let mem = c
                .get_export("memory")
                .and_then(|e| e.into_memory())
                .unwrap();
            let (data, env) = mem.data_and_store_mut(&mut c);
            let n = (len as usize).min(env.pending.len());
            data[ptr as usize..ptr as usize + n].copy_from_slice(&env.pending[..n]);
            n as i32
        },
    )
    .unwrap();
    let inst = l.instantiate_and_start(&mut store, &module).unwrap();
    let ver = inst
        .get_typed_func::<(), i32>(&store, "fc_abi_version")
        .unwrap();
    assert_eq!(ver.call(&mut store, ()).unwrap(), 1);
    let alloc = inst.get_typed_func::<i32, i32>(&store, "fc_alloc").unwrap();
    let call = inst
        .get_typed_func::<(i32, i32, i32), i64>(&store, "fc_call")
        .unwrap();
    let mem = inst.get_memory(&store, "memory").unwrap();
    let payload = abi::encode(&CommandInput {
        name: name.into(),
        args: args.into(),
        channel_id: 1,
        guild_id: None,
    })
    .unwrap();
    store.set_fuel(100_000_000).unwrap();
    let ptr = alloc.call(&mut store, payload.len() as i32).unwrap();
    mem.write(&mut store, ptr as usize, &payload).unwrap();
    let r = call
        .call(&mut store, (5, ptr, payload.len() as i32))
        .unwrap();
    assert_eq!(r, 0);
    store.into_data().calls
}

fn texts(calls: &[(i32, Vec<u8>)], o: i32) -> Vec<String> {
    calls
        .iter()
        .filter(|(op, _)| *op == o)
        .map(|(_, b)| abi::decode::<TextReq>(b).unwrap().text)
        .collect()
}

#[test]
fn calc_inserts_in_the_composer() {
    if wasm().is_none() {
        return;
    }
    let calls = run_command("calc", "15% of 230");
    assert_eq!(texts(&calls, op::COMPOSER_INSERT), ["15% of 230 = 34.5 "]);
    assert!(texts(&calls, op::SEND_MESSAGE).is_empty());
}

#[test]
fn conv_inserts_in_the_composer() {
    if wasm().is_none() {
        return;
    }
    let calls = run_command("conv", "5 mi km");
    assert_eq!(texts(&calls, op::COMPOSER_INSERT), ["5 mi = 8.04672 km "]);
}

#[test]
fn errors_toast_once() {
    if wasm().is_none() {
        return;
    }
    let calls = run_command("calc", "1/0");
    assert_eq!(texts(&calls, op::TOAST), ["division by zero"]);
    assert!(texts(&calls, op::COMPOSER_INSERT).is_empty());
}

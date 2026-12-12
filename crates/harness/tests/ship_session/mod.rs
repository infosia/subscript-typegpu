use std::process::Command;
use std::time::{Duration, Instant};

use subscript_typegpu_harness::{
    ensure_runtime_staticlib, load_program_with_exports_in, load_ship_program_with_exports_in,
    native, run_on_compiler_stack, run_ship_in, EntryArg, ExportSession, RunFailure,
};

fn wait_for_future(
    instance: native::SubscriptTypegpuInstance,
    future: native::SubscriptTypegpuFutureId,
) {
    assert_ne!(future, 0);
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        native::subscript_typegpu_instance_process_events(instance);
        let status = native::subscript_typegpu_future_status(instance, future);
        if status != 0 {
            assert_eq!(status, 1);
            return;
        }
        assert!(Instant::now() < deadline, "facade future timed out");
        std::thread::yield_now();
    }
}

fn check_trap(failure: RunFailure, stdout: &[u8]) {
    assert_eq!(failure.message, "index 0 out of bounds for array length 0");
    assert_eq!(failure.stdout, stdout);
}

fn drive(session: &mut dyn ExportSession, device: native::SubscriptTypegpuDevice) -> Vec<u8> {
    for (name, args, message) in [
        (
            "missing",
            &[][..],
            "`missing` is not a host-callable export",
        ),
        ("frame", &[][..], "`frame` expects 1 argument(s), got 0"),
        (
            "frame",
            &[EntryArg::I32(0)][..],
            "`frame` argument 0 expects u32, got i32",
        ),
    ] {
        let error = session
            .call_export_with(name, args)
            .expect_err("invalid call");
        assert_eq!(error.message, format!("internal lowering error: {message}"));
        assert!(error.stdout.is_empty());
    }
    session
        .call_export_with("init", &[EntryArg::Handle(device.cast())])
        .expect("init");
    session
        .call_export_with("frame", &[EntryArg::U32(7)])
        .expect("frame");
    for (name, arg) in [
        ("printI8", EntryArg::I8(-3)),
        ("printI16", EntryArg::I16(-300)),
        ("printU64", EntryArg::U64((1 << 40) + 1)),
        ("printF16", EntryArg::F16(0x3e00)),
        ("printF32", EntryArg::F32(1.5)),
        ("printF64", EntryArg::F64(-0.25)),
        ("printBool", EntryArg::Bool(true)),
        ("printBool", EntryArg::Bool(false)),
    ] {
        session.call_export_with(name, &[arg]).expect(name);
    }
    session
        .call_export_with("warmup", &[])
        .expect("start warmup");
    assert_ne!(session.async_pending(), 0);
    while session.async_pending() != 0 {
        session.async_step().expect("step warmup");
    }
    let mut output = session.take_output();

    session
        .call_export_with("failAsync", &[])
        .expect("start async trap");
    assert_ne!(session.async_pending(), 0);
    let failure = loop {
        assert_ne!(
            session.async_pending(),
            0,
            "async export completed without a trap"
        );
        if let Err(error) = session.async_step() {
            break error;
        }
    };
    check_trap(failure, b"before await\nafter await\n");
    assert!(session.take_output().is_empty());

    let failure = session
        .call_export_with("fail", &[])
        .expect_err("export should trap");
    check_trap(failure, b"before trap\n");
    assert!(session.take_output().is_empty());
    session
        .call_export_with("shutdown", &[])
        .expect("shutdown after trap");
    output.extend(session.take_output());
    output
}

#[test]
fn dev_and_ship_run_the_same_host_calls() {
    const CHILD_ENV: &str = "SUBSCRIPT_TYPEGPU_SHIP_SESSION_CHILD";
    if std::env::var_os(CHILD_ENV).is_none() {
        if !crate::differential::backend_is_available() {
            return;
        }
        let mut child = Command::new(std::env::current_exe().expect("test executable"));
        child
            .args([
                "--exact",
                "ship_session::dev_and_ship_run_the_same_host_calls",
                "--nocapture",
            ])
            .env(CHILD_ENV, "1")
            .env(
                subscript_codegen::RUNTIME_STATICLIB_ENV,
                ensure_runtime_staticlib().expect("ship runtime"),
            );
        if let Some(backend) = std::env::var_os("SUBSCRIPT_TYPEGPU_SHIP_SESSION_BACKEND") {
            child.env("SUBSCRIPT_TYPEGPU_BACKEND", backend);
        } else {
            child.env_remove("SUBSCRIPT_TYPEGPU_BACKEND");
        }
        let output = child
            .output()
            .expect("run ship session test in child process");
        print!("{}", String::from_utf8_lossy(&output.stdout));
        assert!(
            output.status.success(),
            "child failed with {}\n{}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }

    run_on_compiler_stack(|| {
        let modules = crate::repository_root().join("crates/harness/tests/fixtures/ship-session");
        let program = modules.join("main.ts");
        let instance = native::subscript_typegpu_create_instance();
        assert!(!instance.is_null());
        let future = native::subscript_typegpu_instance_request_adapter(instance);
        wait_for_future(instance, future);
        let adapter = native::subscript_typegpu_request_adapter_take(instance, future);
        assert!(!adapter.is_null());
        let future = native::subscript_typegpu_adapter_request_device_with_descriptor(
            instance,
            adapter,
            std::ptr::null(),
        );
        wait_for_future(instance, future);
        let device = native::subscript_typegpu_request_device_take(instance, future);
        assert!(!device.is_null());

        let (mut dev, dev_exports) =
            load_program_with_exports_in(&program, &modules).expect("load dev session");
        let start = Instant::now();
        let (mut ship, ship_exports) =
            load_ship_program_with_exports_in(&program, &modules).expect("load ship session");
        println!("ship library build and load: {:.3?}", start.elapsed());
        assert_eq!(
            dev_exports,
            [
                "init",
                "frame",
                "shutdown",
                "warmup",
                "fail",
                "failAsync",
                "printI8",
                "printI16",
                "printU64",
                "printF16",
                "printF32",
                "printF64",
                "printBool",
            ]
        );
        assert_eq!(ship_exports, dev_exports);
        let dev_output = drive(&mut dev, device);
        assert_eq!(drive(&mut ship, device), dev_output);
        assert_eq!(
            dev_output,
            b"init\nframe=7 size=4 written=1\ni8=-3\ni16=-300\nu64=1099511627777\n\
              f16=1.5\nf32=1.5\nf64=-0.25\nboolean=true\nboolean=false\n\
              async start\nasync end=0\nshutdown\n"
        );
        print!("{}", String::from_utf8_lossy(&dev_output));
        drop(ship);
        drop(dev);
        native::subscript_typegpu_device_release(device);
        native::subscript_typegpu_adapter_release(adapter);
        native::subscript_typegpu_instance_release(instance);

        let start = Instant::now();
        let standalone = run_ship_in(&modules.join("standalone.ts"), &modules)
            .expect("run standalone ship program");
        println!("run_ship_in: {:.3?}", start.elapsed());
        assert_eq!(standalone, b"async start\nasync end=0\n");
    })
    .expect("compiler thread");
}

#[test]
fn load_removes_old_build_directory() {
    let modules = crate::repository_root().join("crates/harness/tests/fixtures/ship-session");
    let temp = std::env::temp_dir();
    let pid = std::process::id();
    let staging = temp.join(format!("subscript-typegpu-stale-test-{pid}"));
    let old = temp.join(format!("subscript-typegpu-session-stale-test-{pid}"));
    std::fs::create_dir(&staging).expect("create old build directory");
    std::fs::write(staging.join("old.c"), "old build").expect("write old build file");
    std::fs::rename(staging, &old).expect("publish old build directory");
    load_ship_program_with_exports_in(&modules.join("standalone.ts"), &modules)
        .expect("load ship session");
    assert!(!old.exists(), "{} still exists", old.display());
}

#[test]
fn dev_and_ship_accept_wire_alias_parameters_as_i32() {
    run_on_compiler_stack(|| {
        let modules = crate::repository_root().join("crates/harness/tests/fixtures/ship-session");
        let program = modules.join("wire-alias.ts");
        let (mut dev, _) =
            load_program_with_exports_in(&program, &modules).expect("load dev session");
        let (mut ship, _) =
            load_ship_program_with_exports_in(&program, &modules).expect("load ship session");
        let args = [EntryArg::I32(2)];
        dev.call_export_with("printMapState", &args)
            .expect("dev call");
        ship.call_export_with("printMapState", &args)
            .expect("ship call");
        let output = dev.take_output();
        assert_eq!(ship.take_output(), output);
        assert_eq!(output, b"pending\n");
    })
    .expect("compiler thread");
}

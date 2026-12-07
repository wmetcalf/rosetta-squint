// Build script for the in-tree JPEG decode shim (C, uses setjmp/longjmp
// for libjpeg error recovery — Rust panic/catch_unwind isn't safe under
// panic=abort builds like cargo-fuzz).
//
// Compiles c-src/jpeg_decode_shim.c against mozjpeg-sys's headers.
//
// It also compiles the HEIC WebAssembly module to native code ahead of time
// (see `precompile_heic`).

/// Compile src/wasm/libheif_decode.wasm for the build target and write it to
/// OUT_DIR, where heicwasm.rs embeds it.
///
/// Compiling the module at run time costs about 0.6 s and leaves roughly 80 MB
/// of compiler working memory in the process; the compiled code itself is
/// about 5 MB. Doing it here moves that cost to the build.
///
/// This is best effort. If the target is one Cranelift cannot build for from
/// this host, an empty file is written and the crate compiles the module at
/// run time as before.
fn precompile_heic() {
    const WASM: &str = "src/wasm/libheif_decode.wasm";
    println!("cargo:rerun-if-changed={WASM}");
    println!("cargo:rerun-if-env-changed=ROSETTA_SQUINT_HEIC_JIT");
    let out = std::path::Path::new(&std::env::var("OUT_DIR").expect("OUT_DIR"))
        .join("libheif_decode.cwasm");

    let compiled = (|| -> Result<Vec<u8>, String> {
        if std::env::var_os("ROSETTA_SQUINT_HEIC_JIT").is_some() {
            return Err("ROSETTA_SQUINT_HEIC_JIT is set".into());
        }
        let target = std::env::var("TARGET").map_err(|e| e.to_string())?;
        let wasm = std::fs::read(WASM).map_err(|e| e.to_string())?;
        let mut config = wasmtime::Config::new();
        // Must match the engine built in heicwasm.rs.
        config.consume_fuel(true);
        // Naming the target stops wasmtime from enabling the build machine's
        // own CPU features, so the result runs on any CPU of that target.
        config.target(&target).map_err(|e| e.to_string())?;
        let engine = wasmtime::Engine::new(&config).map_err(|e| e.to_string())?;
        engine.precompile_module(&wasm).map_err(|e| e.to_string())
    })();

    let bytes = match compiled {
        Ok(bytes) => bytes,
        Err(why) => {
            println!(
                "cargo:warning=HEIC module not precompiled ({why}); it will be compiled at run time"
            );
            Vec::new()
        }
    };
    std::fs::write(&out, bytes).expect("write precompiled HEIC module");
}

fn main() {
    precompile_heic();
    println!("cargo:rerun-if-changed=c-src/jpeg_decode_shim.c");

    // mozjpeg-sys's build.rs publishes its include directory via the
    // "cargo:include=..." metadata line, which downstream crates pick up
    // as DEP_<links-key>_INCLUDE. Its links key is `jpeg`.
    let mozjpeg_include = std::env::var("DEP_JPEG_INCLUDE")
        .expect("DEP_JPEG_INCLUDE not set — mozjpeg-sys must be a direct dep");

    cc::Build::new()
        .file("c-src/jpeg_decode_shim.c")
        // mozjpeg-sys can export multiple include paths separated by the
        // platform separator (colon on Linux). Split and add each.
        .includes(mozjpeg_include.split(':'))
        .opt_level(2)
        .compile("rid_jpeg_shim");
}

//! HEIC decoding via the shared libheif+libde265 WASM module (decode/wasm/),
//! run in wasmtime. The same WASM artifact is used by every rosetta-squint
//! port, so HEIC output is byte-identical across languages. Replaces the
//! libheif-rs system binding (which couldn't be byte-exact across libheif
//! versions/platforms). See decode/spec/HEIC_REPRODUCIBILITY.md.

use std::sync::OnceLock;

use wasmtime::{Config, Engine, Instance, Linker, Memory, Module, Store, Trap, TypedFunc};
use wasmtime_wasi::preview1::{self as p1, WasiP1Ctx};
use wasmtime_wasi::WasiCtxBuilder;

static WASM: &[u8] = include_bytes!("wasm/libheif_decode.wasm");

// libheif enum values (heif.h)
const CS_RGB: i32 = 1;
const CHROMA_RGB: i32 = 10;
const CHROMA_RGBA: i32 = 11;
const CHAN_INTERLEAVED: i32 = 10;

pub struct HeicResult {
    pub width: usize,
    pub height: usize,
    pub channels: u8, // 3 or 4
    pub data: Vec<u8>,
}

#[derive(Debug)]
pub enum HeicWasmError {
    TooLarge { width: i64, height: i64 },
    /// The caller-supplied fuel budget ran out before the decode finished.
    OutOfFuel,
    Corrupt(String),
}

type Eml = (Engine, Module, Linker<WasiP1Ctx>);

/// The module compiled to native code by build.rs, or empty if the build
/// could not produce one for this target.
static PRECOMPILED: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/libheif_decode.cwasm"));

/// How the HEIC module was loaded in this process. Exposed for tests and
/// diagnostics through [`heic_module_source`].
static SOURCE: OnceLock<&'static str> = OnceLock::new();

/// `"precompiled"` or `"jit"` once the HEIC module has been loaded, `None`
/// before the first HEIC decode.
pub fn heic_module_source() -> Option<&'static str> {
    SOURCE.get().copied()
}

/// One engine and module for the whole process, shared by every thread.
///
/// Fuel metering is a compile-time setting of the module, so the module is
/// always metered and callers that set no budget get `u64::MAX` fuel. That
/// keeps a single compiled artifact instead of one per mode.
fn engine_module_linker() -> &'static Eml {
    static CELL: OnceLock<Eml> = OnceLock::new();
    CELL.get_or_init(|| {
        let mut config = Config::new();
        config.consume_fuel(true);
        let engine = Engine::new(&config).expect("create wasmtime engine");
        // SAFETY: PRECOMPILED is the unmodified output of
        // `Engine::precompile_module`, produced by this crate's build script
        // from the same WASM bytes and embedded in this binary; it is not
        // read from disk or any other run-time source. wasmtime rejects it
        // with an error, not undefined behaviour, if it was built by a
        // different wasmtime version, for another target, or for CPU
        // features this machine lacks, and then the module is compiled here.
        let precompiled = if PRECOMPILED.is_empty() {
            None
        } else {
            unsafe { Module::deserialize(&engine, PRECOMPILED) }.ok()
        };
        let module = match precompiled {
            Some(module) => {
                let _ = SOURCE.set("precompiled");
                module
            }
            None => {
                let _ = SOURCE.set("jit");
                Module::from_binary(&engine, WASM).expect("compile libheif wasm")
            }
        };
        let mut linker = Linker::new(&engine);
        p1::add_to_linker_sync(&mut linker, |c| c).expect("add wasi to linker");
        (engine, module, linker)
    })
}

pub fn decode_heic_wasm(
    bytes: &[u8],
    max_pixels: u64,
    fuel: Option<u64>,
) -> Result<HeicResult, HeicWasmError> {
    // The guest is wasm32: lengths cross the boundary as i32.
    if bytes.len() > i32::MAX as usize {
        return Err(HeicWasmError::Corrupt("input exceeds 2 GiB".into()));
    }
    let (engine, module, linker) = engine_module_linker();
    let wasi = WasiCtxBuilder::new().build_p1();
    let mut store = Store::new(engine, wasi);
    store.set_fuel(fuel.unwrap_or(u64::MAX)).map_err(corrupt)?;
    let instance = linker.instantiate(&mut store, module).map_err(corrupt)?;
    let mem = instance
        .get_memory(&mut store, "memory")
        .ok_or_else(|| HeicWasmError::Corrupt("no exported memory".into()))?;

    let init: TypedFunc<(), ()> = instance.get_typed_func(&mut store, "_initialize").map_err(corrupt)?;
    init.call(&mut store, ()).map_err(corrupt)?;

    let mut d = Driver { store, instance, mem };

    let data_ptr = d.malloc(bytes.len() as i32)?;
    d.mem.write(&mut d.store, data_ptr as usize, bytes).map_err(|e| HeicWasmError::Corrupt(e.to_string()))?;
    let err_ptr = d.malloc(16)?;
    let ctx = d.call0("heif_context_alloc")?;
    d.call_void("heif_context_set_max_decoding_threads", &[ctx, 0])?;
    d.call_void("heif_context_read_from_memory", &[err_ptr, ctx, data_ptr, bytes.len() as i32, 0])?;
    if d.read_u32(err_ptr) != 0 {
        return Err(HeicWasmError::Corrupt(format!("read_from_memory heif_error {}", d.read_u32(err_ptr))));
    }
    let handle_pp = d.malloc(4)?;
    d.call_void("heif_context_get_primary_image_handle", &[err_ptr, ctx, handle_pp])?;
    if d.read_u32(err_ptr) != 0 {
        return Err(HeicWasmError::Corrupt(format!("get_primary_image_handle heif_error {}", d.read_u32(err_ptr))));
    }
    let handle = d.read_u32(handle_pp) as i32;

    let hw = d.call1("heif_image_handle_get_width", &[handle])? as i64;
    let hh = d.call1("heif_image_handle_get_height", &[handle])? as i64;
    if hw * hh > max_pixels as i64 {
        return Err(HeicWasmError::TooLarge { width: hw, height: hh });
    }

    let has_alpha = d.call1("heif_image_handle_has_alpha_channel", &[handle])? != 0;
    let (chroma, bpp, channels) = if has_alpha {
        (CHROMA_RGBA, 4usize, 4u8)
    } else {
        (CHROMA_RGB, 3usize, 3u8)
    };

    let img_pp = d.malloc(4)?;
    d.call_void("heif_decode_image", &[err_ptr, handle, img_pp, CS_RGB, chroma, 0])?;
    if d.read_u32(err_ptr) != 0 {
        return Err(HeicWasmError::Corrupt(format!("decode_image heif_error {}", d.read_u32(err_ptr))));
    }
    let img = d.read_u32(img_pp) as i32;

    let stride_p = d.malloc(4)?;
    let plane_ptr = d.call1("heif_image_get_plane_readonly", &[img, CHAN_INTERLEAVED, stride_p])? as usize;
    let stride = d.read_u32(stride_p) as usize;
    let width = d.call1("heif_image_get_width", &[img, CHAN_INTERLEAVED])? as usize;
    let height = d.call1("heif_image_get_height", &[img, CHAN_INTERLEAVED])? as usize;

    // The handle dimensions were checked above, but these come from the
    // decoded plane. Re-check before sizing a host allocation from them.
    let pixels = (width as u64).checked_mul(height as u64);
    if pixels.is_none_or(|p| p > max_pixels) {
        return Err(HeicWasmError::TooLarge { width: width as i64, height: height as i64 });
    }
    let row = width * bpp;
    if row > stride {
        return Err(HeicWasmError::Corrupt(format!("invalid stride {stride} < row {row}")));
    }
    let mut data = vec![0u8; row * height];
    for y in 0..height {
        let start = plane_ptr + y * stride;
        let dest = y * row;
        d.mem
            .read(&d.store, start, &mut data[dest..dest + row])
            .map_err(|e| HeicWasmError::Corrupt(e.to_string()))?;
    }
    Ok(HeicResult { width, height, channels, data })
}

struct Driver {
    store: Store<WasiP1Ctx>,
    instance: Instance,
    mem: Memory,
}

impl Driver {
    fn read_u32(&self, ptr: i32) -> u32 {
        let p = ptr as usize;
        let b = self.mem.data(&self.store);
        u32::from_le_bytes([b[p], b[p + 1], b[p + 2], b[p + 3]])
    }
    fn malloc(&mut self, n: i32) -> Result<i32, HeicWasmError> {
        let p = self.call1("malloc", &[n])?;
        if p == 0 {
            return Err(HeicWasmError::Corrupt(format!("malloc({n}) failed (out of memory)")));
        }
        Ok(p)
    }
    fn call0(&mut self, name: &str) -> Result<i32, HeicWasmError> {
        let f: TypedFunc<(), i32> = self.instance.get_typed_func(&mut self.store, name).map_err(corrupt)?;
        f.call(&mut self.store, ()).map_err(corrupt)
    }
    fn call1(&mut self, name: &str, args: &[i32]) -> Result<i32, HeicWasmError> {
        let f = self
            .instance
            .get_func(&mut self.store, name)
            .ok_or_else(|| HeicWasmError::Corrupt(format!("no export {name}")))?;
        let params: Vec<wasmtime::Val> = args.iter().map(|&a| wasmtime::Val::I32(a)).collect();
        let mut results = [wasmtime::Val::I32(0)];
        f.call(&mut self.store, &params, &mut results).map_err(corrupt)?;
        Ok(results[0].i32().unwrap_or(0))
    }
    fn call_void(&mut self, name: &str, args: &[i32]) -> Result<(), HeicWasmError> {
        let f = self
            .instance
            .get_func(&mut self.store, name)
            .ok_or_else(|| HeicWasmError::Corrupt(format!("no export {name}")))?;
        let params: Vec<wasmtime::Val> = args.iter().map(|&a| wasmtime::Val::I32(a)).collect();
        f.call(&mut self.store, &params, &mut []).map_err(corrupt)
    }
}

fn corrupt(e: wasmtime::Error) -> HeicWasmError {
    if matches!(e.downcast_ref::<Trap>(), Some(Trap::OutOfFuel)) {
        return HeicWasmError::OutOfFuel;
    }
    HeicWasmError::Corrupt(e.to_string())
}

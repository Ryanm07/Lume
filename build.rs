use std::ffi::{CString, c_char, c_void};

fn main() {
    println!("cargo:rerun-if-changed=arte/lume.ico");
    println!("cargo:rerun-if-changed=src/gpu.hlsl");
    if std::path::Path::new("arte/lume.ico").exists() {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("arte/lume.ico").set("ProductName", "Lume").set("FileDescription", "Lume");
        if let Err(e) = r.compile() {
            println!("cargo:warning=ícone não incluído: {e}")
        }
    }
    let to = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    println!("cargo:rerun-if-changed=src/world.hlsl");
    let world = std::fs::read("src/world.hlsl").unwrap();
    for (name, target) in [("globe", "vs_4_0"), ("surface", "ps_4_0"), ("quad", "vs_4_0"), ("space", "ps_4_0"), ("debris", "ps_4_0")] {
        std::fs::write(to.join(format!("{name}.bin")), shader(&world, name, target)).unwrap()
    }
    let code = std::fs::read("src/gpu.hlsl").unwrap();
    for (name, target) in [("vs", "vs_4_0"), ("ps", "ps_4_0")] {
        std::fs::write(to.join(format!("{name}.bin")), shader(&code, name, target)).unwrap()
    }
}

#[link(name = "d3dcompiler_47", kind = "raw-dylib")]
unsafe extern "system" {
    #[allow(clippy::too_many_arguments)]
    fn D3DCompile(code: *const c_void, len: usize, name: *const c_char, defines: *const c_void, include: *const c_void, entry: *const c_char, target: *const c_char, flags: u32, effect: u32, out: *mut *mut Blob, error: *mut *mut Blob) -> i32;
}
#[repr(C)]
struct Blob {
    table: *const Table,
}
/// Funções de um ID3DBlob, na ordem em que o Windows as guarda.
#[repr(C)]
struct Table {
    base: [usize; 3],
    pointer: unsafe extern "system" fn(*mut Blob) -> *const u8,
    size: unsafe extern "system" fn(*mut Blob) -> usize,
}
fn shader(code: &[u8], entry: &str, target: &str) -> Vec<u8> {
    let (entry, target) = (CString::new(entry).unwrap(), CString::new(target).unwrap());
    let (mut out, mut error) = (std::ptr::null_mut(), std::ptr::null_mut());
    unsafe {
        let read = |b: *mut Blob| std::slice::from_raw_parts(((*(*b).table).pointer)(b), ((*(*b).table).size)(b)).to_vec();
        let nothing = std::ptr::null::<c_void>();
        // 1 << 15: otimização máxima
        let r = D3DCompile(code.as_ptr().cast(), code.len(), nothing.cast(), nothing, nothing, entry.as_ptr(), target.as_ptr(), 1 << 15, 0, &mut out, &mut error);
        if r < 0 {
            panic!("{}", if error.is_null() { String::new() } else { String::from_utf8_lossy(&read(error)).into_owned() })
        }
        read(out)
    }
}

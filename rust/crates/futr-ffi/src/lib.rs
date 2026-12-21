//! C ABI for a thin JVM/native host bridge.
//!
//! All captured data remains data: this interface decodes schema-1 JSON and
//! optional base64 texture assets, then calls the Rust renderer. It never
//! loads Java bytecode or invokes game/mod classes.

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use futr_engine::{FrameRenderer, TextureStore};
use futr_ir::Scene;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr;
use std::slice;
use std::str;

const MAX_SCENE_BYTES: usize = 24 * 1024 * 1024;
const MAX_ASSET_JSON_BYTES: usize = 24 * 1024 * 1024;
const MAX_ASSETS: usize = 128;
const MAX_ASSET_BYTES: usize = 4 * 1024 * 1024;
const MAX_TOTAL_ASSET_BYTES: usize = 16 * 1024 * 1024;
const MAX_PNG_BYTES: usize = 16 * 1024 * 1024;
const STATUS_OK: i32 = 0;
const STATUS_INVALID_ARGUMENT: i32 = 1;
const STATUS_SCENE: i32 = 2;
const STATUS_ASSET: i32 = 3;
const STATUS_RENDER: i32 = 4;
const STATUS_PANIC: i32 = 255;

thread_local! {
    static LAST_ERROR: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Returns the C ABI version. Increment this when exported signatures or
/// ownership rules change.
#[unsafe(no_mangle)]
pub extern "C" fn futr_abi_version() -> u32 { 1 }

/// Renders a schema-1 scene to PNG bytes.
///
/// assets_json is an optional JSON object of asset IDs to base64-encoded
/// image bytes. Pass a null pointer and length zero when no assets are used.
/// On success, this function allocates output bytes; release them with
/// futr_buffer_free.
///
/// # Safety
/// scene_ptr must point to scene_len readable bytes. If assets_len is nonzero,
/// assets_ptr must point to assets_len readable bytes. out_ptr and out_len
/// must point to writable output locations. The caller must not alias these
/// output locations with the input buffers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn futr_render_png(
    scene_ptr: *const u8,
    scene_len: usize,
    assets_ptr: *const u8,
    assets_len: usize,
    out_ptr: *mut *mut u8,
    out_len: *mut usize,
) -> i32 {
    if out_ptr.is_null() || out_len.is_null() {
        set_error("output pointers must not be null");
        return STATUS_INVALID_ARGUMENT;
    }
    // SAFETY: Both output pointers were checked for null and are contractually
    // required to point to writable memory supplied by the caller.
    unsafe {
        *out_ptr = ptr::null_mut();
        *out_len = 0;
    }
    let result = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: The caller guarantees that non-empty input pointers cover
        // their declared lengths; lengths are bounded before slices are made.
        unsafe { render_impl(scene_ptr, scene_len, assets_ptr, assets_len) }
    }));
    let png = match result {
        Ok(Ok(bytes)) => bytes,
        Ok(Err((status, message))) => {
            set_error(&message);
            return status;
        }
        Err(_) => {
            set_error("panic contained at FUTR native boundary");
            return STATUS_PANIC;
        }
    };
    let mut boxed = png.into_boxed_slice();
    let length = boxed.len();
    let pointer = boxed.as_mut_ptr();
    std::mem::forget(boxed);
    // SAFETY: Output locations were validated above. Ownership of pointer is
    // transferred to the caller and must be returned to futr_buffer_free.
    unsafe {
        *out_ptr = pointer;
        *out_len = length;
    }
    set_error("");
    STATUS_OK
}

unsafe fn render_impl(
    scene_ptr: *const u8,
    scene_len: usize,
    assets_ptr: *const u8,
    assets_len: usize,
) -> Result<Vec<u8>, (i32, String)> {
    if scene_ptr.is_null() || scene_len == 0 || scene_len > MAX_SCENE_BYTES {
        return Err((STATUS_INVALID_ARGUMENT, "scene input is null, empty, or too large".into()));
    }
    if assets_len > MAX_ASSET_JSON_BYTES || (assets_len > 0 && assets_ptr.is_null()) {
        return Err((STATUS_INVALID_ARGUMENT, "asset JSON input is invalid or too large".into()));
    }
    // SAFETY: The public function's contract guarantees readable input buffers.
    let scene_bytes = unsafe { slice::from_raw_parts(scene_ptr, scene_len) };
    let scene_text = str::from_utf8(scene_bytes)
        .map_err(|_| (STATUS_SCENE, "scene JSON is not UTF-8".into()))?;
    let scene = Scene::from_json(scene_text)
        .map_err(|error| (STATUS_SCENE, error.to_string()))?;

    let assets_bytes = if assets_len == 0 {
        &[][..]
    } else {
        // SAFETY: The public function's contract guarantees the optional buffer.
        unsafe { slice::from_raw_parts(assets_ptr, assets_len) }
    };
    let encoded_assets: BTreeMap<String, String> = if assets_bytes.is_empty() {
        BTreeMap::new()
    } else {
        serde_json::from_slice(assets_bytes)
            .map_err(|error| (STATUS_ASSET, format!("invalid asset JSON: {error}")))?
    };
    if encoded_assets.len() > MAX_ASSETS {
        return Err((STATUS_ASSET, "too many texture assets".into()));
    }
    let mut total = 0usize;
    let mut textures = TextureStore::new();
    for (id, encoded) in encoded_assets {
        if encoded.len() > MAX_ASSET_BYTES.div_ceil(3) * 4 {
            return Err((STATUS_ASSET, format!("asset {id:?} exceeds encoded size limit")));
        }
        let bytes = BASE64.decode(encoded)
            .map_err(|_| (STATUS_ASSET, format!("asset {id:?} contains invalid base64")))?;
        if bytes.is_empty() || bytes.len() > MAX_ASSET_BYTES {
            return Err((STATUS_ASSET, format!("asset {id:?} is outside byte limits")));
        }
        total = total.checked_add(bytes.len())
            .ok_or_else(|| (STATUS_ASSET, "asset byte count overflow".into()))?;
        if total > MAX_TOTAL_ASSET_BYTES {
            return Err((STATUS_ASSET, "combined assets exceed byte limit".into()));
        }
        textures.insert_encoded(id.clone(), &bytes)
            .map_err(|error| (STATUS_ASSET, error.to_string()))?;
    }

    let mut renderer = FrameRenderer::new();
    let custom_font_loaded = std::env::var("FUTR_FONT_PATH")
        .ok()
        .and_then(|path| std::fs::read(path).ok())
        .is_some_and(|bytes| renderer.fonts_mut().insert("SansSerif", &bytes).is_ok());
    if !custom_font_loaded {
        let _ = renderer.fonts_mut().load_system_default();
    }
    let png = renderer.render_png(&scene, &textures)
        .map_err(|error| (STATUS_RENDER, error.to_string()))?;
    if png.len() > MAX_PNG_BYTES {
        return Err((STATUS_RENDER, "rendered PNG exceeds 16 MiB response limit".into()));
    }
    Ok(png)
}

/// Copies the last error into a caller-owned buffer and returns the required
/// byte count excluding the trailing NUL. The result is thread-local.
///
/// # Safety
/// When capacity is nonzero, buffer must point to at least capacity writable
/// bytes. The pointer may be null only when capacity is zero.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn futr_last_error(buffer: *mut u8, capacity: usize) -> usize {
    let message = LAST_ERROR.with(|value| value.borrow().clone());
    let bytes = message.as_bytes();
    if capacity > 0 && !buffer.is_null() {
        let count = bytes.len().min(capacity - 1);
        // SAFETY: Caller guarantees writable capacity; count is at most capacity - 1.
        unsafe {
            ptr::copy_nonoverlapping(bytes.as_ptr(), buffer, count);
            *buffer.add(count) = 0;
        }
    }
    bytes.len()
}

/// Releases a PNG buffer allocated by futr_render_png.
///
/// # Safety
/// pointer and length must be exactly the pair returned by a successful
/// futr_render_png call, and the buffer must not have been freed already.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn futr_buffer_free(pointer: *mut u8, length: usize) {
    if pointer.is_null() { return; }
    // SAFETY: Guaranteed by the caller contract and paired with Box::into_raw.
    unsafe {
        drop(Box::from_raw(ptr::slice_from_raw_parts_mut(pointer, length)));
    }
}

fn set_error(message: &str) {
    LAST_ERROR.with(|value| {
        let mut value = value.borrow_mut();
        value.clear();
        value.push_str(message);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposes_stable_abi_version() {
        assert_eq!(futr_abi_version(), 1);
    }

    #[test]
    fn rejects_invalid_arguments_without_panicking() {
        let mut output = ptr::null_mut();
        let mut length = usize::MAX;
        // SAFETY: Null scene input is intentionally rejected before dereference;
        // output pointers refer to valid local variables.
        let status = unsafe {
            futr_render_png(ptr::null(), 0, ptr::null(), 0, &mut output, &mut length)
        };
        assert_eq!(status, STATUS_INVALID_ARGUMENT);
        assert!(output.is_null());
        assert_eq!(length, 0);
    }

    #[test]
    fn ffi_render_returns_owned_png_buffer() {
        let scene = br#"{"schema":1,"width":2,"height":2,"commands":[{"op":"fillRect","x":0,"y":0,"width":2,"height":2,"argb":-1}]}"#;
        let mut output = ptr::null_mut();
        let mut length = 0usize;
        // SAFETY: Input points to a live byte slice; output pointers refer to
        // writable local variables and are released with the matching API.
        let status = unsafe {
            futr_render_png(scene.as_ptr(), scene.len(), ptr::null(), 0, &mut output, &mut length)
        };
        assert_eq!(status, STATUS_OK);
        assert!(!output.is_null());
        assert!(length > 8);
        // SAFETY: The pointer/length pair came directly from successful render.
        let png = unsafe { slice::from_raw_parts(output, length) };
        assert_eq!(&png[..8], &[0x89, 80, 78, 71, 13, 10, 26, 10]);
        // SAFETY: Releases this exact buffer once.
        unsafe { futr_buffer_free(output, length) };
    }

    #[test]
    fn last_error_is_copyable_into_host_memory() {
        set_error("ffi test error");
        let mut buffer = [0u8; 32];
        // SAFETY: buffer is writable for its full declared capacity.
        let required = unsafe { futr_last_error(buffer.as_mut_ptr(), buffer.len()) };
        assert_eq!(required, "ffi test error".len());
        assert_eq!(&buffer[..required], b"ffi test error");
        assert_eq!(buffer[required], 0);
    }
}

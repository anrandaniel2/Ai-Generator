//! The functions of `io.github.anrandaniel2.robloxcreator.Native`. Text crosses
//! as UTF-8 bytes. A panic becomes an error the app can show.

use std::ffi::c_void;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use egui_wgpu::wgpu;
use jni_sys::{jbyteArray, jclass, jint, jmethodID, jobject, jvalue, JNIEnv, JavaVM, JNI_EDETACHED, JNI_VERSION_1_6};
use ndk::native_window::NativeWindow;
use raw_window_handle::{AndroidDisplayHandle, DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, RawDisplayHandle, WindowHandle};
use reel_director::phone::Phone;
use reel_stage::Engine;
use serde_json::{json, Value};

use crate::app::{yuv, App, Planes};

static APP: OnceLock<Result<App, String>> = OnceLock::new();

fn app() -> Result<&'static App, String> {
    match APP.get() {
        Some(Ok(a)) => Ok(a),
        Some(Err(e)) => Err(e.clone()),
        None => Err("the app hasn't started".into()),
    }
}

fn engine() -> Result<&'static Engine, String> {
    app()?.engine.as_ref().ok_or_else(|| "no engine is running".into())
}

unsafe fn read(env: *mut JNIEnv, a: jbyteArray) -> Vec<u8> {
    if a.is_null() {
        return Vec::new();
    }
    let n = (**env).GetArrayLength.unwrap()(env, a);
    let mut out = vec![0u8; n as usize];
    (**env).GetByteArrayRegion.unwrap()(env, a, 0, n, out.as_mut_ptr().cast());
    out
}

unsafe fn write(env: *mut JNIEnv, bytes: &[u8]) -> jbyteArray {
    let a = (**env).NewByteArray.unwrap()(env, bytes.len() as jint);
    if !a.is_null() {
        (**env).SetByteArrayRegion.unwrap()(env, a, 0, bytes.len() as jint, bytes.as_ptr().cast());
    }
    a
}

/// `{"ok": value}` or `{"error": text}`.
unsafe fn answer(env: *mut JNIEnv, f: impl FnOnce() -> Result<Value, String>) -> jbyteArray {
    let r = catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|p| {
        let why = p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
        Err(format!("something went wrong inside the app: {why}"))
    });
    let v = match r {
        Ok(v) => json!({ "ok": v }),
        Err(e) => json!({ "error": e }),
    };
    write(env, v.to_string().as_bytes())
}

/// Kotlin's `Native.shell`: Shizuku only speaks to Java.
struct Shell {
    vm: *mut JavaVM,
    class: jclass,
    method: jmethodID,
}
// (a VM, a global reference and a method are for every thread)
unsafe impl Send for Shell {}
unsafe impl Sync for Shell {}

impl Shell {
    unsafe fn new(env: *mut JNIEnv, vm: *mut JavaVM, native: jclass) -> Option<Arc<dyn Phone>> {
        let method = (**env).GetStaticMethodID.unwrap()(env, native, c"shell".as_ptr(), c"([BI)[B".as_ptr());
        if method.is_null() {
            (**env).ExceptionClear.unwrap()(env);
            return None;
        }
        Some(Arc::new(Shell { vm, class: (**env).NewGlobalRef.unwrap()(env, native), method }))
    }
}

impl Phone for Shell {
    fn shell(&self, command: &str, seconds: u64) -> Result<Value, String> {
        unsafe {
            let mut env = std::ptr::null_mut::<c_void>();
            let ours = (**self.vm).GetEnv.unwrap()(self.vm, &mut env, JNI_VERSION_1_6) == JNI_EDETACHED;
            if ours && (**self.vm).AttachCurrentThread.unwrap()(self.vm, &mut env, std::ptr::null_mut()) != 0 {
                return Err("the phone can't be asked right now".into());
            }
            let env = env.cast::<JNIEnv>();
            let text = write(env, command.as_bytes());
            let with = [jvalue { l: text }, jvalue { i: seconds as jint }];
            let r = (**env).CallStaticObjectMethodA.unwrap()(env, self.class, self.method, with.as_ptr());
            let failed = (**env).ExceptionCheck.unwrap()(env) != 0;
            if failed {
                (**env).ExceptionClear.unwrap()(env);
            }
            let answer = if failed { vec![] } else { read(env, r) };
            (**env).DeleteLocalRef.unwrap()(env, text);
            if !failed {
                (**env).DeleteLocalRef.unwrap()(env, r);
            }
            if ours {
                (**self.vm).DetachCurrentThread.unwrap()(self.vm);
            }
            let v: Value = serde_json::from_slice(&answer).map_err(|_| "the command could not be run")?;
            match v["error"].as_str() {
                Some(e) => Err(e.into()),
                None => Ok(v),
            }
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn Java_io_github_anrandaniel2_robloxcreator_Native_start(env: *mut JNIEnv, native: jclass, activity: jobject, files: jbyteArray, cache: jbyteArray, resources: jbyteArray) -> jbyteArray {
    let path = |a| PathBuf::from(String::from_utf8_lossy(&read(env, a)).into_owned());
    let (files, cache, resources) = (path(files), path(cache), path(resources));
    let mut vm = std::ptr::null_mut();
    (**env).GetJavaVM.unwrap()(env, &mut vm);
    // An activity made again only replaces the one Rustudio asks about the phone.
    rustudio_core::android_ffi::init(vm.cast::<c_void>(), activity.cast::<c_void>(), files.clone(), cache.clone(), resources);
    let r = APP.get_or_init(|| {
        // (before any other thread of ours exists)
        std::env::set_var("HOME", &files);
        std::env::set_var("TMPDIR", &cache);
        // The sound output asks for these.
        let global = (**env).NewGlobalRef.unwrap()(env, activity);
        ndk_context::initialize_android_context(vm.cast(), global.cast());
        rustudio_core::diagnostics::init();
        let phone = Shell::new(env, vm, native);
        catch_unwind(AssertUnwindSafe(|| App::start(files, cache, phone))).unwrap_or_else(|_| Err("the app's engine crashed at the start".into()))
    });
    answer(env, || r.as_ref().map(|_| Value::Null).map_err(Clone::clone))
}

#[no_mangle]
pub unsafe extern "C" fn Java_io_github_anrandaniel2_robloxcreator_Native_call(env: *mut JNIEnv, _: jclass, op: jbyteArray, args: jbyteArray) -> jbyteArray {
    let (op, args) = (read(env, op), read(env, args));
    answer(env, || app()?.call(&String::from_utf8_lossy(&op), &serde_json::from_slice(&args).map_err(|e| e.to_string())?))
}

/// android-activity refers to this by name; our activity is Kotlin's.
#[no_mangle]
fn android_main(_: android_activity::AndroidApp) {}

struct Window(NativeWindow);

impl HasWindowHandle for Window {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        self.0.window_handle()
    }
}
impl HasDisplayHandle for Window {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Ok(unsafe { DisplayHandle::borrow_raw(RawDisplayHandle::Android(AndroidDisplayHandle::new())) })
    }
}

#[no_mangle]
pub unsafe extern "C" fn Java_io_github_anrandaniel2_robloxcreator_Native_attach(env: *mut JNIEnv, _: jclass, surface: jobject, w: jint, h: jint) -> jbyteArray {
    let window = NativeWindow::from_surface(env.cast(), surface.cast());
    answer(env, || {
        let window = window.ok_or("the window is gone")?;
        engine()?.attach(wgpu::SurfaceTarget::from(Window(window)), [w.max(1) as u32, h.max(1) as u32])?;
        Ok(Value::Null)
    })
}

/// Returns when the surface is no longer drawn to.
#[no_mangle]
pub unsafe extern "C" fn Java_io_github_anrandaniel2_robloxcreator_Native_detach(env: *mut JNIEnv, _: jclass) -> jbyteArray {
    answer(env, || {
        engine()?.detach();
        Ok(Value::Null)
    })
}

/// Draws export frame `n` into the encoder's planes (direct buffers).
#[no_mangle]
pub unsafe extern "C" fn Java_io_github_anrandaniel2_robloxcreator_Native_frame(
    env: *mut JNIEnv,
    _: jclass,
    n: jint,
    w: jint,
    h: jint,
    y: jobject,
    y_row: jint,
    u: jobject,
    v: jobject,
    uv_row: jint,
    uv_step: jint,
) -> jbyteArray {
    let plane = |b: jobject| {
        let at = (**env).GetDirectBufferAddress.unwrap()(env, b) as *mut u8;
        let len = (**env).GetDirectBufferCapacity.unwrap()(env, b);
        if at.is_null() || len <= 0 { None } else { Some((at, len as usize)) }
    };
    let planes = (plane(y), plane(u), plane(v));
    answer(env, || {
        let (Some(y), Some(u), Some(v)) = planes else { return Err("the video encoder gave no buffer".into()) };
        let rgba = engine()?.export_frame(n as u32)?;
        // U and V may be the same memory one byte apart: each is only
        // written at its own places.
        let p = Planes {
            y: std::slice::from_raw_parts_mut(y.0, y.1),
            y_row: y_row as usize,
            u: std::slice::from_raw_parts_mut(u.0, u.1),
            v: std::slice::from_raw_parts_mut(v.0, v.1),
            uv_row: uv_row as usize,
            uv_step: uv_step as usize,
        };
        yuv(&rgba, [w as usize, h as usize], p)?;
        Ok(Value::Null)
    })
}

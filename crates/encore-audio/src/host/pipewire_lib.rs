//! Loads libpipewire while the app runs, so Encore also starts on a system without it.
//!
//! cpal and the `pipewire` crate call libpipewire directly, which would make the app refuse to start when it is
//! missing. This file defines the functions they call: each one jumps to the address `load` found in the real library.
//! With every function defined here, the linker leaves libpipewire out of the binary (`--as-needed`).
//!
//! No function may be called before `load` has returned true: one that is stops the app with a message.

use std::ffi::c_void;
use std::sync::OnceLock;

#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
compile_error!("the libpipewire forwarders below are written for x86_64 and aarch64 only");

macro_rules! forward {
    ($($name:literal)*) => {
        const NAMES: &[&str] = &[$($name),*];

        // One address per function, in the order of NAMES. Until `load` fills them in, they all point to
        // `encore_pw_unloaded`.
        std::arch::global_asm!(
            ".pushsection .data.encore_pw_slots,\"aw\",@progbits",
            ".balign 8",
            ".globl encore_pw_slots",
            ".hidden encore_pw_slots",
            "encore_pw_slots:",
            $(concat!("encore_slot_", $name, ": .quad encore_pw_unloaded"),)*
            ".popsection",
        );

        // Jumps rather than calls, so arguments (variadic ones too) and the return address stay as they are.
        std::arch::global_asm!(
            ".pushsection .text.encore_pw_forward,\"ax\",@progbits",
            $(
                ".balign 16",
                concat!(".globl ", $name),
                concat!(".hidden ", $name),
                concat!(".type ", $name, ",@function"),
                concat!($name, ":"),
                #[cfg(target_arch = "x86_64")]
                concat!("jmp qword ptr [rip + encore_slot_", $name, "]"),
                #[cfg(target_arch = "aarch64")]
                concat!("adrp x16, encore_slot_", $name),
                #[cfg(target_arch = "aarch64")]
                concat!("ldr x16, [x16, :lo12:encore_slot_", $name, "]"),
                #[cfg(target_arch = "aarch64")]
                "br x16",
            )*
            ".popsection",
        );
    };
}

// Every function the `pipewire` crate can call, not only the ones used today.
forward! {
    "pw_client_info_free"
    "pw_context_connect"
    "pw_context_connect_fd"
    "pw_context_destroy"
    "pw_context_get_properties"
    "pw_context_new"
    "pw_context_update_properties"
    "pw_core_disconnect"
    "pw_deinit"
    "pw_device_info_free"
    "pw_factory_info_free"
    "pw_init"
    "pw_link_info_free"
    "pw_loop_destroy"
    "pw_loop_new"
    "pw_main_loop_destroy"
    "pw_main_loop_get_loop"
    "pw_main_loop_new"
    "pw_main_loop_quit"
    "pw_main_loop_run"
    "pw_module_info_free"
    "pw_node_info_free"
    "pw_port_info_free"
    "pw_properties_clear"
    "pw_properties_copy"
    "pw_properties_free"
    "pw_properties_get"
    "pw_properties_new"
    "pw_properties_new_dict"
    "pw_properties_set"
    "pw_proxy_add_listener"
    "pw_proxy_destroy"
    "pw_proxy_get_id"
    "pw_proxy_get_type"
    "pw_stream_add_listener"
    "pw_stream_connect"
    "pw_stream_dequeue_buffer"
    "pw_stream_destroy"
    "pw_stream_disconnect"
    "pw_stream_flush"
    "pw_stream_get_name"
    "pw_stream_get_node_id"
    "pw_stream_get_properties"
    "pw_stream_get_state"
    "pw_stream_get_time_n"
    "pw_stream_is_driving"
    "pw_stream_new"
    "pw_stream_queue_buffer"
    "pw_stream_set_active"
    "pw_stream_set_control"
    "pw_stream_set_error"
    "pw_stream_trigger_process"
    "pw_stream_update_params"
    "pw_thread_loop_accept"
    "pw_thread_loop_destroy"
    "pw_thread_loop_get_loop"
    "pw_thread_loop_get_time"
    "pw_thread_loop_in_thread"
    "pw_thread_loop_lock"
    "pw_thread_loop_new"
    "pw_thread_loop_signal"
    "pw_thread_loop_start"
    "pw_thread_loop_stop"
    "pw_thread_loop_timed_wait"
    "pw_thread_loop_timed_wait_full"
    "pw_thread_loop_unlock"
    "pw_thread_loop_wait"
}

extern "C" {
    static mut encore_pw_slots: [*mut c_void; NAMES.len()];
}

/// Where a libpipewire function goes when it is called before `load` returned true. That is a bug (something reached
/// cpal's PipeWire host around `host.rs`), so stop with a message rather than jump to the address 0.
#[no_mangle]
extern "C" fn encore_pw_unloaded() -> ! {
    eprintln!("a libpipewire function was called before the library was loaded (host::pipewire_lib::load)");
    std::process::abort();
}

/// Loads libpipewire the first time. False when it isn't installed or is too old to have every function.
pub fn load() -> bool {
    static LOADED: OnceLock<bool> = OnceLock::new();
    *LOADED.get_or_init(|| {
        // SAFETY: libpipewire's initialisers have no preconditions.
        let library = match unsafe { libloading::Library::new("libpipewire-0.3.so.0") } {
            Ok(library) => library,
            Err(e) => {
                tracing::info!("no PipeWire library: {e}");
                return false;
            }
        };
        let mut found = [std::ptr::null_mut(); NAMES.len()];
        for (name, address) in NAMES.iter().zip(&mut found) {
            // SAFETY: only the address is read here; callers use it through the `pipewire` crate's own signatures.
            match unsafe { library.get::<*mut c_void>(name.as_bytes()) } {
                Ok(symbol) => *address = *symbol,
                Err(e) => {
                    tracing::warn!("the PipeWire library is too old: {e}");
                    return false;
                }
            }
        }
        // The functions are called until the app closes.
        std::mem::forget(library);
        // SAFETY: the table has NAMES.len() entries, and OnceLock lets one thread write it before any function is used.
        unsafe { std::ptr::addr_of_mut!(encore_pw_slots).write(found) };
        true
    })
}

#[cfg(test)]
mod tests {
    /// Fails when a dependency calls a libpipewire function missing above: the linker then needs the library again.
    #[test]
    fn the_binary_does_not_need_libpipewire() {
        super::load();
        let out = std::process::Command::new("readelf")
            .arg("-d")
            .arg(std::env::current_exe().unwrap())
            .output()
            .expect("readelf (binutils) is installed wherever Rust links");
        let dynamic = String::from_utf8_lossy(&out.stdout);
        assert!(dynamic.contains("(NEEDED)"), "{dynamic}");
        assert!(!dynamic.contains("libpipewire"), "{dynamic}");
    }
}

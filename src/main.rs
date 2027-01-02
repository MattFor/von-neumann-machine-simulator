// Parts of the engine serve only the command line, which a browser does not have.
#![cfg_attr(target_arch = "wasm32", allow(dead_code))]

mod app;
mod assembler;
mod cli;
mod debugger;
mod exercise;
mod gui;
mod machine;
mod program;
mod utilities;
#[cfg(target_arch = "wasm32")]
mod web;

#[cfg(not(target_arch = "wasm32"))]
use std::ffi::OsString;
#[cfg(not(target_arch = "wasm32"))]
use std::path::{Path, PathBuf};

// A double click on Windows opens a console for the program alone. The window has no use for
// it, so it is left and closes. A console shared with a shell stays.
#[cfg(windows)]
fn leave_own_console() {
    use std::ffi::c_void;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
        fn FreeConsole() -> i32;
        fn GetStdHandle(which: u32) -> *mut c_void;
        fn SetStdHandle(which: u32, handle: *mut c_void) -> i32;
        fn GetConsoleMode(handle: *mut c_void, mode: *mut u32) -> i32;
    }

    // STD_INPUT_HANDLE, STD_OUTPUT_HANDLE and STD_ERROR_HANDLE.
    const STANDARD: [u32; 3] = [-10i32 as u32, -11i32 as u32, -12i32 as u32];

    let mut list = [0u32; 2];

    // SAFETY: the list has room for the two ids asked for, `mode` outlives each call, and null
    // is a valid standard handle.
    unsafe {
        if GetConsoleProcessList(list.as_mut_ptr(), 2) != 1 {
            return;
        }

        let on_console = STANDARD.map(|which| {
            let mut mode = 0;

            GetConsoleMode(GetStdHandle(which), &mut mode) != 0
        });

        if FreeConsole() == 0 {
            return;
        }

        // Leaving closes the console's handles. Unset, their numbers could pass to a file
        // opened later, and a panic message would be written into it.
        for (which, on_console) in STANDARD.into_iter().zip(on_console) {
            if on_console {
                SetStdHandle(which, std::ptr::null_mut());
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn main() {
    web::start();
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    // Not args(), which panics on a file name that is no Unicode.
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();

    // A file alone, as from a double click or dropped on the program, opens in the window.
    let file = match &args[..] {
        [file] if Path::new(file).is_file() => Some(PathBuf::from(file)),
        [] => None,
        _ => {
            let args: Vec<String> = args
                .iter()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect();

            std::process::exit(cli::main(&args))
        }
    };

    #[cfg(windows)]
    leave_own_console();

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size(app::MIN_SIZE)
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../packaging/icon.png"))
                    .unwrap_or_default(),
            ),
        ..Default::default()
    };

    // eframe also names the settings folder after this, and packaging/linux has it as
    // StartupWMClass.
    eframe::run_native(
        "Von Neumann Machine Simulator",
        options,
        Box::new(move |cc| Ok(Box::new(app::VnmApp::new(cc, file.as_deref())))),
    )
}

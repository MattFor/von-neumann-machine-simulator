// The window in a browser page. It has no files to read by path: what is picked or dropped is
// kept here under its name while it is opened, and a saved file is a download.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use eframe::wasm_bindgen::{JsCast, JsValue};
use eframe::web_sys::{self, js_sys};

use crate::app::VnmApp;
use crate::app::gui_state::AppState;
use crate::utilities::{FILE_LIMIT, TOO_LARGE};

pub type Open = fn(&mut AppState, &Path);

// Its name, and what is in it or why that could not be read.
type Content = (PathBuf, Result<Vec<u8>, String>);

thread_local! {
    static ARRIVED: RefCell<Vec<(Open, Content)>> = RefCell::default();
    // The one being opened, for `read`.
    static OPENING: RefCell<Option<Content>> = const { RefCell::new(None) };
    // To draw again once a file is read, which ends outside a frame.
    static CONTEXT: RefCell<Option<egui::Context>> = const { RefCell::new(None) };
}

async fn arrive(open: Open, file: web_sys::File) {
    let content = (file.name().into(), content_of(&file).await);

    ARRIVED.with_borrow_mut(|arrived| arrived.push((open, content)));
    CONTEXT.with_borrow(|context| {
        if let Some(context) = context {
            context.request_repaint();
        }
    });
}

// Refused before it is read when too large: a wrong pick must not fill the memory.
async fn content_of(file: &web_sys::File) -> Result<Vec<u8>, String> {
    if file.size() > FILE_LIMIT as f64 {
        return Err(TOO_LARGE.to_string());
    }

    match wasm_bindgen_futures::JsFuture::from(file.array_buffer()).await {
        Ok(buffer) => Ok(js_sys::Uint8Array::new(&buffer).to_vec()),
        // Such as a folder.
        Err(_) => Err("the browser cannot read it".to_string()),
    }
}

pub fn pick(name: &str, extensions: &[&str], open: Open) {
    let picked = rfd::AsyncFileDialog::new()
        .add_filter(name, extensions)
        .pick_file();

    wasm_bindgen_futures::spawn_local(async move {
        if let Some(file) = picked.await {
            arrive(open, file.inner().clone()).await;
        }
    });
}

// Once a frame: starts reading what was dropped, and opens what has been read.
pub fn open_arrived(context: &egui::Context, state: &mut AppState) {
    CONTEXT.set(Some(context.clone()));

    for file in context.input(|input| input.raw.dropped_files.clone()) {
        if let Some(file) = file.web_file() {
            wasm_bindgen_futures::spawn_local(arrive(AppState::open, file.clone()));
        }
    }

    for (open, content) in ARRIVED.take() {
        let path = content.0.clone();

        OPENING.set(Some(content));
        open(state, &path);
        OPENING.take();
    }
}

pub fn read(path: &Path) -> anyhow::Result<Vec<u8>> {
    OPENING.with_borrow(|opening| match opening {
        Some((name, bytes)) if name == path => bytes.clone().map_err(anyhow::Error::msg),
        _ => Err(anyhow::anyhow!("no such file")),
    })
}

pub fn download(path: &Path, text: &str) -> anyhow::Result<()> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();

    offer(&name, text).map_err(|error| anyhow::anyhow!("the browser refused: {error:?}"))
}

fn offer(name: &str, text: &str) -> Result<(), JsValue> {
    let parts = js_sys::Array::of1(&text.into());
    let blob = web_sys::Blob::new_with_str_sequence(&parts)?;
    let url = web_sys::Url::create_object_url_with_blob(&blob)?;
    let link: web_sys::HtmlAnchorElement = document().create_element("a")?.dyn_into()?;

    link.set_href(&url);
    link.set_download(name);
    link.click();

    // The url is not revoked: a browser may read it only once its own dialog is answered.
    Ok(())
}

fn document() -> web_sys::Document {
    web_sys::window()
        .and_then(|window| window.document())
        .expect("a page")
}

pub fn start() {
    let message = document().get_element_by_id("message").expect("a message");
    let canvas = document()
        .get_element_by_id("simulator")
        .and_then(|canvas| canvas.dyn_into().ok())
        .expect("a canvas");

    wasm_bindgen_futures::spawn_local(async move {
        let started = eframe::WebRunner::new()
            .start(
                canvas,
                eframe::WebOptions::default(),
                Box::new(|cc| Ok(Box::new(VnmApp::new(cc, None)))),
            )
            .await;

        match started {
            Ok(()) => message.remove(),
            Err(error) => message.set_text_content(Some(&format!(
                "The simulator could not start. It needs WebGL. {}",
                error.as_string().unwrap_or_default()
            ))),
        }
    });
}

//! The viewer in a browser (`wasm32-unknown-unknown`, built by `tools/build-web.sh`).
//!
//! A page has no command line, no folders and one thread. The address stands in for
//! the command line ([`arguments`]), a file the viewer writes becomes a download
//! ([`download`]), and a file it reads is one the user picks ([`pick_text`], [`picked`]).

use std::cell::RefCell;

use wasm_bindgen::{JsCast, JsValue, closure::Closure};

use crate::Args;

/// The id of the canvas the viewer draws into, as `web/index.html` names it.
pub const CANVAS: &str = "#verdant";

/// The page's address as command-line words: `?kind=tree&preset=oak&seed=7` reads as
/// `--kind tree --preset oak --seed 7`.
pub fn arguments() -> Vec<String> {
    let query = web_sys::window()
        .and_then(|window| window.location().search().ok())
        .unwrap_or_default();
    crate::query_words(&query, |text| {
        js_sys::decode_uri_component(text)
            .ok()
            .and_then(|decoded| decoded.as_string())
            .unwrap_or_else(|| text.to_string())
    })
}

/// Refuses what only the program on a desktop does: pictures to a file, files by path,
/// and the commands that print.
pub fn only_viewing(args: Args) -> Result<Args, String> {
    let native = [
        (args.command != "view", "a command"),
        (args.screenshot.is_some(), "screenshot"),
        (args.headless, "headless"),
        (!args.input.is_empty() || args.ui, "ui and input"),
        (args.params.is_some(), "params"),
        (args.out.is_some(), "out"),
        (
            args.all || args.json || args.seasons,
            "all, json and seasons",
        ),
    ];
    match native.iter().find(|(given, _)| *given) {
        Some((_, name)) => Err(format!("{name} only works in the desktop program")),
        None => Ok(args),
    }
}

/// Hands `bytes` to the user as a download called `name`.
pub fn download(name: &str, bytes: &[u8], kind: &str) -> Result<(), String> {
    let failed = |error: JsValue| format!("{error:?}");
    let window = web_sys::window().ok_or("the page has no window")?;
    let document = window.document().ok_or("the page has no document")?;
    let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(bytes));
    let bag = web_sys::BlobPropertyBag::new();
    bag.set_type(kind);
    let blob =
        web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &bag).map_err(failed)?;
    let address = web_sys::Url::create_object_url_with_blob(&blob).map_err(failed)?;
    let link: web_sys::HtmlAnchorElement = document
        .create_element("a")
        .map_err(failed)?
        .dyn_into()
        .map_err(|_| "the page made no link")?;
    link.set_href(&address);
    link.set_download(name);
    link.click();
    // Some browsers start to read the file only after this returns, so it stays for a
    // minute before the page lets it go.
    let release = Closure::once_into_js(move || {
        let _ = web_sys::Url::revoke_object_url(&address);
    });
    window
        .set_timeout_with_callback_and_timeout_and_arguments_0(release.unchecked_ref(), 60_000)
        .map(|_| ())
        .map_err(failed)
}

thread_local! {
    /// The file the user picked last, its name and text, until [`picked`] takes it.
    static PICKED: RefCell<Option<(String, String)>> = const { RefCell::new(None) };
}

/// Asks the user for a file whose name ends in one of `endings` (`".json"`); its text
/// turns up in [`picked`] once the browser has read it.
pub fn pick_text(endings: &str) -> Result<(), String> {
    let failed = |error: JsValue| format!("{error:?}");
    let document = web_sys::window()
        .and_then(|window| window.document())
        .ok_or("the page has no document")?;
    let input: web_sys::HtmlInputElement = document
        .create_element("input")
        .map_err(failed)?
        .dyn_into()
        .map_err(|_| "the page made no file field")?;
    input.set_type("file");
    input.set_accept(endings);
    let field = input.clone();
    let chosen = Closure::once_into_js(move || {
        let Some(file) = field.files().and_then(|files| files.get(0)) else {
            return;
        };
        let name = file.name();
        let read = Closure::once(move |text: JsValue| {
            let text = text.as_string().unwrap_or_default();
            PICKED.with(|picked| *picked.borrow_mut() = Some((name, text)));
        });
        // A file that cannot be read leaves nothing picked.
        let _ = file.text().then(&read);
        // The browser calls it later, once; it frees itself then.
        read.forget();
    });
    input.set_onchange(Some(chosen.unchecked_ref()));
    input.click();
    Ok(())
}

/// The name and text of the file [`pick_text`] asked for, once, when it has come.
pub fn picked() -> Option<(String, String)> {
    PICKED.with(|picked| picked.borrow_mut().take())
}

/// A number that differs from one press of a button to the next.
pub fn clock() -> u64 {
    (js_sys::Date::now() * 1000.0) as u64
}

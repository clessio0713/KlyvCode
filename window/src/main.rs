//! KlyvCode in una finestra nativa: stessa interfaccia, ma con una finestra
//! tutta sua (icona di KlyvCode sulla barra delle applicazioni e sul titolo)
//! invece di una finestra di Edge. Usa WebView2, già presente in Windows 11 e
//! nella maggior parte dei Windows 10.
//!
//! Se la finestra non si può creare (per esempio manca WebView2) l'interfaccia
//! si apre nel browser predefinito, come ripiego.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use klyvcode_app::server;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use klyvcode_app::store::WindowPlace;
use tao::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoop};
use tao::window::{Icon, Window, WindowBuilder};
use wry::WebViewBuilder;

/// Icona 128x128 in pixel RGBA grezzi (generata da assets/logo-icon.png).
const ICON_RGBA: &[u8] = include_bytes!("../assets/icon128.rgba");
const ICON_SIZE: u32 = 128;

fn open_default_browser(url: &str) {
    let (prog, args): (&str, Vec<&str>) = if cfg!(windows) {
        ("explorer.exe", vec![url])
    } else if cfg!(target_os = "macos") {
        ("open", vec![url])
    } else {
        ("xdg-open", vec![url])
    };
    let _ = Command::new(prog)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

/// Grandezza e posizione attuali. Ingrandita: si tengono le misure di prima, per quando si riduce.
fn place(window: &Window, last: Option<WindowPlace>) -> Option<WindowPlace> {
    if window.is_minimized() {
        return last;
    }
    if window.is_maximized() {
        return last.map(|l| WindowPlace { max: true, ..l });
    }
    let (pos, size) = (window.outer_position().ok()?, window.inner_size());
    Some(WindowPlace { x: pos.x, y: pos.y, w: size.width, h: size.height, max: false })
}

fn wait_until(flag: &AtomicBool) {
    while !flag.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(500));
    }
}

fn main() {
    // Compilatori portatili di KlyvCode (cartelle «compilatori»): nel PATH di questo
    // processo prima di avviare qualunque thread, così Esegui e il terminale li vedono.
    klyvcode_app::compilers::startup();
    // Se KlyvCode è già aperto, i file vanno a quella finestra e questo processo esce.
    let Some(files) = klyvcode_app::instance::startup() else {
        return;
    };
    let Ok((listener, app)) = server::bind() else {
        klyvcode_app::instance::release_lock();
        return;
    };
    let _instance = klyvcode_app::instance::register(app.port);
    klyvcode_app::updater::boot();
    klyvcode_app::api2::CLEANED_TEMP.store(klyvcode_app::runner::cleanup_stale_temp(), std::sync::atomic::Ordering::Relaxed);
    klyvcode_app::api2::set_startup(files);
    let url = app.url();
    println!("KlyvCode v.{} pronto su {url}", klyvcode_app::VERSION);
    // indirizzo con il token: solo nella cartella privata delle impostazioni
    klyvcode_app::selfcheck::at_startup(&url);

    // Il server gira in un thread; quando finisce («Esci» o inattività) lo segnala.
    let done = Arc::new(AtomicBool::new(false));
    {
        let (app, done) = (app.clone(), done.clone());
        std::thread::spawn(move || {
            server::serve(
                listener,
                app,
                Duration::from_secs(120),
                Duration::from_secs(180),
            );
            done.store(true, Ordering::SeqCst);
        });
    }

    // Installato (es. in C:\Program Files): i dati della finestra vanno in
    // %LOCALAPPDATA%\KlyvCode\WebView2, perché accanto all'exe non si può scrivere.
    if let Some(d) = klyvcode_app::store::webview_data_dir() {
        let _ = std::fs::create_dir_all(&d);
        std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", &d);
    }
    let event_loop = EventLoop::new();
    let icon = Icon::from_rgba(ICON_RGBA.to_vec(), ICON_SIZE, ICON_SIZE).ok();
    let mut builder = WindowBuilder::new()
        .with_title(&klyvcode_app::version::title())
        .with_window_icon(icon)
        .with_inner_size(LogicalSize::new(1280.0, 800.0));
    // grandezza e posizione dell'ultima volta
    let saved = WindowPlace::load(WindowPlace::NATIVE);
    if let Some(p) = saved {
        let screens: Vec<_> = event_loop
            .available_monitors()
            .map(|m| (m.position().x, m.position().y, m.size().width, m.size().height))
            .collect();
        let (pos, w, h) = p.fit(&screens);
        builder = builder.with_inner_size(PhysicalSize::new(w, h)).with_maximized(p.max);
        if let Some((x, y)) = pos {
            builder = builder.with_position(PhysicalPosition::new(x, y));
        }
    }
    let window = match builder.build(&event_loop)
    {
        Ok(w) => w,
        Err(_) => {
            open_default_browser(&url);
            wait_until(&done);
            return;
        }
    };
    let webview = match WebViewBuilder::new().with_url(&url).build(&window) {
        Ok(v) => v,
        Err(_) => {
            drop(window);
            open_default_browser(&url);
            wait_until(&done);
            return;
        }
    };

    let (mut stored, mut seen) = (saved, saved);
    event_loop.run(move |event, _, control_flow| {
        // La finestra e la pagina devono restare vive finché il programma gira.
        let _keep = (&window, &webview);
        if done.load(Ordering::SeqCst) {
            klyvcode_app::instance::unregister();
            *control_flow = ControlFlow::Exit;
            return;
        }
        // un altro avvio ha consegnato dei file: la finestra torna in primo piano
        if klyvcode_app::api2::take_focus_request() {
            window.set_minimized(false);
            window.set_focus();
        }
        // Ogni 300 ms si controlla se il server si è fermato (pulsante «Esci»).
        *control_flow = ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(300));
        let closing = matches!(event, Event::WindowEvent { event: WindowEvent::CloseRequested, .. });
        // si salva quando la finestra sta ferma (non durante il trascinamento) e alla chiusura
        if closing || matches!(event, Event::NewEvents(StartCause::ResumeTimeReached { .. })) {
            let now = place(&window, seen);
            if now != stored && (closing || now == seen) {
                if let Some(p) = now {
                    p.save(WindowPlace::NATIVE);
                }
                stored = now;
            }
            seen = now;
        }
        if closing {
            app.request_quit();
            klyvcode_app::instance::unregister();
            *control_flow = ControlFlow::Exit;
        }
    });
}

//! Callisto Redux: G-Police (1997) mit moderner Grafik. Eine EXE, zwei Rollen: der Launcher (Tauri) und, von ihm
//! noch einmal gestartet, der Spielprozess, in dem der originale 32-Bit-Code läuft.
#![windows_subsystem = "windows"]
// Der Spielcode kennt keine Besitzer und Laufzeiten: seine Daten und unsere dazu sind globale
// Werte, die nur seine Threads anfassen, und die laufen alle auf einem Prozessorkern (game::CORE).
#![allow(static_mut_refs, clippy::missing_safety_doc, clippy::missing_transmute_annotations, clippy::precedence, function_casts_as_integer)]

#[cfg(not(all(windows, target_arch = "x86")))]
compile_error!("nur für i686-pc-windows-msvc: der originale Spielcode ist 32 Bit");

// zuerst, wegen der Makros
#[macro_use]
mod runtime;
mod audio;
mod hud;
mod input;
mod lang;
mod launcher;
mod menu;
mod settings;
mod testing;
mod video;

// überall kurz als crate::render, crate::mem ... erreichbar
use audio::music;
use input::{controls, dinput, pad, pilot};
use launcher::{archive, host, import, inno, start};
use menu::{canvas, controls_page, front, overlay, pause_menu, settings_page};
use runtime::{at, game, image, imports, log, mem, native, registry};
use video::{cabin, d3d, ddraw, far, gl, polish, render, smooth, wide, window};

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let code = match args.as_slice() {
        [] => launcher::run(),
        // das letzte ist das Fenster, in das sich das Spiel setzt; 0: ein eigenes
        [a, dir, host] if a == "--game" => {
            unsafe { window::HOST = host.to_string_lossy().parse().unwrap_or(0) };
            game::run(dir.as_ref())
        }
        // ohne Launcher: aus Abbild, ZIP oder Ordner (2) in einen Ordner (3)
        [a, from, to] if a == "--import" => match import::run(from.as_ref(), to.as_ref(), None, &mut |_, _| {}) {
            Ok(dir) => { println!("{}", dir.display()); 0 }
            Err(e) => { println!("{e}"); 1 }
        },
        [a] if a == "--check-start" => start::check(),
        // ohne Launcher gleich ins Spiel
        [dir, ..] => start::play(dir.as_ref(), 0).map_or_else(|e| start::fail(&e), |code| code as i32),
    };
    std::process::exit(code);
}

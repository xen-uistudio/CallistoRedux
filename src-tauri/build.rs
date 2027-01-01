fn main() {
    // Der Spielcode gehört fest an 0x400000. Unsere EXE liegt immer weit davon entfernt, und alle
    // Zeiger bleiben unter 2 GB, wie es das Spiel von 1998 kennt.
    for a in ["/DYNAMICBASE:NO", "/BASE:0x20000000", "/LARGEADDRESSAWARE:NO"] {
        println!("cargo:rustc-link-arg-bins={a}");
    }
    // Ohne asInvoker lenkte Windows bei 32 Bit das Schreiben in geschützte Ordner heimlich um, und
    // die Spieldaten lägen nicht dort, wo der Launcher sie anzeigt.
    let windows = tauri_build::WindowsAttributes::new().app_manifest(include_str!("app.manifest"));
    tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows)).expect("tauri-build");
}

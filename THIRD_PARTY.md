# Third-party components

The help window is Rust + Slint using the shared `bread-ui` crate. Its fonts,
icons and primitives come from the Bread Design Standard and the system
toolchain. Rust crates are pinned in `Cargo.lock`, under MIT and Apache-2.0
licences. Release third-party notices are generated with `cargo-about`.

The tour overlay uses GTK4 and gtk4-layer-shell through the crates pinned in
`crates/breadhelp-tour/Cargo.lock`.

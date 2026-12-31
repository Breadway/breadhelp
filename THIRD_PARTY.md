# Third-party components

## Fonts

`frontend/static/fonts/outfit-{400,500,600}.ttf` are Outfit, Copyright 2021
The Outfit Project Authors (https://github.com/Outfitio/Outfit-Fonts), SIL
Open Font License 1.1. Licence:
[`frontend/static/fonts/Outfit-OFL.txt`](frontend/static/fonts/Outfit-OFL.txt).

`frontend/static/fonts/varelaround-400.ttf` is Varela Round, Copyright 2023
The Varela Round Project Authors
(https://github.com/alefalefalef/Varela-Round-Hebrew/), with Reserved Font
Names 'Varela' and 'Varela Round', SIL Open Font License 1.1. Licence:
[`frontend/static/fonts/VarelaRound-OFL.txt`](frontend/static/fonts/VarelaRound-OFL.txt).

## Icons

`frontend/package.json` depends on `@lucide/svelte` (ISC, Copyright (c) 2026
Lucide Icons and Contributors). The licence text is
[`licenses/Lucide-ISC.txt`](licenses/Lucide-ISC.txt).

## Frontend packages

`frontend/package.json` depends on Svelte, SvelteKit, Tauri API packages and
other npm packages pinned in `frontend/package-lock.json`, under MIT and
Apache-2.0 licences. Release notices list the exact resolved versions.

## Tauri and Rust crates

The desktop shell uses Tauri 2 and the Rust crates pinned in `Cargo.lock`,
under MIT and Apache-2.0 licences. Release third-party notices are generated
with `cargo-about`.

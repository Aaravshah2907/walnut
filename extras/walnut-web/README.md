# Walnut browser client

This is the Leptos 0.8 client, kept in a nested workspace so its WebAssembly dependencies do not enter the native Rust workspace. It is a standards based browser app (HTML, CSS, WebAssembly) and has no macOS specific runtime dependency, so it can be served to current desktop and mobile browsers across operating systems. It uses the authenticated v1 financial API and the existing session cookie.

## Build

Install the WebAssembly target and matching tools:

```sh
rustup target add wasm32-unknown-unknown
cargo install trunk --locked
cargo install wasm-bindgen-cli --version 0.2.130 --locked
```

From this directory, build with `trunk build --release` or run the development server with `trunk serve`. Configure the reverse proxy to serve this app and forward `/api` to the Walnut server on the same origin so the HttpOnly session cookie is sent with API calls.

The app restores sessions through `/api/me`, supports registration and email verification links, login with optional TOTP, logout, and TOTP setup/enable. It also supports account and category management, transaction create/edit/delete, text search, paginated listing, and transaction details through `/api/v1`. A same-origin reverse proxy is required so browser cookie and API requests share the deployment origin.

The appearance menu uses the same 17 built-in theme names and palette colors as the TUI. Its initial theme is `kaladin-sylphrena`, matching the current TUI configuration; the browser saves its selection on that device. Custom TUI themes and later TUI theme changes do not sync automatically to a browser.

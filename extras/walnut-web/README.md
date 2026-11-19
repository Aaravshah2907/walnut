# Walnut browser client

This is the Leptos 0.8 client, kept in a nested workspace so its WebAssembly dependencies do not enter the native Rust workspace. It is a standards based browser app (HTML, CSS, WebAssembly) and has no macOS specific runtime dependency, so it can be served to current desktop and mobile browsers across operating systems. It uses the authenticated v1 financial API and the existing session cookie.

## Build

Install the WebAssembly target and matching tools (the root `./setup.sh` checks these prerequisites):

```sh
rustup target add wasm32-unknown-unknown
cargo install trunk --locked
cargo install wasm-bindgen-cli --version 0.2.130 --locked
```

From the repository root, `cargo build` builds this browser bundle as well as the native workspace. For a standalone optimized bundle, run `trunk build --release` from this directory.

For local development, run `cargo run -p walnut-tui -- web` from the repository root. It starts the Walnut API and a Trunk dev server with `/api` forwarding configured. Running `trunk serve` directly does not start the API or install the proxy, so auth requests can fail with 405. For deployments, serve the generated bundle and forward `/api` unchanged to the Walnut server on the same origin so HttpOnly session cookies are sent with API calls.

The app restores sessions through `/api/me`, supports registration and email verification links, login with optional TOTP, logout, and TOTP setup/enable. It also supports account and category management, transaction create/edit/delete, text search, paginated listing, and transaction details through `/api/v1`. A same-origin reverse proxy is required so browser cookie and API requests share the deployment origin.

The appearance menu uses the same 17 built-in theme names and palette colors as the TUI. Its initial theme is `kaladin-sylphrena`, matching the current TUI configuration; the browser saves its selection on that device. Custom TUI themes and later TUI theme changes do not sync automatically to a browser.

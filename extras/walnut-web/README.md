# Walnut browser client

This is the Leptos 0.8 client, kept in a nested workspace so its WebAssembly dependencies do not enter the native Rust workspace. It uses the authenticated v1 financial API and the existing session cookie.

## Build

Install the WebAssembly target and matching tools:

```sh
rustup target add wasm32-unknown-unknown
cargo install trunk --locked
cargo install wasm-bindgen-cli --version 0.2.130 --locked
```

From this directory, build with `trunk build --release` or run the development server with `trunk serve`. Configure the reverse proxy to serve this app and forward `/api` to the Walnut server on the same origin so the HttpOnly session cookie is sent with API calls.

The app restores sessions through `/api/me`, supports registration and email verification links, login with optional TOTP, logout, TOTP setup/enable, account selection, and transaction creation/listing through `/api/v1`.

//! Walnut's terminal UI as a library: widgets, screens and the app logic. The `walnut`
//! binary and the book's screenshot generator both use it.

pub mod app;
pub mod cli;
pub mod cli_handler;
pub mod clipboard;
pub mod config;
pub mod data;
pub mod export;
pub mod form;
pub mod fmt;
pub mod fuzzy;
pub mod keymap;
pub mod logging;
pub mod runner;
pub mod theme;
pub mod ui;
pub mod widgets;

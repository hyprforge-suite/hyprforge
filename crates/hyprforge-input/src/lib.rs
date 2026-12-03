//! Keyboard, pointer and touchpad settings.
//!
//! Almost everything here lives in [`hyprforge_core::hlconfig`], the
//! generic `hl.config` overlay machinery every settings category shares.
//! This crate is the part that is actually about input: the [`catalog`] of
//! options, and the [`setup`] require line that decides where the
//! generated file is sourced. [`devices`] says which kinds of input device
//! are plugged in (a touchpad, a touchscreen, a tablet), read from the udev
//! database, so an app can draw a touchpad's settings only on a machine that
//! has one — and tell "none" from "could not read".

pub mod apply;
pub mod catalog;
pub mod devices;
pub mod setup;
pub mod xkb;

pub use catalog::CATALOG;
pub use hyprforge_core::hlconfig::{
    codegen, import, model, storage, Invalid, Kind, Setting, Settings, Value,
};

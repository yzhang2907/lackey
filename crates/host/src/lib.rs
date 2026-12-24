//! Pure logic of the halokey host side: action model, layered keymap, gesture state machine.
//!
//! Nothing here touches the device, reads a clock or emits events. Time is injected by the caller,
//! and the output is a sequence of [`Transition`]s that the platform adapter layer turns into real
//! keyboard / mouse events or action execution. The JSON format is compatible with olanzi's
//! `HostKeymap` / `HostProfile` (Swift Codable's `{"variant": {"_0": …}}` enum encoding), so
//! configs exported from olanzi can be imported directly.

#![forbid(unsafe_code)]

pub mod action;
pub mod error;
pub mod gesture;
pub mod keymap;
pub mod lighting;
pub mod profile;
pub mod runner;

pub use action::{
    ApplicationTarget, Halo, HaloOption, HostAction, KeyEntry, MacroStep, NamedHostAction,
    PointerDelta, ScrollDelta,
};
pub use error::Error;
pub use gesture::{GestureRouter, Transition};
pub use keymap::{ControlActionMap, ControlGesture, HostKeymap, HostLayer, LongPressBehavior};
pub use lighting::{LayerLighting, LightEffect, LightMode};
pub use profile::HostProfile;
pub use runner::{ActionRunner, Activation, ActivationState, Launcher, MacroKeys, RunError};

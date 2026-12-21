//! Type-safe process modelling library with compile-time flow and parameter invariants.

#![cfg_attr(coverage_nightly, feature(coverage_attribute))]

pub mod builder;
pub mod error_coproduct;
pub mod frunk;
pub mod param_list;
pub mod step;

mod sealed {
  pub trait Sealed {}
}

/// Marker trait equivalent to [`Send`] when the `send` feature is enabled, and unconditionally
/// implemented when `send` is disabled (e.g. for single-threaded WASM targets).
#[cfg(feature = "send")]
pub trait MaybeSend: Send {}
#[cfg(feature = "send")]
impl<T: Send + ?Sized> MaybeSend for T {}

/// Marker trait equivalent to [`Send`] when the `send` feature is enabled, and unconditionally
/// implemented when `send` is disabled (e.g. for single-threaded WASM targets).
#[cfg(not(feature = "send"))]
pub trait MaybeSend {}
#[cfg(not(feature = "send"))]
impl<T: ?Sized> MaybeSend for T {}

/// Marker trait equivalent to [`Sync`] when the `send` feature is enabled, and unconditionally
/// implemented when `send` is disabled (e.g. for single-threaded WASM targets).
#[cfg(feature = "send")]
pub trait MaybeSync: Sync {}
#[cfg(feature = "send")]
impl<T: Sync + ?Sized> MaybeSync for T {}

/// Marker trait equivalent to [`Sync`] when the `send` feature is enabled, and unconditionally
/// implemented when `send` is disabled (e.g. for single-threaded WASM targets).
#[cfg(not(feature = "send"))]
pub trait MaybeSync {}
#[cfg(not(feature = "send"))]
impl<T: ?Sized> MaybeSync for T {}

/// Marker trait equivalent to `UnwindSafe` + `RefUnwindSafe` when the `send` feature is enabled,
/// and unconditionally implemented when `send` is disabled (e.g. for single-threaded WASM targets).
#[cfg(feature = "send")]
pub trait MaybeUnwindSafe: std::panic::UnwindSafe + std::panic::RefUnwindSafe {}
#[cfg(feature = "send")]
impl<T: std::panic::UnwindSafe + std::panic::RefUnwindSafe + ?Sized> MaybeUnwindSafe for T {}

/// Marker trait equivalent to `UnwindSafe` + `RefUnwindSafe` when the `send` feature is enabled,
/// and unconditionally implemented when `send` is disabled (e.g. for single-threaded WASM targets).
#[cfg(not(feature = "send"))]
pub trait MaybeUnwindSafe {}
#[cfg(not(feature = "send"))]
impl<T: ?Sized> MaybeUnwindSafe for T {}

pub use frunk::coproduct::{CNil, CoprodInjector, Coproduct};
pub use frunk::hlist::{HCons, HList, HNil};
pub use frunk::plucker::{Here, Plucker, There};
pub use frunk::to_ref::ToRef;
#[doc(hidden)]
pub use typenum;

// cargo doc --no-deps --package type_process_builder --features docs
/// View the diagrams
#[cfg(feature = "docs")]
#[doc = simple_mermaid::mermaid!("../doc/brrricks_app_session_flow.mmd")]
#[doc = simple_mermaid::mermaid!("../doc/process_builder_states.mmd")]
pub mod documentation_diagrams {}

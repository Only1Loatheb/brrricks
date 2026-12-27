//! Type-safe process modelling library with compile-time flow, parameter, and error invariants.
//!
//! # Overview
//!
//! A process is composed from typed steps defined in [`step`]:
//! - [`step::entry`] starts a [`builder::FlowingProcess`] with initial parameters.
//! - [`builder::FlowingProcess::then`] / [`builder::FlowingProcess::show`] append [`step::Operation`]
//!   and interactive [`step::Form`] steps.
//! - [`builder::FlowingProcess::split`] / [`builder::FlowingProcess::show_split`] branch into a
//!   [`builder::FinalizedSplit`], whose remaining cases are handled via [`builder::FinalizedSplit`]
//!   and [`builder::FlowingSplit`].
//! - [`builder::FlowingProcess::end`] / [`builder::FlowingProcess::show_end`] /
//!   [`builder::FlowingProcess::then_end`] terminate the flow (via [`step::Final`],
//!   [`step::FinalForm`], or a finalised sub-process) into a [`builder::FinalizedProcess`], which
//!   builds into a [`builder::RunnableProcess`].
//!
//! # Error Handling
//!
//! Step errors are accumulated and deduplicated at compile time into a
//! [`error_coproduct::NonEmptyErrorCoproduct`] (always including
//! [`builder::SerializationError`] and [`builder::InvalidStepIndexError`]). Execution returns a
//! type-erased [`builder::ProcessError`] that can be inspected with
//! [`builder::ProcessError::downcast_ref`], [`builder::ProcessError::downcast`],
//! [`builder::ProcessError::peel`] / [`builder::ProcessError::peel_last`], or exhaustively matched
//! with [`match_error!`].
//!
//! # Feature Flags
//!
//! - `send` *(enabled by default)*: requires `Send + Sync` on steps, parameters, messages, errors,
//!   and futures, and uses `anyhow::Error` for single-pointer [`builder::ProcessError`] storage.
//!   Disable with `default-features = false` for single-threaded targets such as
//!   `wasm32-unknown-unknown`.
//! - `create-back-token`: exposes `step::BackToken::create` for process runners that drive
//!   back-navigation.
//! - `docs`: renders architecture and state-machine Mermaid diagrams in rustdoc.

pub mod builder;
pub mod error_coproduct;
#[doc(hidden)]
pub mod frunk;
pub mod param_list;
pub mod step;

mod sealed {
  pub trait Sealed {}
}

/// Marker traits that conditionally require [`Send`] and [`Sync`] when the `send` feature is enabled.
#[doc(hidden)]
pub mod marker {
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
}

pub use frunk::coproduct::{CNil, CoprodInjector, Coproduct};
pub use frunk::hlist::{HCons, HList, HNil};
pub use frunk::to_ref::ToRef;
#[doc(hidden)]
pub use typenum;

// cargo doc --no-deps --package type_process_builder --features docs
/// View the diagrams
#[cfg(feature = "docs")]
#[doc = simple_mermaid::mermaid!("../doc/brrricks_app_session_flow.mmd")]
#[doc = simple_mermaid::mermaid!("../doc/process_builder_states.mmd")]
pub mod documentation_diagrams {}

//! Type-safe process modelling library with compile-time flow and parameter invariants.

pub mod builder;
pub mod error_coproduct;
pub mod frunk;
pub mod param_list;
pub mod step;

mod sealed {
  use crate::{CNil, Coproduct};

  pub trait Sealed {}

  /// Selects the payload type of [`crate::builder::ProcessError`].
  ///
  /// `CNil` is represented by [`core::convert::Infallible`] so that `ProcessError<CNil>` is
  /// uninhabited; non-empty error coproducts store a type-erased error.
  #[doc(hidden)]
  pub trait ErrorStorage {
    type Inner: Send + Sync + Unpin + 'static;

    fn store(err: anyhow::Error) -> Self::Inner;
    fn erase(inner: Self::Inner) -> anyhow::Error;
    fn borrow(inner: &Self::Inner) -> &anyhow::Error;
  }

  impl ErrorStorage for CNil {
    type Inner = core::convert::Infallible;

    #[allow(clippy::unreachable)]
    fn store(_err: anyhow::Error) -> Self::Inner {
      unreachable!("ProcessError<CNil> cannot store an error")
    }

    #[inline(always)]
    fn erase(inner: Self::Inner) -> anyhow::Error {
      match inner {}
    }

    #[inline(always)]
    fn borrow(inner: &Self::Inner) -> &anyhow::Error {
      match *inner {}
    }
  }

  impl<H, T> ErrorStorage for Coproduct<H, T> {
    type Inner = anyhow::Error;

    #[inline(always)]
    fn store(err: anyhow::Error) -> Self::Inner {
      err
    }

    #[inline(always)]
    fn erase(inner: Self::Inner) -> anyhow::Error {
      inner
    }

    #[inline(always)]
    fn borrow(inner: &Self::Inner) -> &anyhow::Error {
      inner
    }
  }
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

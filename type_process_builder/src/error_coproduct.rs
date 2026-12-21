use crate::error_coproduct::contains::CoprodContains;
use crate::{CNil, Coproduct, MaybeSend, MaybeSync};
use std::error::Error;
use typenum::{B0, Unsigned};

pub mod contains;
pub mod union;

/// Trait implemented by user-defined step error types so the builder can deduplicate errors
/// across a process using compile-time UIDs.
///
/// Use [`crate::impl_step_error!`] to implement this trait and check for duplicate UIDs at compile time.
/// `U0` and `U1` are reserved for built-in [`crate::builder::SerializationError`] and
/// [`crate::builder::InvalidStepIndexError`]; [`crate::impl_step_error!`] offsets user UIDs by `+2` automatically.
pub trait StepError: Error + MaybeSend + MaybeSync + 'static {
  type UID: Unsigned;
}

/// Macro to implement [`StepError`] for one or more error types.
///
/// Ensures that no duplicate [`Unsigned`] UIDs are passed within a single invocation at compile time.
///
/// # Usage:
/// ```
/// use type_process_builder::impl_step_error;
/// use typenum::{U0, U1};
///
/// #[derive(Debug, thiserror::Error)]
/// #[error("db error")]
/// struct DbError;
///
/// #[derive(Debug, thiserror::Error)]
/// #[error("network error")]
/// struct NetworkError;
///
/// impl_step_error! {
///   DbError => U0,
///   NetworkError => U1,
/// }
/// ```
///
/// Passing duplicate typenum UIDs within the same invocation results in a compile-time error:
/// ```compile_fail,E0119
/// use type_process_builder::impl_step_error;
/// use typenum::U0;
///
/// #[derive(Debug, thiserror::Error)]
/// #[error("err a")]
/// struct ErrA;
///
/// #[derive(Debug, thiserror::Error)]
/// #[error("err b")]
/// struct ErrB;
///
/// impl_step_error! {
///   ErrA => U0,
///   ErrB => U0,
/// }
/// ```
#[macro_export]
macro_rules! impl_step_error {
  ($type:ty, $uid:ty) => {
    impl $crate::error_coproduct::StepError for $type {
      type UID = <$uid as ::core::ops::Add<$crate::typenum::U2>>::Output;
    }
  };
  ($($type:ty => $uid:ty),* $(,)?) => {
    $(
      $crate::impl_step_error!($type, $uid);
    )*
    const _: () = {
      #[allow(dead_code)]
      trait DuplicateErrorUidInMacroInvocation {}
      $(
        impl DuplicateErrorUidInMacroInvocation for $uid {}
      )*
    };
  };
}

pub(crate) mod sealed {
  use super::{ErrorCoproduct, StepError};
  use crate::{CNil, Coproduct, MaybeSend, MaybeSync, MaybeUnwindSafe};
  use std::fmt::{self, Debug, Display, Formatter};

  pub trait Sealed {}
  impl Sealed for typenum::B0 {}

  #[cfg(feature = "send")]
  pub struct ErasedError(anyhow::Error);

  #[cfg(not(feature = "send"))]
  pub struct ErasedError(Box<dyn std::error::Error + 'static>);

  #[cfg(feature = "send")]
  impl ErasedError {
    #[inline(always)]
    pub fn new<E: StepError>(err: E) -> Self {
      Self(anyhow::Error::new(err))
    }

    #[inline(always)]
    pub fn downcast_ref<E: StepError>(&self) -> Option<&E> {
      self.0.downcast_ref::<E>()
    }

    #[inline(always)]
    pub fn downcast<E: StepError>(self) -> Result<E, Self> {
      self.0.downcast::<E>().map_err(Self)
    }
  }

  #[cfg(not(feature = "send"))]
  impl ErasedError {
    #[inline(always)]
    pub fn new<E: StepError>(err: E) -> Self {
      Self(Box::new(err))
    }

    #[inline(always)]
    pub fn downcast_ref<E: StepError>(&self) -> Option<&E> {
      self.0.downcast_ref::<E>()
    }

    #[inline(always)]
    pub fn downcast<E: StepError>(self) -> Result<E, Self> {
      match self.0.downcast::<E>() {
        Ok(err) => Ok(*err),
        Err(err) => Err(Self(err)),
      }
    }
  }

  impl Debug for ErasedError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
      Debug::fmt(&self.0, f)
    }
  }

  impl Display for ErasedError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
      Display::fmt(&self.0, f)
    }
  }

  impl std::error::Error for ErasedError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
      self.0.source()
    }
  }

  #[doc(hidden)]
  pub trait ErrorStorage {
    type Inner: MaybeSend + MaybeSync + MaybeUnwindSafe + Unpin + 'static;

    fn erase(inner: Self::Inner) -> ErasedError;
    fn borrow(inner: &Self::Inner) -> &ErasedError;
  }

  pub trait NonEmptyErrorStorage: ErrorStorage<Inner = ErasedError> {}

  impl<H, T> NonEmptyErrorStorage for Coproduct<H, T> {}

  impl ErrorStorage for CNil {
    type Inner = core::convert::Infallible;

    #[inline(always)]
    fn erase(inner: Self::Inner) -> ErasedError {
      match inner {}
    }

    #[inline(always)]
    fn borrow(inner: &Self::Inner) -> &ErasedError {
      match *inner {}
    }
  }

  impl<H, T> ErrorStorage for Coproduct<H, T> {
    type Inner = ErasedError;

    #[inline(always)]
    fn erase(inner: Self::Inner) -> ErasedError {
      inner
    }

    #[inline(always)]
    fn borrow(inner: &Self::Inner) -> &ErasedError {
      inner
    }
  }

  pub trait ConvertStepError {
    fn into_process_error<Target: ErrorCoproduct + NonEmptyErrorStorage>(self) -> crate::builder::ProcessError<Target>;
  }
}

#[diagnostic::on_unimplemented(
  message = "cannot include error: duplicate error UID for `{Err}` found in ErrorCoproduct",
  note = "Error `{Err}` appears multiple times in the error coproduct, or multiple errors share the same UID"
)]
pub trait PreventDuplicateErrorUidInCoproduct<Err>: sealed::Sealed {}

impl<Err> PreventDuplicateErrorUidInCoproduct<Err> for B0 {}

/// Sealed marker trait for a deduplicated [`Coproduct`] of [`StepError`]s (terminated by [`CNil`]).
pub trait ErrorCoproduct:
  crate::sealed::Sealed
  + crate::error_coproduct::sealed::ErrorStorage
  + sealed::ConvertStepError
  + MaybeSend
  + MaybeSync
  + 'static
{
}

impl sealed::ConvertStepError for CNil {
  #[inline(always)]
  fn into_process_error<Target: ErrorCoproduct + sealed::NonEmptyErrorStorage>(
    self,
  ) -> crate::builder::ProcessError<Target> {
    match self {}
  }
}

impl ErrorCoproduct for CNil {}

impl<Head: StepError, Tail: ErrorCoproduct + CoprodContains<Head>> sealed::ConvertStepError for Coproduct<Head, Tail>
where
  <Tail as CoprodContains<Head>>::IsContained: PreventDuplicateErrorUidInCoproduct<Head>,
{
  #[inline(always)]
  fn into_process_error<Target: ErrorCoproduct + sealed::NonEmptyErrorStorage>(
    self,
  ) -> crate::builder::ProcessError<Target> {
    match self {
      Coproduct::Inl(h) => crate::builder::ProcessError::from_concrete(h),
      Coproduct::Inr(t) => t.into_process_error(),
    }
  }
}

impl<Head: StepError, Tail: ErrorCoproduct + CoprodContains<Head>> ErrorCoproduct for Coproduct<Head, Tail> where
  <Tail as CoprodContains<Head>>::IsContained: PreventDuplicateErrorUidInCoproduct<Head>
{
}

/// Marker trait proving that [`ErrorCoproduct`] `Self` contains step error `E`.
pub trait ContainsError<E: StepError>: ErrorCoproduct + sealed::NonEmptyErrorStorage {}

impl<E: StepError, C: ErrorCoproduct + sealed::NonEmptyErrorStorage + CoprodContains<E, IsContained = typenum::B1>>
  ContainsError<E> for C
{
}

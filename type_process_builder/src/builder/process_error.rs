use crate::CNil;
use crate::builder::StepIndex;
use crate::error_coproduct::contains::CoprodContains;
use crate::error_coproduct::sealed::ErasedError;
use crate::error_coproduct::{
  ContainsError, ErrorCoproduct, NonEmptyErrorCoproduct, PreventDuplicateErrorUidInCoproduct, StepError,
};
use std::error::Error;
use std::fmt::{self, Debug, Display, Formatter};
use std::marker::PhantomData;

/// Failed to serialize or deserialize a [`crate::param_list::SessionContext`] or
/// [`crate::builder::FormContext`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SerializationError {
  /// Serialization failed (for example, output buffer full or unsupported type).
  Serialize(String),
  /// Deserialization failed because the input ended unexpectedly.
  UnexpectedEnd,
  /// Deserialization failed due to malformed or invalid data.
  InvalidData(String),
}

impl SerializationError {
  pub(crate) fn from_postcard(err: postcard::Error) -> Self {
    match err {
      postcard::Error::DeserializeUnexpectedEnd => Self::UnexpectedEnd,
      postcard::Error::WontImplement
      | postcard::Error::NotYetImplemented
      | postcard::Error::SerializeBufferFull
      | postcard::Error::SerializeSeqLengthUnknown
      | postcard::Error::SerdeSerCustom
      | postcard::Error::CollectStrError => Self::Serialize(err.to_string()),
      other => Self::InvalidData(other.to_string()),
    }
  }
}

impl Display for SerializationError {
  fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
    match self {
      Self::Serialize(msg) => write!(f, "failed to serialize process state: {msg}"),
      Self::UnexpectedEnd => f.write_str("failed to deserialize process state: unexpected end of input"),
      Self::InvalidData(msg) => write!(f, "failed to deserialize process state: {msg}"),
    }
  }
}

impl Error for SerializationError {}

impl StepError for SerializationError {
  type UID = typenum::U0;
}

/// The supplied [`crate::builder::PreviousRunYieldedAt`] does not match any valid resume point in
/// the process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidStepIndexError(pub StepIndex);

impl Display for InvalidStepIndexError {
  fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
    write!(f, "invalid step index: {}", self.0)
  }
}

impl Error for InvalidStepIndexError {}

impl StepError for InvalidStepIndexError {
  type UID = typenum::U1;
}

/// Library-level errors injected by [`crate::step::Entry`] and present in every process.
pub type LibraryErrors = crate::Coprod![SerializationError, InvalidStepIndexError];

/// Type-erased, pointer-sized error returned by process execution, tagged with the compile-time
/// [`NonEmptyErrorCoproduct`] `StepErrors` of all possible error types.
pub struct ProcessError<StepErrors: NonEmptyErrorCoproduct> {
  inner: ErasedError,
  _marker: PhantomData<fn() -> StepErrors>,
}

impl<StepErrors: NonEmptyErrorCoproduct> Debug for ProcessError<StepErrors> {
  fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
    Debug::fmt(&self.inner, f)
  }
}

impl<StepErrors: NonEmptyErrorCoproduct> Display for ProcessError<StepErrors> {
  fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
    Display::fmt(&self.inner, f)
  }
}

impl<StepErrors: NonEmptyErrorCoproduct> Error for ProcessError<StepErrors> {
  fn source(&self) -> Option<&(dyn Error + 'static)> {
    self.inner.source()
  }
}

impl<StepErrors: NonEmptyErrorCoproduct> ProcessError<StepErrors> {
  fn from_erased(inner: ErasedError) -> Self {
    Self { inner, _marker: PhantomData }
  }

  #[inline(always)]
  pub(crate) fn from_serialization(err: SerializationError) -> Self {
    Self::from_erased(ErasedError::new(err))
  }

  #[inline(always)]
  pub(crate) fn invalid_step_index(idx: StepIndex) -> Self {
    Self::from_erased(ErasedError::new(InvalidStepIndexError(idx)))
  }

  #[inline(always)]
  pub(crate) fn from_concrete<E: StepError>(err: E) -> Self {
    Self::from_erased(ErasedError::new(err))
  }

  #[inline(always)]
  pub(crate) fn from_step_error<E: ErrorCoproduct>(err: E) -> Self {
    err.into_process_error()
  }

  #[inline(always)]
  pub(crate) fn widen<NextErrors: NonEmptyErrorCoproduct>(self) -> ProcessError<NextErrors> {
    ProcessError::from_erased(self.inner)
  }

  /// Attempts to borrow this error as concrete type `E`.
  ///
  /// Only compiles when `E` is a member of `StepErrors`.
  #[must_use]
  pub fn downcast_ref<E: StepError>(&self) -> Option<&E>
  where
    StepErrors: ContainsError<E>,
  {
    self.inner.downcast_ref::<E>()
  }

  /// Attempts to take ownership of this error as concrete type `E`, returning `Err(self)` otherwise.
  ///
  /// Only compiles when `E` is a member of `StepErrors`.
  pub fn downcast<E: StepError>(self) -> Result<E, Self>
  where
    StepErrors: ContainsError<E>,
  {
    self.inner.downcast::<E>().map_err(Self::from_erased)
  }
}

impl<Head, Second, Rest> ProcessError<crate::Coproduct<Head, crate::Coproduct<Second, Rest>>>
where
  Head: StepError,
  crate::Coproduct<Second, Rest>: NonEmptyErrorCoproduct + CoprodContains<Head>,
  <crate::Coproduct<Second, Rest> as CoprodContains<Head>>::IsContained: PreventDuplicateErrorUidInCoproduct<Head>,
{
  /// Peels off the head error type `Head`, returning `Ok(Head)` if it matches or
  /// `Err(ProcessError<Coproduct<Second, Rest>>)` with the remaining possible error types.
  pub fn peel(self) -> Result<Head, ProcessError<crate::Coproduct<Second, Rest>>> {
    self.inner.downcast::<Head>().map_err(ProcessError::from_erased)
  }
}

impl<Head: StepError> ProcessError<crate::Coproduct<Head, CNil>> {
  /// Consumes the last remaining error type `Head`, returning `Err(self)` if the stored error
  /// does not match (which can only happen if the error-coproduct invariant is broken).
  ///
  /// Available only when exactly one error variant remains, so adding or removing error variants
  /// makes existing peeling chains fail to compile instead of silently falling into the `Err`
  /// branch.
  pub fn peel_last(self) -> Result<Head, Self> {
    self.inner.downcast::<Head>().map_err(Self::from_erased)
  }
}

/// Exhaustively matches a [`ProcessError`] by peeling each variant in order.
///
/// Each arm corresponds to one variant in the [`NonEmptyErrorCoproduct`] (in order, ending with
/// [`crate::builder::SerializationError`] and [`crate::builder::InvalidStepIndexError`]). Adding
/// or removing an error variant from the process causes a compile-time error.
///
/// # Example
/// ```
/// use type_process_builder::builder::{FinalizedProcess, FlowingProcess};
/// use type_process_builder::step::{Final, ProcessMessages, entry};
/// use type_process_builder::{Coprod, HNil, impl_step_error, match_error};
/// use typenum::U0;
///
/// #[derive(Debug)]
/// struct Messages;
/// impl ProcessMessages for Messages {
///   type FormMessage = String;
///   type FinalMessage = String;
/// }
///
/// #[derive(Debug, thiserror::Error)]
/// #[error("boom")]
/// struct BoomError;
///
/// impl_step_error!(BoomError, U0);
///
/// struct FailingFinal;
/// impl Final for FailingFinal {
///   type Consumes = HNil;
///   type FinalMessage = String;
///   type Error = Coprod![BoomError];
///
///   async fn handle(&self, _: HNil) -> Result<String, Self::Error> {
///     Err(type_process_builder::Coproduct::inject(BoomError))
///   }
/// }
///
/// # let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
/// # rt.block_on(async {
/// let process = entry::<HNil, Messages>().end(FailingFinal).build("demo", 0);
/// let err = process.start_run(HNil, None).await.unwrap_err();
///
/// let msg = match_error!(err, {
///   BoomError => "handled boom",
///   _ser => "serialization error",
///   _idx => "invalid step index",
/// });
/// assert_eq!(msg, "handled boom");
/// # });
/// ```
#[macro_export]
macro_rules! match_error {
  ($err:expr, { $pat:pat => $body:expr $(,)? }) => {
    match $err.peel_last() {
      ::core::result::Result::Ok($pat) => $body,
      ::core::result::Result::Err(rem) => ::core::panic!("unexpected remaining error: {rem}"),
    }
  };
  ($err:expr, { $pat:pat => $body:expr, $($rest:tt)+ }) => {
    match $err.peel() {
      ::core::result::Result::Ok($pat) => $body,
      ::core::result::Result::Err(rem) => $crate::match_error!(rem, { $($rest)+ }),
    }
  };
}

pub(crate) trait IntoProcessError<T>: Sized {
  fn into_process_err<Next: NonEmptyErrorCoproduct>(self) -> Result<T, ProcessError<Next>>;
}

impl<T, E: NonEmptyErrorCoproduct> IntoProcessError<T> for Result<T, ProcessError<E>> {
  #[inline(always)]
  fn into_process_err<Next: NonEmptyErrorCoproduct>(self) -> Result<T, ProcessError<Next>> {
    self.map_err(ProcessError::widen)
  }
}

impl<T, E: ErrorCoproduct> IntoProcessError<T> for Result<T, E> {
  #[inline(always)]
  fn into_process_err<Next: NonEmptyErrorCoproduct>(self) -> Result<T, ProcessError<Next>> {
    self.map_err(ProcessError::from_step_error)
  }
}

impl<T> IntoProcessError<T> for Result<T, SerializationError> {
  #[inline(always)]
  fn into_process_err<Next: NonEmptyErrorCoproduct>(self) -> Result<T, ProcessError<Next>> {
    self.map_err(ProcessError::from_serialization)
  }
}

impl<T> IntoProcessError<T> for Result<T, postcard::Error> {
  #[inline(always)]
  fn into_process_err<Next: NonEmptyErrorCoproduct>(self) -> Result<T, ProcessError<Next>> {
    self.map_err(|err| ProcessError::from_serialization(SerializationError::from_postcard(err)))
  }
}

#[cfg(test)]
mod tests {
  use super::{IntoProcessError, LibraryErrors, ProcessError, SerializationError, StepError};
  use crate::{CNil, Coproduct};
  use std::error::Error;
  use std::fmt::{self, Display, Formatter};

  #[derive(Debug)]
  struct HeadError;

  #[derive(Debug)]
  struct OtherError;

  impl Display for HeadError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
      f.write_str("head error")
    }
  }

  impl Display for OtherError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
      f.write_str("other error")
    }
  }

  impl Error for HeadError {}

  impl Error for OtherError {}

  impl StepError for HeadError {
    type UID = typenum::U0;
  }

  impl StepError for OtherError {
    type UID = typenum::U1;
  }

  #[test]
  fn test_postcard_error_into_process_error() {
    let result =
      Result::<(), postcard::Error>::Err(postcard::Error::DeserializeUnexpectedEnd).into_process_err::<LibraryErrors>();
    let err = result.err();
    assert_eq!(
      err.as_ref().and_then(|err| err.downcast_ref::<SerializationError>()),
      Some(&SerializationError::UnexpectedEnd)
    );
  }

  #[test]
  fn test_peel_last_invariant_mismatch_returns_original_error() {
    assert_eq!(HeadError.to_string(), "head error");
    assert_eq!(OtherError.to_string(), "other error");
    let err = ProcessError::<Coproduct<HeadError, CNil>>::from_concrete(OtherError);
    assert_eq!(err.peel_last().err().map(|remaining| remaining.to_string()), Some(String::from("other error")));
  }

  #[cfg(feature = "send")]
  #[test]
  fn test_process_error_unwind_safe() {
    fn assert_unwind<T: std::panic::UnwindSafe + std::panic::RefUnwindSafe>() {}
    fn generic<E: crate::error_coproduct::NonEmptyErrorCoproduct>() {
      assert_unwind::<ProcessError<E>>();
    }
    generic::<LibraryErrors>();
    assert_unwind::<ProcessError<LibraryErrors>>();
  }

  #[test]
  fn test_serialization_error_from_postcard_and_display() {
    assert_eq!(
      SerializationError::from_postcard(postcard::Error::DeserializeUnexpectedEnd),
      SerializationError::UnexpectedEnd
    );
    assert_eq!(
      SerializationError::UnexpectedEnd.to_string(),
      "failed to deserialize process state: unexpected end of input"
    );

    let ser = SerializationError::from_postcard(postcard::Error::SerializeBufferFull);
    assert!(matches!(ser, SerializationError::Serialize(_)));
    assert!(ser.to_string().starts_with("failed to serialize process state: "));

    let de = SerializationError::from_postcard(postcard::Error::DeserializeBadVarint);
    assert!(matches!(de, SerializationError::InvalidData(_)));
    assert!(de.to_string().starts_with("failed to deserialize process state: "));
  }
}

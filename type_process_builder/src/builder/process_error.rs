use crate::CNil;
use crate::builder::StepIndex;
use crate::error_coproduct::contains::CoprodContains;
use crate::error_coproduct::sealed::{ErasedError, ErrorStorage, NonEmptyErrorStorage};
use crate::error_coproduct::{ContainsError, ErrorCoproduct, PreventDuplicateErrorUidInCoproduct, StepError};
use std::error::Error;
use std::fmt::{self, Debug, Display, Formatter};

/// Failed to serialize or deserialize a [`crate::builder::SessionContext`] or
/// [`crate::builder::FormContext`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SerializationError {
  WontImplement,
  NotYetImplemented,
  SerializeBufferFull,
  SerializeSeqLengthUnknown,
  DeserializeUnexpectedEnd,
  DeserializeBadVarint,
  DeserializeBadBool,
  DeserializeBadChar,
  DeserializeBadUtf8,
  DeserializeBadOption,
  DeserializeBadEnum,
  DeserializeBadEncoding,
  DeserializeBadCrc,
  SerdeSerCustom,
  SerdeDeCustom,
  CollectStrError,
  Other(String),
}

#[cfg_attr(coverage_nightly, coverage(off))]
impl SerializationError {
  pub(crate) fn from_postcard(err: postcard::Error) -> Self {
    match err {
      postcard::Error::WontImplement => Self::WontImplement,
      postcard::Error::NotYetImplemented => Self::NotYetImplemented,
      postcard::Error::SerializeBufferFull => Self::SerializeBufferFull,
      postcard::Error::SerializeSeqLengthUnknown => Self::SerializeSeqLengthUnknown,
      postcard::Error::DeserializeUnexpectedEnd => Self::DeserializeUnexpectedEnd,
      postcard::Error::DeserializeBadVarint => Self::DeserializeBadVarint,
      postcard::Error::DeserializeBadBool => Self::DeserializeBadBool,
      postcard::Error::DeserializeBadChar => Self::DeserializeBadChar,
      postcard::Error::DeserializeBadUtf8 => Self::DeserializeBadUtf8,
      postcard::Error::DeserializeBadOption => Self::DeserializeBadOption,
      postcard::Error::DeserializeBadEnum => Self::DeserializeBadEnum,
      postcard::Error::DeserializeBadEncoding => Self::DeserializeBadEncoding,
      postcard::Error::DeserializeBadCrc => Self::DeserializeBadCrc,
      postcard::Error::SerdeSerCustom => Self::SerdeSerCustom,
      postcard::Error::SerdeDeCustom => Self::SerdeDeCustom,
      postcard::Error::CollectStrError => Self::CollectStrError,
      other => Self::Other(other.to_string()),
    }
  }
}

impl Display for SerializationError {
  fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
    let detail = match self {
      Self::WontImplement => "unsupported feature",
      Self::NotYetImplemented => "not yet implemented",
      Self::SerializeBufferFull => "serialize buffer is full",
      Self::SerializeSeqLengthUnknown => "sequence length must be known",
      Self::DeserializeUnexpectedEnd => "unexpected end of buffer",
      Self::DeserializeBadVarint => "bad varint",
      Self::DeserializeBadBool => "bad bool discriminant",
      Self::DeserializeBadChar => "invalid unicode char",
      Self::DeserializeBadUtf8 => "invalid utf-8",
      Self::DeserializeBadOption => "bad option discriminant",
      Self::DeserializeBadEnum => "bad enum discriminant",
      Self::DeserializeBadEncoding => "bad encoding",
      Self::DeserializeBadCrc => "bad CRC",
      Self::SerdeSerCustom => "serde serialization error",
      Self::SerdeDeCustom => "serde deserialization error",
      Self::CollectStrError => "collect_str error",
      Self::Other(msg) => msg.as_str(),
    };
    write!(f, "failed to serialize or deserialize process state: {detail}")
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

/// Type-erased error returned by process execution, tagged with the compile-time
/// [`ErrorCoproduct`] `StepErrors` of all possible error types.
///
/// Non-empty coproducts store a pointer-sized type-erased error; [`ProcessError<CNil>`] stores
/// [`core::convert::Infallible`] and is therefore uninhabited and zero-sized.
pub struct ProcessError<StepErrors: ErrorCoproduct> {
  inner: <StepErrors as ErrorStorage>::Inner,
}

impl<StepErrors: ErrorCoproduct> Debug for ProcessError<StepErrors> {
  fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
    Debug::fmt(<StepErrors as ErrorStorage>::borrow(&self.inner), f)
  }
}

impl<StepErrors: ErrorCoproduct> Display for ProcessError<StepErrors> {
  fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
    Display::fmt(<StepErrors as ErrorStorage>::borrow(&self.inner), f)
  }
}

impl<StepErrors: ErrorCoproduct> Error for ProcessError<StepErrors> {
  fn source(&self) -> Option<&(dyn Error + 'static)> {
    <StepErrors as ErrorStorage>::borrow(&self.inner).source()
  }
}

impl<StepErrors: ErrorCoproduct> ProcessError<StepErrors> {
  #[inline(always)]
  pub(crate) fn widen<NextErrors: ErrorCoproduct + NonEmptyErrorStorage>(self) -> ProcessError<NextErrors> {
    ProcessError { inner: <StepErrors as ErrorStorage>::erase(self.inner) }
  }

  /// Attempts to borrow this error as concrete type `E`.
  ///
  /// Only compiles when `E` is a member of `StepErrors`.
  #[must_use]
  pub fn downcast_ref<E: StepError>(&self) -> Option<&E>
  where
    StepErrors: ContainsError<E>,
  {
    <StepErrors as ErrorStorage>::borrow(&self.inner).downcast_ref::<E>()
  }
}

impl<StepErrors: ErrorCoproduct + NonEmptyErrorStorage> ProcessError<StepErrors> {
  fn from_erased(err: ErasedError) -> Self {
    Self { inner: err }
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

  /// Attempts to take ownership of this error as concrete type `E`, returning `Err(self)` otherwise.
  ///
  /// Only compiles when `E` is a member of `StepErrors`.
  pub fn downcast<E: StepError>(self) -> Result<E, Self>
  where
    StepErrors: ContainsError<E>,
  {
    <StepErrors as ErrorStorage>::erase(self.inner).downcast::<E>().map_err(Self::from_erased)
  }
}

impl<Head, Second, Rest> ProcessError<crate::Coproduct<Head, crate::Coproduct<Second, Rest>>>
where
  Head: StepError,
  crate::Coproduct<Second, Rest>: ErrorCoproduct + NonEmptyErrorStorage + CoprodContains<Head>,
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
    self.inner.downcast::<Head>().map_err(|inner| Self { inner })
  }
}

pub(crate) trait IntoProcessError<T>: Sized {
  fn into_process_err<Next: ErrorCoproduct + NonEmptyErrorStorage>(self) -> Result<T, ProcessError<Next>>;
}

impl<T, E: ErrorCoproduct> IntoProcessError<T> for Result<T, ProcessError<E>> {
  #[inline(always)]
  fn into_process_err<Next: ErrorCoproduct + NonEmptyErrorStorage>(self) -> Result<T, ProcessError<Next>> {
    self.map_err(ProcessError::widen)
  }
}

impl<T, E: ErrorCoproduct> IntoProcessError<T> for Result<T, E> {
  #[inline(always)]
  fn into_process_err<Next: ErrorCoproduct + NonEmptyErrorStorage>(self) -> Result<T, ProcessError<Next>> {
    self.map_err(ProcessError::from_step_error)
  }
}

impl<T> IntoProcessError<T> for Result<T, SerializationError> {
  #[inline(always)]
  fn into_process_err<Next: ErrorCoproduct + NonEmptyErrorStorage>(self) -> Result<T, ProcessError<Next>> {
    self.map_err(ProcessError::from_serialization)
  }
}

impl<T> IntoProcessError<T> for Result<T, postcard::Error> {
  #[inline(always)]
  fn into_process_err<Next: ErrorCoproduct + NonEmptyErrorStorage>(self) -> Result<T, ProcessError<Next>> {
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
      Some(&SerializationError::DeserializeUnexpectedEnd)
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
    fn generic<E: crate::error_coproduct::ErrorCoproduct>() {
      assert_unwind::<ProcessError<E>>();
    }
    generic::<LibraryErrors>();
    assert_unwind::<ProcessError<LibraryErrors>>();
  }

  #[test]
  fn test_serialization_error_from_postcard_and_display() {
    let postcard_errors = [
      postcard::Error::WontImplement,
      postcard::Error::NotYetImplemented,
      postcard::Error::SerializeBufferFull,
      postcard::Error::SerializeSeqLengthUnknown,
      postcard::Error::DeserializeUnexpectedEnd,
      postcard::Error::DeserializeBadVarint,
      postcard::Error::DeserializeBadBool,
      postcard::Error::DeserializeBadChar,
      postcard::Error::DeserializeBadUtf8,
      postcard::Error::DeserializeBadOption,
      postcard::Error::DeserializeBadEnum,
      postcard::Error::DeserializeBadEncoding,
      postcard::Error::DeserializeBadCrc,
      postcard::Error::SerdeSerCustom,
      postcard::Error::SerdeDeCustom,
      postcard::Error::CollectStrError,
    ];
    for err in postcard_errors {
      let ser_err = SerializationError::from_postcard(err);
      assert!(ser_err.to_string().starts_with("failed to serialize or deserialize process state: "));
    }
    let other = SerializationError::Other("custom".to_string());
    assert_eq!(other.to_string(), "failed to serialize or deserialize process state: custom");
  }
}

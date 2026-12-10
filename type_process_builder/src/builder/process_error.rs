use crate::CNil;
use crate::builder::StepIndex;
use crate::error_coproduct::contains::CoprodContains;
use crate::error_coproduct::{
  ContainsError, ErrorCoproduct, ErrorPlucker, PreventDuplicateErrorUidInCoproduct, StepError,
};
use std::error::Error;
use std::fmt::{self, Debug, Display, Formatter};
use std::marker::PhantomData;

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

struct ProcessErrorInner {
  inner: anyhow::Error,
  contexts: Vec<String>,
}

/// Type-erased, constant-size error returned by process execution, tagged with the
/// compile-time [`ErrorCoproduct`] `StepErrors` of all possible error types.
pub struct ProcessError<StepErrors: ErrorCoproduct> {
  boxed: Box<ProcessErrorInner>,
  _marker: PhantomData<StepErrors>,
}

impl<StepErrors: ErrorCoproduct> Debug for ProcessError<StepErrors> {
  fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
    if self.boxed.contexts.is_empty() {
      return Debug::fmt(&self.boxed.inner, f);
    }
    let mut rev = self.boxed.contexts.iter().rev();
    if let Some(outer) = rev.next() {
      writeln!(f, "{outer}")?;
    }
    writeln!(f, "\nCaused by:")?;
    let mut idx = 0usize;
    for ctx in rev {
      writeln!(f, "    {idx}: {ctx}")?;
      idx += 1;
    }
    for cause in self.boxed.inner.chain() {
      writeln!(f, "    {idx}: {cause}")?;
      idx += 1;
    }
    Ok(())
  }
}

impl<StepErrors: ErrorCoproduct> Display for ProcessError<StepErrors> {
  fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
    for ctx in self.boxed.contexts.iter().rev() {
      write!(f, "{ctx}: ")?;
    }
    Display::fmt(&self.boxed.inner, f)
  }
}

impl<StepErrors: ErrorCoproduct> Error for ProcessError<StepErrors> {
  fn source(&self) -> Option<&(dyn Error + 'static)> {
    self.boxed.inner.source()
  }
}

impl<StepErrors: ErrorCoproduct> ProcessError<StepErrors> {
  #[inline(always)]
  pub(crate) fn from_serialization(err: SerializationError) -> Self {
    Self { boxed: Box::new(ProcessErrorInner { inner: anyhow::Error::new(err), contexts: Vec::new() }), _marker: PhantomData }
  }

  #[inline(always)]
  pub(crate) fn invalid_step_index(idx: StepIndex) -> Self {
    Self {
      boxed: Box::new(ProcessErrorInner { inner: anyhow::Error::new(InvalidStepIndexError(idx)), contexts: Vec::new() }),
      _marker: PhantomData,
    }
  }

  #[inline(always)]
  pub(crate) fn from_concrete<E: StepError>(err: E) -> Self {
    Self { boxed: Box::new(ProcessErrorInner { inner: anyhow::Error::new(err), contexts: Vec::new() }), _marker: PhantomData }
  }

  #[inline(always)]
  pub(crate) fn from_step_error<E: ErrorCoproduct>(err: E) -> Self {
    err.into_process_error()
  }

  #[inline(always)]
  pub(crate) fn widen<NextErrors: ErrorCoproduct>(self) -> ProcessError<NextErrors> {
    ProcessError { boxed: self.boxed, _marker: PhantomData }
  }

  /// Attaches a human-readable context message to this error without obscuring the underlying
  /// concrete error type from [`downcast_ref`](Self::downcast_ref), [`downcast`](Self::downcast),
  /// [`peel`](Self::peel), or [`pluck`](Self::pluck).
  #[must_use]
  pub fn context<C: Display>(mut self, context: C) -> Self {
    self.boxed.contexts.push(context.to_string());
    self
  }

  /// Lazily attaches a human-readable context message to this error.
  #[must_use]
  pub fn with_context<C: Display, F: FnOnce() -> C>(mut self, f: F) -> Self {
    self.boxed.contexts.push(f().to_string());
    self
  }

  /// Returns all context messages attached to this error, in the order they were added.
  #[must_use]
  pub fn contexts(&self) -> &[String] {
    &self.boxed.contexts
  }

  /// Attempts to borrow this error as concrete type `E`.
  ///
  /// Only compiles when `E` is a member of `StepErrors`.
  #[must_use]
  pub fn downcast_ref<E: StepError>(&self) -> Option<&E>
  where
    StepErrors: ContainsError<E>,
  {
    self.boxed.inner.downcast_ref::<E>()
  }

  /// Attempts to take ownership of this error as concrete type `E`, returning `Err(self)` otherwise.
  ///
  /// Only compiles when `E` is a member of `StepErrors`.
  pub fn downcast<E: StepError>(self) -> Result<E, Self>
  where
    StepErrors: ContainsError<E>,
  {
    let inner_box = self.boxed;
    let contexts = inner_box.contexts;
    inner_box.inner.downcast::<E>().map_err(|inner| Self {
      boxed: Box::new(ProcessErrorInner { inner, contexts }),
      _marker: PhantomData,
    })
  }

  /// Extracts concrete error `E` from any position in `StepErrors`, returning `Ok(E)` if it
  /// matches or `Err(ProcessError<Remainder>)` with `E` removed from the type-level error set.
  pub fn pluck<E: StepError, Index>(self) -> Result<E, ProcessError<StepErrors::Remainder>>
  where
    StepErrors: ErrorPlucker<E, Index>,
  {
    let inner_box = self.boxed;
    let contexts = inner_box.contexts;
    inner_box.inner.downcast::<E>().map_err(|inner| ProcessError {
      boxed: Box::new(ProcessErrorInner { inner, contexts }),
      _marker: PhantomData,
    })
  }
}

impl<Head: StepError, Tail: ErrorCoproduct + CoprodContains<Head>> ProcessError<crate::Coproduct<Head, Tail>>
where
  <Tail as CoprodContains<Head>>::IsContained: PreventDuplicateErrorUidInCoproduct<Head>,
{
  /// Peels off the head error type `Head`, returning `Ok(Head)` if it matches or
  /// `Err(ProcessError<Tail>)` with the remaining possible error types.
  pub fn peel(self) -> Result<Head, ProcessError<Tail>> {
    let inner_box = self.boxed;
    let contexts = inner_box.contexts;
    inner_box.inner.downcast::<Head>().map_err(|inner| ProcessError {
      boxed: Box::new(ProcessErrorInner { inner, contexts }),
      _marker: PhantomData,
    })
  }
}

/// Extension trait for attaching context to `Result<T, ProcessError<E>>` values.
pub trait ProcessErrorContext<T, E: ErrorCoproduct>: crate::sealed::Sealed {
  /// Wraps the error value with additional context if `Err`.
  fn context<C: Display>(self, context: C) -> Result<T, ProcessError<E>>;

  /// Lazily wraps the error value with additional context if `Err`.
  fn with_context<C: Display, F: FnOnce() -> C>(self, f: F) -> Result<T, ProcessError<E>>;
}

impl<T, E: ErrorCoproduct> crate::sealed::Sealed for Result<T, ProcessError<E>> {}

impl<T, E: ErrorCoproduct> ProcessErrorContext<T, E> for Result<T, ProcessError<E>> {
  #[inline(always)]
  fn context<C: Display>(self, context: C) -> Result<T, ProcessError<E>> {
    self.map_err(|err| err.context(context))
  }

  #[inline(always)]
  fn with_context<C: Display, F: FnOnce() -> C>(self, f: F) -> Result<T, ProcessError<E>> {
    self.map_err(|err| err.with_context(f))
  }
}

/// Exhaustively (or partially, with a trailing `_` arm) matches a [`ProcessError`] by concrete
/// error type in any order.
///
/// Each arm has the form `ErrorType as pattern => expr`. If no trailing `_ => expr` (or
/// `_ as remaining => expr`) arm is provided, the compiler enforces that every error in the
/// process's [`ErrorCoproduct`] is handled.
///
/// # Example
/// ```ignore
/// let db = match_process_error!(err, {
///   DbError as db => db,
///   NetworkError as _ => return Err("network"),
///   SerializationError as ser => panic!("ser: {ser}"),
///   InvalidStepIndexError as idx => panic!("idx: {idx}"),
/// });
/// ```
#[macro_export]
macro_rules! match_process_error {
  ($err:expr, { $($arms:tt)* }) => {{
    let __process_error = $err;
    $crate::match_process_error!(@arms __process_error, $($arms)*)
  }};
  (@arms $err:ident, _ => $body:expr $(,)?) => {{
    let _ = $err;
    $body
  }};
  (@arms $err:ident, _ as $pat:pat => $body:expr $(,)?) => {{
    let $pat = $err;
    $body
  }};
  (@arms $err:ident $(,)?) => {
    $err.absurd()
  };
  (@arms $err:ident, $ty:ty as $pat:pat => $body:expr, $($rest:tt)*) => {
    match $err.pluck::<$ty, _>() {
      ::core::result::Result::Ok($pat) => $body,
      ::core::result::Result::Err(__remaining) => $crate::match_process_error!(@arms __remaining, $($rest)*),
    }
  };
  (@arms $err:ident, $ty:ty as $pat:pat => $body:expr) => {
    match $err.pluck::<$ty, _>() {
      ::core::result::Result::Ok($pat) => $body,
      ::core::result::Result::Err(__remaining) => __remaining.absurd(),
    }
  };
}

impl ProcessError<CNil> {
  /// Proves at compile time that all error variants have been exhaustively handled.
  ///
  /// Because `ProcessError<CNil>` cannot be constructed, reaching this method means every
  /// possible error in the process's [`ErrorCoproduct`] has been peeled off. If a new error
  /// is added to or removed from the process, the compiler will reject the caller's code.
  #[allow(clippy::unreachable)]
  pub fn absurd(self) -> ! {
    unreachable!("ProcessError<CNil> is uninhabited: {}", self.boxed.inner)
  }
}

pub(crate) trait IntoProcessError<T>: Sized {
  fn into_process_err<Next: ErrorCoproduct>(self) -> Result<T, ProcessError<Next>>;
}

impl<T, E: ErrorCoproduct> IntoProcessError<T> for Result<T, ProcessError<E>> {
  #[inline(always)]
  fn into_process_err<Next: ErrorCoproduct>(self) -> Result<T, ProcessError<Next>> {
    self.map_err(ProcessError::widen)
  }
}

impl<T, E: ErrorCoproduct> IntoProcessError<T> for Result<T, E> {
  #[inline(always)]
  fn into_process_err<Next: ErrorCoproduct>(self) -> Result<T, ProcessError<Next>> {
    self.map_err(ProcessError::from_step_error)
  }
}

impl<T> IntoProcessError<T> for Result<T, SerializationError> {
  #[inline(always)]
  fn into_process_err<Next: ErrorCoproduct>(self) -> Result<T, ProcessError<Next>> {
    self.map_err(ProcessError::from_serialization)
  }
}

impl<T> IntoProcessError<T> for Result<T, postcard::Error> {
  #[inline(always)]
  fn into_process_err<Next: ErrorCoproduct>(self) -> Result<T, ProcessError<Next>> {
    self.map_err(|err| ProcessError::from_serialization(SerializationError::from_postcard(err)))
  }
}

#[cfg(test)]
mod tests {
  use super::SerializationError;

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

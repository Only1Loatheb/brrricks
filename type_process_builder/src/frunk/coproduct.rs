use crate::frunk::plucker::{Here, There};

/// Enum type representing a Coproduct (ad-hoc sum type).
#[derive(PartialEq, Debug, Eq, Clone, Copy, PartialOrd, Ord, Hash)]
pub enum Coproduct<H, T> {
  Inl(H),
  Inr(T),
}

/// Empty enum for terminating a Coproduct type signature.
#[derive(PartialEq, Debug, Eq, Clone, Copy, PartialOrd, Ord, Hash)]
pub enum CNil {}

impl crate::sealed::Sealed for CNil {}

/// Trait for injecting a value into a Coproduct by type.
#[diagnostic::on_unimplemented(
  message = "cannot inject `{InjectType}` into error coproduct `{Self}`",
  note = "If merging step errors across steps, ensure `{InjectType}` does not share the same `StepError::UID` with a different error type"
)]
pub trait CoprodInjector<InjectType, Index>: crate::sealed::Sealed {
  fn inject(to_insert: InjectType) -> Self;
}

impl<H, T> crate::sealed::Sealed for Coproduct<H, T> {}

impl<I, Tail> CoprodInjector<I, Here> for Coproduct<I, Tail> {
  #[inline(always)]
  fn inject(to_insert: I) -> Self {
    Coproduct::Inl(to_insert)
  }
}

impl<Head, I, Tail, TailIndex> CoprodInjector<I, There<TailIndex>> for Coproduct<Head, Tail>
where
  Tail: CoprodInjector<I, TailIndex>,
{
  #[inline(always)]
  fn inject(to_insert: I) -> Self {
    let tail_inserted = <Tail as CoprodInjector<I, TailIndex>>::inject(to_insert);
    Coproduct::Inr(tail_inserted)
  }
}

impl<Head, Tail> Coproduct<Head, Tail> {
  #[inline(always)]
  pub fn inject<T, Index>(to_insert: T) -> Self
  where
    Self: CoprodInjector<T, Index>,
  {
    CoprodInjector::inject(to_insert)
  }
}

impl<Tag, Head, Tail> Coproduct<(Tag, Head), Tail> {
  /// Drops the tag of the head variant.
  #[inline(always)]
  pub(crate) fn untag_head(self) -> Coproduct<Head, Tail> {
    match self {
      Coproduct::Inl((_, head)) => Coproduct::Inl(head),
      Coproduct::Inr(tail) => Coproduct::Inr(tail),
    }
  }
}

/// Type macro for creating `Coproduct` type signatures.
#[macro_export]
macro_rules! Coprod {
  () => { $crate::frunk::coproduct::CNil };
  (...$Rest:ty) => { $Rest };
  ($A:ty) => { $crate::Coprod![$A,] };
  ($A:ty, $($tok:tt)*) => {
    $crate::frunk::coproduct::Coproduct<$A, $crate::Coprod![$($tok)*]>
  };
}

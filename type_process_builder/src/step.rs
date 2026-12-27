use crate::error_coproduct::ErrorCoproduct;
use crate::frunk::coproduct::Coproduct;
use crate::frunk::to_ref::ToRef;
use crate::marker::{MaybeSend, MaybeSync};
use crate::param_list::ParamList;
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::future::Future;
use std::marker::PhantomData;

pub trait ProcessMessages: MaybeSend + MaybeSync {
  type FormMessage: MaybeSend + MaybeSync;
  type FinalMessage: MaybeSend + MaybeSync;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry<Produces: ParamList, Messages: ProcessMessages> {
  pub(crate) phantom_data: PhantomData<(Produces, Messages)>,
}

#[must_use]
pub const fn entry<Produces: ParamList, Messages: ProcessMessages>() -> Entry<Produces, Messages> {
  Entry { phantom_data: PhantomData }
}

#[must_use]
#[derive(Debug, PartialEq, Eq)]
pub enum OperationOutcome<Produced, FinalMessage: MaybeSend + MaybeSync> {
  Successful(Produced),
  Finish(FinalMessage),
}

pub trait Operation: MaybeSend + MaybeSync {
  type Consumes: ParamList + for<'a> ToRef<'a>;
  type Produces: ParamList;
  type FinalMessage: MaybeSend + MaybeSync;
  type Error: ErrorCoproduct;
  fn handle(
    &self,
    consumes: <Self::Consumes as ToRef<'_>>::Ref,
  ) -> impl Future<Output = Result<OperationOutcome<Self::Produces, Self::FinalMessage>, Self::Error>> + MaybeSend;
}

/// Capability token passed to [`Form`] and [`FormSplitter`] steps when back-navigation is available
/// (i.e. `None` on the first interactive step, `Some(BackToken)` on subsequent steps).
///
/// Kept as a runtime token rather than encoded in the type system so processes composed dynamically
/// (e.g. in a GUI editor) can also support back-navigation.
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackToken(pub(crate) ());

impl BackToken {
  /// Creates a [`BackToken`] that enables `InputValidation::Back` in form steps.
  ///
  /// Intended for crates that drive back-navigation (e.g. process runners).
  #[cfg(feature = "create-back-token")]
  pub const fn create() -> Self {
    Self(())
  }
}

#[must_use]
#[derive(Debug, PartialEq, Eq)]
pub enum InputValidation<Produced, Messages: ProcessMessages, FormContext> {
  Successful(Produced),
  Retry(Messages::FormMessage, FormContext),
  Finish(Messages::FinalMessage),
  Back(BackToken),
}

#[must_use]
#[derive(Debug, PartialEq, Eq)]
pub struct FormWithContext<FormMessage, FormContext>(pub FormMessage, pub FormContext);

pub trait Form: MaybeSend + MaybeSync {
  type CreateFormConsumes: ParamList + for<'a> ToRef<'a>;
  type ValidateInputConsumes: ParamList + for<'a> ToRef<'a>;
  type Produces: ParamList;
  type Context: Serialize + DeserializeOwned;
  type Messages: ProcessMessages;
  type Error: ErrorCoproduct;
  fn create_form(
    &self,
    consumes: <Self::CreateFormConsumes as ToRef<'_>>::Ref,
    back_token: Option<BackToken>,
  ) -> impl Future<
    Output = Result<FormWithContext<<Self::Messages as ProcessMessages>::FormMessage, Self::Context>, Self::Error>,
  > + MaybeSend;
  fn handle_input(
    &self,
    consumes: <Self::ValidateInputConsumes as ToRef<'_>>::Ref,
    user_input: &str,
    form_context: Self::Context,
    back_token: Option<BackToken>,
  ) -> impl Future<Output = Result<InputValidation<Self::Produces, Self::Messages, Self::Context>, Self::Error>> + MaybeSend;
}

pub trait SplitterOutput: crate::sealed::Sealed + MaybeSend + MaybeSync {}
impl<
  FirstTag: MaybeSend + MaybeSync,
  FirstCase: ParamList,
  SecondTag: MaybeSend + MaybeSync,
  SecondCase: ParamList,
  OtherCases: MaybeSend + MaybeSync,
> SplitterOutput for Coproduct<(FirstTag, FirstCase), Coproduct<(SecondTag, SecondCase), OtherCases>>
{
}

/// Works with at least two cases.
/// If you want single option form, just produce link form with a single link using Form step
pub trait Splitter: MaybeSend + MaybeSync {
  type Consumes: ParamList + for<'a> ToRef<'a>;
  type Produces: SplitterOutput;
  type Error: ErrorCoproduct;
  fn handle(
    &self,
    consumes: <Self::Consumes as ToRef<'_>>::Ref,
  ) -> impl Future<Output = Result<Self::Produces, Self::Error>> + MaybeSend;
}

/// Works with at least two cases.
/// Just produce link form with a single link using Form step
pub trait FormSplitter: MaybeSend + MaybeSync {
  type CreateFormConsumes: ParamList + for<'a> ToRef<'a>;
  type ValidateInputConsumes: ParamList + for<'a> ToRef<'a>;
  type Produces: SplitterOutput;
  type Context: Serialize + DeserializeOwned;
  type Messages: ProcessMessages;
  type Error: ErrorCoproduct;
  fn create_form(
    &self,
    consumes: <Self::CreateFormConsumes as ToRef<'_>>::Ref,
    back_token: Option<BackToken>,
  ) -> impl Future<
    Output = Result<FormWithContext<<Self::Messages as ProcessMessages>::FormMessage, Self::Context>, Self::Error>,
  > + MaybeSend;
  fn handle_input(
    &self,
    consumes: <Self::ValidateInputConsumes as ToRef<'_>>::Ref,
    user_input: &str,
    form_context: Self::Context,
    back_token: Option<BackToken>,
  ) -> impl Future<Output = Result<InputValidation<Self::Produces, Self::Messages, Self::Context>, Self::Error>> + MaybeSend;
}

pub trait Final: MaybeSend + MaybeSync {
  type Consumes: ParamList;
  type FinalMessage: MaybeSend + MaybeSync;
  type Error: ErrorCoproduct;
  fn handle(
    &self,
    consumes: Self::Consumes,
  ) -> impl Future<Output = Result<Self::FinalMessage, Self::Error>> + MaybeSend;
}

#[must_use]
#[derive(Debug, PartialEq, Eq)]
pub enum FinalInputValidation<Messages: ProcessMessages, FormContext> {
  Retry(Messages::FormMessage, FormContext),
  Finish(Messages::FinalMessage),
  Back(BackToken),
}

pub trait FinalForm: MaybeSend + MaybeSync {
  type CreateFormConsumes: ParamList + for<'a> ToRef<'a>;
  type ValidateInputConsumes: ParamList;
  type Context: Serialize + DeserializeOwned;
  type Messages: ProcessMessages;
  type Error: ErrorCoproduct;
  fn create_form(
    &self,
    consumes: <Self::CreateFormConsumes as ToRef<'_>>::Ref,
    back_token: Option<BackToken>,
  ) -> impl Future<
    Output = Result<FormWithContext<<Self::Messages as ProcessMessages>::FormMessage, Self::Context>, Self::Error>,
  > + MaybeSend;
  fn handle_input(
    &self,
    consumes: Self::ValidateInputConsumes,
    user_input: &str,
    form_context: Self::Context,
    back_token: Option<BackToken>,
  ) -> impl Future<Output = Result<FinalInputValidation<Self::Messages, Self::Context>, Self::Error>> + MaybeSend;
}

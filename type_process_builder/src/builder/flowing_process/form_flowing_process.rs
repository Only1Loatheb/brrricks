use crate::builder::IntoProcessError;
use crate::builder::flowing_process::sealed;
use crate::builder::{
  CurrentRunYieldedAt, FlowingProcess, IntermediateRunOutcome, IntermediateRunResult, IntermediateStartOutcome,
  IntermediateStartResult, ParamList, PreviousRunYieldedAt, ProcessError, StepIndex,
};
use crate::error_coproduct::union::CoprodUnion;
use crate::marker::{MaybeSend, MaybeSync};
use crate::param_list::borrow_just::BorrowJust;
use crate::param_list::concat::Concat;
use crate::param_list::sealed::ParamList as _;
use crate::step::BackToken;
use crate::step::{Form, FormWithContext, InputValidation};
use std::marker::PhantomData;

pub struct FormFlowingProcess<
  ProcessBefore: FlowingProcess,
  FormStep: Form,
  ProcessBeforeProducesToCreateFormConsumesIndices,
  ProcessBeforeProducesToValidateInputConsumesIndices,
  ErrorUnionIndices,
> {
  pub(crate) process_before: ProcessBefore,
  pub(crate) form_step: FormStep,
  pub(crate) step_index: StepIndex,
  pub(crate) phantom_data: PhantomData<(
    ProcessBeforeProducesToCreateFormConsumesIndices,
    ProcessBeforeProducesToValidateInputConsumesIndices,
    ErrorUnionIndices,
  )>,
}

impl<
  ProcessBefore: FlowingProcess,
  FormStep: Form<Messages = ProcessBefore::Messages>,
  ProcessBeforeProducesToCreateFormConsumesIndices: MaybeSync + MaybeSend,
  ProcessBeforeProducesToValidateInputConsumesIndices: MaybeSync + MaybeSend,
  ErrorUnionIndices: MaybeSync + MaybeSend,
> sealed::FlowingProcess
  for FormFlowingProcess<
    ProcessBefore,
    FormStep,
    ProcessBeforeProducesToCreateFormConsumesIndices,
    ProcessBeforeProducesToValidateInputConsumesIndices,
    ErrorUnionIndices,
  >
where
  FormStep::Produces: Concat<ProcessBefore::Produces> + Concat<ProcessBefore::EverProduced>,
  FormStep::Error: CoprodUnion<ProcessBefore::Errors, ErrorUnionIndices>,
  for<'a> &'a ProcessBefore::Produces:
    BorrowJust<'a, FormStep::CreateFormConsumes, ProcessBeforeProducesToCreateFormConsumesIndices>,
  for<'a> &'a ProcessBefore::Produces:
    BorrowJust<'a, FormStep::ValidateInputConsumes, ProcessBeforeProducesToValidateInputConsumesIndices>,
{
  type EntryConsumes = ProcessBefore::EntryConsumes;
  type Produces = <FormStep::Produces as Concat<ProcessBefore::Produces>>::Concatenated;
  type Messages = ProcessBefore::Messages;
  type EverProduced = <FormStep::Produces as Concat<ProcessBefore::EverProduced>>::Concatenated;
  type Errors = <FormStep::Error as CoprodUnion<ProcessBefore::Errors, ErrorUnionIndices>>::Union;

  async fn resume_run(
    &self,
    previous_run_produced: &[u8],
    previous_run_yielded_at: PreviousRunYieldedAt,
    user_input: &str,
    form_context: Option<&[u8]>,
    back_token: Option<BackToken>,
  ) -> IntermediateRunResult<Self::Produces, Self::Messages, Self::Errors> {
    if previous_run_yielded_at.0 < self.step_index {
      let process_before_output = self
        .process_before
        .resume_run(previous_run_produced, previous_run_yielded_at, user_input, form_context, back_token)
        .await
        .into_process_err()?;
      match process_before_output {
        IntermediateRunOutcome::Continue(process_before_produces) => {
          self.continue_run(process_before_produces, back_token).await.map(Into::into)
        },
        IntermediateRunOutcome::Yield(a, b, c, d) => Ok(IntermediateRunOutcome::Yield(a, b, c, d)),
        IntermediateRunOutcome::YieldBack(a, b, c) => Ok(IntermediateRunOutcome::YieldBack(a, b, c)),
        IntermediateRunOutcome::Finish(a) => Ok(IntermediateRunOutcome::Finish(a)),
        IntermediateRunOutcome::RetryUserInput(a, b) => Ok(IntermediateRunOutcome::RetryUserInput(a, b)),
        IntermediateRunOutcome::Back => Ok(IntermediateRunOutcome::Back),
      }
    } else if previous_run_yielded_at.0 != self.step_index {
      Err(ProcessError::invalid_step_index(previous_run_yielded_at.0))
    } else if let Some(form_context) = form_context {
      let process_before_produces =
        ProcessBefore::Produces::deserialize_param_list(previous_run_produced).into_process_err()?;
      let last_step_consumes = BorrowJust::<FormStep::ValidateInputConsumes, _>::borrow_just(&process_before_produces);
      let context: FormStep::Context = postcard::from_bytes(form_context).into_process_err()?;
      match self.form_step.handle_input(last_step_consumes, user_input, context, back_token).await.into_process_err()? {
        InputValidation::Successful(a) => Ok(IntermediateRunOutcome::Continue(a.concat(process_before_produces))),
        InputValidation::Retry(a, b) => Ok(IntermediateRunOutcome::RetryUserInput(
          a,
          crate::builder::FormContext::from_bytes(crate::param_list::serialize_to_boxed_slice(&b).into_process_err()?),
        )),
        InputValidation::Finish(a) => Ok(IntermediateRunOutcome::Finish(a)),
        InputValidation::Back(_) => Ok(IntermediateRunOutcome::Back),
      }
    } else {
      let process_before_produces =
        ProcessBefore::Produces::deserialize_param_list(previous_run_produced).into_process_err()?;
      let (form, form_ctx) = self.create_form_and_context(&process_before_produces, back_token).await?;
      Ok(IntermediateRunOutcome::YieldBack(form, CurrentRunYieldedAt(self.step_index), form_ctx))
    }
  }

  async fn run_from_entry(
    &self,
    entry_consumes: Self::EntryConsumes,
    back_token: Option<BackToken>,
  ) -> IntermediateStartResult<Self::Produces, Self::Messages, Self::Errors> {
    let process_before_output =
      self.process_before.run_from_entry(entry_consumes, back_token).await.into_process_err()?;
    match process_before_output {
      IntermediateStartOutcome::Continue(process_before_produces) => {
        self.continue_run(process_before_produces, back_token).await
      },
      IntermediateStartOutcome::Yield(a, b, c, d) => Ok(IntermediateStartOutcome::Yield(a, b, c, d)),
      IntermediateStartOutcome::Finish(a) => Ok(IntermediateStartOutcome::Finish(a)),
    }
  }

  fn enumerate_steps(&mut self, last_used_index: StepIndex) -> StepIndex {
    let used_index = self.process_before.enumerate_steps(last_used_index);
    self.step_index = used_index + 1;
    self.step_index
  }
}

impl<
  ProcessBefore: FlowingProcess,
  FormStep: Form<Messages = ProcessBefore::Messages>,
  ProcessBeforeProducesToCreateFormConsumesIndices: MaybeSync + MaybeSend,
  ProcessBeforeProducesToValidateInputConsumesIndices: MaybeSync + MaybeSend,
  ErrorUnionIndices: MaybeSync + MaybeSend,
>
  FormFlowingProcess<
    ProcessBefore,
    FormStep,
    ProcessBeforeProducesToCreateFormConsumesIndices,
    ProcessBeforeProducesToValidateInputConsumesIndices,
    ErrorUnionIndices,
  >
where
  FormStep::Produces: Concat<ProcessBefore::Produces> + Concat<ProcessBefore::EverProduced>,
  FormStep::Error: CoprodUnion<ProcessBefore::Errors, ErrorUnionIndices>,
  for<'a> &'a ProcessBefore::Produces:
    BorrowJust<'a, FormStep::CreateFormConsumes, ProcessBeforeProducesToCreateFormConsumesIndices>,
  for<'a> &'a ProcessBefore::Produces:
    BorrowJust<'a, FormStep::ValidateInputConsumes, ProcessBeforeProducesToValidateInputConsumesIndices>,
{
  async fn create_form_and_context(
    &self,
    process_before_produces: &ProcessBefore::Produces,
    back_token: Option<BackToken>,
  ) -> Result<
    (<ProcessBefore::Messages as crate::step::ProcessMessages>::FormMessage, crate::builder::FormContext),
    ProcessError<<Self as sealed::FlowingProcess>::Errors>,
  > {
    let last_step_consumes = BorrowJust::<FormStep::CreateFormConsumes, _>::borrow_just(process_before_produces);
    let FormWithContext(form, form_context) =
      self.form_step.create_form(last_step_consumes, back_token).await.into_process_err()?;
    Ok((
      form,
      crate::builder::FormContext::from_bytes(
        crate::param_list::serialize_to_boxed_slice(&form_context).into_process_err()?,
      ),
    ))
  }

  async fn continue_run(
    &self,
    process_before_produces: ProcessBefore::Produces,
    back_token: Option<BackToken>,
  ) -> IntermediateStartResult<
    <Self as sealed::FlowingProcess>::Produces,
    ProcessBefore::Messages,
    <Self as sealed::FlowingProcess>::Errors,
  > {
    let (form, form_ctx) = self.create_form_and_context(&process_before_produces, back_token).await?;
    let session_context = process_before_produces.serialize_param_list().into_process_err()?;
    Ok(IntermediateStartOutcome::Yield(form, session_context, CurrentRunYieldedAt(self.step_index), form_ctx))
  }
}

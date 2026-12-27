use crate::builder::IntoProcessError;
use crate::builder::finalized_process::sealed;
use crate::builder::flowing_process::FlowingProcess;
use crate::builder::{
  CurrentRunYieldedAt, FormContext, IntermediateRunOutcome, IntermediateStartOutcome, PreviousRunYieldedAt,
  ProcessError, RunOutcome, RunResult, StartRunOutcome, StartRunResult, StepIndex,
};
use crate::error_coproduct::union::CoprodUnion;
use crate::marker::{MaybeSend, MaybeSync};
use crate::param_list::ParamList;
use crate::param_list::borrow_just::BorrowJust;
use crate::param_list::extract::Extract;
use crate::param_list::sealed::ParamList as _;
use crate::step::{BackToken, FinalForm, FinalInputValidation, FormWithContext, ProcessMessages};
use std::marker::PhantomData;

pub struct FinalFormFinalizedProcess<
  ProcessBefore: FlowingProcess,
  FinalFormStep: FinalForm<Messages = ProcessBefore::Messages>,
  ProcessBeforeProducesToCreateFormConsumesIndices,
  ProcessBeforeProducesToValidateInputConsumesIndices,
  ErrorUnionIndices,
> {
  pub(crate) process_before: ProcessBefore,
  pub(crate) final_form_step: FinalFormStep,
  pub(crate) step_index: StepIndex,
  pub(crate) phantom_data: PhantomData<(
    ProcessBeforeProducesToCreateFormConsumesIndices,
    ProcessBeforeProducesToValidateInputConsumesIndices,
    ErrorUnionIndices,
  )>,
}

impl<
  ProcessBefore: FlowingProcess,
  FinalFormStep: FinalForm<Messages = ProcessBefore::Messages>,
  ProcessBeforeProducesToCreateFormConsumesIndices: MaybeSync + MaybeSend,
  ProcessBeforeProducesToValidateInputConsumesIndices: MaybeSync + MaybeSend,
  ErrorUnionIndices: MaybeSync + MaybeSend,
> sealed::FinalizedProcess
  for FinalFormFinalizedProcess<
    ProcessBefore,
    FinalFormStep,
    ProcessBeforeProducesToCreateFormConsumesIndices,
    ProcessBeforeProducesToValidateInputConsumesIndices,
    ErrorUnionIndices,
  >
where
  FinalFormStep::Error: CoprodUnion<ProcessBefore::Errors, ErrorUnionIndices>,
  for<'a> &'a ProcessBefore::Produces:
    BorrowJust<'a, FinalFormStep::CreateFormConsumes, ProcessBeforeProducesToCreateFormConsumesIndices>,
  ProcessBefore::Produces:
    Extract<FinalFormStep::ValidateInputConsumes, ProcessBeforeProducesToValidateInputConsumesIndices>,
{
  type EntryConsumes = ProcessBefore::EntryConsumes;
  type Messages = ProcessBefore::Messages;
  type EverProduced = ProcessBefore::EverProduced;
  type Errors = <FinalFormStep::Error as CoprodUnion<ProcessBefore::Errors, ErrorUnionIndices>>::Union;

  async fn resume_run(
    &self,
    previous_run_produced: &[u8],
    previous_run_yielded_at: PreviousRunYieldedAt,
    user_input: &str,
    form_context: Option<&[u8]>,
    back_token: Option<BackToken>,
  ) -> RunResult<Self::Messages, Self::Errors> {
    if previous_run_yielded_at.0 < self.step_index {
      let outcome = self
        .process_before
        .resume_run(previous_run_produced, previous_run_yielded_at, user_input, form_context, back_token)
        .await
        .into_process_err()?;
      match outcome {
        IntermediateRunOutcome::Continue(val) => self.continue_run(val, back_token).await.map(Into::into),
        IntermediateRunOutcome::Yield(a, b, c, d) => Ok(RunOutcome::Yield(a, b, c, d)),
        IntermediateRunOutcome::YieldBack(a, b, c) => Ok(RunOutcome::YieldBack(a, b, c)),
        IntermediateRunOutcome::Finish(a) => Ok(RunOutcome::Finish(a)),
        IntermediateRunOutcome::RetryUserInput(a, b) => Ok(RunOutcome::RetryUserInput(a, b)),
        IntermediateRunOutcome::Back => Ok(RunOutcome::Back),
      }
    } else if previous_run_yielded_at.0 != self.step_index {
      Err(ProcessError::invalid_step_index(previous_run_yielded_at.0))
    } else if let Some(form_context) = form_context {
      let process_before_produces =
        ProcessBefore::Produces::deserialize_param_list(previous_run_produced).into_process_err()?;
      let last_step_consumes = process_before_produces.extract();
      let context: FinalFormStep::Context = postcard::from_bytes(form_context).into_process_err()?;
      match self
        .final_form_step
        .handle_input(last_step_consumes, user_input, context, back_token)
        .await
        .into_process_err()?
      {
        FinalInputValidation::Retry(a, b) => Ok(RunOutcome::RetryUserInput(
          a,
          FormContext::from_bytes(crate::param_list::serialize_to_boxed_slice(&b).into_process_err()?),
        )),
        FinalInputValidation::Finish(a) => Ok(RunOutcome::Finish(a)),
        FinalInputValidation::Back(_) => Ok(RunOutcome::Back),
      }
    } else {
      let process_before_produces =
        ProcessBefore::Produces::deserialize_param_list(previous_run_produced).into_process_err()?;
      let (form, form_ctx) = self.create_form_and_context(&process_before_produces, back_token).await?;
      Ok(RunOutcome::YieldBack(form, CurrentRunYieldedAt(self.step_index), form_ctx))
    }
  }

  async fn run_from_entry(
    &self,
    entry_consumes: Self::EntryConsumes,
    back_token: Option<BackToken>,
  ) -> StartRunResult<Self::Messages, Self::Errors> {
    let outcome = self.process_before.run_from_entry(entry_consumes, back_token).await.into_process_err()?;
    match outcome {
      IntermediateStartOutcome::Continue(val) => self.continue_run(val, back_token).await,
      IntermediateStartOutcome::Yield(a, b, c, d) => Ok(StartRunOutcome::Yield(a, b, c, d)),
      IntermediateStartOutcome::Finish(a) => Ok(StartRunOutcome::Finish(a)),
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
  FinalFormStep: FinalForm<Messages = ProcessBefore::Messages>,
  ProcessBeforeProducesToCreateFormConsumesIndices: MaybeSync + MaybeSend,
  ProcessBeforeProducesToValidateInputConsumesIndices: MaybeSync + MaybeSend,
  ErrorUnionIndices: MaybeSync + MaybeSend,
>
  FinalFormFinalizedProcess<
    ProcessBefore,
    FinalFormStep,
    ProcessBeforeProducesToCreateFormConsumesIndices,
    ProcessBeforeProducesToValidateInputConsumesIndices,
    ErrorUnionIndices,
  >
where
  FinalFormStep::Error: CoprodUnion<ProcessBefore::Errors, ErrorUnionIndices>,
  for<'a> &'a ProcessBefore::Produces:
    BorrowJust<'a, FinalFormStep::CreateFormConsumes, ProcessBeforeProducesToCreateFormConsumesIndices>,
  ProcessBefore::Produces:
    Extract<FinalFormStep::ValidateInputConsumes, ProcessBeforeProducesToValidateInputConsumesIndices>,
{
  async fn create_form_and_context(
    &self,
    process_before_produces: &ProcessBefore::Produces,
    back_token: Option<BackToken>,
  ) -> Result<
    (<ProcessBefore::Messages as ProcessMessages>::FormMessage, FormContext),
    ProcessError<<Self as sealed::FinalizedProcess>::Errors>,
  > {
    let last_step_consumes = BorrowJust::<FinalFormStep::CreateFormConsumes, _>::borrow_just(process_before_produces);
    let FormWithContext(form, form_context) =
      self.final_form_step.create_form(last_step_consumes, back_token).await.into_process_err()?;
    Ok((form, FormContext::from_bytes(crate::param_list::serialize_to_boxed_slice(&form_context).into_process_err()?)))
  }

  async fn continue_run(
    &self,
    process_before_produces: ProcessBefore::Produces,
    back_token: Option<BackToken>,
  ) -> StartRunResult<ProcessBefore::Messages, <Self as sealed::FinalizedProcess>::Errors> {
    let (form, form_ctx) = self.create_form_and_context(&process_before_produces, back_token).await?;
    let session_context = process_before_produces.serialize_param_list().into_process_err()?;
    Ok(StartRunOutcome::Yield(form, session_context, CurrentRunYieldedAt(self.step_index), form_ctx))
  }
}

use crate::builder::IntoProcessError;
use crate::builder::finalized_split_process::sealed;
use crate::builder::{
  FlowingProcess, IntermediateFinalizedSplitOutcome, IntermediateFinalizedSplitResult,
  IntermediateFinalizedSplitStartOutcome, IntermediateFinalizedSplitStartResult, IntermediateRunOutcome,
  IntermediateStartOutcome, PreviousRunYieldedAt, StepIndex,
};
use crate::error_coproduct::union::CoprodUnion;
use crate::marker::{MaybeSend, MaybeSync};
use crate::param_list::borrow_just::BorrowJust;
use crate::step::{BackToken, Splitter};
use std::marker::PhantomData;

pub struct SplitProcessSplitter<
  ProcessBefore: FlowingProcess,
  SplitterStep: Splitter,
  ProcessBeforeProducesToSplitterStepConsumesIndices,
  ErrorUnionIndices,
> {
  pub(crate) process_before: ProcessBefore,
  pub(crate) splitter: SplitterStep,
  pub(crate) phantom_data: PhantomData<(ProcessBeforeProducesToSplitterStepConsumesIndices, ErrorUnionIndices)>,
}

impl<
  ProcessBefore: FlowingProcess,
  SplitterStep: Splitter,
  ProcessBeforeProducesToSplitterStepConsumesIndices: MaybeSync + MaybeSend,
  ErrorUnionIndices: MaybeSync + MaybeSend,
> sealed::FinalizedSplitProcess<SplitterStep::Produces>
  for SplitProcessSplitter<
    ProcessBefore,
    SplitterStep,
    ProcessBeforeProducesToSplitterStepConsumesIndices,
    ErrorUnionIndices,
  >
where
  SplitterStep::Error: CoprodUnion<ProcessBefore::Errors, ErrorUnionIndices>,
  for<'a> &'a ProcessBefore::Produces:
    BorrowJust<'a, SplitterStep::Consumes, ProcessBeforeProducesToSplitterStepConsumesIndices>,
{
  type EntryConsumes = ProcessBefore::EntryConsumes;
  type ProcessBeforeSplitProduces = ProcessBefore::Produces;
  type Messages = ProcessBefore::Messages;
  type ProcessBeforeSplitEverProduced = ProcessBefore::EverProduced;
  type EverProduced = ProcessBefore::EverProduced;
  type Errors = <SplitterStep::Error as CoprodUnion<ProcessBefore::Errors, ErrorUnionIndices>>::Union;

  async fn resume_run(
    &self,
    previous_run_produced: &[u8],
    previous_run_yielded_at: PreviousRunYieldedAt,
    user_input: &str,
    form_context: Option<&[u8]>,
    back_token: Option<BackToken>,
  ) -> IntermediateFinalizedSplitResult<
    Self::ProcessBeforeSplitProduces,
    SplitterStep::Produces,
    Self::Messages,
    Self::Errors,
  > {
    let process_before_output = self
      .process_before
      .resume_run(previous_run_produced, previous_run_yielded_at, user_input, form_context, back_token)
      .await
      .into_process_err()?;
    match process_before_output {
      IntermediateRunOutcome::Continue(process_before_split_produced) => {
        self.continue_run(process_before_split_produced).await.map(Into::into)
      },
      IntermediateRunOutcome::Yield(a, b, c, d) => Ok(IntermediateFinalizedSplitOutcome::Yield(a, b, c, d)),
      IntermediateRunOutcome::YieldBack(a, b, c) => Ok(IntermediateFinalizedSplitOutcome::YieldBack(a, b, c)),
      IntermediateRunOutcome::Finish(a) => Ok(IntermediateFinalizedSplitOutcome::Finish(a)),
      IntermediateRunOutcome::RetryUserInput(a, b) => Ok(IntermediateFinalizedSplitOutcome::RetryUserInput(a, b)),
      IntermediateRunOutcome::Back => Ok(IntermediateFinalizedSplitOutcome::Back),
    }
  }

  async fn run_split_from_entry(
    &self,
    entry_consumes: Self::EntryConsumes,
    back_token: Option<BackToken>,
  ) -> IntermediateFinalizedSplitStartResult<
    Self::ProcessBeforeSplitProduces,
    SplitterStep::Produces,
    Self::Messages,
    Self::Errors,
  > {
    let process_before_output =
      self.process_before.run_from_entry(entry_consumes, back_token).await.into_process_err()?;
    match process_before_output {
      IntermediateStartOutcome::Continue(process_before_split_produced) => {
        self.continue_run(process_before_split_produced).await
      },
      IntermediateStartOutcome::Yield(a, b, c, d) => Ok(IntermediateFinalizedSplitStartOutcome::Yield(a, b, c, d)),
      IntermediateStartOutcome::Finish(a) => Ok(IntermediateFinalizedSplitStartOutcome::Finish(a)),
    }
  }

  /// Assigning an index is unnecessary because a process never yields at [`Splitter`] step
  fn enumerate_steps(&mut self, last_used_index: StepIndex) -> StepIndex {
    self.process_before.enumerate_steps(last_used_index)
  }
}

impl<
  ProcessBefore: FlowingProcess,
  SplitterStep: Splitter,
  ProcessBeforeProducesToSplitterStepConsumesIndices: MaybeSync + MaybeSend,
  ErrorUnionIndices: MaybeSync + MaybeSend,
>
  SplitProcessSplitter<
    ProcessBefore,
    SplitterStep,
    ProcessBeforeProducesToSplitterStepConsumesIndices,
    ErrorUnionIndices,
  >
where
  SplitterStep::Error: CoprodUnion<ProcessBefore::Errors, ErrorUnionIndices>,
  for<'a> &'a ProcessBefore::Produces:
    BorrowJust<'a, SplitterStep::Consumes, ProcessBeforeProducesToSplitterStepConsumesIndices>,
{
  async fn continue_run(
    &self,
    process_before_split_produced: ProcessBefore::Produces,
  ) -> IntermediateFinalizedSplitStartResult<
    ProcessBefore::Produces,
    SplitterStep::Produces,
    ProcessBefore::Messages,
    <Self as sealed::FinalizedSplitProcess<SplitterStep::Produces>>::Errors,
  > {
    let splitter_step_consumes = (&process_before_split_produced).borrow_just();
    let splitter_produces_to_other_cases = self.splitter.handle(splitter_step_consumes).await.into_process_err()?;
    Ok(IntermediateFinalizedSplitStartOutcome::GoToCase {
      process_before_split_produced,
      splitter_produces_to_other_cases,
    })
  }
}

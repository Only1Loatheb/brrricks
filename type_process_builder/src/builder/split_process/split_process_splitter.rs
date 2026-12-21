use crate::builder::IntoProcessError;
use crate::builder::split_process::sealed;
use crate::builder::{
  FlowingProcess, IntermediateFinalizedSplitOutcome, IntermediateFinalizedSplitResult,
  IntermediateFinalizedSplitStartOutcome, IntermediateFinalizedSplitStartResult, IntermediateRunOutcome,
  IntermediateStartOutcome, ParamList, PreviousRunYieldedAt, StepIndex,
};
use crate::error_coproduct::union::CoprodUnion;
use crate::frunk::coproduct::Coproduct;
use crate::marker::{MaybeSend, MaybeSync};
use crate::param_list::borrow_just::BorrowJust;
use crate::param_list::concat::Concat;
use crate::step::BackToken;
use crate::step::Splitter;
use std::marker::PhantomData;

pub struct SplitProcessSplitter<
  Tag: MaybeSend + MaybeSync,
  ProcessBefore: FlowingProcess,
  SplitterProducesForFirstCase: ParamList,
  SplitterProducesForOtherCases,
  SplitterStep: Splitter<Produces = Coproduct<(Tag, SplitterProducesForFirstCase), SplitterProducesForOtherCases>>,
  ProcessBeforeProducesToSplitterStepConsumesIndices,
  ErrorUnionIndices,
> {
  pub(crate) process_before: ProcessBefore,
  pub(crate) splitter: SplitterStep,
  pub(crate) phantom_data: PhantomData<(ProcessBeforeProducesToSplitterStepConsumesIndices, ErrorUnionIndices)>,
}

impl<
  Tag: MaybeSend + MaybeSync,
  ProcessBefore: FlowingProcess,
  SplitterProducesForFirstCase: ParamList + Concat<ProcessBefore::Produces> + Concat<ProcessBefore::EverProduced>,
  SplitterProducesForOtherCases: MaybeSend + MaybeSync,
  SplitterStep: Splitter<Produces = Coproduct<(Tag, SplitterProducesForFirstCase), SplitterProducesForOtherCases>>,
  ProcessBeforeProducesToSplitterStepConsumesIndices: MaybeSync + MaybeSend,
  ErrorUnionIndices: MaybeSync + MaybeSend,
> sealed::SplitProcess<SplitterProducesForOtherCases>
  for SplitProcessSplitter<
    Tag,
    ProcessBefore,
    SplitterProducesForFirstCase,
    SplitterProducesForOtherCases,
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
  type SplitterProducesForFirstCase = SplitterProducesForFirstCase;
  type SplitterTagForFirstCase = Tag;
  type Messages = ProcessBefore::Messages;
  type ProcessBeforeSplitEverProduced = ProcessBefore::EverProduced;
  type EverProduced = ProcessBefore::EverProduced; // SplitterProducesForFirstCase is included in first case produces when handling first case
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
    Coproduct<Self::SplitterProducesForFirstCase, SplitterProducesForOtherCases>,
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

  async fn run_from_entry(
    &self,
    entry_consumes: Self::EntryConsumes,
    back_token: Option<BackToken>,
  ) -> IntermediateFinalizedSplitStartResult<
    Self::ProcessBeforeSplitProduces,
    Coproduct<Self::SplitterProducesForFirstCase, SplitterProducesForOtherCases>,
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
  Tag: MaybeSend + MaybeSync,
  ProcessBefore: FlowingProcess,
  SplitterProducesForFirstCase: ParamList + Concat<ProcessBefore::Produces> + Concat<ProcessBefore::EverProduced>,
  SplitterProducesForOtherCases: MaybeSend + MaybeSync,
  SplitterStep: Splitter<Produces = Coproduct<(Tag, SplitterProducesForFirstCase), SplitterProducesForOtherCases>>,
  ProcessBeforeProducesToSplitterStepConsumesIndices: MaybeSync + MaybeSend,
  ErrorUnionIndices: MaybeSync + MaybeSend,
>
  SplitProcessSplitter<
    Tag,
    ProcessBefore,
    SplitterProducesForFirstCase,
    SplitterProducesForOtherCases,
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
    Coproduct<SplitterProducesForFirstCase, SplitterProducesForOtherCases>,
    ProcessBefore::Messages,
    <Self as sealed::SplitProcess<SplitterProducesForOtherCases>>::Errors,
  > {
    let splitter_step_consumes = (&process_before_split_produced).borrow_just();
    let splitter_produces_to_other_cases =
      self.splitter.handle(splitter_step_consumes).await.into_process_err()?.untag_head();
    Ok(IntermediateFinalizedSplitStartOutcome::GoToCase {
      process_before_split_produced,
      splitter_produces_to_other_cases,
    })
  }
}

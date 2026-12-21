use crate::builder::IntoProcessError;
use crate::builder::flowing_split_process::sealed;
use crate::builder::{
  FinalizedProcess, FlowingSplitProcess, IntermediateFlowingSplitOutcome, IntermediateFlowingSplitResult,
  IntermediateFlowingSplitStartOutcome, IntermediateFlowingSplitStartResult, ParamList, PreviousRunYieldedAt,
  RunOutcome, StartRunOutcome, StepIndex,
};
use crate::error_coproduct::union::CoprodUnion;
use crate::frunk::coproduct::Coproduct;
use crate::marker::{MaybeSend, MaybeSync};
use crate::param_list::concat::Concat;
use crate::param_list::union::Union;
use crate::step::BackToken;
use std::marker::PhantomData;

#[must_use]
pub(crate) struct FinalizedCaseOfFlowingSplitProcess<
  ThisTag: MaybeSend + MaybeSync,
  SplitterProducesForThisCase: ParamList + Concat<ProcessBefore::ProcessBeforeSplitProduces>,
  SplitterProducesForOtherCases: MaybeSend + MaybeSync,
  ProcessBefore: FlowingSplitProcess<Coproduct<(ThisTag, SplitterProducesForThisCase), SplitterProducesForOtherCases>>,
  ThisCase: FinalizedProcess<
    EntryConsumes = <SplitterProducesForThisCase as Concat<ProcessBefore::ProcessBeforeSplitProduces>>::Concatenated,
  >,
  ErrorUnionIndices: MaybeSync + MaybeSend,
> {
  pub(crate) split_process_before: ProcessBefore,
  pub(crate) case_index: StepIndex,
  pub(crate) this_case: ThisCase,
  pub(crate) phantom_data:
    PhantomData<(ThisTag, SplitterProducesForThisCase, SplitterProducesForOtherCases, ErrorUnionIndices)>,
}
impl<
  ThisTag: MaybeSend + MaybeSync,
  SplitterProducesForThisCase: ParamList + Concat<ProcessBefore::ProcessBeforeSplitProduces>,
  SplitterProducesForOtherCases: MaybeSend + MaybeSync,
  ProcessBefore: FlowingSplitProcess<Coproduct<(ThisTag, SplitterProducesForThisCase), SplitterProducesForOtherCases>>,
  ThisCase: FinalizedProcess<
      EntryConsumes = <SplitterProducesForThisCase as Concat<ProcessBefore::ProcessBeforeSplitProduces>>::Concatenated,
      Messages = ProcessBefore::Messages,
    >,
  ErrorUnionIndices: MaybeSync + MaybeSend,
> sealed::FlowingSplitProcess<SplitterProducesForOtherCases>
  for FinalizedCaseOfFlowingSplitProcess<
    ThisTag,
    SplitterProducesForThisCase,
    SplitterProducesForOtherCases,
    ProcessBefore,
    ThisCase,
    ErrorUnionIndices,
  >
where
  ThisCase::EverProduced: Union<ProcessBefore::EverProduced>,
  ThisCase::Errors: CoprodUnion<ProcessBefore::Errors, ErrorUnionIndices>,
{
  type EntryConsumes = ProcessBefore::EntryConsumes;
  type ProcessBeforeSplitProduces = ProcessBefore::ProcessBeforeSplitProduces;
  type SplitterProducesForThisCase = SplitterProducesForThisCase;
  type EveryFlowingCaseProduces = ProcessBefore::EveryFlowingCaseProduces;
  type Messages = ProcessBefore::Messages;
  type ProcessBeforeSplitEverProduced = ProcessBefore::ProcessBeforeSplitEverProduced;
  type EverProduced = <ThisCase::EverProduced as Union<ProcessBefore::EverProduced>>::Union;
  type Errors = <ThisCase::Errors as CoprodUnion<ProcessBefore::Errors, ErrorUnionIndices>>::Union;

  async fn resume_run(
    &self,
    previous_run_produced: &[u8],
    previous_run_yielded_at: PreviousRunYieldedAt,
    user_input: &str,
    form_context: Option<&[u8]>,
    back_token: Option<BackToken>,
  ) -> IntermediateFlowingSplitResult<
    Self::ProcessBeforeSplitProduces,
    SplitterProducesForOtherCases,
    Self::EveryFlowingCaseProduces,
    Self::Messages,
    Self::Errors,
  > {
    if previous_run_yielded_at.0 < self.case_index {
      let process_before_output = self
        .split_process_before
        .resume_run(previous_run_produced, previous_run_yielded_at, user_input, form_context, back_token)
        .await
        .into_process_err()?;
      match process_before_output {
        IntermediateFlowingSplitOutcome::Continue(a) => Ok(IntermediateFlowingSplitOutcome::Continue(a)),
        IntermediateFlowingSplitOutcome::GoToCase {
          process_before_split_produced,
          splitter_produces_to_other_cases,
        } => self
          .continue_run(process_before_split_produced, splitter_produces_to_other_cases.untag_head(), back_token)
          .await
          .map(Into::into),
        IntermediateFlowingSplitOutcome::Yield(a, b, c, d) => Ok(IntermediateFlowingSplitOutcome::Yield(a, b, c, d)),
        IntermediateFlowingSplitOutcome::YieldBack(a, b, c) => Ok(IntermediateFlowingSplitOutcome::YieldBack(a, b, c)),
        IntermediateFlowingSplitOutcome::Finish(a) => Ok(IntermediateFlowingSplitOutcome::Finish(a)),
        IntermediateFlowingSplitOutcome::RetryUserInput(a, b) => {
          Ok(IntermediateFlowingSplitOutcome::RetryUserInput(a, b))
        },
        IntermediateFlowingSplitOutcome::Back => Ok(IntermediateFlowingSplitOutcome::Back),
      }
    } else {
      match self
        .this_case
        .resume_run(previous_run_produced, previous_run_yielded_at, user_input, form_context, back_token)
        .await
        .into_process_err()?
      {
        RunOutcome::Yield(a, b, c, d) => Ok(IntermediateFlowingSplitOutcome::Yield(a, b, c, d)),
        RunOutcome::YieldBack(a, b, c) => Ok(IntermediateFlowingSplitOutcome::YieldBack(a, b, c)),
        RunOutcome::Finish(a) => Ok(IntermediateFlowingSplitOutcome::Finish(a)),
        RunOutcome::RetryUserInput(a, b) => Ok(IntermediateFlowingSplitOutcome::RetryUserInput(a, b)),
        RunOutcome::Back => Ok(IntermediateFlowingSplitOutcome::Back),
      }
    }
  }

  async fn run_split_from_entry(
    &self,
    entry_consumes: Self::EntryConsumes,
    back_token: Option<BackToken>,
  ) -> IntermediateFlowingSplitStartResult<
    Self::ProcessBeforeSplitProduces,
    SplitterProducesForOtherCases,
    Self::EveryFlowingCaseProduces,
    Self::Messages,
    Self::Errors,
  > {
    let process_before_output =
      self.split_process_before.run_split_from_entry(entry_consumes, back_token).await.into_process_err()?;
    match process_before_output {
      IntermediateFlowingSplitStartOutcome::Continue(a) => Ok(IntermediateFlowingSplitStartOutcome::Continue(a)),
      IntermediateFlowingSplitStartOutcome::GoToCase {
        process_before_split_produced,
        splitter_produces_to_other_cases,
      } => {
        self
          .continue_run(process_before_split_produced, splitter_produces_to_other_cases.untag_head(), back_token)
          .await
      },
      IntermediateFlowingSplitStartOutcome::Yield(a, b, c, d) => {
        Ok(IntermediateFlowingSplitStartOutcome::Yield(a, b, c, d))
      },
      IntermediateFlowingSplitStartOutcome::Finish(a) => Ok(IntermediateFlowingSplitStartOutcome::Finish(a)),
    }
  }

  fn enumerate_steps(&mut self, last_used_index: StepIndex) -> StepIndex {
    let used_index = self.split_process_before.enumerate_steps(last_used_index);
    self.case_index = used_index + 1;
    self.this_case.enumerate_steps(self.case_index)
  }
}

impl<
  ThisTag: MaybeSend + MaybeSync,
  SplitterProducesForThisCase: ParamList + Concat<ProcessBefore::ProcessBeforeSplitProduces>,
  SplitterProducesForOtherCases: MaybeSend + MaybeSync,
  ProcessBefore: FlowingSplitProcess<Coproduct<(ThisTag, SplitterProducesForThisCase), SplitterProducesForOtherCases>>,
  ThisCase: FinalizedProcess<
      EntryConsumes = <SplitterProducesForThisCase as Concat<ProcessBefore::ProcessBeforeSplitProduces>>::Concatenated,
      Messages = ProcessBefore::Messages,
    >,
  ErrorUnionIndices: MaybeSync + MaybeSend,
>
  FinalizedCaseOfFlowingSplitProcess<
    ThisTag,
    SplitterProducesForThisCase,
    SplitterProducesForOtherCases,
    ProcessBefore,
    ThisCase,
    ErrorUnionIndices,
  >
where
  ThisCase::EverProduced: Union<ProcessBefore::EverProduced>,
  ThisCase::Errors: CoprodUnion<ProcessBefore::Errors, ErrorUnionIndices>,
{
  async fn continue_run(
    &self,
    process_before_split_produced: ProcessBefore::ProcessBeforeSplitProduces,
    splitter_produces_for_this_case_or_other_cases_consumes: Coproduct<
      SplitterProducesForThisCase,
      SplitterProducesForOtherCases,
    >,
    back_token: Option<BackToken>,
  ) -> IntermediateFlowingSplitStartResult<
    ProcessBefore::ProcessBeforeSplitProduces,
    SplitterProducesForOtherCases,
    ProcessBefore::EveryFlowingCaseProduces,
    ProcessBefore::Messages,
    <ThisCase::Errors as CoprodUnion<ProcessBefore::Errors, ErrorUnionIndices>>::Union,
  > {
    match splitter_produces_for_this_case_or_other_cases_consumes {
      Coproduct::Inl(splitter_produces_for_this_case) => {
        let this_case_consumes = splitter_produces_for_this_case.concat(process_before_split_produced);
        match self.this_case.run_from_entry(this_case_consumes, back_token).await.into_process_err()? {
          StartRunOutcome::Yield(a, b, c, d) => Ok(IntermediateFlowingSplitStartOutcome::Yield(a, b, c, d)),
          StartRunOutcome::Finish(a) => Ok(IntermediateFlowingSplitStartOutcome::Finish(a)),
        }
      },
      Coproduct::Inr(splitter_produces_to_other_cases) => Ok(IntermediateFlowingSplitStartOutcome::GoToCase {
        process_before_split_produced,
        splitter_produces_to_other_cases,
      }),
    }
  }
}

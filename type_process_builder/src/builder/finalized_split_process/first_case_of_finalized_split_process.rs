use crate::builder::IntoProcessError;
use crate::builder::case_entry::{CaseEntry, case_entry};
use crate::builder::finalized_split_process::sealed;
use crate::builder::{
  FinalizedProcess, FlowingCaseOfFinalizedSplitProcess, FlowingProcess, IntermediateFinalizedSplitOutcome,
  IntermediateFinalizedSplitResult, IntermediateFinalizedSplitStartOutcome, IntermediateFinalizedSplitStartResult,
  NextCaseOfFinalizedSplitProcess, ParamList, PreviousRunYieldedAt, RunOutcome, SplitProcess, StartRunOutcome,
  StepIndex, WILL_BE_RENUMBERED,
};
use crate::error_coproduct::union::CoprodUnion;
use crate::frunk::coproduct::Coproduct;
use crate::marker::{MaybeSend, MaybeSync};
use crate::param_list::concat::Concat;
use crate::param_list::union::Union;
use crate::step::BackToken;
use std::marker::PhantomData;

#[must_use]
pub struct FirstCaseOfFinalizedSplitProcess<
  ThisTag: MaybeSend + MaybeSync,
  SplitterProducesForThisCase: ParamList + Concat<ProcessBefore::ProcessBeforeSplitProduces>,
  SplitterProducesForOtherCases: MaybeSend + MaybeSync,
  ProcessBefore: SplitProcess<SplitterProducesForOtherCases>,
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
  NextTag: MaybeSend + MaybeSync,
  SplitterProducesForOtherCases: MaybeSend + MaybeSync,
  ProcessBefore: SplitProcess<Coproduct<(NextTag, SplitterProducesForNextCase), SplitterProducesForOtherCases>>,
  SplitterProducesForNextCase: ParamList + Concat<ProcessBefore::ProcessBeforeSplitProduces> + Concat<ProcessBefore::ProcessBeforeSplitEverProduced>,
  ThisCase: FinalizedProcess<
      EntryConsumes = <ProcessBefore::SplitterProducesForFirstCase as Concat<
        ProcessBefore::ProcessBeforeSplitProduces,
      >>::Concatenated,
      Messages = ProcessBefore::Messages,
    >,
  ErrorUnionIndices: MaybeSync + MaybeSend,
>
  FirstCaseOfFinalizedSplitProcess<
    ProcessBefore::SplitterTagForFirstCase,
    ProcessBefore::SplitterProducesForFirstCase,
    Coproduct<(NextTag, SplitterProducesForNextCase), SplitterProducesForOtherCases>,
    ProcessBefore,
    ThisCase,
    ErrorUnionIndices,
  >
where
  ThisCase::EverProduced: Union<ProcessBefore::EverProduced>,
  ThisCase::Errors: CoprodUnion<ProcessBefore::Errors, ErrorUnionIndices>,
{
  pub fn case_end<
    NextCase: FinalizedProcess<
      EntryConsumes=<SplitterProducesForNextCase as Concat<ProcessBefore::ProcessBeforeSplitProduces>>::Concatenated,
      Messages = ProcessBefore::Messages,
    >,
    NextErrorIndices: MaybeSync + MaybeSend,
  >(
    self,
    _assumed_tag: NextTag,
    create_case: impl FnOnce(
      CaseEntry<
        <SplitterProducesForNextCase as Concat<ProcessBefore::ProcessBeforeSplitProduces>>::Concatenated,
        <SplitterProducesForNextCase as Concat<ProcessBefore::ProcessBeforeSplitEverProduced>>::Concatenated,
        ProcessBefore::Messages,
      >,
    ) -> NextCase,
  ) -> NextCaseOfFinalizedSplitProcess<
    NextTag,
    SplitterProducesForNextCase,
    SplitterProducesForOtherCases,
    Self,
    NextCase,
    NextErrorIndices,
  >{
    NextCaseOfFinalizedSplitProcess {
      split_process_before: self,
      case_index: WILL_BE_RENUMBERED,
      this_case: create_case(case_entry::<
        <SplitterProducesForNextCase as Concat<ProcessBefore::ProcessBeforeSplitProduces>>::Concatenated,
        <SplitterProducesForNextCase as Concat<ProcessBefore::ProcessBeforeSplitEverProduced>>::Concatenated,
        ProcessBefore::Messages,
      >()),
      phantom_data: Default::default(),
    }
  }

  pub fn case_via<
    NextCase: FlowingProcess<
      EntryConsumes=<SplitterProducesForNextCase as Concat<ProcessBefore::ProcessBeforeSplitProduces>>::Concatenated,
      Messages = ProcessBefore::Messages,
    >,
    NextErrorIndices: MaybeSync + MaybeSend,
  >(
    self,
    _assumed_tag: NextTag,
    create_case: impl FnOnce(CaseEntry<
      <SplitterProducesForNextCase as Concat<ProcessBefore::ProcessBeforeSplitProduces>>::Concatenated,
      <SplitterProducesForNextCase as Concat<ProcessBefore::ProcessBeforeSplitEverProduced>>::Concatenated,
      ProcessBefore::Messages,
    >) -> NextCase,
  ) -> FlowingCaseOfFinalizedSplitProcess<
    NextTag,
    SplitterProducesForNextCase,
    SplitterProducesForOtherCases,
    Self,
    NextCase,
    NextErrorIndices,
  >{
    FlowingCaseOfFinalizedSplitProcess {
      split_process_before: self,
      case_index: WILL_BE_RENUMBERED,
      this_case: create_case(case_entry::<
        <SplitterProducesForNextCase as Concat<ProcessBefore::ProcessBeforeSplitProduces>>::Concatenated,
        <SplitterProducesForNextCase as Concat<ProcessBefore::ProcessBeforeSplitEverProduced>>::Concatenated,
        ProcessBefore::Messages,
      >()),
      phantom_data: Default::default(),
    }
  }
}

impl<
  SplitterProducesForOtherCases: MaybeSend + MaybeSync,
  ProcessBefore: SplitProcess<SplitterProducesForOtherCases>,
  ThisCase: FinalizedProcess<
      EntryConsumes = <ProcessBefore::SplitterProducesForFirstCase as Concat<
        <ProcessBefore>::ProcessBeforeSplitProduces,
      >>::Concatenated,
      Messages = ProcessBefore::Messages,
    >,
  ErrorUnionIndices: MaybeSync + MaybeSend,
> sealed::FinalizedSplitProcess<SplitterProducesForOtherCases>
  for FirstCaseOfFinalizedSplitProcess<
    ProcessBefore::SplitterTagForFirstCase,
    ProcessBefore::SplitterProducesForFirstCase,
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
  type SplitterProducesForThisCase = ProcessBefore::SplitterProducesForFirstCase;
  type SplitterTagForThisCase = ProcessBefore::SplitterTagForFirstCase;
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
  ) -> IntermediateFinalizedSplitResult<
    Self::ProcessBeforeSplitProduces,
    SplitterProducesForOtherCases,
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
        IntermediateFinalizedSplitOutcome::GoToCase {
          process_before_split_produced,
          splitter_produces_to_other_cases,
        } => self
          .continue_run(process_before_split_produced, splitter_produces_to_other_cases, back_token)
          .await
          .map(Into::into),
        IntermediateFinalizedSplitOutcome::Yield(a, b, c, d) => {
          Ok(IntermediateFinalizedSplitOutcome::Yield(a, b, c, d))
        },
        IntermediateFinalizedSplitOutcome::YieldBack(a, b, c) => {
          Ok(IntermediateFinalizedSplitOutcome::YieldBack(a, b, c))
        },
        IntermediateFinalizedSplitOutcome::Finish(a) => Ok(IntermediateFinalizedSplitOutcome::Finish(a)),
        IntermediateFinalizedSplitOutcome::RetryUserInput(a, b) => {
          Ok(IntermediateFinalizedSplitOutcome::RetryUserInput(a, b))
        },
        IntermediateFinalizedSplitOutcome::Back => Ok(IntermediateFinalizedSplitOutcome::Back),
      }
    } else {
      match self
        .this_case
        .resume_run(previous_run_produced, previous_run_yielded_at, user_input, form_context, back_token)
        .await
        .into_process_err()?
      {
        RunOutcome::Yield(a, b, c, d) => Ok(IntermediateFinalizedSplitOutcome::Yield(a, b, c, d)),
        RunOutcome::YieldBack(a, b, c) => Ok(IntermediateFinalizedSplitOutcome::YieldBack(a, b, c)),
        RunOutcome::Finish(a) => Ok(IntermediateFinalizedSplitOutcome::Finish(a)),
        RunOutcome::RetryUserInput(a, b) => Ok(IntermediateFinalizedSplitOutcome::RetryUserInput(a, b)),
        RunOutcome::Back => Ok(IntermediateFinalizedSplitOutcome::Back),
      }
    }
  }

  async fn run_split_from_entry(
    &self,
    entry_consumes: Self::EntryConsumes,
    back_token: Option<BackToken>,
  ) -> IntermediateFinalizedSplitStartResult<
    Self::ProcessBeforeSplitProduces,
    SplitterProducesForOtherCases,
    Self::Messages,
    Self::Errors,
  > {
    let process_before_output =
      self.split_process_before.run_from_entry(entry_consumes, back_token).await.into_process_err()?;
    match process_before_output {
      IntermediateFinalizedSplitStartOutcome::GoToCase {
        process_before_split_produced,
        splitter_produces_to_other_cases,
      } => self.continue_run(process_before_split_produced, splitter_produces_to_other_cases, back_token).await,
      IntermediateFinalizedSplitStartOutcome::Yield(a, b, c, d) => {
        Ok(IntermediateFinalizedSplitStartOutcome::Yield(a, b, c, d))
      },
      IntermediateFinalizedSplitStartOutcome::Finish(a) => Ok(IntermediateFinalizedSplitStartOutcome::Finish(a)),
    }
  }

  fn enumerate_steps(&mut self, last_used_index: StepIndex) -> StepIndex {
    let used_index = self.split_process_before.enumerate_steps(last_used_index);
    self.case_index = used_index + 1;
    self.this_case.enumerate_steps(self.case_index)
  }
}

impl<
  SplitterProducesForOtherCases: MaybeSend + MaybeSync,
  ProcessBefore: SplitProcess<SplitterProducesForOtherCases>,
  ThisCase: FinalizedProcess<
      EntryConsumes = <ProcessBefore::SplitterProducesForFirstCase as Concat<
        <ProcessBefore>::ProcessBeforeSplitProduces,
      >>::Concatenated,
      Messages = ProcessBefore::Messages,
    >,
  ErrorUnionIndices: MaybeSync + MaybeSend,
>
  FirstCaseOfFinalizedSplitProcess<
    ProcessBefore::SplitterTagForFirstCase,
    ProcessBefore::SplitterProducesForFirstCase,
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
      ProcessBefore::SplitterProducesForFirstCase,
      SplitterProducesForOtherCases,
    >,
    back_token: Option<BackToken>,
  ) -> IntermediateFinalizedSplitStartResult<
    ProcessBefore::ProcessBeforeSplitProduces,
    SplitterProducesForOtherCases,
    ProcessBefore::Messages,
    <ThisCase::Errors as CoprodUnion<ProcessBefore::Errors, ErrorUnionIndices>>::Union,
  > {
    match splitter_produces_for_this_case_or_other_cases_consumes {
      Coproduct::Inl(splitter_produces_for_this_case) => {
        let this_case_consumes = splitter_produces_for_this_case.concat(process_before_split_produced);
        match self.this_case.run_from_entry(this_case_consumes, back_token).await.into_process_err()? {
          StartRunOutcome::Yield(a, b, c, d) => Ok(IntermediateFinalizedSplitStartOutcome::Yield(a, b, c, d)),
          StartRunOutcome::Finish(a) => Ok(IntermediateFinalizedSplitStartOutcome::Finish(a)),
        }
      },
      Coproduct::Inr(splitter_produces_to_other_cases) => Ok(IntermediateFinalizedSplitStartOutcome::GoToCase {
        process_before_split_produced,
        splitter_produces_to_other_cases,
      }),
    }
  }
}

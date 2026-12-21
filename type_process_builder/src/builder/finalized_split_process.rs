pub mod first_case_of_finalized_split_process;
pub mod next_case_of_finalized_split_process;

use crate::builder::case_entry::{CaseEntry, case_entry};
use crate::builder::finalized_process;
use crate::builder::finalized_split_process::next_case_of_finalized_split_process::NextCaseOfFinalizedSplitProcess;
use crate::builder::flowing_split_process::FlowingSplit;
use crate::builder::flowing_split_process::flowing_case_of_finalized_split_process::FlowingCaseOfFinalizedSplitProcess;
use crate::builder::{
  FinalizedProcess, FlowingProcess, FlowingSplitProcess, IntermediateFinalizedSplitOutcome,
  IntermediateFinalizedSplitStartOutcome, ParamList, PreviousRunYieldedAt, RunOutcome, RunResult, StartRunOutcome,
  StartRunResult, StepIndex, WILL_BE_RENUMBERED,
};
use crate::error_coproduct::union::CoprodUnion;
use crate::frunk::coproduct::{CNil, Coproduct};
use crate::marker::{MaybeSend, MaybeSync};
use crate::param_list::concat::Concat;
use crate::param_list::union::Union;
use crate::step::BackToken;

pub(crate) mod sealed {
  use crate::builder::{
    IntermediateFinalizedSplitResult, IntermediateFinalizedSplitStartResult, PreviousRunYieldedAt, StepIndex,
  };
  use crate::error_coproduct::NonEmptyErrorCoproduct;
  use crate::marker::{MaybeSend, MaybeSync};
  use crate::param_list::ParamList;
  use crate::param_list::concat::Concat;
  use crate::step::{BackToken, ProcessMessages};
  use std::future::Future;

  pub trait FinalizedSplitProcess<SplitterProducesForOtherCases>: Sized + MaybeSend + MaybeSync {
    // Please specify all associated types at the impl FinalizedSplitProcess side for inference to work.
    type EntryConsumes: ParamList;
    type ProcessBeforeSplitProduces: ParamList;
    type SplitterProducesForThisCase: ParamList + Concat<Self::ProcessBeforeSplitProduces>;
    type SplitterTagForThisCase: MaybeSend + MaybeSync;
    type Messages: ProcessMessages;
    type ProcessBeforeSplitEverProduced: ParamList;
    type EverProduced: ParamList;
    type Errors: NonEmptyErrorCoproduct;

    fn resume_run(
      &self,
      previous_run_produced: &[u8],
      previous_run_yielded_at: PreviousRunYieldedAt,
      user_input: &str,
      form_context: Option<&[u8]>,
      back_token: Option<BackToken>,
    ) -> impl Future<
      Output = IntermediateFinalizedSplitResult<
        Self::ProcessBeforeSplitProduces,
        SplitterProducesForOtherCases,
        Self::Messages,
        Self::Errors,
      >,
    > + MaybeSend;

    fn run_split_from_entry(
      &self,
      entry_consumes: Self::EntryConsumes,
      back_token: Option<BackToken>,
    ) -> impl Future<
      Output = IntermediateFinalizedSplitStartResult<
        Self::ProcessBeforeSplitProduces,
        SplitterProducesForOtherCases,
        Self::Messages,
        Self::Errors,
      >,
    > + MaybeSend;

    fn enumerate_steps(&mut self, last_used_index: StepIndex) -> StepIndex;
  }
}

#[doc(hidden)]
pub trait FinalizedSplitProcess<SplitterProducesForOtherCases>:
  sealed::FinalizedSplitProcess<SplitterProducesForOtherCases>
{
}

impl<SplitterProducesForOtherCases, T: sealed::FinalizedSplitProcess<SplitterProducesForOtherCases>>
  FinalizedSplitProcess<SplitterProducesForOtherCases> for T
{
}

/// An in-progress split whose handled branches all finalized.
///
/// Continue adding branches with [`Self::case_end`] or [`Self::case_via`]. Once all variants of the
/// splitter output have been handled, this type implements [`FinalizedProcess`].
#[must_use]
pub struct FinalizedSplit<P>(pub(crate) P);

impl<P> FinalizedSplit<P> {
  pub fn case_end<
    NextTag: MaybeSend + MaybeSync,
    SplitterProducesForNextCase: ParamList + Concat<P::ProcessBeforeSplitProduces> + Concat<P::ProcessBeforeSplitEverProduced>,
    SplitterProducesForOtherCases: MaybeSend + MaybeSync,
    NextCase: FinalizedProcess<
        EntryConsumes = <SplitterProducesForNextCase as Concat<P::ProcessBeforeSplitProduces>>::Concatenated,
        Messages = P::Messages,
      >,
    NextErrorIndices: MaybeSync + MaybeSend,
  >(
    self,
    _assumed_tag: NextTag,
    create_case: impl FnOnce(
      CaseEntry<
        <SplitterProducesForNextCase as Concat<P::ProcessBeforeSplitProduces>>::Concatenated,
        <SplitterProducesForNextCase as Concat<P::ProcessBeforeSplitEverProduced>>::Concatenated,
        P::Messages,
      >,
    ) -> NextCase,
  ) -> FinalizedSplit<
    impl FinalizedSplitProcess<
      SplitterProducesForOtherCases,
      EntryConsumes = P::EntryConsumes,
      ProcessBeforeSplitProduces = P::ProcessBeforeSplitProduces,
      SplitterProducesForThisCase = SplitterProducesForNextCase,
      SplitterTagForThisCase = NextTag,
      Messages = P::Messages,
      ProcessBeforeSplitEverProduced = P::ProcessBeforeSplitEverProduced,
      EverProduced = <NextCase::EverProduced as Union<P::EverProduced>>::Union,
      Errors = <NextCase::Errors as CoprodUnion<P::Errors, NextErrorIndices>>::Union,
    >,
  >
  where
    P: FinalizedSplitProcess<Coproduct<(NextTag, SplitterProducesForNextCase), SplitterProducesForOtherCases>>,
    NextCase::EverProduced: Union<P::EverProduced>,
    NextCase::Errors: CoprodUnion<P::Errors, NextErrorIndices>,
  {
    FinalizedSplit(NextCaseOfFinalizedSplitProcess::<_, _, _, _, _, NextErrorIndices> {
      split_process_before: self.0,
      case_index: WILL_BE_RENUMBERED,
      this_case: create_case(case_entry::<
        <SplitterProducesForNextCase as Concat<P::ProcessBeforeSplitProduces>>::Concatenated,
        <SplitterProducesForNextCase as Concat<P::ProcessBeforeSplitEverProduced>>::Concatenated,
        P::Messages,
      >()),
      phantom_data: Default::default(),
    })
  }

  pub fn case_via<
    NextTag: MaybeSend + MaybeSync,
    SplitterProducesForNextCase: ParamList + Concat<P::ProcessBeforeSplitProduces> + Concat<P::ProcessBeforeSplitEverProduced>,
    SplitterProducesForOtherCases: MaybeSend + MaybeSync,
    NextCase: FlowingProcess<
        EntryConsumes = <SplitterProducesForNextCase as Concat<P::ProcessBeforeSplitProduces>>::Concatenated,
        Messages = P::Messages,
      >,
    NextErrorIndices: MaybeSync + MaybeSend,
  >(
    self,
    _assumed_tag: NextTag,
    create_case: impl FnOnce(
      CaseEntry<
        <SplitterProducesForNextCase as Concat<P::ProcessBeforeSplitProduces>>::Concatenated,
        <SplitterProducesForNextCase as Concat<P::ProcessBeforeSplitEverProduced>>::Concatenated,
        P::Messages,
      >,
    ) -> NextCase,
  ) -> FlowingSplit<
    impl FlowingSplitProcess<
      SplitterProducesForOtherCases,
      EntryConsumes = P::EntryConsumes,
      ProcessBeforeSplitProduces = P::ProcessBeforeSplitProduces,
      SplitterProducesForThisCase = SplitterProducesForNextCase,
      EveryFlowingCaseProduces = NextCase::Produces,
      Messages = P::Messages,
      ProcessBeforeSplitEverProduced = P::ProcessBeforeSplitEverProduced,
      EverProduced = <NextCase::EverProduced as Union<P::EverProduced>>::Union,
      Errors = <NextCase::Errors as CoprodUnion<P::Errors, NextErrorIndices>>::Union,
    >,
  >
  where
    P: FinalizedSplitProcess<Coproduct<(NextTag, SplitterProducesForNextCase), SplitterProducesForOtherCases>>,
    NextCase::EverProduced: Union<P::EverProduced>,
    NextCase::Errors: CoprodUnion<P::Errors, NextErrorIndices>,
  {
    FlowingSplit(FlowingCaseOfFinalizedSplitProcess::<_, _, _, _, _, NextErrorIndices> {
      split_process_before: self.0,
      case_index: WILL_BE_RENUMBERED,
      this_case: create_case(case_entry::<
        <SplitterProducesForNextCase as Concat<P::ProcessBeforeSplitProduces>>::Concatenated,
        <SplitterProducesForNextCase as Concat<P::ProcessBeforeSplitEverProduced>>::Concatenated,
        P::Messages,
      >()),
      phantom_data: Default::default(),
    })
  }
}

impl<P: FinalizedSplitProcess<CNil>> finalized_process::sealed::FinalizedProcess for FinalizedSplit<P> {
  type EntryConsumes = P::EntryConsumes;
  type Messages = P::Messages;
  type EverProduced = P::EverProduced;
  type Errors = P::Errors;

  async fn resume_run(
    &self,
    previous_run_produced: &[u8],
    previous_run_yielded_at: PreviousRunYieldedAt,
    user_input: &str,
    form_context: Option<&[u8]>,
    back_token: Option<BackToken>,
  ) -> RunResult<Self::Messages, Self::Errors> {
    match self
      .0
      .resume_run(previous_run_produced, previous_run_yielded_at, user_input, form_context, back_token)
      .await?
    {
      IntermediateFinalizedSplitOutcome::GoToCase { splitter_produces_to_other_cases, .. } => {
        match splitter_produces_to_other_cases {}
      },
      IntermediateFinalizedSplitOutcome::Yield(a, b, c, d) => Ok(RunOutcome::Yield(a, b, c, d)),
      IntermediateFinalizedSplitOutcome::YieldBack(a, b, c) => Ok(RunOutcome::YieldBack(a, b, c)),
      IntermediateFinalizedSplitOutcome::Finish(a) => Ok(RunOutcome::Finish(a)),
      IntermediateFinalizedSplitOutcome::RetryUserInput(a, b) => Ok(RunOutcome::RetryUserInput(a, b)),
      IntermediateFinalizedSplitOutcome::Back => Ok(RunOutcome::Back),
    }
  }

  async fn run_from_entry(
    &self,
    entry_consumes: Self::EntryConsumes,
    back_token: Option<BackToken>,
  ) -> StartRunResult<Self::Messages, Self::Errors> {
    match self.0.run_split_from_entry(entry_consumes, back_token).await? {
      IntermediateFinalizedSplitStartOutcome::GoToCase { splitter_produces_to_other_cases, .. } => {
        match splitter_produces_to_other_cases {}
      },
      IntermediateFinalizedSplitStartOutcome::Yield(a, b, c, d) => Ok(StartRunOutcome::Yield(a, b, c, d)),
      IntermediateFinalizedSplitStartOutcome::Finish(a) => Ok(StartRunOutcome::Finish(a)),
    }
  }

  fn enumerate_steps(&mut self, last_used_index: StepIndex) -> StepIndex {
    self.0.enumerate_steps(last_used_index)
  }
}

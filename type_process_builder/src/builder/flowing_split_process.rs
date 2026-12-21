pub mod finalized_case_of_flowing_split_process;
pub mod first_case_of_flowing_split_process;
pub mod flowing_case_of_finalized_split_process;
pub mod flowing_case_of_flowing_split_process;

use crate::builder::case_entry::{CaseEntry, case_entry};
use crate::builder::flowing_process;
use crate::builder::flowing_split_process::finalized_case_of_flowing_split_process::FinalizedCaseOfFlowingSplitProcess;
use crate::builder::flowing_split_process::flowing_case_of_flowing_split_process::FlowingCaseOfFlowingSplitProcess;
use crate::builder::{
  FinalizedProcess, FlowingProcess, IntermediateFlowingSplitOutcome, IntermediateFlowingSplitStartOutcome,
  IntermediateRunOutcome, IntermediateRunResult, IntermediateStartOutcome, IntermediateStartResult, ParamList,
  PreviousRunYieldedAt, StepIndex, WILL_BE_RENUMBERED,
};
use crate::error_coproduct::union::CoprodUnion;
use crate::frunk::coproduct::{CNil, Coproduct};
use crate::marker::{MaybeSend, MaybeSync};
use crate::param_list::concat::Concat;
use crate::param_list::extract::Extract;
use crate::param_list::intersect::Intersect;
use crate::param_list::union::Union;
use crate::step::BackToken;

pub(crate) mod sealed {
  use crate::builder::{
    IntermediateFlowingSplitResult, IntermediateFlowingSplitStartResult, PreviousRunYieldedAt, StepIndex,
  };
  use crate::marker::{MaybeSend, MaybeSync};
  use crate::param_list::ParamList;
  use crate::param_list::concat::Concat;
  use crate::step::{BackToken, ProcessMessages};
  use std::future::Future;

  pub trait FlowingSplitProcess<SplitterProducesForOtherCases>: Sized + MaybeSend + MaybeSync {
    // Please specify all associated types at the impl FlowingSplitProcess side for inference to work.
    type EntryConsumes: ParamList;
    type ProcessBeforeSplitProduces: ParamList;
    type SplitterProducesForThisCase: ParamList + Concat<Self::ProcessBeforeSplitProduces>;
    type EveryFlowingCaseProduces: ParamList; // already includes ProcessBeforeSplitProduces;
    type Messages: ProcessMessages;
    type ProcessBeforeSplitEverProduced: ParamList;
    type EverProduced: ParamList;
    type Errors: crate::error_coproduct::NonEmptyErrorCoproduct;

    fn resume_run(
      &self,
      previous_run_produced: &[u8],
      previous_run_yielded_at: PreviousRunYieldedAt,
      user_input: &str,
      form_context: Option<&[u8]>,
      back_token: Option<BackToken>,
    ) -> impl Future<
      Output = IntermediateFlowingSplitResult<
        Self::ProcessBeforeSplitProduces,
        SplitterProducesForOtherCases,
        Self::EveryFlowingCaseProduces,
        Self::Messages,
        Self::Errors,
      >,
    > + MaybeSend;

    fn run_split_from_entry(
      &self,
      entry_consumes: Self::EntryConsumes,
      back_token: Option<BackToken>,
    ) -> impl Future<
      Output = IntermediateFlowingSplitStartResult<
        Self::ProcessBeforeSplitProduces,
        SplitterProducesForOtherCases,
        Self::EveryFlowingCaseProduces,
        Self::Messages,
        Self::Errors,
      >,
    > + MaybeSend;

    fn enumerate_steps(&mut self, last_used_index: StepIndex) -> StepIndex;
  }
}

#[doc(hidden)]
pub trait FlowingSplitProcess<SplitterProducesForOtherCases>:
  sealed::FlowingSplitProcess<SplitterProducesForOtherCases>
{
}

impl<SplitterProducesForOtherCases, T: sealed::FlowingSplitProcess<SplitterProducesForOtherCases>>
  FlowingSplitProcess<SplitterProducesForOtherCases> for T
{
}

/// An in-progress split where at least one handled branch continues flowing.
///
/// Continue adding branches with [`Self::case_end`] or [`Self::case_via`]. Once all variants of the
/// splitter output have been handled, this type implements [`FlowingProcess`].
#[must_use]
pub struct FlowingSplit<P>(pub(crate) P);

impl<P> FlowingSplit<P> {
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
  ) -> FlowingSplit<
    impl FlowingSplitProcess<
      SplitterProducesForOtherCases,
      EntryConsumes = P::EntryConsumes,
      ProcessBeforeSplitProduces = P::ProcessBeforeSplitProduces,
      SplitterProducesForThisCase = SplitterProducesForNextCase,
      EveryFlowingCaseProduces = P::EveryFlowingCaseProduces,
      Messages = P::Messages,
      ProcessBeforeSplitEverProduced = P::ProcessBeforeSplitEverProduced,
      EverProduced = <NextCase::EverProduced as Union<P::EverProduced>>::Union,
      Errors = <NextCase::Errors as CoprodUnion<P::Errors, NextErrorIndices>>::Union,
    >,
  >
  where
    P: FlowingSplitProcess<Coproduct<(NextTag, SplitterProducesForNextCase), SplitterProducesForOtherCases>>,
    NextCase::EverProduced: Union<P::EverProduced>,
    NextCase::Errors: CoprodUnion<P::Errors, NextErrorIndices>,
  {
    FlowingSplit(FinalizedCaseOfFlowingSplitProcess::<_, _, _, _, _, NextErrorIndices> {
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
    NextIndices: MaybeSync + MaybeSend,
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
      EveryFlowingCaseProduces = <P::EveryFlowingCaseProduces as Intersect<NextCase::Produces>>::Intersection,
      Messages = P::Messages,
      ProcessBeforeSplitEverProduced = P::ProcessBeforeSplitEverProduced,
      EverProduced = <NextCase::EverProduced as Union<P::EverProduced>>::Union,
      Errors = <NextCase::Errors as CoprodUnion<P::Errors, NextErrorIndices>>::Union,
    >,
  >
  where
    P: FlowingSplitProcess<Coproduct<(NextTag, SplitterProducesForNextCase), SplitterProducesForOtherCases>>,
    P::EveryFlowingCaseProduces: Intersect<NextCase::Produces>,
    <P::EveryFlowingCaseProduces as Intersect<NextCase::Produces>>::Intersection: ParamList,
    NextCase::Produces:
      Extract<<P::EveryFlowingCaseProduces as Intersect<NextCase::Produces>>::Intersection, NextIndices>,
    NextCase::EverProduced: Union<P::EverProduced>,
    NextCase::Errors: CoprodUnion<P::Errors, NextErrorIndices>,
  {
    FlowingSplit(FlowingCaseOfFlowingSplitProcess::<_, _, _, _, _, NextIndices, NextErrorIndices> {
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

impl<P: FlowingSplitProcess<CNil>> flowing_process::sealed::FlowingProcess for FlowingSplit<P> {
  type EntryConsumes = P::EntryConsumes;
  type Produces = P::EveryFlowingCaseProduces;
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
  ) -> IntermediateRunResult<Self::Produces, Self::Messages, Self::Errors> {
    match self
      .0
      .resume_run(previous_run_produced, previous_run_yielded_at, user_input, form_context, back_token)
      .await?
    {
      IntermediateFlowingSplitOutcome::Continue(a) => Ok(IntermediateRunOutcome::Continue(a)),
      IntermediateFlowingSplitOutcome::GoToCase { splitter_produces_to_other_cases, .. } => {
        match splitter_produces_to_other_cases {}
      },
      IntermediateFlowingSplitOutcome::Yield(a, b, c, d) => Ok(IntermediateRunOutcome::Yield(a, b, c, d)),
      IntermediateFlowingSplitOutcome::YieldBack(a, b, c) => Ok(IntermediateRunOutcome::YieldBack(a, b, c)),
      IntermediateFlowingSplitOutcome::Finish(a) => Ok(IntermediateRunOutcome::Finish(a)),
      IntermediateFlowingSplitOutcome::RetryUserInput(a, b) => Ok(IntermediateRunOutcome::RetryUserInput(a, b)),
      IntermediateFlowingSplitOutcome::Back => Ok(IntermediateRunOutcome::Back),
    }
  }

  async fn run_from_entry(
    &self,
    entry_consumes: Self::EntryConsumes,
    back_token: Option<BackToken>,
  ) -> IntermediateStartResult<Self::Produces, Self::Messages, Self::Errors> {
    match self.0.run_split_from_entry(entry_consumes, back_token).await? {
      IntermediateFlowingSplitStartOutcome::Continue(a) => Ok(IntermediateStartOutcome::Continue(a)),
      IntermediateFlowingSplitStartOutcome::GoToCase { splitter_produces_to_other_cases, .. } => {
        match splitter_produces_to_other_cases {}
      },
      IntermediateFlowingSplitStartOutcome::Yield(a, b, c, d) => Ok(IntermediateStartOutcome::Yield(a, b, c, d)),
      IntermediateFlowingSplitStartOutcome::Finish(a) => Ok(IntermediateStartOutcome::Finish(a)),
    }
  }

  fn enumerate_steps(&mut self, last_used_index: StepIndex) -> StepIndex {
    self.0.enumerate_steps(last_used_index)
  }
}

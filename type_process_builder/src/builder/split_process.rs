use crate::marker::{MaybeSend, MaybeSync};
pub mod split_process_form_splitter;
pub mod split_process_splitter;

use crate::builder::case_entry::{CaseEntry, case_entry};
use crate::builder::finalized_split_process::first_case_of_finalized_split_process::FirstCaseOfFinalizedSplitProcess;
use crate::builder::flowing_split_process::first_case_of_flowing_split_process::FirstCaseOfFlowingSplitProcess;
use crate::builder::{
  FinalizedProcess, FinalizedSplit, FinalizedSplitProcess, FlowingProcess, FlowingSplit, FlowingSplitProcess,
  WILL_BE_RENUMBERED,
};
use crate::error_coproduct::union::CoprodUnion;
use crate::param_list::concat::Concat;
use crate::param_list::union::Union;

pub(crate) mod sealed {
  use crate::builder::{
    IntermediateFinalizedSplitResult, IntermediateFinalizedSplitStartResult, ParamList, PreviousRunYieldedAt, StepIndex,
  };
  use crate::frunk::coproduct::Coproduct;
  use crate::marker::{MaybeSend, MaybeSync};
  use crate::param_list::concat::Concat;
  use crate::step::{BackToken, ProcessMessages};
  use std::future::Future;

  pub trait SplitProcess<SplitterProducesForOtherCases: MaybeSend + MaybeSync>: Sized + MaybeSend + MaybeSync {
    // Please specify all associated types at the impl SplitProcess side for inference to work.
    type EntryConsumes: ParamList;
    type ProcessBeforeSplitProduces: ParamList;
    type SplitterProducesForFirstCase: ParamList
      + Concat<Self::ProcessBeforeSplitProduces>
      + Concat<Self::ProcessBeforeSplitEverProduced>;
    type SplitterTagForFirstCase: MaybeSend + MaybeSync;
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
      Output = IntermediateFinalizedSplitResult<
        Self::ProcessBeforeSplitProduces,
        Coproduct<Self::SplitterProducesForFirstCase, SplitterProducesForOtherCases>,
        Self::Messages,
        Self::Errors,
      >,
    > + MaybeSend;

    fn run_from_entry(
      &self,
      entry_consumes: Self::EntryConsumes,
      back_token: Option<BackToken>,
    ) -> impl Future<
      Output = IntermediateFinalizedSplitStartResult<
        Self::ProcessBeforeSplitProduces,
        Coproduct<Self::SplitterProducesForFirstCase, SplitterProducesForOtherCases>,
        Self::Messages,
        Self::Errors,
      >,
    > + MaybeSend;

    fn enumerate_steps(&mut self, last_used_index: StepIndex) -> StepIndex;
  }
}

/// A process state immediately after `.split(...)` or `.show_split(...)`, awaiting the first branch.
/// Splits require at least two cases (enforced by [`crate::step::SplitterOutput`]); the first case
/// transitions into a split-case state and subsequent cases complete the split once all variants are handled.
#[must_use]
pub trait SplitProcess<SplitterProducesForOtherCases: MaybeSend + MaybeSync>:
  sealed::SplitProcess<SplitterProducesForOtherCases>
{
  fn case_end<
    ThisCase: FinalizedProcess<
        EntryConsumes = <Self::SplitterProducesForFirstCase as Concat<Self::ProcessBeforeSplitProduces>>::Concatenated,
        Messages = Self::Messages,
      >,
    ErrorUnionIndices: MaybeSync + MaybeSend,
  >(
    self,
    _assumed_tag: Self::SplitterTagForFirstCase,
    create_case: impl FnOnce(
      CaseEntry<
        <Self::SplitterProducesForFirstCase as Concat<Self::ProcessBeforeSplitProduces>>::Concatenated,
        <Self::SplitterProducesForFirstCase as Concat<Self::ProcessBeforeSplitEverProduced>>::Concatenated,
        Self::Messages,
      >,
    ) -> ThisCase,
  ) -> FinalizedSplit<
    impl FinalizedSplitProcess<
      SplitterProducesForOtherCases,
      EntryConsumes = Self::EntryConsumes,
      ProcessBeforeSplitProduces = Self::ProcessBeforeSplitProduces,
      SplitterProducesForThisCase = Self::SplitterProducesForFirstCase,
      SplitterTagForThisCase = Self::SplitterTagForFirstCase,
      Messages = Self::Messages,
      ProcessBeforeSplitEverProduced = Self::ProcessBeforeSplitEverProduced,
      EverProduced = <ThisCase::EverProduced as Union<Self::EverProduced>>::Union,
      Errors = <ThisCase::Errors as CoprodUnion<Self::Errors, ErrorUnionIndices>>::Union,
    >,
  >
  where
    ThisCase::EverProduced: Union<Self::EverProduced>,
    ThisCase::Errors: CoprodUnion<Self::Errors, ErrorUnionIndices>,
  {
    FinalizedSplit(FirstCaseOfFinalizedSplitProcess::<_, _, _, _, _, ErrorUnionIndices> {
      split_process_before: self,
      case_index: WILL_BE_RENUMBERED,
      this_case: create_case(case_entry::<
        <Self::SplitterProducesForFirstCase as Concat<Self::ProcessBeforeSplitProduces>>::Concatenated,
        <Self::SplitterProducesForFirstCase as Concat<Self::ProcessBeforeSplitEverProduced>>::Concatenated,
        Self::Messages,
      >()),
      phantom_data: Default::default(),
    })
  }

  fn case_via<
    ThisCase: FlowingProcess<
        EntryConsumes = <Self::SplitterProducesForFirstCase as Concat<Self::ProcessBeforeSplitProduces>>::Concatenated,
        Messages = Self::Messages,
      >,
    ErrorUnionIndices: MaybeSync + MaybeSend,
  >(
    self,
    _assumed_tag: Self::SplitterTagForFirstCase,
    create_case: impl FnOnce(
      CaseEntry<
        <Self::SplitterProducesForFirstCase as Concat<Self::ProcessBeforeSplitProduces>>::Concatenated,
        <Self::SplitterProducesForFirstCase as Concat<Self::ProcessBeforeSplitEverProduced>>::Concatenated,
        Self::Messages,
      >,
    ) -> ThisCase,
  ) -> FlowingSplit<
    impl FlowingSplitProcess<
      SplitterProducesForOtherCases,
      EntryConsumes = Self::EntryConsumes,
      ProcessBeforeSplitProduces = Self::ProcessBeforeSplitProduces,
      SplitterProducesForThisCase = Self::SplitterProducesForFirstCase,
      EveryFlowingCaseProduces = ThisCase::Produces,
      Messages = Self::Messages,
      ProcessBeforeSplitEverProduced = Self::ProcessBeforeSplitEverProduced,
      EverProduced = <ThisCase::EverProduced as Union<Self::EverProduced>>::Union,
      Errors = <ThisCase::Errors as CoprodUnion<Self::Errors, ErrorUnionIndices>>::Union,
    >,
  >
  where
    ThisCase::EverProduced: Union<Self::EverProduced>,
    ThisCase::Errors: CoprodUnion<Self::Errors, ErrorUnionIndices>,
  {
    FlowingSplit(FirstCaseOfFlowingSplitProcess::<Self::SplitterTagForFirstCase, _, _, _, _, ErrorUnionIndices> {
      split_process_before: self,
      case_index: WILL_BE_RENUMBERED,
      this_case: create_case(case_entry::<
        <Self::SplitterProducesForFirstCase as Concat<Self::ProcessBeforeSplitProduces>>::Concatenated,
        <Self::SplitterProducesForFirstCase as Concat<Self::ProcessBeforeSplitEverProduced>>::Concatenated,
        Self::Messages,
      >()),
      phantom_data: Default::default(),
    })
  }
}

impl<SplitterProducesForOtherCases: MaybeSend + MaybeSync, T: sealed::SplitProcess<SplitterProducesForOtherCases>>
  SplitProcess<SplitterProducesForOtherCases> for T
{
}

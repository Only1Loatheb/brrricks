pub(crate) mod finalized_process;
pub(crate) mod finalized_split_process;
pub(crate) mod flowing_process;
pub(crate) mod flowing_split_process;
pub(crate) mod process_error;
pub(crate) mod runnable_process;
pub(crate) mod split_process;

pub(crate) use crate::param_list::{ParamList, SessionContext};
pub(crate) use crate::step::ProcessMessages;
pub use finalized_process::FinalizedProcess;
pub use finalized_split_process::FinalizedSplit;
#[doc(hidden)]
pub use finalized_split_process::FinalizedSplitProcess;
pub use flowing_process::FlowingProcess;
pub(crate) use flowing_process::case_entry;
#[doc(hidden)]
pub use flowing_process::case_entry::CaseEntry;
pub use flowing_split_process::FlowingSplit;
#[doc(hidden)]
pub use flowing_split_process::FlowingSplitProcess;
pub(crate) use process_error::IntoProcessError;
pub use process_error::{InvalidStepIndexError, LibraryErrors, ProcessError, SerializationError};
pub use runnable_process::RunnableProcess;

pub type StepIndex = i32;

#[derive(PartialEq, Debug, Eq, Clone, Copy, PartialOrd, Ord, Hash)]
pub struct PreviousRunYieldedAt(pub StepIndex);

#[derive(PartialEq, Debug, Eq, Clone, Copy, PartialOrd, Ord, Hash)]
pub struct CurrentRunYieldedAt(pub StepIndex);

impl From<CurrentRunYieldedAt> for PreviousRunYieldedAt {
  #[inline(always)]
  fn from(yielded_at: CurrentRunYieldedAt) -> Self {
    Self(yielded_at.0)
  }
}

pub(crate) const WILL_BE_RENUMBERED: StepIndex = StepIndex::MAX;

/// Serialized per-step form state persisted between showing a form and handling its input.
#[must_use]
#[derive(Debug, Clone, PartialEq, Eq, Default, Hash)]
pub struct FormContext(Box<[u8]>);

impl FormContext {
  /// Wraps raw serialized bytes into a [`FormContext`].
  pub fn from_bytes(bytes: impl Into<Box<[u8]>>) -> Self {
    Self(bytes.into())
  }

  /// Borrows the underlying serialized bytes.
  #[must_use]
  pub fn as_bytes(&self) -> &[u8] {
    &self.0
  }

  /// Consumes this context and returns the underlying serialized bytes.
  #[must_use]
  pub fn into_bytes(self) -> Vec<u8> {
    self.0.into_vec()
  }
}

pub(crate) use sealed::*;

pub(crate) mod sealed {
  use super::{CurrentRunYieldedAt, FormContext, ParamList, ProcessError, ProcessMessages, SessionContext};

  #[derive(Debug, PartialEq, Eq)]
  pub enum IntermediateStartOutcome<Produced: ParamList, Messages: ProcessMessages> {
    Continue(Produced),
    Yield(Messages::FormMessage, SessionContext, CurrentRunYieldedAt, FormContext),
    Finish(Messages::FinalMessage),
  }

  pub type IntermediateStartResult<Produced, Messages, StepErrors> =
    Result<IntermediateStartOutcome<Produced, Messages>, ProcessError<StepErrors>>;

  impl<Produced: ParamList, Messages: ProcessMessages> From<IntermediateStartOutcome<Produced, Messages>>
    for IntermediateRunOutcome<Produced, Messages>
  {
    #[inline(always)]
    fn from(outcome: IntermediateStartOutcome<Produced, Messages>) -> Self {
      match outcome {
        IntermediateStartOutcome::Continue(a) => Self::Continue(a),
        IntermediateStartOutcome::Yield(a, b, c, d) => Self::Yield(a, b, c, d),
        IntermediateStartOutcome::Finish(a) => Self::Finish(a),
      }
    }
  }

  #[derive(Debug, PartialEq, Eq)]
  pub enum IntermediateRunOutcome<Produced: ParamList, Messages: ProcessMessages> {
    Continue(Produced),
    Yield(Messages::FormMessage, SessionContext, CurrentRunYieldedAt, FormContext),
    YieldBack(Messages::FormMessage, CurrentRunYieldedAt, FormContext),
    Finish(Messages::FinalMessage),
    RetryUserInput(Messages::FormMessage, FormContext),
    Back,
  }

  pub type IntermediateRunResult<Produced, Messages, StepErrors> =
    Result<IntermediateRunOutcome<Produced, Messages>, ProcessError<StepErrors>>;

  #[derive(Debug, PartialEq, Eq)]
  pub enum IntermediateFinalizedSplitStartOutcome<
    ProcessBeforeSplitProduced: ParamList,
    SplitterProducesForOtherCases,
    Messages: ProcessMessages,
  > {
    GoToCase {
      process_before_split_produced: ProcessBeforeSplitProduced,
      splitter_produces_to_other_cases: SplitterProducesForOtherCases,
    },
    Yield(Messages::FormMessage, SessionContext, CurrentRunYieldedAt, FormContext),
    Finish(Messages::FinalMessage),
  }

  pub type IntermediateFinalizedSplitStartResult<
    ProcessBeforeSplitProduced,
    SplitterProducesForOtherCases,
    Messages,
    StepErrors,
  > = Result<
    IntermediateFinalizedSplitStartOutcome<ProcessBeforeSplitProduced, SplitterProducesForOtherCases, Messages>,
    ProcessError<StepErrors>,
  >;

  impl<ProcessBeforeSplitProduced: ParamList, SplitterProducesForOtherCases, Messages: ProcessMessages>
    From<IntermediateFinalizedSplitStartOutcome<ProcessBeforeSplitProduced, SplitterProducesForOtherCases, Messages>>
    for IntermediateFinalizedSplitOutcome<ProcessBeforeSplitProduced, SplitterProducesForOtherCases, Messages>
  {
    #[inline(always)]
    fn from(
      outcome: IntermediateFinalizedSplitStartOutcome<
        ProcessBeforeSplitProduced,
        SplitterProducesForOtherCases,
        Messages,
      >,
    ) -> Self {
      match outcome {
        IntermediateFinalizedSplitStartOutcome::GoToCase {
          process_before_split_produced,
          splitter_produces_to_other_cases,
        } => Self::GoToCase { process_before_split_produced, splitter_produces_to_other_cases },
        IntermediateFinalizedSplitStartOutcome::Yield(a, b, c, d) => Self::Yield(a, b, c, d),
        IntermediateFinalizedSplitStartOutcome::Finish(a) => Self::Finish(a),
      }
    }
  }

  #[derive(Debug, PartialEq, Eq)]
  pub enum IntermediateFinalizedSplitOutcome<
    ProcessBeforeSplitProduced: ParamList,
    SplitterProducesForOtherCases,
    Messages: ProcessMessages,
  > {
    GoToCase {
      process_before_split_produced: ProcessBeforeSplitProduced,
      splitter_produces_to_other_cases: SplitterProducesForOtherCases,
    },
    Yield(Messages::FormMessage, SessionContext, CurrentRunYieldedAt, FormContext),
    YieldBack(Messages::FormMessage, CurrentRunYieldedAt, FormContext),
    Finish(Messages::FinalMessage),
    RetryUserInput(Messages::FormMessage, FormContext),
    Back,
  }

  pub type IntermediateFinalizedSplitResult<
    ProcessBeforeSplitProduced,
    SplitterProducesForOtherCases,
    Messages,
    StepErrors,
  > = Result<
    IntermediateFinalizedSplitOutcome<ProcessBeforeSplitProduced, SplitterProducesForOtherCases, Messages>,
    ProcessError<StepErrors>,
  >;

  #[derive(Debug, PartialEq, Eq)]
  pub enum IntermediateFlowingSplitStartOutcome<
    ProcessBeforeSplitProduced: ParamList,
    SplitterProducesForOtherCases,
    FlowingCaseProduced: ParamList,
    Messages: ProcessMessages,
  > {
    Continue(FlowingCaseProduced),
    GoToCase {
      process_before_split_produced: ProcessBeforeSplitProduced,
      splitter_produces_to_other_cases: SplitterProducesForOtherCases,
    },
    Yield(Messages::FormMessage, SessionContext, CurrentRunYieldedAt, FormContext),
    Finish(Messages::FinalMessage),
  }

  pub type IntermediateFlowingSplitStartResult<
    ProcessBeforeSplitProduced,
    SplitterProducesForOtherCases,
    FlowingCaseProduced,
    Messages,
    StepErrors,
  > = Result<
    IntermediateFlowingSplitStartOutcome<
      ProcessBeforeSplitProduced,
      SplitterProducesForOtherCases,
      FlowingCaseProduced,
      Messages,
    >,
    ProcessError<StepErrors>,
  >;

  impl<
    ProcessBeforeSplitProduced: ParamList,
    SplitterProducesForOtherCases,
    FlowingCaseProduced: ParamList,
    Messages: ProcessMessages,
  >
    From<
      IntermediateFlowingSplitStartOutcome<
        ProcessBeforeSplitProduced,
        SplitterProducesForOtherCases,
        FlowingCaseProduced,
        Messages,
      >,
    >
    for IntermediateFlowingSplitOutcome<
      ProcessBeforeSplitProduced,
      SplitterProducesForOtherCases,
      FlowingCaseProduced,
      Messages,
    >
  {
    #[inline(always)]
    fn from(
      outcome: IntermediateFlowingSplitStartOutcome<
        ProcessBeforeSplitProduced,
        SplitterProducesForOtherCases,
        FlowingCaseProduced,
        Messages,
      >,
    ) -> Self {
      match outcome {
        IntermediateFlowingSplitStartOutcome::Continue(a) => Self::Continue(a),
        IntermediateFlowingSplitStartOutcome::GoToCase {
          process_before_split_produced,
          splitter_produces_to_other_cases,
        } => Self::GoToCase { process_before_split_produced, splitter_produces_to_other_cases },
        IntermediateFlowingSplitStartOutcome::Yield(a, b, c, d) => Self::Yield(a, b, c, d),
        IntermediateFlowingSplitStartOutcome::Finish(a) => Self::Finish(a),
      }
    }
  }

  #[derive(Debug, PartialEq, Eq)]
  pub enum IntermediateFlowingSplitOutcome<
    ProcessBeforeSplitProduced: ParamList,
    SplitterProducesForOtherCases,
    FlowingCaseProduced: ParamList,
    Messages: ProcessMessages,
  > {
    Continue(FlowingCaseProduced), // includes ProcessBeforeSplitProduced
    GoToCase {
      process_before_split_produced: ProcessBeforeSplitProduced,
      splitter_produces_to_other_cases: SplitterProducesForOtherCases,
    },
    Yield(Messages::FormMessage, SessionContext, CurrentRunYieldedAt, FormContext),
    YieldBack(Messages::FormMessage, CurrentRunYieldedAt, FormContext),
    Finish(Messages::FinalMessage),
    RetryUserInput(Messages::FormMessage, FormContext),
    Back,
  }

  pub type IntermediateFlowingSplitResult<
    ProcessBeforeSplitProduced,
    SplitterProducesForOtherCases,
    FlowingCaseProduced,
    Messages,
    StepErrors,
  > = Result<
    IntermediateFlowingSplitOutcome<
      ProcessBeforeSplitProduced,
      SplitterProducesForOtherCases,
      FlowingCaseProduced,
      Messages,
    >,
    ProcessError<StepErrors>,
  >;
}

/// Outcome of a [`RunnableProcess::start_run`] call.
#[must_use]
#[derive(Debug, PartialEq, Eq)]
pub enum StartRunOutcome<FormMessage, FinalMessage> {
  /// Process paused at a form step; persist the returned context/step and present the form message.
  Yield(FormMessage, SessionContext, CurrentRunYieldedAt, FormContext),
  /// Process completed with a final message.
  Finish(FinalMessage),
}

pub type StartRunResult<Messages, StepErrors> = Result<
  StartRunOutcome<<Messages as ProcessMessages>::FormMessage, <Messages as ProcessMessages>::FinalMessage>,
  ProcessError<StepErrors>,
>;

impl<FormMessage, FinalMessage> From<StartRunOutcome<FormMessage, FinalMessage>>
  for RunOutcome<FormMessage, FinalMessage>
{
  #[inline(always)]
  fn from(outcome: StartRunOutcome<FormMessage, FinalMessage>) -> Self {
    match outcome {
      StartRunOutcome::Yield(a, b, c, d) => Self::Yield(a, b, c, d),
      StartRunOutcome::Finish(a) => Self::Finish(a),
    }
  }
}

/// Outcome of a single [`RunnableProcess::resume_run`] call.
#[must_use]
#[derive(Debug, PartialEq, Eq)]
pub enum RunOutcome<FormMessage, FinalMessage> {
  /// Process paused at a new form step; persist the returned context/step and present the form message.
  Yield(FormMessage, SessionContext, CurrentRunYieldedAt, FormContext),
  /// Process paused after navigating back to an already-visited form step whose [`SessionContext`] is unchanged.
  YieldBack(FormMessage, CurrentRunYieldedAt, FormContext),
  /// Process completed with a final message.
  Finish(FinalMessage),
  /// User input was rejected by the current form step; re-prompt with the updated [`FormContext`].
  RetryUserInput(FormMessage, FormContext),
  /// User requested navigating back to the previous form step.
  Back,
}

pub type RunResult<Messages, StepErrors> = Result<
  RunOutcome<<Messages as ProcessMessages>::FormMessage, <Messages as ProcessMessages>::FinalMessage>,
  ProcessError<StepErrors>,
>;

#[cfg(test)]
mod tests {
  use super::{FormContext, RunOutcome, SessionContext, StartRunOutcome};
  use std::mem::size_of;

  #[test]
  fn test_context_newtype_conversions() {
    let session = SessionContext::from_bytes(vec![1, 2, 3]);
    assert_eq!(session.as_bytes(), &[1, 2, 3]);
    assert_eq!(session.into_bytes(), vec![1, 2, 3]);

    let form = FormContext::from_bytes(vec![4, 5]);
    assert_eq!(form.as_bytes(), &[4, 5]);
    assert_eq!(form.into_bytes(), vec![4, 5]);

    assert_eq!(size_of::<SessionContext>(), 2 * size_of::<usize>());
    assert_eq!(size_of::<FormContext>(), 2 * size_of::<usize>());
    assert_eq!(size_of::<Option<FormContext>>(), 2 * size_of::<usize>());
    #[cfg(target_pointer_width = "64")]
    {
      assert_eq!(size_of::<StartRunOutcome<String, String>>(), 64);
      assert_eq!(size_of::<RunOutcome<String, String>>(), 64);
    }
  }
}

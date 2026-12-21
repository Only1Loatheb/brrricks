use crate::builder::finalized_process::FinalizedProcess;
use crate::builder::{FormContext, PreviousRunYieldedAt, RunResult, SessionContext, StartRunResult};
use crate::step::BackToken;

#[must_use]
pub struct RunnableProcess<UnderlyingProcess: FinalizedProcess> {
  pub(crate) finalized_process: UnderlyingProcess,
  pub(crate) name: &'static str,
  pub(crate) version: u32,
}

impl<UnderlyingProcess: FinalizedProcess> RunnableProcess<UnderlyingProcess> {
  pub async fn start_run(
    &self,
    entry_consumes: UnderlyingProcess::EntryConsumes,
    back_token: Option<BackToken>,
  ) -> StartRunResult<UnderlyingProcess::Messages, UnderlyingProcess::Errors> {
    self.finalized_process.run_from_entry(entry_consumes, back_token).await
  }

  pub async fn resume_run(
    &self,
    previous_run_produced: &SessionContext,
    previous_run_yielded_at: PreviousRunYieldedAt,
    user_input: &str,
    form_context: Option<&FormContext>,
    back_token: Option<BackToken>,
  ) -> RunResult<UnderlyingProcess::Messages, UnderlyingProcess::Errors> {
    self
      .finalized_process
      .resume_run(
        previous_run_produced.as_bytes(),
        previous_run_yielded_at,
        user_input,
        form_context.map(FormContext::as_bytes),
        back_token,
      )
      .await
  }

  #[must_use]
  pub const fn name(&self) -> &'static str {
    self.name
  }

  #[must_use]
  pub const fn version(&self) -> u32 {
    self.version
  }
}

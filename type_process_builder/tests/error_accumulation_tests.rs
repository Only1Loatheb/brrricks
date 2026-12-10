#![allow(clippy::unused_async_trait_impl)]
use std::error::Error;
use type_process_builder::builder::{
  FinalizedProcess, FlowingProcess, PreviousRunYieldedAt, ProcessError, RunOutcome, SplitProcess, StepIndex,
};
use type_process_builder::step::{
  BackToken, Final, Form, FormSplitter, FormWithContext, InputValidation, Operation, OperationOutcome, ProcessMessages,
  Splitter, entry,
};
use type_process_builder::{CNil, Coprod, Coproduct, HNil, ToRef, impl_step_error};
use typenum::{U0, U1, U2};

#[derive(Debug, PartialEq, Eq)]
struct Messages;
impl ProcessMessages for Messages {
  type FormMessage = String;
  type FinalMessage = String;
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("db error: {0}")]
struct DbError(&'static str);

#[derive(Debug, thiserror::Error)]
#[error("network error")]
struct NetworkError(#[source] std::io::Error);

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("validation error")]
struct ValidationError;

impl_step_error! {
  DbError => U0,
  NetworkError => U1,
  ValidationError => U2,
}

struct FailOpA(bool);
impl Operation for FailOpA {
  type Consumes = HNil;
  type Produces = HNil;
  type FinalMessage = String;
  type Error = Coprod![DbError];

  async fn handle(&self, _: <Self::Consumes as ToRef<'_>>::Ref) -> Result<OperationOutcome<HNil, String>, Self::Error> {
    if self.0 { Err(Coproduct::inject(DbError("op_a"))) } else { Ok(OperationOutcome::Successful(HNil)) }
  }
}

struct FailOpB(bool);
impl Operation for FailOpB {
  type Consumes = HNil;
  type Produces = HNil;
  type FinalMessage = String;
  // Intentionally repeats DbError (deduplicated via CoprodUnion) and adds NetworkError
  type Error = Coprod![DbError, NetworkError];

  async fn handle(&self, _: <Self::Consumes as ToRef<'_>>::Ref) -> Result<OperationOutcome<HNil, String>, Self::Error> {
    if self.0 {
      Err(Coproduct::inject(NetworkError(std::io::Error::other("timeout"))))
    } else {
      Ok(OperationOutcome::Successful(HNil))
    }
  }
}

struct FailForm {
  fail_create: bool,
  fail_input: bool,
}
impl Form for FailForm {
  type CreateFormConsumes = HNil;
  type ValidateInputConsumes = HNil;
  type Produces = HNil;
  type Context = ();
  type Messages = Messages;
  type Error = Coprod![ValidationError, DbError];

  async fn create_form(
    &self,
    _: <Self::CreateFormConsumes as ToRef<'_>>::Ref,
    _: Option<BackToken>,
  ) -> Result<FormWithContext<String, ()>, Self::Error> {
    if self.fail_create {
      Err(Coproduct::inject(DbError("form_create")))
    } else {
      Ok(FormWithContext("prompt".into(), ()))
    }
  }

  async fn handle_input(
    &self,
    _: <Self::ValidateInputConsumes as ToRef<'_>>::Ref,
    _: &str,
    (): (),
    _: Option<BackToken>,
  ) -> Result<InputValidation<HNil, Messages, ()>, Self::Error> {
    if self.fail_input { Err(Coproduct::inject(ValidationError)) } else { Ok(InputValidation::Successful(HNil)) }
  }
}

struct Case1;
struct Case2;

struct FailSplitter {
  fail: bool,
  pick_case1: bool,
}
impl Splitter for FailSplitter {
  type Consumes = HNil;
  type Produces = Coprod![(Case1, HNil), (Case2, HNil)];
  type Error = Coprod![DbError];

  async fn handle(&self, _: <Self::Consumes as ToRef<'_>>::Ref) -> Result<Self::Produces, Self::Error> {
    if self.fail {
      Err(Coproduct::inject(DbError("splitter")))
    } else if self.pick_case1 {
      Ok(Self::Produces::inject((Case1, HNil)))
    } else {
      Ok(Self::Produces::inject((Case2, HNil)))
    }
  }
}

struct FailFormSplitter {
  fail_create: bool,
  fail_input: bool,
  pick_case1: bool,
}
impl FormSplitter for FailFormSplitter {
  type CreateFormConsumes = HNil;
  type ValidateInputConsumes = HNil;
  type Produces = Coprod![(Case1, HNil), (Case2, HNil)];
  type Context = ();
  type Messages = Messages;
  type Error = Coprod![ValidationError];

  async fn create_form(
    &self,
    _: <Self::CreateFormConsumes as ToRef<'_>>::Ref,
    _: Option<BackToken>,
  ) -> Result<FormWithContext<String, ()>, Self::Error> {
    if self.fail_create {
      Err(Coproduct::inject(ValidationError))
    } else {
      Ok(FormWithContext("split_prompt".into(), ()))
    }
  }

  async fn handle_input(
    &self,
    _: <Self::ValidateInputConsumes as ToRef<'_>>::Ref,
    _: &str,
    (): (),
    _: Option<BackToken>,
  ) -> Result<InputValidation<Self::Produces, Messages, ()>, Self::Error> {
    if self.fail_input {
      Err(Coproduct::inject(ValidationError))
    } else if self.pick_case1 {
      Ok(InputValidation::Successful(Self::Produces::inject((Case1, HNil))))
    } else {
      Ok(InputValidation::Successful(Self::Produces::inject((Case2, HNil))))
    }
  }
}

struct FailFinal(bool);
impl Final for FailFinal {
  type Consumes = HNil;
  type FinalMessage = String;
  type Error = Coprod![DbError];

  async fn handle(&self, _: HNil) -> Result<String, Self::Error> {
    if self.0 { Err(Coproduct::inject(DbError("final"))) } else { Ok("done".into()) }
  }
}

#[cfg(test)]
fn empty_ctx() -> Vec<u8> {
  postcard::to_allocvec(&HNil).unwrap()
}

#[tokio::test]
async fn test_linear_error_accumulation_and_deduplication() {
  // FailOpA -> [DbError]
  // FailOpB -> [DbError, NetworkError] => deduplicated union is [NetworkError, DbError]
  // FailFinal -> [DbError]             => still [NetworkError, DbError]
  let process = entry::<HNil, Messages>().then(FailOpA(true)).then(FailOpB(false)).end(FailFinal(false)).build("p", 0);

  let err = process.resume_run(&empty_ctx(), PreviousRunYieldedAt(StepIndex::MIN), "", None, None).await.unwrap_err();
  // Targeted check via downcast_ref (type-checked against ErrorCoproduct)
  assert_eq!(err.downcast_ref::<DbError>(), Some(&DbError("op_a")));
  assert!(err.downcast_ref::<NetworkError>().is_none());
  assert_eq!(format!("{err}"), "db error: op_a");
  assert!(err.source().is_none());

  // Exhaustive handling via peel() + CNil absurd()
  let db = match err.peel() {
    Ok(NetworkError(_)) => panic!("unexpected NetworkError"),
    Err(rem) => match rem.peel() {
      Ok(db) => db,
      Err(rem) => match rem.peel() {
        Ok(ser) => panic!("unexpected SerializationError: {ser}"),
        Err(rem) => match rem.peel() {
          Ok(idx) => panic!("unexpected InvalidStepIndexError: {idx}"),
          Err(cnil) => cnil.absurd(),
        },
      },
    },
  };
  assert_eq!(db, DbError("op_a"));

  // Trigger NetworkError (and check Display, Debug, Error::source(), and downcast)
  let process_b =
    entry::<HNil, Messages>().then(FailOpA(false)).then(FailOpB(true)).end(FailFinal(false)).build("p", 0);
  let err_b =
    process_b.resume_run(&empty_ctx(), PreviousRunYieldedAt(StepIndex::MIN), "", None, None).await.unwrap_err();
  assert!(err_b.to_string().contains("network error"));
  assert!(format!("{err_b:?}").contains("network error"));
  assert!(err_b.downcast_ref::<NetworkError>().is_some());
  assert!(err_b.source().is_some());
  let err_b = err_b.downcast::<DbError>().unwrap_err();
  let net_err = err_b.downcast::<NetworkError>().expect("expected NetworkError");
  assert!(net_err.source().is_some());

  // Trigger FailFinal error
  let process_f =
    entry::<HNil, Messages>().then(FailOpA(false)).then(FailOpB(false)).end(FailFinal(true)).build("p", 0);
  let err_f =
    process_f.resume_run(&empty_ctx(), PreviousRunYieldedAt(StepIndex::MIN), "", None, None).await.unwrap_err();
  assert!(err_f.to_string().contains("db error: final"));
  assert_eq!(err_f.downcast_ref::<DbError>(), Some(&DbError("final")));
}

#[tokio::test]
async fn test_form_and_form_splitter_errors() {
  // Form create_form error
  let p_create = entry::<HNil, Messages>()
    .show(FailForm { fail_create: true, fail_input: false })
    .end(FailFinal(false))
    .build("p", 0);
  let err = p_create.resume_run(&empty_ctx(), PreviousRunYieldedAt(StepIndex::MIN), "", None, None).await.unwrap_err();
  assert!(err.to_string().contains("db error: form_create"));

  // Form handle_input error
  let p_input = entry::<HNil, Messages>()
    .show(FailForm { fail_create: false, fail_input: true })
    .end(FailFinal(false))
    .build("p", 0);
  let RunOutcome::Yield(_, ctx, yielded_at, form_ctx) =
    p_input.resume_run(&empty_ctx(), PreviousRunYieldedAt(StepIndex::MIN), "", None, None).await.unwrap()
  else {
    panic!("expected yield");
  };
  let err =
    p_input.resume_run(&ctx, PreviousRunYieldedAt(yielded_at.0), "hi", Some(&form_ctx), None).await.unwrap_err();
  assert!(err.to_string().contains("validation error"));

  // FormSplitter create_form error
  let p_fs_create = entry::<HNil, Messages>()
    .show_split(FailFormSplitter { fail_create: true, fail_input: false, pick_case1: true })
    .case_end(Case1, |x| x.end(FailFinal(false)))
    .case_end(Case2, |x| x.end(FailFinal(false)))
    .build("p", 0);
  let err =
    p_fs_create.resume_run(&empty_ctx(), PreviousRunYieldedAt(StepIndex::MIN), "", None, None).await.unwrap_err();
  assert!(err.to_string().contains("validation error"));

  // FormSplitter handle_input error
  let p_fs_input = entry::<HNil, Messages>()
    .show_split(FailFormSplitter { fail_create: false, fail_input: true, pick_case1: true })
    .case_end(Case1, |x| x.end(FailFinal(false)))
    .case_end(Case2, |x| x.end(FailFinal(false)))
    .build("p", 0);
  let RunOutcome::Yield(_, ctx, yielded_at, form_ctx) =
    p_fs_input.resume_run(&empty_ctx(), PreviousRunYieldedAt(StepIndex::MIN), "", None, None).await.unwrap()
  else {
    panic!("expected yield");
  };
  let err =
    p_fs_input.resume_run(&ctx, PreviousRunYieldedAt(yielded_at.0), "1", Some(&form_ctx), None).await.unwrap_err();
  assert!(err.to_string().contains("validation error"));
}

#[tokio::test]
async fn test_split_branch_error_accumulation() {
  // Error from splitter itself
  let p_split_err = entry::<HNil, Messages>()
    .split(FailSplitter { fail: true, pick_case1: true })
    .case_via(Case1, |x| x.then(FailOpB(false)))
    .case_via(Case2, |x| x.show(FailForm { fail_create: false, fail_input: false }))
    .end(FailFinal(false))
    .build("p", 0);
  let err =
    p_split_err.resume_run(&empty_ctx(), PreviousRunYieldedAt(StepIndex::MIN), "", None, None).await.unwrap_err();
  assert!(err.to_string().contains("db error: splitter"));

  // Error from Case1 (flowing split)
  let p_case1_err = entry::<HNil, Messages>()
    .split(FailSplitter { fail: false, pick_case1: true })
    .case_via(Case1, |x| x.then(FailOpB(true)))
    .case_via(Case2, |x| x.show(FailForm { fail_create: false, fail_input: false }))
    .end(FailFinal(false))
    .build("p", 0);
  let err =
    p_case1_err.resume_run(&empty_ctx(), PreviousRunYieldedAt(StepIndex::MIN), "", None, None).await.unwrap_err();
  assert!(err.to_string().contains("network error"));

  // Error from Case2 (flowing split)
  let p_case2_err = entry::<HNil, Messages>()
    .split(FailSplitter { fail: false, pick_case1: false })
    .case_via(Case1, |x| x.then(FailOpB(false)))
    .case_via(Case2, |x| x.show(FailForm { fail_create: true, fail_input: false }))
    .end(FailFinal(false))
    .build("p", 0);
  let err =
    p_case2_err.resume_run(&empty_ctx(), PreviousRunYieldedAt(StepIndex::MIN), "", None, None).await.unwrap_err();
  assert!(err.to_string().contains("db error: form_create"));

  // Error from finalized split Case1 and Case2
  let p_fin_case1 = entry::<HNil, Messages>()
    .split(FailSplitter { fail: false, pick_case1: true })
    .case_end(Case1, |x| x.then(FailOpA(true)).end(FailFinal(false)))
    .case_end(Case2, |x| x.then(FailOpB(true)).end(FailFinal(false)))
    .build("p", 0);
  let err =
    p_fin_case1.resume_run(&empty_ctx(), PreviousRunYieldedAt(StepIndex::MIN), "", None, None).await.unwrap_err();
  assert!(err.to_string().contains("db error: op_a"));

  let p_fin_case2 = entry::<HNil, Messages>()
    .split(FailSplitter { fail: false, pick_case1: false })
    .case_end(Case1, |x| x.then(FailOpA(true)).end(FailFinal(false)))
    .case_end(Case2, |x| x.then(FailOpB(true)).end(FailFinal(false)))
    .build("p", 0);
  let err =
    p_fin_case2.resume_run(&empty_ctx(), PreviousRunYieldedAt(StepIndex::MIN), "", None, None).await.unwrap_err();
  assert!(err.to_string().contains("network error"));
}

#[tokio::test]
async fn test_then_via_error_accumulation() {
  let p_before = entry::<HNil, Messages>()
    .then(FailOpA(true))
    .then_via(entry::<HNil, Messages>().then(FailOpB(false)))
    .end(FailFinal(false))
    .build("p", 0);
  let err = p_before.resume_run(&empty_ctx(), PreviousRunYieldedAt(StepIndex::MIN), "", None, None).await.unwrap_err();
  assert_eq!(err.downcast_ref::<DbError>(), Some(&DbError("op_a")));

  let p_sub = entry::<HNil, Messages>()
    .then(FailOpA(false))
    .then_via(entry::<HNil, Messages>().then(FailOpB(true)))
    .end(FailFinal(false))
    .build("p", 0);
  let err = p_sub.resume_run(&empty_ctx(), PreviousRunYieldedAt(StepIndex::MIN), "", None, None).await.unwrap_err();
  assert!(err.downcast_ref::<NetworkError>().is_some());

  let p_sub_form_input = entry::<HNil, Messages>()
    .then(FailOpA(false))
    .then_via(entry::<HNil, Messages>().show(FailForm { fail_create: false, fail_input: true }))
    .end(FailFinal(false))
    .build("p", 0);
  let RunOutcome::Yield(_, ctx, yielded_at, form_ctx) =
    p_sub_form_input.resume_run(&empty_ctx(), PreviousRunYieldedAt(StepIndex::MIN), "", None, None).await.unwrap()
  else {
    panic!("expected yield");
  };
  let err = p_sub_form_input
    .resume_run(&ctx, PreviousRunYieldedAt(yielded_at.0), "hi", Some(&form_ctx), None)
    .await
    .unwrap_err();
  assert_eq!(err.downcast_ref::<ValidationError>(), Some(&ValidationError));
}

#[tokio::test]
async fn test_three_case_split_resume_errors() {
  struct Case3;
  struct PickThreeSplitter(u8);
  impl Splitter for PickThreeSplitter {
    type Consumes = HNil;
    type Produces = Coprod![(Case1, HNil), (Case2, HNil), (Case3, HNil)];
    type Error = CNil;

    async fn handle(&self, _: <Self::Consumes as ToRef<'_>>::Ref) -> Result<Self::Produces, Self::Error> {
      Ok(match self.0 {
        1 => Self::Produces::inject((Case1, HNil)),
        2 => Self::Produces::inject((Case2, HNil)),
        _ => Self::Produces::inject((Case3, HNil)),
      })
    }
  }

  // Error in process_before.resume_run before show_split
  let p_before_fs = entry::<HNil, Messages>()
    .show(FailForm { fail_create: false, fail_input: true })
    .show_split(FailFormSplitter { fail_create: false, fail_input: false, pick_case1: true })
    .case_end(Case1, |x| x.end(FailFinal(false)))
    .case_end(Case2, |x| x.end(FailFinal(false)))
    .build("p", 0);
  let RunOutcome::Yield(_, ctx, y, fctx) =
    p_before_fs.resume_run(&empty_ctx(), PreviousRunYieldedAt(StepIndex::MIN), "", None, None).await.unwrap()
  else {
    panic!("expected yield");
  };
  let err = p_before_fs.resume_run(&ctx, PreviousRunYieldedAt(y.0), "hi", Some(&fctx), None).await.unwrap_err();
  assert_eq!(err.downcast_ref::<ValidationError>(), Some(&ValidationError));

  // 3-case all-flowing split: errors in Case1 (via split_process_before) and Case2 (via this_case)
  for case_num in [1u8, 2] {
    let p = entry::<HNil, Messages>()
      .split(PickThreeSplitter(case_num))
      .case_via(Case1, |x| x.show(FailForm { fail_create: false, fail_input: true }))
      .case_via(Case2, |x| x.show(FailForm { fail_create: false, fail_input: true }))
      .case_via(Case3, |x| x.show(FailForm { fail_create: false, fail_input: false }))
      .end(FailFinal(false))
      .build("p", 0);
    let RunOutcome::Yield(_, ctx, y, fctx) =
      p.resume_run(&empty_ctx(), PreviousRunYieldedAt(StepIndex::MIN), "", None, None).await.unwrap()
    else {
      panic!("expected yield");
    };
    let err = p.resume_run(&ctx, PreviousRunYieldedAt(y.0), "hi", Some(&fctx), None).await.unwrap_err();
    assert_eq!(err.downcast_ref::<ValidationError>(), Some(&ValidationError));
  }

  // 3-case mixed split (case_via -> case_end -> case_end): errors in Case1, Case2, and Case3
  for case_num in [1u8, 2, 3] {
    let p = entry::<HNil, Messages>()
      .split(PickThreeSplitter(case_num))
      .case_via(Case1, |x| x.show(FailForm { fail_create: false, fail_input: true }))
      .case_end(Case2, |x| x.show(FailForm { fail_create: false, fail_input: true }).end(FailFinal(false)))
      .case_end(Case3, |x| x.show(FailForm { fail_create: false, fail_input: true }).end(FailFinal(false)))
      .end(FailFinal(false))
      .build("p", 0);
    let RunOutcome::Yield(_, ctx, y, fctx) =
      p.resume_run(&empty_ctx(), PreviousRunYieldedAt(StepIndex::MIN), "", None, None).await.unwrap()
    else {
      panic!("expected yield");
    };
    let err = p.resume_run(&ctx, PreviousRunYieldedAt(y.0), "hi", Some(&fctx), None).await.unwrap_err();
    assert_eq!(err.downcast_ref::<ValidationError>(), Some(&ValidationError));
  }
}

#[tokio::test]
async fn test_then_end_error_accumulation() {
  let p_before = entry::<HNil, Messages>()
    .then(FailOpA(true))
    .then_end(entry::<HNil, Messages>().then(FailOpB(false)).end(FailFinal(false)))
    .build("p", 0);
  let err = p_before.resume_run(&empty_ctx(), PreviousRunYieldedAt(StepIndex::MIN), "", None, None).await.unwrap_err();
  assert_eq!(err.downcast_ref::<DbError>(), Some(&DbError("op_a")));

  let p_sub = entry::<HNil, Messages>()
    .then(FailOpA(false))
    .then_end(entry::<HNil, Messages>().then(FailOpB(true)).end(FailFinal(false)))
    .build("p", 0);
  let err = p_sub.resume_run(&empty_ctx(), PreviousRunYieldedAt(StepIndex::MIN), "", None, None).await.unwrap_err();
  assert!(err.downcast_ref::<NetworkError>().is_some());
}

#[tokio::test]
async fn test_infallible_process_has_library_errors() {
  struct InfallibleFinal;
  impl Final for InfallibleFinal {
    type Consumes = HNil;
    type FinalMessage = String;
    type Error = CNil;

    async fn handle(&self, _: HNil) -> Result<String, CNil> {
      Ok("ok".into())
    }
  }

  let process = entry::<HNil, Messages>().end(InfallibleFinal).build("infallible", 0);
  let res: Result<RunOutcome<Messages>, ProcessError<type_process_builder::builder::LibraryErrors>> =
    process.resume_run(&empty_ctx(), PreviousRunYieldedAt(StepIndex::MIN), "", None, None).await;
  assert_eq!(res.unwrap(), RunOutcome::Finish("ok".into()));

  let idx_err = process.resume_run(&empty_ctx(), PreviousRunYieldedAt(999), "", None, None).await.unwrap_err();
  assert!(idx_err.to_string().contains("invalid step index: 999"));
  let idx = idx_err.peel().unwrap_err().peel().unwrap_or_else(|cnil| cnil.absurd());
  assert_eq!(idx.0, 999);

  let ser_err = type_process_builder::builder::SerializationError::DeserializeUnexpectedEnd;
  assert!(ser_err.to_string().contains("failed to serialize or deserialize process state"));
  assert!(ser_err.source().is_none());
}

#[tokio::test]
async fn test_process_error_context_preserves_typing_and_formats() {
  use type_process_builder::builder::{InvalidStepIndexError, ProcessErrorContext, SerializationError};
  use type_process_builder::match_process_error_ref;

  let process = entry::<HNil, Messages>().then(FailOpA(true)).then(FailOpB(false)).end(FailFinal(false)).build("p", 0);

  let err = process
    .resume_run(&empty_ctx(), PreviousRunYieldedAt(StepIndex::MIN), "", None, None)
    .await
    .context("running op_a")
    .context("via result")
    .with_context(|| format!("session {}", 42))
    .unwrap_err();

  // Direct methods on ProcessError and ContextualProcessError
  let process_b =
    entry::<HNil, Messages>().then(FailOpA(false)).then(FailOpB(true)).end(FailFinal(false)).build("p", 0);
  let direct_ctx = process_b
    .resume_run(&empty_ctx(), PreviousRunYieldedAt(StepIndex::MIN), "", None, None)
    .await
    .unwrap_err()
    .context("direct_1")
    .context("direct_2")
    .with_context(|| "direct_3");
  assert!(direct_ctx.chain().count() >= 3);
  assert!(direct_ctx.source().is_some());

  let direct_result_lazy = process_b
    .resume_run(&empty_ctx(), PreviousRunYieldedAt(StepIndex::MIN), "", None, None)
    .await
    .with_context(|| "result_lazy_1")
    .unwrap_err();
  assert_eq!(format!("{direct_result_lazy}"), "result_lazy_1");

  let direct_lazy = process_b
    .resume_run(&empty_ctx(), PreviousRunYieldedAt(StepIndex::MIN), "", None, None)
    .await
    .unwrap_err()
    .with_context(|| "lazy_1");
  assert_eq!(format!("{direct_lazy}"), "lazy_1");

  assert_eq!(format!("{err}"), "session 42");
  assert_eq!(format!("{err:#}"), "session 42: via result: running op_a: db error: op_a");
  let dbg = format!("{err:?}");
  assert!(dbg.contains("session 42"));
  assert!(dbg.contains("Caused by:"));
  assert!(dbg.contains("running op_a"));
  assert!(dbg.contains("db error: op_a"));
  assert!(err.source().is_some());
  assert_eq!(err.chain().count(), 4);

  // By-reference inspection and exhaustive matching still work after context is attached
  assert_eq!(err.downcast_ref::<DbError>(), Some(&DbError("op_a")));
  assert!(err.downcast_ref::<NetworkError>().is_none());

  // Put non-matching variants before DbError so ContextualProcessErrorView::pluck hits both Err and Ok
  let msg = match_process_error_ref!(err, {
    NetworkError as net => panic!("unexpected net: {net}"),
    InvalidStepIndexError as idx => panic!("unexpected idx: {idx}"),
    DbError as DbError(inner) => format!("db:{inner}"),
    SerializationError as ser => panic!("unexpected ser: {ser}"),
  });
  assert_eq!(msg, "db:op_a");

  let partial = match_process_error_ref!(err, {
    NetworkError as _ => "net",
    _ => "other",
  });
  assert_eq!(partial, "other");
}

#[tokio::test]
async fn test_match_process_error_exhaustive_out_of_order_and_partial() {
  use type_process_builder::builder::{InvalidStepIndexError, SerializationError};
  use type_process_builder::match_process_error;

  let process = entry::<HNil, Messages>().then(FailOpA(true)).then(FailOpB(false)).end(FailFinal(false)).build("p", 0);
  let err = process.resume_run(&empty_ctx(), PreviousRunYieldedAt(StepIndex::MIN), "", None, None).await.unwrap_err();

  // Exhaustive match in arbitrary order (DbError before NetworkError, etc.)
  let msg = match_process_error!(err, {
    DbError as DbError(inner) => format!("db:{inner}"),
    InvalidStepIndexError as idx => panic!("unexpected idx: {idx}"),
    NetworkError as net => panic!("unexpected net: {net}"),
    SerializationError as ser => panic!("unexpected ser: {ser}"),
  });
  assert_eq!(msg, "db:op_a");

  // Partial match with `_ as rem` fallback
  let process_b =
    entry::<HNil, Messages>().then(FailOpA(false)).then(FailOpB(true)).end(FailFinal(false)).build("p", 0);
  let err_b =
    process_b.resume_run(&empty_ctx(), PreviousRunYieldedAt(StepIndex::MIN), "", None, None).await.unwrap_err();

  let handled = match_process_error!(err_b, {
    DbError as _ => "db".to_string(),
    _ as remaining => format!("other: {remaining}"),
  });
  assert!(handled.starts_with("other: network error"));
}

#[cfg(all(test, target_pointer_width = "64"))]
mod size_asserts {
  use super::ProcessError;
  use crate::{Coprod, impl_step_error};
  use typenum::*;

  #[derive(Debug, thiserror::Error)]
  #[error("network error")]
  struct NetworkError(#[source] std::io::Error);

  #[derive(Debug, thiserror::Error)]
  #[error("other error")]
  struct OtherError(#[source] std::io::Error);

  #[derive(Debug, thiserror::Error)]
  #[error("another error")]
  struct AnotherError(#[source] std::io::Error);

  #[derive(Debug, thiserror::Error)]
  #[error("huge error")]
  #[allow(dead_code)]
  struct HugeError([u8; 1024]);

  impl_step_error! {
    NetworkError =>  U0,
    OtherError =>  U1,
    AnotherError =>  U2,
    HugeError => U3,
  }

  const _: () = assert!(size_of::<ProcessError<Coprod!(NetworkError, OtherError, AnotherError, HugeError)>>() == 8);
  const _: () = assert!(size_of::<ProcessError<crate::CNil>>() == 8);
  const _: () = assert!(
    size_of::<
      type_process_builder::builder::ContextualProcessError<Coprod!(NetworkError, OtherError, AnotherError, HugeError)>,
    >()
      == 8
  );
  const _: () = assert!(size_of::<type_process_builder::builder::ContextualProcessError<crate::CNil>>() == 8);
}

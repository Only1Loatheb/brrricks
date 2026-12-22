use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::rc::Rc;
use type_process_builder::builder::{FinalizedProcess, FlowingProcess, StartRunOutcome};
use type_process_builder::step::{Final, Operation, OperationOutcome, ProcessMessages, entry};
use type_process_builder::{
  CNil, Coprod, Coproduct, HList, ToRef, hlist, hlist_pat, impl_param_value, impl_step_error, match_error,
};
use typenum::{U0, U1};
use wstd::http::{Body, Client, Request, Response, StatusCode};

struct Messages;
impl ProcessMessages for Messages {
  type FormMessage = String;
  type FinalMessage = String;
}

#[derive(Serialize, Deserialize)]
struct UpstreamUrl(String);

#[derive(Serialize, Deserialize)]
struct UpstreamResponse {
  body: String,
  call_count: u32,
}

impl_param_value! {
  UpstreamUrl => U0,
  UpstreamResponse => U1,
}

/// Genuinely `!Send` and `!Sync` step error (wraps `Rc<str>`).
#[derive(Debug)]
struct HttpCallError(Rc<str>);

impl Display for HttpCallError {
  fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
    write!(f, "upstream http error: {}", self.0)
  }
}

impl Error for HttpCallError {}

impl_step_error!(HttpCallError, U0);

/// Genuinely `!Send` and `!Sync` step holding an `Rc<RefCell<u32>>` and making a `!Send`
/// outgoing WASI HTTP call via `wstd::http::Client`.
struct FetchUpstreamOperation {
  call_counter: Rc<RefCell<u32>>,
}

impl Operation for FetchUpstreamOperation {
  type Consumes = HList![UpstreamUrl];
  type Produces = HList![UpstreamResponse];
  type FinalMessage = String;
  type Error = Coprod![HttpCallError];

  async fn handle(
    &self,
    hlist_pat![UpstreamUrl(url)]: <Self::Consumes as ToRef<'_>>::Ref,
  ) -> Result<OperationOutcome<Self::Produces, Self::FinalMessage>, Self::Error> {
    let call_count = {
      let mut count = self.call_counter.borrow_mut();
      *count += 1;
      *count
    };

    let req = Request::get(url.as_str())
      .body(Body::empty())
      .map_err(|err| Coproduct::inject(HttpCallError(Rc::from(err.to_string()))))?;

    let resp =
      Client::new().send(req).await.map_err(|err| Coproduct::inject(HttpCallError(Rc::from(err.to_string()))))?;

    let status = resp.status();
    let body = resp
      .into_body()
      .str_contents()
      .await
      .map_err(|err| Coproduct::inject(HttpCallError(Rc::from(err.to_string()))))?
      .to_owned();

    if !status.is_success() {
      return Err(Coproduct::inject(HttpCallError(Rc::from(format!("status {status}: {body}")))));
    }

    Ok(OperationOutcome::Successful(hlist![UpstreamResponse { body, call_count }]))
  }
}

struct FormatFinal;

impl Final for FormatFinal {
  type Consumes = HList![UpstreamResponse];
  type FinalMessage = String;
  type Error = CNil;

  async fn handle(&self, hlist_pat![resp]: Self::Consumes) -> Result<Self::FinalMessage, Self::Error> {
    Ok(format!("wasm-ok(calls={}): {}", resp.call_count, resp.body))
  }
}

#[wstd::http_server]
async fn main(request: Request<Body>) -> Result<Response<Body>, wstd::http::Error> {
  let Some(upstream_url) = request.headers().get("x-upstream-url").and_then(|v| v.to_str().ok()) else {
    return Ok(Response::builder().status(StatusCode::BAD_REQUEST).body(Body::from("missing x-upstream-url header"))?);
  };

  let process = entry::<HList![UpstreamUrl], Messages>()
    .then(FetchUpstreamOperation { call_counter: Rc::new(RefCell::new(0)) })
    .end(FormatFinal)
    .build("wasm_http_demo", 1);

  match process.start_run(hlist![UpstreamUrl(upstream_url.to_owned())], None).await {
    Ok(StartRunOutcome::Finish(msg)) => Ok(Response::builder().status(StatusCode::OK).body(Body::from(msg))?),
    Ok(StartRunOutcome::Yield(..)) => {
      Ok(Response::builder().status(StatusCode::INTERNAL_SERVER_ERROR).body(Body::from("unexpected yield"))?)
    },
    Err(err) => {
      let body = match_error!(err, {
        http_err => http_err.to_string(),
        ser_err => ser_err.to_string(),
        idx_err => idx_err.to_string(),
      });
      Ok(Response::builder().status(StatusCode::BAD_GATEWAY).body(Body::from(body))?)
    },
  }
}

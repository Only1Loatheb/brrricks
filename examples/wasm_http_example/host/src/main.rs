use bytes::Bytes;
use http::{Request, Response, StatusCode};
use http_body_util::{BodyExt, Empty, Full};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::TokioIo;
use std::net::SocketAddr;
use std::path::PathBuf;
use tokio::net::TcpListener;
use wasmtime::component::{Component, Linker, ResourceTable};
use wasmtime::{Config, Engine, Store};
use wasmtime_wasi::{WasiCtx, WasiCtxBuilder, WasiCtxView, WasiView};
use wasmtime_wasi_http::p2::bindings::ProxyPre;
use wasmtime_wasi_http::p2::body::HyperOutgoingBody;
use wasmtime_wasi_http::{WasiHttpCtx, WasiHttpCtxView, WasiHttpView, default_hooks};

struct HostState {
  wasi: WasiCtx,
  http: WasiHttpCtx,
  table: ResourceTable,
}

impl WasiView for HostState {
  fn ctx(&mut self) -> WasiCtxView<'_> {
    WasiCtxView { ctx: &mut self.wasi, table: &mut self.table }
  }
}

impl WasiHttpView for HostState {
  fn http(&mut self) -> WasiHttpCtxView<'_> {
    WasiHttpCtxView { ctx: &mut self.http, table: &mut self.table, hooks: default_hooks() }
  }
}

async fn start_mock_upstream() -> SocketAddr {
  let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind mock upstream");
  let addr = listener.local_addr().expect("local addr");
  tokio::spawn(async move {
    while let Ok((stream, _)) = listener.accept().await {
      tokio::spawn(async move {
        let io = TokioIo::new(stream);
        let svc = service_fn(|req: Request<hyper::body::Incoming>| async move {
          let resp = match req.uri().path() {
            "/hello" => Response::builder()
              .status(StatusCode::OK)
              .body(Full::new(Bytes::from_static(b"hello from host upstream")))
              .expect("build ok"),
            _ => Response::builder()
              .status(StatusCode::INTERNAL_SERVER_ERROR)
              .body(Full::new(Bytes::from_static(b"upstream failed")))
              .expect("build err"),
          };
          Ok::<_, std::convert::Infallible>(resp)
        });
        let _ = http1::Builder::new().serve_connection(io, svc).await;
      });
    }
  });
  addr
}

async fn invoke_wasm(engine: &Engine, proxy_pre: &ProxyPre<HostState>, upstream_url: &str) -> (StatusCode, String) {
  let mut store = Store::new(
    engine,
    HostState {
      wasi: WasiCtxBuilder::new().inherit_stdout().inherit_stderr().build(),
      http: WasiHttpCtx::new(),
      table: ResourceTable::new(),
    },
  );

  let (sender, receiver) = tokio::sync::oneshot::channel();
  let req = Request::builder()
    .method("GET")
    .uri("http://localhost/")
    .header("x-upstream-url", upstream_url)
    .body(Empty::<Bytes>::new().map_err(|never| match never {}).boxed_unsync())
    .expect("build incoming request");

  let req_handle = store
    .data_mut()
    .http()
    .new_incoming_request(wasmtime_wasi_http::p2::bindings::http::types::Scheme::Http, req)
    .expect("new incoming request");
  let out_handle = store.data_mut().http().new_response_outparam(sender).expect("new response outparam");

  let proxy = proxy_pre.instantiate_async(&mut store).await.expect("instantiate proxy");
  let task =
    tokio::spawn(
      async move { proxy.wasi_http_incoming_handler().call_handle(&mut store, req_handle, out_handle).await },
    );

  let resp: Response<HyperOutgoingBody> = receiver.await.expect("recv response").expect("wasi http response");
  let status = resp.status();
  let body = resp.into_body().collect().await.expect("collect body").to_bytes();
  task.await.expect("join wasm task").expect("call_handle succeeded");
  (status, String::from_utf8(body.to_vec()).expect("utf8 body"))
}

fn guest_wasm_path() -> PathBuf {
  PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../guest/target/wasm32-wasip2/debug/wasm_http_guest.wasm")
}

async fn run_e2e() {
  let wasm_path = guest_wasm_path();
  assert!(
    wasm_path.exists(),
    "guest wasm not found at {}; build it first with: cargo build --manifest-path examples/wasm_http_example/guest/Cargo.toml --target wasm32-wasip2",
    wasm_path.display()
  );

  let upstream_addr = start_mock_upstream().await;

  let engine = Engine::new(&Config::new()).expect("create wasmtime engine");
  let component = Component::from_file(&engine, &wasm_path).expect("load guest wasm component");

  let mut linker: Linker<HostState> = Linker::new(&engine);
  wasmtime_wasi::p2::add_to_linker_async(&mut linker).expect("add wasi p2");
  wasmtime_wasi_http::p2::add_only_http_to_linker_async(&mut linker).expect("add wasi http p2");
  let proxy_pre = ProxyPre::new(linker.instantiate_pre(&component).expect("instantiate_pre")).expect("proxy_pre");

  // 1. Happy path: incoming HTTP -> !Send type_process_builder -> outgoing HTTP -> Final response
  let ok_url = format!("http://{upstream_addr}/hello");
  let (status, body) = invoke_wasm(&engine, &proxy_pre, &ok_url).await;
  assert_eq!(status, StatusCode::OK);
  assert_eq!(body, "wasm-ok(calls=1): hello from host upstream");
  println!("OK response: {status} -> {body}");

  // 2. Error path: upstream 500 -> !Send HttpCallError(Rc<str>) -> ProcessError + match_error! -> 502
  let fail_url = format!("http://{upstream_addr}/fail");
  let (status, body) = invoke_wasm(&engine, &proxy_pre, &fail_url).await;
  assert_eq!(status, StatusCode::BAD_GATEWAY);
  assert_eq!(body, "upstream http error: status 500 Internal Server Error: upstream failed");
  println!("ERR response: {status} -> {body}");
}

#[tokio::main]
async fn main() {
  run_e2e().await;
}

#[tokio::test]
async fn test_wasm_http_incoming_and_outgoing() {
  run_e2e().await;
}

//! A local stand-in for core_operations. Each test says what core answers and can then check what
//! the gateway asked for and what it gave the caller.
#![allow(dead_code, clippy::result_large_err)]

use bytes::{Buf, BufMut};
use graphql::{schema, AuthSource, Context, JWKSet};
use prost::Message;
use proto::tonic::codec::{Codec, DecodeBuf, Decoder, EncodeBuf, Encoder};
use proto::tonic::codegen::{http, BoxFuture, Service};
use proto::tonic::server::{Grpc, NamedService, UnaryService};
use proto::tonic::{body::BoxBody, transport::Server, Request, Response, Status};
use std::convert::Infallible;
use std::sync::{Arc, Mutex, OnceLock};
use std::task::{self, Poll};
use warp::Filter;

/// The method core was asked for, and the encoded request.
pub type Call = (String, Vec<u8>);
type Answer = dyn Fn(&str, &[u8]) -> Result<Vec<u8>, Status> + Send + Sync;

/// The gateway keeps one connection to core for the whole process, so all tests share one server
/// and take turns with it.
static ONE_AT_A_TIME: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
static SERVER: OnceLock<StandIn> = OnceLock::new();

pub struct Core {
    _turn: tokio::sync::MutexGuard<'static, ()>,
}

impl Core {
    pub async fn start(
        answer: impl Fn(&str, &[u8]) -> Result<Vec<u8>, Status> + Send + Sync + 'static,
    ) -> Self {
        let turn = ONE_AT_A_TIME.lock().await;
        let server = SERVER.get_or_init(serve);
        *server.answer.lock().unwrap() = Arc::new(answer);
        server.calls.lock().unwrap().clear();
        Self { _turn: turn }
    }

    pub fn calls(&self, method: &str) -> Vec<Vec<u8>> {
        let calls = SERVER.get().unwrap().calls.lock().unwrap();
        let wanted = calls.iter().filter(|(name, _)| name == method);
        wanted.map(|(_, request)| request.clone()).collect()
    }

    pub fn total_calls(&self) -> usize {
        SERVER.get().unwrap().calls.lock().unwrap().len()
    }
}

/// Runs on its own thread, because each `#[tokio::test]` stops its runtime when it ends.
fn serve() -> StandIn {
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = port.local_addr().unwrap();
    drop(port);
    let service = StandIn {
        answer: Arc::new(Mutex::new(Arc::new(|method, _| {
            Err(Status::unimplemented(method.to_string()))
        }))),
        calls: Arc::default(),
    };
    let served = service.clone();
    let (ready, connected) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        runtime.block_on(async {
            let server = Server::builder().add_service(served).serve(address);
            let server = tokio::spawn(server);
            while tokio::net::TcpStream::connect(address).await.is_err() {
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
            // The gateway's shared connection lives as long as the runtime that opened it.
            std::env::set_var("GRPC_URL", format!("http://{address}"));
            let connect = graphql::resolvers::grpc_client::connect_grpc_client_with_metadata;
            assert!(connect(None).await.is_ok(), "no connection to the stand-in");
            ready.send(()).unwrap();
            server.await.unwrap().expect("core stand-in");
        });
    });
    connected.recv().expect("core stand-in did not start");
    service
}

/// The encoded form of an answer.
pub fn reply(message: impl Message) -> Result<Vec<u8>, Status> {
    Ok(message.encode_to_vec())
}

#[derive(Clone)]
struct StandIn {
    answer: Arc<Mutex<Arc<Answer>>>,
    calls: Arc<Mutex<Vec<Call>>>,
}

impl NamedService for StandIn {
    const NAME: &'static str = "grpc_services.GRPCServices";
}

impl Service<http::Request<BoxBody>> for StandIn {
    type Response = http::Response<BoxBody>;
    type Error = Infallible;
    type Future = BoxFuture<Self::Response, Self::Error>;

    fn poll_ready(&mut self, _: &mut task::Context<'_>) -> Poll<Result<(), Infallible>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, request: http::Request<BoxBody>) -> Self::Future {
        let path = request.uri().path();
        let method = path.rsplit('/').next().unwrap_or_default().to_string();
        let call = OneCall {
            method,
            core: self.clone(),
        };
        Box::pin(async move { Ok(Grpc::new(Bytes).unary(call, request).await) })
    }
}

struct OneCall {
    method: String,
    core: StandIn,
}

impl UnaryService<Vec<u8>> for OneCall {
    type Response = Vec<u8>;
    type Future = BoxFuture<Response<Vec<u8>>, Status>;

    fn call(&mut self, request: Request<Vec<u8>>) -> Self::Future {
        let request = request.into_inner();
        let core = self.core.clone();
        let method = self.method.clone();
        core.calls
            .lock()
            .unwrap()
            .push((method.clone(), request.clone()));
        let answer = core.answer.lock().unwrap().clone();
        // An answer may block, as a core that is stuck does.
        Box::pin(async move {
            tokio::task::spawn_blocking(move || answer(&method, &request))
                .await
                .unwrap_or_else(|e| Err(Status::internal(e.to_string())))
                .map(Response::new)
        })
    }
}

/// Passes messages on as they are; the tests encode and decode them.
#[derive(Clone, Copy)]
struct Bytes;

impl Codec for Bytes {
    type Encode = Vec<u8>;
    type Decode = Vec<u8>;
    type Encoder = Self;
    type Decoder = Self;
    fn encoder(&mut self) -> Self {
        *self
    }
    fn decoder(&mut self) -> Self {
        *self
    }
}

impl Encoder for Bytes {
    type Item = Vec<u8>;
    type Error = Status;
    fn encode(&mut self, item: Vec<u8>, buffer: &mut EncodeBuf<'_>) -> Result<(), Status> {
        buffer.put_slice(&item);
        Ok(())
    }
}

impl Decoder for Bytes {
    type Item = Vec<u8>;
    type Error = Status;
    fn decode(&mut self, buffer: &mut DecodeBuf<'_>) -> Result<Option<Vec<u8>>, Status> {
        Ok(Some(buffer.copy_to_bytes(buffer.remaining()).to_vec()))
    }
}

pub fn guest() -> Context {
    caller(AuthSource::Session("0".into()), false)
}

pub fn customer(user_id: &str) -> Context {
    caller(AuthSource::Jwt(user_id.into()), false)
}

pub fn admin() -> Context {
    caller(AuthSource::Jwt("1".into()), true)
}

fn caller(auth: AuthSource, is_admin: bool) -> Context {
    Context {
        jwks: JWKSet { keys: vec![] },
        redis_url: None,
        auth: Some(auth),
        request_id: None,
        idempotency_key: None,
        client_action: None,
        guest_session_id: None,
        jwt_subject: None,
        admin_authorized: Some(is_admin),
        admin_resolution_source: None,
        account_status: None,
    }
}

/// Runs the request like the server does, and returns its JSON answer.
pub async fn ask(context: Context, query: &str) -> serde_json::Value {
    let body = serde_json::json!({ "query": query }).to_string().into();
    let handler = graphql::graphql_handler::handle_graphql_request;
    let response = handler(context, body, Arc::new(schema())).await.unwrap();
    let body = warp::test::request()
        .reply(&warp::any().map({
            let response = Arc::new(Mutex::new(Some(response)));
            move || response.lock().unwrap().take().unwrap()
        }))
        .await;
    serde_json::from_slice(body.body()).unwrap()
}

//! The developer route, `POST /dev/control`, which hands a debug build's
//! `enbate7 dev` commands to the window.

use std::net::TcpStream;
use std::sync::mpsc::{self, RecvTimeoutError, SyncSender, TrySendError};

use super::{
    DEVELOPER_CONTROL_TIMEOUT, HttpContext, HttpRequest, HttpResponse, MAX_DEVELOPER_CONTROL_BYTES,
    RequestAction, body_read_response, json_post_action, read_body_bounded,
};
use crate::control::developer_control::DeveloperCall;

/// A developer request whose body is still to be read.
pub(super) struct Action {
    content_length: usize,
    body_prefix: Vec<u8>,
}

/// Whether `POST path` is the developer route.
pub(super) fn routes(path: &str) -> bool {
    path == "/dev/control"
}

pub(super) fn action(request: HttpRequest, context: &HttpContext) -> RequestAction {
    json_post_action(
        request,
        context.developer_control.is_some(),
        "developer-control-unavailable",
        MAX_DEVELOPER_CONTROL_BYTES,
        "developer-control-too-large",
        |content_length, body_prefix| {
            RequestAction::Developer(Action {
                content_length,
                body_prefix,
            })
        },
    )
}

/// Reads the request's body and answers it.
pub(super) fn handle(
    stream: &mut TcpStream,
    action: Action,
    context: &HttpContext,
) -> HttpResponse {
    let mut body = action.body_prefix;
    if let Err(error) = read_body_bounded(
        stream,
        action.content_length,
        &mut body,
        &context.shutdown,
        MAX_DEVELOPER_CONTROL_BYTES,
        DEVELOPER_CONTROL_TIMEOUT,
    ) {
        return body_read_response(error);
    }
    control(&body, context.developer_control.as_ref())
}

fn control(body: &[u8], controls: Option<&SyncSender<DeveloperCall>>) -> HttpResponse {
    let Ok(command) = serde_json::from_slice(body) else {
        return HttpResponse::code(400, "invalid-developer-command");
    };
    let Some(controls) = controls else {
        return HttpResponse::code(404, "developer-control-unavailable");
    };
    let (reply, response) = mpsc::sync_channel(1);
    match controls.try_send(DeveloperCall { command, reply }) {
        Ok(()) => {}
        Err(TrySendError::Full(_)) => {
            return HttpResponse::code(503, "developer-control-busy");
        }
        Err(TrySendError::Disconnected(_)) => {
            return HttpResponse::code(503, "developer-control-unavailable");
        }
    }
    match response.recv_timeout(DEVELOPER_CONTROL_TIMEOUT) {
        Ok(reply) => HttpResponse::json(200, &reply),
        Err(RecvTimeoutError::Timeout) => HttpResponse::code(504, "developer-ui-timeout"),
        Err(RecvTimeoutError::Disconnected) => {
            HttpResponse::code(503, "developer-control-unavailable")
        }
    }
}

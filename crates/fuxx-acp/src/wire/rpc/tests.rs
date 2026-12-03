use super::*;
use proptest::prelude::*;

fn any_id() -> impl Strategy<Value = RpcId> {
    prop_oneof![
        any::<i64>().prop_map(|n| RpcId::Num(n.into())),
        ".*".prop_map(RpcId::Str)
    ]
}

proptest! {
    /// An id the agent picked comes back unchanged in fuxx's answer, and parses back to itself.
    #[test]
    fn an_answer_keeps_the_agents_id(id in any_id()) {
        let line = Outgoing::error(&id, &AcpError::UnknownMethod("x".into()));
        let kept = matches!(parse(&line), Some(Incoming::Response { id: got, result: Err(_) }) if got == id);
        prop_assert!(kept);
    }

    /// A request of the agent's keeps its id too.
    #[test]
    fn a_request_keeps_its_id(id in any_id(), method in "[a-z/_]{1,20}") {
        let line = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": {}}).to_string();
        prop_assert_eq!(parse(&line), Some(Incoming::Request { id, method, params: Payload(json!({})) }));
    }

    /// Any text at all: parse never panics.
    #[test]
    fn parse_never_panics(line in ".*") {
        let _ = parse(&line);
    }
}

#[test]
fn fuxx_numbers_its_requests_from_one() {
    let mut out = Outgoing::default();
    let (a, _) = out.request("initialize", Payload(json!({})));
    let (b, line) = out.request("session/new", Payload(json!({})));
    assert_eq!((a, b.clone()), (RpcId::Num(1.into()), RpcId::Num(2.into())));
    assert_eq!(serde_json::from_str::<Value>(&line).unwrap()["id"], 2);
}

#[test]
fn an_error_answer_parses_to_an_rpc_error() {
    let line = r#"{"jsonrpc":"2.0","id":3,"error":{"code":-32603,"message":"boom"}}"#;
    assert_eq!(
        parse(line),
        Some(Incoming::Response {
            id: RpcId::Num(3.into()),
            result: Err(AcpError::Rpc {
                code: -32603,
                message: "boom".into()
            })
        })
    );
}

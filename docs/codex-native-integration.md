# Codex App Server integration

Codex Thread Studio is a terminal-free App Server client.

Implemented protocol surface:

- initialization owned by the Rust broker;
- `thread/list`, `thread/start`, `thread/read`, `thread/resume`, `thread/fork`, `thread/name/set`, `thread/archive`, and `thread/delete`;
- `turn/start`, `turn/steer`, and `turn/interrupt`;
- structured Turn/Item lifecycle and common delta notifications;
- command, file-change, and permission approval responses;
- Turn/Item-anchored text comments and prompt assembly.

The implementation intentionally uses the stable stdio JSONL transport rather than App Server's experimental WebSocket listener. See [Architecture](architecture.md) and [Product specification](product.md) for boundaries and acceptance criteria.

## App Server recovery

Studio connects through a local gateway. The gateway can use a shared Codex
daemon through its proxy or start an embedded App Server over stdio. A daemon
upgrade can stop the proxy while the WebView's gateway connection stays open.
When a previously ready App Server stops, Studio rejects pending requests with
the transport reason and closes that backend's selected socket. The existing
reconnect handler establishes a fresh connection and refreshes the selected
session on a generation change. It does not replay an outstanding send.
Initialization failures remain visible for manual retry.

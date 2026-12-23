# Codex App Server integration

Codex Thread Studio is a terminal-free App Server client.

Implemented protocol surface:

- initialization owned by the Rust broker;
- `thread/list`, `thread/start`, `thread/read`, `thread/resume`, `thread/fork`, `thread/name/set`, `thread/archive`, and `thread/delete`;
- `turn/start`, `turn/steer`, and `turn/interrupt`;
- structured Turn/Item lifecycle and common delta notifications;
- command, file-change, and permission approval responses;
- Turn/Item-anchored text comments and prompt assembly.

## App Server recovery

Studio connects through a local gateway. The gateway can use a shared Codex
daemon through its proxy or start an embedded App Server over stdio. A daemon
upgrade can stop the proxy while the WebView's gateway connection stays open.
When a previously ready App Server stops, Studio rejects pending requests with
the transport reason and closes that backend's selected socket. The existing
reconnect handler establishes a fresh connection and refreshes the selected
session on a generation change. It does not replay an outstanding send.
Initialization failures remain visible for manual retry.

## Fast mode

The Composer badge, `/status` and `/fast` use the effective service tier for the
session. Codex returns `serviceTier` alongside `thread` on start, fork and resume.
Studio also listens for `thread/settings/updated`. Both `priority` and `fast`
identify Fast mode. A null tier clears the previous value. Catalog and history
responses that omit the tier leave the last observation intact.

Only an explicit Studio selection is saved as a session override and sent on
future turns. It takes precedence over the observed tier. Studio does not
rewrite the CLI profile. The badge describes the selected tier for the next
turn, not the processing speed of an individual request.

## Blocked deletion

Studio sends a single delete request for the confirmed session. If Codex reports a
history dependency, Studio keeps the error open and shows copyable IDs. The
normal catalog can omit empty forks and attached side chats. On local backends a
bounded worker reads only the first record of active and archived rollout files
under the server-reported Codex home. It follows `history_base.thread_id`
transitively, listing descendants before their parents. References to continuation
segments resolve to the owning session. Spawn lineage and copied
history alone do not establish a dependency. This read-only fallback can be
removed when the protocol exposes the complete reverse dependency graph.

When local metadata is unavailable (including WSL) or a scan is incomplete,
Studio labels the results as partial and can include attached chats returned
by the same backend. Inspect the IDs before acting. Copying an ID or the error
does not resume or delete another session.

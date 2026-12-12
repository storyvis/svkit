# svvoice

Product-agnostic contracts for the voice runtime: frames, events, epochs, ids, plans and the WebSocket protocol. No Tokio runtime, no browser APIs. Crate map: [../README.md](../README.md).

Code: `src/frame.rs`, `src/epoch.rs`, `src/plan.rs`, `src/topology.rs`, `src/protocol.rs`, `src/conversation.rs`

```mermaid
flowchart LR
    I["ingress"] --> V["vad"]
    V --> S["stt"]
    S --> L["llm"]
    L --> T["tts"]
    T -->|"assistant_output (epoch gate)"| E["egress"]
    V -.->|"VoiceCommand::Interrupt"| A["Session actor"]
    A -.->|"ControlFrame::Interrupt"| T
    A -.-> L
```

A session is a validated graph of processors joined by bounded channels. `ResolvedVoicePlanV2` holds the topology, node bindings, `TurnStrategy` (`Local`, `ProviderManaged`, `Hybrid`) and provider refs. `svvoice-pipeline` compiles it; the platform API lowers the authoring graph.

| Concept | How it works | Where |
|---|---|---|
| `VoiceFrame` | `System`, `Control` or `Data`. Audio frames carry an `AudioFrameRef` descriptor, never samples | `core` |
| Audio pool | Fixed reusable slots; generation counters make a stale reference fail instead of reading reused memory | `svvoice-audio` |
| Epoch | Barge-in advances it. The `assistant_output` edge drops audio from older epochs, and processors cancel in-flight work on `ControlFrame::Interrupt` | `core`, `runtime-tokio/src/session.rs` |
| Turns | `TurnCoordinator` maps speech segments and provider utterances to one `TurnId`. A speech stop is provisional until STT commits or discards | `runtime-tokio/src/turn.rs` |
| Session actor | `NativeVoiceSession` selects with priority commands first. Processors must report ready within `startup_timeout` (12 s) | `runtime-tokio/src/session.rs` |
| VAD | 512-sample windows at 16 kHz, then endpointing on probability and energy | `svvoice-vad-silero` |
| Ledger | `ConversationLedger` is pure and synchronous: bounded history, commit or discard of assistant text | `core/src/conversation.rs` |
| Protocol | `VoiceClientMessage`, `VoiceServerMessage` JSON over one WebSocket | `core/src/protocol.rs` |

Dependency boundaries are tests: `core/tests/product_agnostic_dependencies.rs` and `dependency_boundary_tests` in `audio`, `runtime-tokio` and `vad-silero`.

```sh
nix develop -c cargo test -p svvoice -p svvoice-audio -p svvoice-runtime-tokio -p svvoice-vad-silero
```

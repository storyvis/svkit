# svkit

The StoryVis platform's client contract and client libraries, shared by the
platform and by the apps built on it.

| Crate | What it is | Targets |
|---|---|---|
| `svtypes` | Typed ids (`SvIdTag`, `FileId`, …) and the wire types of auth, Drive, collab, media, generation, model cards, voice and teams | native, wasm32 |
| `svweb` | Leptos/wasm client kit: the fetch client (`http`), sign-in redirect, Drive client, toast, menus, media viewer, graph canvas, icons | wasm32 (types build natively) |
| `svacl` | ACL permission flags | native, wasm32 |
| `svprompt` | Prompt registry types and in-memory loading | native, wasm32 |
| `svchat-core` | Headless agent chat thread: block model, sink, composer | native, wasm32 |
| `svvoice` | Voice agent runtime contracts: graph and plan types, frames, protocol | native, wasm32 |

Nothing here runs only on a server, and nothing here holds a secret.

## Using it

Depend on every svkit crate at the **same tag**. Mixing tags gives two copies of
`FileId`, and the build fails.

```toml
[workspace.dependencies]
svtypes = { git = "https://github.com/storyvis/svkit", tag = "v0.2.1" }
svweb   = { git = "https://github.com/storyvis/svkit", tag = "v0.2.1" }
```

A browser or agent client also enables `svtypes/forward-compat` (see below).

To work on svkit and a consumer together, point the consumer at a checkout
without committing it:

```sh
cargo --config 'patch."https://github.com/storyvis/svkit".svtypes.path="../svkit/crates/svtypes"' check
```

## Versions

One version for the whole workspace, tagged `vX.Y.Z`. Before 1.0 a minor bump
may break the Rust API (`cargo-semver-checks` decides); a patch never does.
The wire rules below hold across every release, minor or not.

## Compatibility

A server always deploys before the clients that talk to it, and a client may
run for weeks: an open tab or a deployed agent. So:

1. **Fields are only added.** A new request field has `#[serde(default)]`; a
   new optional response field skips serializing when absent. A field is never
   renamed, removed or retyped. A route constant never changes.
2. **Enums a server sends can grow.** Each has an `Unknown` variant behind
   the `forward-compat` feature, which clients enable and servers don't. A
   client reads a value it doesn't know as `Unknown`; a server still refuses
   one in a request.
3. **Response types never use `deny_unknown_fields`.**
4. **svid tags are forever.** `tags.lock` lists every released tag, and a test
   holds the enum to it. svkit owns tags 0–1023; the platform's own registry
   uses 1024–4094.
5. **Fixtures.** `crates/svtypes/tests/wire/v*/` keeps what each release put
   on the wire. Every release's fixtures must decode with today's types.
6. **CRDT documents.** Ids keep their stored form (their canonical text), so
   saved documents hydrate after every release (`tests/crdt_ids.rs`).

## Contributing

Issues are welcome. Pull requests are reviewed by the code owners; sign off
your commits (`git commit -s`, the DCO). CI must pass: formatting, clippy
(native and wasm32), tests, the wire and tag checks, svvoice's Tokio check,
the reference denylist and gitleaks.

Report a vulnerability privately: see [SECURITY.md](SECURITY.md).

## Licence

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option. Unless you explicitly state
otherwise, any contribution you submit for inclusion in svkit, as defined in
the Apache-2.0 license, is dual licensed as above, without any additional
terms or conditions.

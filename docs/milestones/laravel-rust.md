# Milestone: Laravel Rust and private user notebooks

Build on the official Laravel Rust framework (0.3, Axum and SQLite) in a staged `mimepad/` project on branch `laravel-rust`. Preserve the existing CLI and MCP service. Defer the notebook UI, drawings and images to the [next milestone](notebook-and-canvases.md).

## Identity before data access

Reserve a stable local owner (ID 1, username `owner`). Keep `mimepad password` for the owner and provide a local CLI to provision additional users and change their passwords. No self-registration. Store unique usernames and salted Argon2id hashes in SQLite. An account without a hash cannot sign in. Import the old TOML owner hash once, only for the owner, validating before transfer. Commit before removing only the matching field by atomic config replacement, preserve file permissions and comments, and make retries safe without overwriting newer credentials. Keep an unconfigured built-in issuer locked.

Reuse explicit OAuth approval, public HTTPS client metadata validation, S256 PKCE, hashed opaque credentials, expiry, rotation, revocation and discovery. Identify users on the consent form, defaulting omitted usernames to owner for old clients. Bind every grant to a user. Derive identity from the authenticated grant on every request, never from tool arguments. Password changes invalidate that account's grants. Restrict host-level Codex and OpenCode access to the owner at consent and dispatch. External introspection remains a trusted single-owner deployment mode with its existing environment secret, audience and scope checks. No implicit external user provisioning.

## Storage transition

Keep the existing SQLite file, path selection and restrictive file creation. Before Laravel touches it, validate application ID, version and empty-database status. Bootstrap empty databases from the embedded v7 schema. Retain the v5 and v6 upgrade paths. Reject unsupported and unrelated databases without modification.

Use Laravel's compiled transactional migrations and migration history from this baseline. Assign existing notes, flat folders and grants to the owner. Preserve note IDs, exact Markdown, timestamps, grants and token hashes. Give folders a composite key (user ID, name) and enforce matching note ownership with a composite foreign key. Keep globally generated integer note IDs. Scope every read, search, folder operation and patch to the current user. Missing and foreign records should be indistinguishable. Validate foreign keys and handle restart after migration failure. Document offline backup and restore, including the matching config.

## Delivery checkpoints

1. Review this plan with Claude Opus and Astra xhigh before implementation. Record findings and decisions.
2. Stage the replacement in the subdirectory. Configure a real Laravel application and SQLite migrations, retain the Axum-compatible MCP transport and existing agent integrations. Preserve config lookup, explicit paths, init, password command, listen address, existing OAuth settings and single-binary distribution. Support top-level base_url and reject conflicting resource settings.
3. Exercise fresh installs and upgrades from v5–v7, unsupported databases, repeated startup, credentials transfer, OAuth grants, bearer authorization, two users with identical folder names, search and edit isolation, and owner-only agent access. Run existing HTTP and agent suites plus formatting, lint and build checks. Use disposable fixtures under gitignored tmp only. Never migrate the running service or live data during development.
4. Only after parity, replace tracked application files at root from the staged project. Preserve unrelated work, Git metadata, project guidance, licenses, docs, CI and release scripts. Remove staging, rerun verification at root, and commit. Keep the prior revision available for rollback.

## Review decisions before implementation

Claude Opus reviewed the plan and recommended verifying framework compatibility, pinning the beta, defining migration history and credential precedence, and limiting sign-in attempts. Pin Laravel Rust 0.3.0 and verify upgrades with CI before changing versions. Keep foreign keys enabled by creating replacement tables and dropping the old child before its parent. Laravel history tracks changes after v7. Retain the Argon2 concurrency limit and add throttling. Defer account deletion and self-service lifecycle features. External mode ignores local logins and remains owner-only.

GPT-6.3 Astra (xhigh) reviewed the plan against the code. Advance user_version to 8 in the ownership transaction to block older binaries. Recheck the verified hash in the grant transaction, scope the repository per request and test unfiltered search. Reject mixed issuer settings before import. SQLite wins if the legacy hash differs, leaving the conflicting file intact for explicit resolution. Use toml_edit for cleanup. Fail clearly if cleanup cannot finish and retry on restart.

The cutover replaces Cargo.toml, Cargo.lock, src/, tests/ and adds database/ from staging. The pre-cutover commit retains the original app. If framework integration fails, leave the original app in place.

---
name: vault-token
description: Read one SweepLoom vault token, or create a software passkey, only after a person on this machine approves.
---

# Vault token and passkey

The vault is a local encrypted folder. You are on MCP.

## Token

1. Call `vault_items`. If `locked` is true, stop and tell the user to run `sweeploom vault unlock`.
2. Call `vault_token` with `{ "name": "<item>" }`.
3. The call blocks. Tell the user to run `sweeploom vault pending`, then `sweeploom vault approve <id>` in another terminal.
4. Use the returned token in the local tool that needs it. Do not repeat the token in the chat.

There is no `confirm` argument. Sending one is an invalid call and does not reveal the token.

## Passkey

`vault_create_passkey` with `{ "name", "rp_id", "user_name" }` creates a P-256 key in the vault after the same approval. `rp_id` is a domain such as `chatgpt.com`, not a URL. The reply is the public key only. This does not register the passkey with the website. Never ask for the private key. There is no tool that returns it.

## Rules

- Do not put a passphrase, a token, or a private key into a tool argument.
- Do not apply cleanup to the vault folder.
- Do not sync or copy the vault. The Vault screen and `vault pin`, `vault sync`, and `vault watch` are for the person. There is no MCP tool for them.

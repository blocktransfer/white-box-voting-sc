# White-box voting contract

A single-poll Soroban reference contract for a **mock** shareholder vote. Every
eligible address has one equally weighted ballot. This is for generated demo
addresses only; do not put shareholder identities, control numbers, records
or other personal data on-chain. It is not a secret ballot. The caller's
address and selection are public in transaction data, contract state and the
ballot event. Nothing here establishes eligibility, proxy authority, or legal
sufficiency for a real meeting.

## Rules

- Create one contract instance per poll. The constructor requires admin
  authorization and fixes two to eight unique public options, an opening ledger
  and a closing ledger. The closing ledger must be within 17,280 ledgers of
  registration of the contract. Ledger sequences do not promise clock times.
- Before opening, the admin may enroll addresses. Enrollment is add-only and
  cannot be changed after opening. There is no token-balance check, revocation,
  delegation, weighting, quorum, early close or admin override.
- A voter authorizes a ballot with a zero-based option index. The voting
  interval is inclusive at open and exclusive at close. The voter cannot
  change or repeat a vote. The result is visible during voting and last tallies
  remain after close as long as the relevant state is available.
- A successful vote updates the fixed-size instance tally plus the voter's
  existing persistent entry and emits one event. Enrollment creates one voter
  entry; the contract does not maintain a voter list or rescan ballot history
  to get totals. One shared tally entry is a contention point; this is not a
  design for high-throughput polls.

## Retention and verification

The constructor and enrollment bump relevant storage TTL to cover the remaining
schedule plus a 17,280-ledger audit margin. Construction rejects settings the
host cannot retain for that interval. Poll state is in contract instance storage;
voter state is persistent rather than temporary, so archived entries can be
restored instead of silently becoming unspent. The demo does not extend TTL
after the margin or operate an archive. Independently retain inclusion, event,
and ledger data needed for a longer audit.

Use [Soroban SDK storage documentation](https://docs.rs/soroban-sdk/30.0.0/soroban_sdk/storage/struct.Storage.html)
for TTL and restoration details. Local resource counts are from the SDK test
host, not a fee quote, live benchmark, throughput claim or security audit.

## Test without a network

    cargo test --locked -- --nocapture
    rustup target add wasm32v1-none
    stellar contract build --locked --optimize=false
    cargo test --locked --test wasm -- --ignored --nocapture

Use Stellar CLI 30.1.0 and Rust 1.100.1 (or compatible later versions). Tests run a local simulated ledger with generated addresses. No wallets,
transactions, financial assets, or deployments are used.

License: AGPL-3.0-only.

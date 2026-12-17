// SPDX-License-Identifier: AGPL-3.0-only
use soroban_sdk::{
    symbol_short,
    testutils::{Address as _, Ledger},
    vec, Address, Env,
};
use white_box_voting_sc::{Ballot, VotingClient};

#[test]
#[ignore = "build the release contract for wasm32v1-none before running"]
fn compiled_contract_runs_on_the_local_host() {
    let wasm = std::fs::read("target/wasm32v1-none/release/white_box_voting_sc.wasm")
        .expect("build the release Wasm first");
    let env = Env::default();
    env.ledger().set_sequence_number(100);
    env.ledger().set_max_entry_ttl(100_000);
    // The constructor runs below the SDK deployment host call.
    env.mock_all_auths_allowing_non_root_auth();
    let admin = Address::generate(&env);
    let voter = Address::generate(&env);
    let contract = env.register(
        wasm.as_slice(),
        (
            &admin,
            vec![&env, symbol_short!("YES"), symbol_short!("NO")],
            105u32,
            110u32,
        ),
    );
    env.mock_all_auths();
    let client = VotingClient::new(&env, &contract);
    client.enroll(&voter);
    env.ledger().set_sequence_number(105);
    client.cast(&voter, &1);
    let resources = env.cost_estimate().resources();
    assert!(resources.write_entries <= 3);
    assert!(resources.contract_events_size_bytes > 0);
    assert!(client.try_cast(&voter, &0).is_err());
    assert_eq!(client.ballot(&voter), Some(Ballot::Cast(1)));
    assert_eq!(client.poll().counts, vec![&env, 0u64, 1u64]);
    println!(
        "Compiled Wasm / local SDK host: {} instructions; {} record writes, {} write bytes; {} event bytes",
        resources.instructions, resources.write_entries, resources.write_bytes, resources.contract_events_size_bytes,
    );
}

// SPDX-License-Identifier: AGPL-3.0-only
use super::*;
use soroban_sdk::{
    symbol_short,
    testutils::{Address as _, Ledger},
    vec,
};

fn fixture() -> (Env, Address, Address, Address) {
    let env = Env::default();
    env.ledger().set_sequence_number(100);
    env.ledger().set_max_entry_ttl(100_000);
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let voter = Address::generate(&env);
    let contract = env.register(
        Voting,
        (
            &admin,
            vec![&env, symbol_short!("YES"), symbol_short!("NO")],
            105u32,
            110u32,
        ),
    );
    (env, admin, voter, contract)
}

#[test]
fn public_tally_and_one_ballot_per_eligible_address() {
    let (env, _, voter, contract) = fixture();
    let voter2 = Address::generate(&env);
    let outsider = Address::generate(&env);
    let client = VotingClient::new(&env, &contract);
    client.enroll(&voter);
    client.enroll(&voter2);
    assert_eq!(client.try_enroll(&voter), Err(Ok(Error::AlreadyEligible)));
    assert_eq!(client.ballot(&voter), Some(Ballot::Eligible));
    env.ledger().set_sequence_number(105);
    assert_eq!(client.try_cast(&outsider, &0), Err(Ok(Error::NotEligible)));
    assert_eq!(client.try_cast(&voter, &2), Err(Ok(Error::UnknownOption)));
    client.cast(&voter, &0);
    assert_eq!(client.ballot(&voter), Some(Ballot::Cast(0)));
    assert_eq!(client.try_cast(&voter, &1), Err(Ok(Error::AlreadyVoted)));
    client.cast(&voter2, &1);
    assert_eq!(client.poll().counts, vec![&env, 1u64, 1u64]);
    env.ledger().set_sequence_number(110);
    assert_eq!(client.poll().counts, vec![&env, 1u64, 1u64]);
}

#[test]
fn half_open_window_and_registration_cutoff() {
    let (env, _, voter, contract) = fixture();
    let client = VotingClient::new(&env, &contract);
    client.enroll(&voter);
    env.ledger().set_sequence_number(104);
    assert_eq!(client.try_cast(&voter, &0), Err(Ok(Error::VotingClosed)));
    env.ledger().set_sequence_number(105);
    assert_eq!(
        client.try_enroll(&Address::generate(&env)),
        Err(Ok(Error::RegistrationClosed))
    );
    env.ledger().set_sequence_number(110);
    assert_eq!(client.try_cast(&voter, &0), Err(Ok(Error::VotingClosed)));
    assert_eq!(client.poll().counts, vec![&env, 0u64, 0u64]);
}

#[test]
fn registration_and_ballots_require_the_respective_authorizations() {
    let (env, _, voter, contract) = fixture();
    let client = VotingClient::new(&env, &contract);
    env.set_auths(&[]);
    assert!(client.try_enroll(&voter).is_err());
    assert_eq!(client.ballot(&voter), None);
    env.mock_all_auths();
    client.enroll(&voter);
    env.ledger().set_sequence_number(105);
    env.set_auths(&[]);
    assert!(client.try_cast(&voter, &1).is_err());
    assert_eq!(client.ballot(&voter), Some(Ballot::Eligible));
    assert_eq!(client.poll().counts, vec![&env, 0u64, 0u64]);
}

#[test]
fn overflow_does_not_spend_a_ballot() {
    let (env, _, voter, contract) = fixture();
    let client = VotingClient::new(&env, &contract);
    client.enroll(&voter);
    env.as_contract(&contract, || {
        let mut poll = Voting::poll(env.clone());
        poll.counts.set(0, u64::MAX);
        env.storage().instance().set(&Key::Poll, &poll);
    });
    env.ledger().set_sequence_number(105);
    assert_eq!(client.try_cast(&voter, &0), Err(Ok(Error::Overflow)));
    assert_eq!(client.ballot(&voter), Some(Ballot::Eligible));
}

#[test]
fn ballot_resource_budget_stays_bounded_and_emits_an_event() {
    let (env, _, voter, contract) = fixture();
    let client = VotingClient::new(&env, &contract);
    client.enroll(&voter);
    env.ledger().set_sequence_number(105);
    client.cast(&voter, &0);
    let measured = env.cost_estimate().resources();
    assert!(measured.write_entries <= 3);
    assert!(measured.contract_events_size_bytes > 0);
    std::println!(
        "Native Soroban host estimate: {} writes / {} bytes; {} event bytes",
        measured.write_entries,
        measured.write_bytes,
        measured.contract_events_size_bytes,
    );
}

#[test]
fn invalid_options_and_unbounded_schedules_are_rejected() {
    let (env, admin, _, contract) = fixture();
    let yes = symbol_short!("YES");
    let no = symbol_short!("NO");
    env.as_contract(&contract, || {
        let duplicate = vec![&env, yes.clone(), yes.clone()];
        assert_eq!(
            Voting::__constructor(env.clone(), admin.clone(), duplicate, 105, 110),
            Err(Error::InvalidOptions)
        );
    });
    env.as_contract(&contract, || {
        let valid = vec![&env, yes, no];
        assert_eq!(
            Voting::__constructor(env.clone(), admin, valid, 105, 100 + MAX_SCHEDULE + 1),
            Err(Error::InvalidSchedule)
        );
    });
    assert_eq!(VotingClient::new(&env, &contract).poll().closes_at, 110);
}

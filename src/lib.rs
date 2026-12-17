// SPDX-License-Identifier: AGPL-3.0-only
#![no_std]

use soroban_sdk::{
    contract, contracterror, contractevent, contractimpl, contracttype, Address, Env, Symbol, Vec,
};

const MAX_OPTIONS: u32 = 8;
const MAX_SCHEDULE: u32 = 17_280;
const AUDIT_MARGIN: u32 = 17_280;

#[contracttype]
#[derive(Clone)]
enum Key {
    Poll,
    Voter(Address),
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Ballot {
    Eligible,
    Cast(u32),
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Poll {
    pub admin: Address,
    pub opens_at: u32,
    pub closes_at: u32,
    pub options: Vec<Symbol>,
    pub counts: Vec<u64>,
}

#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum Error {
    InvalidOptions = 1,
    InvalidSchedule = 2,
    RegistrationClosed = 3,
    AlreadyEligible = 4,
    VotingClosed = 5,
    NotEligible = 6,
    AlreadyVoted = 7,
    UnknownOption = 8,
    Overflow = 9,
}

#[contractevent(topics = ["ballot"], data_format = "single-value")]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BallotCast {
    #[topic]
    pub voter: Address,
    pub choice: u32,
}

#[contract]
pub struct Voting;

#[contractimpl]
impl Voting {
    pub fn __constructor(
        env: Env,
        admin: Address,
        options: Vec<Symbol>,
        opens_at: u32,
        closes_at: u32,
    ) -> Result<(), Error> {
        admin.require_auth();
        let now = env.ledger().sequence();
        if opens_at <= now || closes_at <= opens_at || closes_at - now > MAX_SCHEDULE {
            return Err(Error::InvalidSchedule);
        }
        let ttl = retention_ttl(&env, closes_at)?;
        let count = options.len();
        if !(2..=MAX_OPTIONS).contains(&count) {
            return Err(Error::InvalidOptions);
        }
        let mut counts = Vec::new(&env);
        for i in 0..count {
            let option = options.get_unchecked(i);
            if (0..i).any(|j| options.get_unchecked(j) == option) {
                return Err(Error::InvalidOptions);
            }
            counts.push_back(0);
        }
        env.storage().instance().set(
            &Key::Poll,
            &Poll {
                admin,
                opens_at,
                closes_at,
                options,
                counts,
            },
        );
        env.storage().instance().extend_ttl(ttl, ttl);
        Ok(())
    }

    pub fn enroll(env: Env, voter: Address) -> Result<(), Error> {
        let poll = Self::poll(env.clone());
        poll.admin.require_auth();
        if env.ledger().sequence() >= poll.opens_at {
            return Err(Error::RegistrationClosed);
        }
        let key = Key::Voter(voter);
        let storage = env.storage().persistent();
        if storage.has(&key) {
            return Err(Error::AlreadyEligible);
        }
        let ttl = retention_ttl(&env, poll.closes_at)?;
        storage.set(&key, &Ballot::Eligible);
        storage.extend_ttl(&key, ttl, ttl);
        Ok(())
    }

    pub fn cast(env: Env, voter: Address, choice: u32) -> Result<(), Error> {
        voter.require_auth();
        let mut poll = Self::poll(env.clone());
        let now = env.ledger().sequence();
        if now < poll.opens_at || now >= poll.closes_at {
            return Err(Error::VotingClosed);
        }
        let current = poll.counts.get(choice).ok_or(Error::UnknownOption)?;
        let key = Key::Voter(voter.clone());
        let storage = env.storage().persistent();
        match storage.get(&key) {
            Some(Ballot::Eligible) => {}
            Some(Ballot::Cast(_)) => return Err(Error::AlreadyVoted),
            None => return Err(Error::NotEligible),
        }
        poll.counts
            .set(choice, current.checked_add(1).ok_or(Error::Overflow)?);
        storage.set(&key, &Ballot::Cast(choice));
        env.storage().instance().set(&Key::Poll, &poll);
        BallotCast { voter, choice }.publish(&env);
        Ok(())
    }

    pub fn poll(env: Env) -> Poll {
        env.storage().instance().get(&Key::Poll).unwrap()
    }

    pub fn ballot(env: Env, voter: Address) -> Option<Ballot> {
        env.storage().persistent().get(&Key::Voter(voter))
    }
}

fn retention_ttl(env: &Env, closes_at: u32) -> Result<u32, Error> {
    let ttl = closes_at
        .checked_sub(env.ledger().sequence())
        .and_then(|remaining| remaining.checked_add(AUDIT_MARGIN))
        .ok_or(Error::InvalidSchedule)?;
    if ttl > env.storage().max_ttl() {
        return Err(Error::InvalidSchedule);
    }
    Ok(ttl)
}

#[cfg(test)]
extern crate std;

#[cfg(test)]
mod test;

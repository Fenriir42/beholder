# 0036: Discord login moves after 1.0

## Context

The spec listed Discord login as phase 7, before 1.0. The group wants a 1.0 pre-release this week, and the features they use at the table (exploration maps, Bicorne, a guided character creator) mattered more to them. Discord is also unreachable from China without a VPN, so password login is what the group actually depends on.

## Decision

Discord login and account linking move to "after 1.0" in the spec and the roadmap. The account model is unchanged and still allows linking later.

## Alternatives

- **Ship 1.0 with Discord login:** delays the release by OAuth setup, a new server route, keyring handling and tests, for a login most of the group can't use reliably.

## Consequences

- 1.0 has password login only, as today.

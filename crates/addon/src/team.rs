//! Which team the current **account** plays for (RF-03a).
//!
//! Two sources, in this order:
//! 1. the **manual override** in the settings window, which wins for every account — it is
//!    the escape hatch for the odd case where the old and the new team share a matchup;
//! 2. the **per-account memory**, keyed by the account name arcdps reports
//!    (`:Jhoin.1234`), so every character of that account shares the team and a second account
//!    in the other region gets its own picker instead of inheriting the main's team.
//!
//! The character name is the key while arcdps has not said which account we are in (or is not
//! installed). If the player picks before that, the pick is saved under the character; its entry
//! is read as a fallback and **promoted** to the account as soon as arcdps reports it
//! ([`settle_in`]), so every character of the account shares it. The per-character map of versions
//! up to 0.26.5 is still **not migrated** (decision of the player, 2026-11-01).
//!
//! Without arcdps at all there is no account to look up, but the character is known and the
//! account it was last seen with is remembered (`accounts_by_character`), so two accounts keep
//! their own team; a character nobody has seen falls back to the **last team used**
//! (`last_team`). The widget says so when one is substituted ([`fallback_in`], request of the
//! player, 2026-12-07). It is only used while the account is unknown: with arcdps, a new account
//! still gets its own picker.
//!
//! **Every entry point has an `_in` variant that takes the configuration by reference.** The
//! locking wrappers must never run while the caller already holds the configuration:
//! `std::sync::Mutex` is not reentrant, and calling `selected()` from inside the settings
//! window froze the game on 2026-10-31, the first time it was drawn after entering a map.

use gw2lurker_core::Roster;

use crate::config::Config;

/// Trims a name and treats a blank one as missing.
fn name(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

/// Key the team is saved under: the **account** wins; the character is the fallback while arcdps
/// has not said which account we are in, or is not installed.
pub fn key(account: Option<&str>, character: Option<&str>) -> Option<String> {
    name(account).or_else(|| name(character)).map(str::to_owned)
}

/// Key of the player playing right now, or `None` if neither source has an answer yet.
pub fn current_key() -> Option<String> {
    key(
        crate::arc_team::self_account().as_deref(),
        crate::ffi::character_name().as_deref(),
    )
}

/// Team of the current account, reading an already-locked configuration.
pub fn selected_in(config: &Config) -> Option<u32> {
    let account = crate::arc_team::self_account();
    let character = crate::ffi::character_name();
    resolve(
        config.team_id,
        &config.roster,
        account.as_deref(),
        character.as_deref(),
    )
    .or_else(|| {
        last_resort(
            config.last_team,
            account.as_deref(),
            character.as_deref(),
            &config.roster,
            &config.accounts_by_character,
        )
    })
}

/// The team kept because arcdps is not there, if that is the one in use right now.
///
/// `None` when arcdps gave the account, when a saved team was found or when there is nothing
/// remembered: in those cases nothing is being substituted.
pub fn fallback_in(config: &Config) -> Option<u32> {
    let last = last_resort(
        config.last_team,
        crate::arc_team::self_account().as_deref(),
        crate::ffi::character_name().as_deref(),
        &config.roster,
        &config.accounts_by_character,
    )?;
    (selected_in(config) == Some(last)).then_some(last)
}

/// Characters whose account is remembered at most; the map is bounded on purpose (ADR-015).
pub const MAX_CHARACTER_ACCOUNTS: usize = 100;

/// Team kept while arcdps has not said which account we are in.
///
/// Without arcdps the account is unknown, so the entry saved under it cannot be found (the
/// character is a different key) and the picker asked again on every entry, with North America
/// preselected. The character is known, though, and if it was ever seen together with an account
/// the team of **that** account is used: two accounts in different regions must not borrow each
/// other's team (the player has one in NA and one in EU). A character nobody has seen falls back
/// to the last team used. With an account there is an answer to look up: nothing is inherited.
fn last_resort(
    last: Option<u32>,
    account: Option<&str>,
    character: Option<&str>,
    roster: &Roster,
    accounts: &std::collections::BTreeMap<String, String>,
) -> Option<u32> {
    if name(account).is_some() {
        return None;
    }
    if let Some(account) = name(character).and_then(|character| accounts.get(character)) {
        // El personaje ya se vio con una cuenta: manda su equipo, aunque no tenga. Caer al
        // último global aquí podría enseñar el de la otra cuenta.
        return roster.get(account);
    }
    last.filter(|id| *id != 0)
}

/// The actual rule, pure so it can be tested without Nexus: the manual override wins, then the
/// entry under the account. While arcdps has not said which account we are in (or is not
/// installed), the character is the key. Once the account is known its entry wins, but the
/// **current character's** entry is still read as a fallback: a pick made before arcdps reported
/// the account was saved under the character and must not ask again (bug report of 2026-12-05).
pub fn resolve(
    manual: Option<u32>,
    roster: &Roster,
    account: Option<&str>,
    character: Option<&str>,
) -> Option<u32> {
    manual.or_else(|| {
        name(account)
            .and_then(|account| roster.get(account))
            .or_else(|| name(character).and_then(|character| roster.get(character)))
    })
}

/// Remembers the team for the current account and clears the manual override.
pub fn remember_in(config: &mut Config, team_id: u32) {
    remember_under(
        config,
        crate::arc_team::self_account().as_deref(),
        crate::ffi::character_name().as_deref(),
        team_id,
    );
}

/// Binds the current character to an account the player chose by hand.
///
/// Without arcdps there is no account name, so the picker lets the player say which saved
/// account this character belongs to. The answer is remembered exactly like arcdps would have
/// remembered it, and the account's team becomes the team in use (request of the player,
/// 2026-12-07). Takes the already-locked configuration: never call it with a guard alive.
pub fn bind_account_in(config: &mut Config, account: &str) {
    let team = bind_account(
        &mut config.accounts_by_character,
        &config.roster,
        crate::ffi::character_name().as_deref(),
        account,
    );
    if let Some(team) = team {
        config.last_team = Some(team);
    }
}

/// The rule behind [`bind_account_in`], pure so it can be tested without Nexus.
fn bind_account(
    accounts: &mut std::collections::BTreeMap<String, String>,
    roster: &Roster,
    character: Option<&str>,
    account: &str,
) -> Option<u32> {
    remember_account(accounts, Some(account), character);
    roster.get(account)
}

/// Forgets the team of the current account.
pub fn forget_in(config: &mut Config) {
    forget_under(
        config,
        crate::arc_team::self_account().as_deref(),
        crate::ffi::character_name().as_deref(),
    );
}

/// Promotes the current character's saved team to the account once arcdps knows it.
///
/// arcdps sends the account a moment after the map loads. If the player picked before that, the
/// team was saved under the character; as soon as the account is known it becomes the account's
/// entry, so every character of the account shares it (bug report of 2026-12-05). If the account
/// already has an entry, a stale character entry is dropped. Only the current character is
/// touched: entries of other characters or accounts are never attributed to this account.
pub fn settle_in(config: &mut Config) {
    let account = crate::arc_team::self_account();
    let character = crate::ffi::character_name();
    if let Some(team) = settle_and_resolve(
        &mut config.roster,
        &mut config.accounts_by_character,
        account.as_deref(),
        character.as_deref(),
        config.team_id,
    ) {
        // Lo que de verdad se está usando, para poder seguirlo sin arcdps la próxima vez.
        config.last_team = Some(team);
    }
}

/// Promotion, the account behind the character, and the team it all leaves in use. Pure so it
/// can be tested without Nexus.
fn settle_and_resolve(
    roster: &mut Roster,
    accounts: &mut std::collections::BTreeMap<String, String>,
    account: Option<&str>,
    character: Option<&str>,
    manual: Option<u32>,
) -> Option<u32> {
    promote(roster, account, character);
    remember_account(accounts, account, character);
    resolve(manual, roster, account, character)
}

/// Remembers which account a character belongs to, so a later session without arcdps can tell
/// the player's accounts apart, and keeps the map bounded.
fn remember_account(
    accounts: &mut std::collections::BTreeMap<String, String>,
    account: Option<&str>,
    character: Option<&str>,
) {
    let (Some(account), Some(character)) = (name(account), name(character)) else {
        return;
    };
    if account == character {
        return;
    }
    accounts.insert(character.to_owned(), account.to_owned());
    while accounts.len() > MAX_CHARACTER_ACCOUNTS {
        // Nunca el personaje que acaba de verse: los demás son los más viejos que haya,
        // en orden alfabético (basta para que el fichero no crezca sin freno).
        let Some(stale) = accounts
            .keys()
            .find(|key| key.as_str() != character)
            .cloned()
        else {
            break;
        };
        accounts.remove(&stale);
    }
}

/// The rule behind [`settle_in`]'s promotion, pure so it can be tested without Nexus.
fn promote(roster: &mut Roster, account: Option<&str>, character: Option<&str>) {
    let Some(account) = name(account) else {
        return;
    };
    let Some(character) = name(character) else {
        return;
    };
    if account == character {
        return;
    }
    match roster.get(account) {
        Some(_) => roster.forget(character),
        None => {
            if let Some(team) = roster.get(character) {
                roster.set(account, team);
                roster.forget(character);
            }
        }
    }
}

/// The rule behind [`remember_in`], pure so it can be tested: the pick is saved under the same
/// key [`resolve`] reads first, and it replaces a manual override, which would hide it otherwise.
/// With the account known, the current character's stale entry is removed so it cannot resurface.
fn remember_under(
    config: &mut Config,
    account: Option<&str>,
    character: Option<&str>,
    team_id: u32,
) {
    config.team_id = None;
    // También se guarda aparte: sin arcdps no se puede saber bajo qué cuenta se eligió.
    config.last_team = Some(team_id);
    let Some(target) = key(account, character) else {
        return;
    };
    config.roster.set(&target, team_id);
    if let Some(character) = name(character).filter(|character| *character != target.as_str()) {
        config.roster.forget(character);
    }
}

/// The rule behind [`forget_in`]: it clears both keys [`resolve`] may read for this identity.
fn forget_under(config: &mut Config, account: Option<&str>, character: Option<&str>) {
    config.team_id = None;
    // Si no, sin arcdps el respaldo devolvería el equipo que se acaba de olvidar.
    config.last_team = None;
    if let Some(account) = name(account) {
        config.roster.forget(account);
    }
    if let Some(character) = name(character) {
        config.roster.forget(character);
    }
}

/// Team of the current account. Locks the configuration: never call it with a guard alive.
pub fn selected() -> Option<u32> {
    selected_in(&crate::runtime())
}

/// Promotes the current character's entry to the account. Locks the configuration.
pub fn settle() {
    settle_in(&mut crate::runtime());
}

/// Remembers the team for the current account. Locks the configuration.
pub fn remember(team_id: u32) {
    remember_in(&mut crate::runtime(), team_id);
}

/// Forgets the team of the current account. Locks the configuration.
pub fn forget() {
    forget_in(&mut crate::runtime());
}

/// Name the team has in the bundled tables for a language (no override).
pub fn automatic_name(language: &str, team_id: u32) -> String {
    gw2lurker_core::bundled()
        .name_in(language, team_id)
        .map(str::to_owned)
        .unwrap_or_else(|| format!("({team_id})"))
}

/// Name shown to the player: their own translation wins over the bundled one (RF-03f).
pub fn display_name(config: &Config, language: &str, team_id: u32) -> String {
    config
        .custom_name(team_id, language)
        .map(str::to_owned)
        .unwrap_or_else(|| automatic_name(language, team_id))
}

#[cfg(test)]
mod tests;

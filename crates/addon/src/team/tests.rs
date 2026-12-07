//! Tests of the team memory (RF-03a).

use super::*;
use std::collections::BTreeMap;

#[test]
fn rf03a_without_arcdps_the_last_used_team_is_kept() {
    // Petición del jugador (2026-12-07): sin arcdps no hay cuenta que buscar, la entrada
    // guardada vive bajo la cuenta y el selector volvía a pedir equipo con NA delante.
    // Se sigue con el último equipo usado en vez de preguntar.
    let roster = Roster::default();
    let accounts = BTreeMap::new();
    assert_eq!(
        last_resort(Some(12014), None, None, &roster, &accounts),
        Some(12014),
        "sin cuenta se mantiene el último equipo"
    );
    assert_eq!(
        last_resort(Some(12014), Some(":Jhoin.1234"), None, &roster, &accounts),
        None,
        "con cuenta manda su entrada: no se hereda el equipo de otra"
    );
    assert_eq!(last_resort(None, None, None, &roster, &accounts), None);
    assert_eq!(
        last_resort(Some(0), None, None, &roster, &accounts),
        None,
        "0 no es un equipo"
    );
}

#[test]
fn rf03a_without_arcdps_each_account_keeps_its_own_team() {
    // El jugador tiene dos cuentas, una en NA y otra en EU. Sin arcdps no se sabe la
    // cuenta, pero Mumble sí da el personaje: se usa el equipo de la cuenta con la que
    // se vio ese personaje, nunca el último global de la otra.
    let mut roster = Roster::default();
    roster.set(":Europa.1111", 12014);
    roster.set(":America.2222", 11011);
    let mut accounts = BTreeMap::new();
    accounts.insert("Personaje Eu".to_owned(), ":Europa.1111".to_owned());
    accounts.insert("Personaje Na".to_owned(), ":America.2222".to_owned());

    assert_eq!(
        last_resort(None, None, Some("Personaje Eu"), &roster, &accounts),
        Some(12014)
    );
    assert_eq!(
        last_resort(None, None, Some("Personaje Na"), &roster, &accounts),
        Some(11011)
    );
    assert_eq!(
        last_resort(Some(12015), None, Some("Personaje Eu"), &roster, &accounts),
        Some(12014),
        "el personaje conocido no hereda el último equipo de otra cuenta"
    );
    assert_eq!(
        last_resort(Some(12015), None, Some("Nuevo"), &roster, &accounts),
        Some(12015),
        "un personaje que nunca se vio con arcdps usa el último equipo"
    );

    roster.forget(":Europa.1111");
    assert_eq!(
        last_resort(Some(11011), None, Some("Personaje Eu"), &roster, &accounts),
        None,
        "mapeado a una cuenta sin equipo: se pregunta, no se presta el de la otra"
    );
}

#[test]
fn rf03a_binding_a_character_to_an_account_resolves_its_team() {
    // Petición del jugador (2026-12-07): sin arcdps, que pregunte a qué cuenta pertenece
    // el personaje y lo recuerde para siempre.
    let mut roster = Roster::default();
    roster.set(":Eu.1111", 12014);
    roster.set(":Na.2222", 11011);
    let mut accounts = BTreeMap::new();

    let team = bind_account(&mut accounts, &roster, Some("Aksho"), ":Eu.1111");
    assert_eq!(team, Some(12014));
    assert_eq!(
        last_resort(None, None, Some("Aksho"), &roster, &accounts),
        Some(12014),
        "el personaje ya resuelve el equipo de la cuenta elegida"
    );
    assert_eq!(
        last_resort(None, None, Some("Aksho"), &roster, &BTreeMap::new()),
        None,
        "sin la asociación no se sabía nada"
    );
}

#[test]
fn rf03a_the_account_behind_each_character_is_remembered_and_bounded() {
    let mut accounts = BTreeMap::new();
    remember_account(&mut accounts, Some(":A.1"), Some("Jhoin"));
    assert_eq!(accounts.get("Jhoin").map(String::as_str), Some(":A.1"));

    // Repetirlo no duplica y lo que no es una identidad completa no entra.
    remember_account(&mut accounts, Some(":A.1"), Some("Jhoin"));
    remember_account(&mut accounts, None, Some("Nadie"));
    remember_account(&mut accounts, Some(":A.1"), Some(":A.1"));
    assert_eq!(accounts.len(), 1);

    for index in 0..=MAX_CHARACTER_ACCOUNTS {
        let character = format!("Personaje {index}");
        remember_account(&mut accounts, Some(":A.1"), Some(character.as_str()));
    }
    assert_eq!(
        accounts.len(),
        MAX_CHARACTER_ACCOUNTS,
        "el mapa está acotado"
    );
    assert!(
        accounts.contains_key(&format!("Personaje {MAX_CHARACTER_ACCOUNTS}")),
        "el personaje que acaba de verse no se tira"
    );
}

#[test]
fn rf03a_picking_remembers_the_last_team_and_forgetting_clears_it() {
    let mut config = Config::default();
    remember_under(&mut config, Some(":Jhoin.1234"), Some("Jhoin"), 12014);
    assert_eq!(
        config.last_team,
        Some(12014),
        "el último equipo queda para cuando arcdps no esté"
    );

    forget_under(&mut config, Some(":Jhoin.1234"), Some("Jhoin"));
    assert_eq!(
        config.last_team, None,
        "olvidar el equipo no deja que vuelva solo por el respaldo"
    );
}

#[test]
fn rf03a_settling_records_the_team_in_use_as_the_last_one() {
    let mut roster = Roster::default();
    let mut accounts = BTreeMap::new();
    roster.set(":Jhoin.1234", 12014);
    assert_eq!(
        settle_and_resolve(
            &mut roster,
            &mut accounts,
            Some(":Jhoin.1234"),
            Some("Jhoin"),
            None
        ),
        Some(12014)
    );
    assert_eq!(
        accounts.get("Jhoin").map(String::as_str),
        Some(":Jhoin.1234"),
        "el personaje queda asociado a su cuenta"
    );

    let mut roster = Roster::default();
    let mut accounts = BTreeMap::new();
    roster.set("Jhoin", 11011);
    assert_eq!(
        settle_and_resolve(
            &mut roster,
            &mut accounts,
            Some(":Jhoin.1234"),
            Some("Jhoin"),
            None
        ),
        Some(11011),
        "también el equipo promocionado del personaje"
    );
}

#[test]
fn rf03f_a_translation_belongs_to_one_team() {
    // The bug of 2026-10-31: the name written for one team showed up on the next one.
    let mut config = Config::default();
    config.set_custom_name(
        11011,
        "es",
        "Invernadero de Lutgardis",
        "Lutgardis Conservatory",
    );
    config.set_custom_name(12014, "es", "Bosquemugoso", "Pajar de la Gran Casa");

    assert_eq!(
        config.custom_name(11011, "es"),
        Some("Invernadero de Lutgardis")
    );
    assert_eq!(config.custom_name(12014, "es"), Some("Bosquemugoso"));
    assert_eq!(
        config.custom_name(12015, "es"),
        None,
        "un equipo sin traducir no hereda la de otro"
    );
    assert_eq!(
        config.custom_name(11011, "fr"),
        None,
        "ni otro idioma del mismo equipo"
    );
}

#[test]
fn rf03a_override_wins_over_the_roster() {
    let mut roster = Roster::default();
    roster.set("Jhoin.1234", 12014);

    assert_eq!(
        resolve(Some(12015), &roster, Some("Jhoin.1234"), Some("Jhoin")),
        Some(12015)
    );
    assert_eq!(
        resolve(None, &roster, Some("Jhoin.1234"), Some("Jhoin")),
        Some(12014)
    );
    assert_eq!(
        resolve(None, &roster, Some("Otra.5678"), Some("Otro")),
        None,
        "una cuenta sin equipo no hereda el de otra"
    );
    assert_eq!(
        resolve(None, &roster, None, None),
        None,
        "sin Mumble ni arcdps no se inventa nada"
    );
}

#[test]
fn rf03a_the_team_is_remembered_per_account_and_shared_by_its_characters() {
    // Petición del jugador (2026-11-01): el equipo se guarda por cuenta, así que todos los
    // personajes de esa cuenta lo comparten y una segunda cuenta no lo hereda.
    let mut roster = Roster::default();
    let account = key(Some("Jhoin.1234"), Some("Jhoin"));
    assert_eq!(account.as_deref(), Some("Jhoin.1234"));
    roster.set(account.as_deref().expect("cuenta"), 12014);

    let other_character = key(Some("Jhoin.1234"), Some("Alt Del Main"));
    assert_eq!(other_character.as_deref(), Some("Jhoin.1234"));
    assert_eq!(
        resolve(
            None,
            &roster,
            other_character.as_deref(),
            Some("Alt Del Main")
        ),
        Some(12014),
        "otro personaje de la misma cuenta ya tiene equipo: no se pregunta"
    );

    let second_account = key(Some("Alt.5678"), Some("Bot"));
    assert_eq!(second_account.as_deref(), Some("Alt.5678"));
    assert_eq!(
        resolve(None, &roster, second_account.as_deref(), Some("Bot")),
        None,
        "una cuenta nueva empieza en blanco"
    );
    assert_eq!(
        key(None, Some("Jhoin")).as_deref(),
        Some("Jhoin"),
        "sin cuenta todavía, la clave es el personaje (lo que guardaban las versiones viejas)"
    );
    assert_eq!(key(Some("  "), Some(" Jhoin ")).as_deref(), Some("Jhoin"));
}

#[test]
fn rf03a_a_character_entry_is_the_fallback_until_the_account_has_one() {
    // Un pick hecho antes de que arcdps dijera la cuenta se guardó bajo el personaje. Se sigue
    // leyendo para no volver a preguntar, pero solo para ese personaje; otro personaje de la
    // misma cuenta no hereda una entrada que no es suya.
    let mut roster = Roster::default();
    roster.set("Jhoin", 11011);

    assert_eq!(
        resolve(None, &roster, Some(":Jhoin.1234"), Some("Jhoin")),
        Some(11011),
        "el personaje actual sigue viendo su equipo mientras la cuenta no tenga entrada"
    );
    assert_eq!(
        resolve(None, &roster, Some(":Jhoin.1234"), Some("Alt Del Main")),
        None,
        "otro personaje no lee la entrada de un personaje distinto"
    );
    assert_eq!(
        resolve(None, &roster, None, Some("Jhoin")),
        Some(11011),
        "sin cuenta (sin arcdps) el personaje es la clave"
    );
}

#[test]
fn rf03a_the_account_entry_wins_over_the_character_fallback() {
    let mut roster = Roster::default();
    roster.set(":Jhoin.1234", 12014);
    roster.set("Jhoin", 11011);

    assert_eq!(
        resolve(None, &roster, Some(":Jhoin.1234"), Some("Jhoin")),
        Some(12014)
    );
}

#[test]
fn rf03a_a_pick_saved_before_arcdps_knew_the_account_is_promoted() {
    // Bug del 2026-12-05: se eligió equipo con un personaje antes de que llegara la cuenta;
    // al conocerla, la entrada se mueve a la cuenta para que la compartan sus personajes.
    let mut roster = Roster::default();
    roster.set("Jhoin", 11011);

    promote(&mut roster, Some(":Jhoin.1234"), Some("Jhoin"));

    assert_eq!(roster.get(":Jhoin.1234"), Some(11011));
    assert_eq!(
        roster.get("Jhoin"),
        None,
        "la entrada del personaje se retira"
    );
}

#[test]
fn rf03a_promotion_does_not_touch_other_characters_or_accounts() {
    let mut roster = Roster::default();
    roster.set("Jhoin", 11011);
    roster.set("Alt Del Main", 12014);
    roster.set(":Otra.5678", 12015);

    promote(&mut roster, Some(":Jhoin.1234"), Some("Jhoin"));

    assert_eq!(roster.get("Alt Del Main"), Some(12014));
    assert_eq!(roster.get(":Otra.5678"), Some(12015));
}

#[test]
fn rf03a_promotion_keeps_the_account_entry_and_drops_a_stale_character_one() {
    let mut roster = Roster::default();
    roster.set(":Jhoin.1234", 12014);
    roster.set("Jhoin", 11011);

    promote(&mut roster, Some(":Jhoin.1234"), Some("Jhoin"));

    assert_eq!(roster.get(":Jhoin.1234"), Some(12014));
    assert_eq!(roster.get("Jhoin"), None);
}

#[test]
fn rf03a_without_an_account_or_character_there_is_nothing_to_promote() {
    let mut roster = Roster::default();
    roster.set("Jhoin", 11011);

    promote(&mut roster, None, Some("Jhoin"));
    promote(&mut roster, Some(":Jhoin.1234"), None);

    assert_eq!(roster.get("Jhoin"), Some(11011));
}

#[test]
fn rf03a_picking_a_team_saves_it_under_the_account_only() {
    // Con un equipo manual puesto, elegir otro lo sustituye: si no, la elección no se vería.
    let mut config = Config {
        team_id: Some(11011),
        ..Config::default()
    };
    config.roster.set("Jhoin", 11011);

    remember_under(&mut config, Some(":Jhoin.1234"), Some("Jhoin"), 12014);

    assert_eq!(config.team_id, None);
    assert_eq!(config.roster.len(), 1, "una sola entrada, la de la cuenta");
    assert_eq!(config.roster.get(":Jhoin.1234"), Some(12014));
    assert_eq!(config.roster.get("Jhoin"), None, "nada por personaje");
}

#[test]
fn rf03a_forgetting_clears_both_keys_of_the_current_identity_and_nothing_else() {
    let mut config = Config::default();
    config.roster.set(":Jhoin.1234", 12014);
    config.roster.set("Jhoin", 12014);
    config.roster.set(":Otra.5678", 11011);

    forget_under(&mut config, Some(":Jhoin.1234"), Some("Jhoin"));

    assert_eq!(
        resolve(None, &config.roster, Some(":Jhoin.1234"), Some("Jhoin")),
        None
    );
    assert_eq!(
        config.roster.get(":Otra.5678"),
        Some(11011),
        "las demás cuentas no se tocan"
    );
}

#[test]
fn rf03f_the_players_translation_wins_over_the_bundled_one() {
    // El nombre automático no se fija aquí a propósito: sale de `data/team-names.json`, y el
    // jugador puede traducirlo cuando quiera (petición de 2026-10-31). Lo que se prueba es el
    // mecanismo: sin nombre propio manda la tabla, con nombre propio manda el suyo, y vaciarlo
    // vuelve a la tabla.
    let mut config = Config::default();
    let automatic = automatic_name("es", 12014);
    assert!(!automatic.trim().is_empty(), "12014 sin nombre en español");
    assert_eq!(
        display_name(&config, "es", 12014),
        automatic,
        "sin traducción propia se usa la de la tabla"
    );

    config.set_custom_name(12014, "es", "Bosquemugoso", &automatic);
    assert_eq!(display_name(&config, "es", 12014), "Bosquemugoso");
    assert_eq!(
        display_name(&config, "en", 12014),
        "Great House Aviary",
        "la traducción es por idioma: en inglés no se cuela el nombre español"
    );

    config.set_custom_name(12014, "es", "  ", &automatic);
    assert_eq!(
        display_name(&config, "es", 12014),
        automatic,
        "vaciar el campo vuelve al automático"
    );
}

#[test]
fn rf03f_writing_the_automatic_name_is_not_an_override() {
    let mut config = Config::default();
    config.set_custom_name(
        12014,
        "es",
        "Pajar de la Gran Casa",
        "Pajar de la Gran Casa",
    );
    assert!(
        config.team_translations.is_empty(),
        "dejarlo como estaba no crea una entrada"
    );

    config.set_custom_name(12014, "fr", "Bosquemugoso", "Volière de la Grande Maison");
    assert_eq!(
        config
            .team_translations
            .get("12014")
            .and_then(|by_language| by_language.get("fr"))
            .map(String::as_str),
        Some("Bosquemugoso")
    );
}

#[test]
fn rf03f_the_old_single_alias_is_still_honoured() {
    let mut config = Config {
        team_alias: Some("Conservatorio de lutgardis".to_owned()),
        ..Config::default()
    };
    assert_eq!(
        display_name(&config, "es", 11011),
        "Conservatorio de lutgardis",
        "el alias de 0.5.x se sigue usando hasta que se guarde la traducción"
    );

    config.set_custom_name(
        11011,
        "es",
        "Invernadero de Lutgardis",
        "Lutgardis Conservatory",
    );
    assert_eq!(config.team_alias, None, "al guardar se migra y se limpia");
    assert_eq!(
        display_name(&config, "es", 11011),
        "Invernadero de Lutgardis"
    );
}

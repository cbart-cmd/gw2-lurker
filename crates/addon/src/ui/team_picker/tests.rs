//! Tests of the team picker: the narrowing and when it opens by itself (RF-03a, RF-03j).

use super::*;

fn candidate(team_id: u32, match_id: &str, color: TeamColor) -> Candidate {
    Candidate {
        team_id,
        match_id: match_id.to_owned(),
        color,
        worlds: Vec::new(),
    }
}

#[test]
fn rf03a_narrowing_starts_at_the_saved_team() {
    let list = vec![
        candidate(12014, "2-2", TeamColor::Blue),
        candidate(12015, "2-2", TeamColor::Red),
        candidate(11001, "1-1", TeamColor::Green),
    ];
    let start = initial_narrowing(Narrowing::default(), &list, Some(12015), &[]);
    assert_eq!(start.region, Some(Region::Eu));
    assert_eq!(start.colour, Some(TeamColor::Red));

    let fallback = initial_narrowing(Narrowing::default(), &list, None, &[]);
    assert_eq!(fallback.region, Some(Region::Eu), "la región del primero");
    assert_eq!(fallback.colour, None, "sin equipo no se adivina el color");

    assert_eq!(
        initial_narrowing(Narrowing::default(), &[], None, &[]),
        Narrowing::default()
    );
}

#[test]
fn rf03a_a_saved_team_that_no_longer_plays_still_narrows_to_its_region() {
    // Sin esto, un equipo de EU que ya no juega caía en la primera región de la lista (NA),
    // que es justo lo que el jugador veía al entrar sin arcdps.
    let list = vec![candidate(11001, "1-1", TeamColor::Green)];
    let start = initial_narrowing(Narrowing::default(), &list, Some(12015), &[]);
    assert_eq!(start.region, Some(Region::Eu));
    assert_eq!(start.colour, None, "sin datos vivos no se adivina el color");

    let start = initial_narrowing(Narrowing::default(), &list, Some(11002), &[]);
    assert_eq!(start.region, Some(Region::Na));

    assert_eq!(
        initial_narrowing(Narrowing::default(), &list, Some(9999), &[]),
        Narrowing {
            region: Some(Region::Na),
            colour: None
        },
        "un id que no es equipo no inventa región: queda la primera de la lista"
    );
}

#[test]
fn rf03a_saved_teams_decide_the_region_but_two_regions_do_not_guess() {
    // Informe del jugador (2026-12-07): con dos cuentas, una EU y otra NA, el selector abría
    // en Norteamérica solo porque su matchup va primero. Si todo lo guardado es de una región,
    // se usa esa; si hay de varias, no se preselecciona.
    let na_only = vec![candidate(11001, "1-1", TeamColor::Green)];

    assert_eq!(
        initial_narrowing(Narrowing::default(), &na_only, None, &[12004, 12007]).region,
        Some(Region::Eu),
        "los equipos guardados de EU mandan aunque la lista viva empiece por NA"
    );
    assert_eq!(
        initial_narrowing(Narrowing::default(), &na_only, None, &[11009, 12004]),
        Narrowing::default(),
        "con equipos en las dos regiones no se adivina"
    );
    assert_eq!(
        initial_narrowing(Narrowing::default(), &na_only, None, &[]).region,
        Some(Region::Na),
        "sin equipos guardados se mantiene el arranque de siempre"
    );
}

#[test]
fn rf03a_only_accounts_are_offered_as_accounts() {
    // Petición del jugador (2026-12-07): sin arcdps, preguntar a qué cuenta pertenece el
    // personaje. Solo se ofrecen las claves que son cuentas (arcdps las escribe con `:`).
    let mut roster = gw2lurker_core::Roster::default();
    roster.set(":Eu.1111", 12014);
    roster.set(":Na.2222", 11011);
    roster.set("Aksho", 12004);

    assert_eq!(
        saved_accounts(&roster),
        vec![
            (":Eu.1111".to_owned(), 12014),
            (":Na.2222".to_owned(), 11011)
        ],
        "las entradas de personaje no se ofrecen como cuentas"
    );
    assert!(saved_accounts(&gw2lurker_core::Roster::default()).is_empty());
}

#[test]
fn rf03a_without_arcdps_the_account_is_chosen_when_there_is_no_doubt() {
    // Petición del jugador (2026-12-07): si solo hay una cuenta guardada, o solo una en la
    // región en la que juega, no hace falta preguntar.
    let two = vec![
        (":Eu.1111".to_owned(), 12014),
        (":Na.2222".to_owned(), 11011),
    ];
    assert_eq!(
        auto_account(&two, Some(Region::Eu)).as_deref(),
        Some(":Eu.1111")
    );
    assert_eq!(
        auto_account(&two, Some(Region::Na)).as_deref(),
        Some(":Na.2222")
    );
    assert_eq!(auto_account(&two, None), None, "sin región no se adivina");
    assert_eq!(
        auto_account(&[(":Solo.3333".to_owned(), 12004)], None).as_deref(),
        Some(":Solo.3333"),
        "la única cuenta guardada es la tuya"
    );

    let both_eu = vec![(":A.1".to_owned(), 12014), (":B.2".to_owned(), 12015)];
    assert_eq!(
        auto_account(&both_eu, Some(Region::Eu)),
        None,
        "dos cuentas en la misma región: se pregunta"
    );
    assert_eq!(auto_account(&[], Some(Region::Eu)), None);
}

#[test]
fn rf03a_the_region_comes_only_from_real_game_data() {
    let list = vec![
        Candidate {
            team_id: 12014,
            match_id: "2-2".to_owned(),
            color: TeamColor::Blue,
            worlds: vec![2014, 2206],
        },
        Candidate {
            team_id: 11001,
            match_id: "1-1".to_owned(),
            color: TeamColor::Green,
            worlds: vec![1014],
        },
    ];
    assert_eq!(
        current_region(&list, Some(12014), None),
        Some(Region::Eu),
        "el equipo detectado manda"
    );
    assert_eq!(
        current_region(&list, None, Some(2206)),
        Some(Region::Eu),
        "un shard que aparece en los mundos de un candidato"
    );
    assert_eq!(
        current_region(&list, None, Some(9999)),
        None,
        "un shard desconocido no inventa región"
    );
    assert_eq!(current_region(&list, None, None), None);
    assert_eq!(current_region(&[], Some(12014), Some(2206)), None);
}

#[test]
fn rf03a_both_regions_are_always_offered() {
    // Regression of the 2026-10-31 bug: with no live teams the drop-down was empty.
    // `draw_region` now offers EU and NA unconditionally, so the control always works;
    // what this pins is that no data does not fabricate a preselection either.
    let start = initial_narrowing(Narrowing::default(), &[], None, &[]);
    assert_eq!(start.region, None, "sin datos no se preselecciona región");
    assert_eq!(start.colour, None);
}

#[test]
fn rf03a_the_colour_is_offered_before_any_data() {
    // `draw_colour` iterates `TeamColor::ALL`, which is static: the control is never empty.
    assert_eq!(TeamColor::ALL.len(), 3);
}

#[test]
fn rf03a_narrowing_is_remembered_between_frames() {
    let remembered = Narrowing {
        region: Some(Region::Na),
        colour: Some(TeamColor::Green),
    };
    let list = vec![candidate(12014, "2-2", TeamColor::Blue)];
    let start = initial_narrowing(remembered, &list, Some(12014), &[]);
    assert_eq!(
        start,
        Narrowing {
            region: Some(Region::Na),
            colour: Some(TeamColor::Green)
        },
        "lo que el jugador eligió gana a lo deducido"
    );
}

#[test]
fn rf03a_three_steps_bring_the_list_down_to_a_handful() {
    let mut list = Vec::new();
    for index in 1..=5 {
        list.push(candidate(
            12000 + index,
            &format!("2-{index}"),
            TeamColor::Blue,
        ));
        list.push(candidate(
            12100 + index,
            &format!("2-{index}"),
            TeamColor::Red,
        ));
        list.push(candidate(
            11000 + index,
            &format!("1-{index}"),
            TeamColor::Blue,
        ));
    }
    assert_eq!(list.len(), 15, "lo que vería el jugador sin filtrar");

    let eu_blue = select::of_region_and_color(&list, Region::Eu, TeamColor::Blue);
    assert_eq!(eu_blue.len(), 5, "un equipo azul por matchup de EU");

    let na_blue = select::of_region_and_color(&list, Region::Na, TeamColor::Blue);
    assert_eq!(na_blue.len(), 5);
    assert!(
        select::of_region_and_color(&list, Region::Na, TeamColor::Red).is_empty(),
        "y se avisa en vez de mostrar una lista vacía sin explicación"
    );
}

#[test]
fn rf03a_picking_and_clearing_are_told_apart() {
    assert_eq!(
        team_change(None, Some(12014)),
        Some(TeamChange::Pick(12014))
    );
    assert_eq!(
        team_change(Some(12014), Some(12015)),
        Some(TeamChange::Pick(12015))
    );
    assert_eq!(team_change(Some(12014), None), Some(TeamChange::Clear));
    assert_eq!(team_change(Some(12014), Some(12014)), None);
    assert_eq!(team_change(None, None), None);
}

#[test]
fn rf03j_each_map_entry_is_checked_once_after_the_grace() {
    let start = Instant::now();
    let mut entry = Entry::default();
    const EBG: u32 = 38;
    const LOUNGE: u32 = 1315;

    assert!(
        !entry.due(EBG, true, start),
        "recién entrado: arcdps aún no dio la cuenta"
    );
    assert!(entry.due(EBG, true, start + GRACE));
    entry.settled = true;
    assert!(!entry.due(EBG, true, start + GRACE * 3), "ya decidido");

    assert!(
        !entry.due(15, false, start + GRACE * 4),
        "fuera de MvM nunca"
    );
    assert!(!entry.due(15, false, start + GRACE * 9));

    let back = start + GRACE * 10;
    entry.replayed = true;
    assert!(!entry.due(LOUNGE, true, back), "otra entrada: otra espera");
    assert!(!entry.replayed, "y se vuelve a pedir el self-join");
    assert!(entry.due(LOUNGE, true, back + GRACE), "y otra comprobación");
}

#[test]
fn rf03j_a_no_team_prompt_closes_when_the_team_appears() {
    // Bug del 2026-12-06: arcdps llegó después de abrirse el selector; si el equipo aparece
    // mientras está en pantalla, la pregunta ya no tiene sentido.
    assert!(resolved_while_open(Some(Prompt::NoTeam), Some(12014)));
    assert!(!resolved_while_open(Some(Prompt::NoTeam), None));
    assert!(
        !resolved_while_open(Some(Prompt::NewMatchup), Some(12014)),
        "un cambio de emparejamiento sigue pidiendo confirmación"
    );
    assert!(!resolved_while_open(None, Some(12014)));
}

#[test]
fn rf03j_an_entry_waits_for_data_and_records_the_first_matchup_silently() {
    let none = Selection::Missing;
    assert_eq!(
        step(None, &none, None, None),
        Step::Open(Prompt::NoTeam),
        "un jugador nuevo"
    );
    assert_eq!(
        step(Some(12014), &none, None, None),
        Step::Wait,
        "sin la lista de equipos no se decide nada"
    );
    assert_eq!(
        step(Some(12014), &none, Some("2-2:12014,12015,12016"), None),
        Step::Record("2-2:12014,12015,12016".to_owned()),
        "lo de antes de actualizar no es un cambio: se apunta sin preguntar"
    );
    assert_eq!(
        step(
            Some(12014),
            &none,
            Some("2-2:12014,12015,12016"),
            Some("2-2:12014,12015,12016")
        ),
        Step::Done
    );
    assert_eq!(
        step(
            Some(12014),
            &none,
            Some("2-2:12014,12015,12099"),
            Some("2-2:12014,12015,12016")
        ),
        Step::Open(Prompt::NewMatchup)
    );
}

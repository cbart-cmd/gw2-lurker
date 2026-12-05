//! Followed guilds selector (T-44).
//!
//! It used to list **every** guild of the matchup, which grows without bound and ends up being a
//! wall of rows nobody reads (report of 2026-10-31). Now it shows only what the player follows,
//! and adding is a deliberate action with two ways in:
//!
//! 1. **What claimed something during the current tracking cycle** — the worker already has those claims,
//!    so this costs no network at all.
//! 2. **Search by team and name** — the team is mandatory and comes from the player's region,
//!    because a guild only matters if it plays in your matchup.
//!
//! The cap is [`MAX_FOLLOWED`]: ten is more than anyone watches, and every followed guild is a
//! ring on the map plus a filter on the alerts.
//!
//! Since 0.18.0 the two sections are drawn by the **Guilds** tab and not by the settings:
//! following a guild is something you decide while looking at the match, not a preference you go
//! hunting for (report of 2026-10-31).

use std::collections::BTreeMap;

use gw2lurker_core::model::Region;
use gw2lurker_core::Timestamp;
use gw2lurker_core::{Candidate, FollowList, MAX_FOLLOWED};
use nexus::imgui::{InputText, Selectable, Ui};

use crate::i18n;

/// How many guilds the current-tracking-cycle shortcut offers.
const MAX_SESSION_ROWS: usize = 10;

/// What the player typed in the search box. Session state on purpose: it is a tool, not a
/// setting.
static SEARCH_TEXT: std::sync::OnceLock<std::sync::Mutex<String>> = std::sync::OnceLock::new();

fn text_slot() -> std::sync::MutexGuard<'static, String> {
    SEARCH_TEXT
        .get_or_init(|| std::sync::Mutex::new(String::new()))
        .lock()
        .unwrap_or_else(|error| error.into_inner())
}

/// Guild waiting for a *yes* before it stops being followed.
///
/// The `×` removes a followed guild and there is no undo, so it asks first, in the same row: a
/// modal for two buttons is heavier than the action (report of 2026-10-31).
static PENDING_REMOVE: std::sync::OnceLock<std::sync::Mutex<Option<String>>> =
    std::sync::OnceLock::new();

fn pending_remove() -> std::sync::MutexGuard<'static, Option<String>> {
    PENDING_REMOVE
        .get_or_init(|| std::sync::Mutex::new(None))
        .lock()
        .unwrap_or_else(|error| error.into_inner())
}

/// Width reserved on the right of each followed row for the `×`.
///
/// The `Selectable` of the label spans the whole width of the tab, so a button drawn after it
/// with `same_line` ends up **outside** the window and cannot be clicked — which is exactly what
/// «pulsar x no lo borra» looked like (report of 2026-10-31). The space is reserved first, the
/// same trick the title bar uses for its own close button.
const REMOVE_WIDTH: f32 = 24.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Select(String),
    ShowOnMap(String),
}

fn followed_action(guild: &str, row_clicked: bool, map_clicked: bool) -> Option<Action> {
    if map_clicked {
        Some(Action::ShowOnMap(guild.to_owned()))
    } else if row_clicked {
        Some(Action::Select(guild.to_owned()))
    } else {
        None
    }
}

/// Guilds the player follows, with a `×` to stop following each one.
///
/// It lives in the *Guilds* tab and not in the settings: following a guild is something you
/// decide while looking at the match, not a preference you go hunting for (report of 2026-10-31).
///
/// `known` es el mapa **de lo que se dibuja** (`settings.json` + la memoria de la sesión, ver
/// [`crate::session_names`]); `saved` es solo `settings.json`, donde vive el nombre de los clanes
/// que sigues. Se separan porque al dejar de seguir hay que borrar el nombre **de los ajustes**,
/// pero hasta ese momento el nombre puede venir de la sesión (informe del jugador, 2026-11-01: la
/// lista enseñaba ids porque solo se le pasaba el mapa de los ajustes).
pub fn followed_section(
    ui: &Ui,
    follow: &mut FollowList,
    known: &BTreeMap<String, String>,
    saved: &mut BTreeMap<String, String>,
) -> Option<Action> {
    let count = format!("{}/{MAX_FOLLOWED}", follow.len());
    ui.text(i18n::format("Followed guilds ({0})", &[&count]));

    if follow.is_empty() {
        ui.text_disabled(i18n::text("None followed yet"));
        return None;
    }
    let mut remove = None;
    let mut chosen = None;
    let mut pending = pending_remove();
    let selected = super::guilds::selected_guild();
    for guild in follow.clone().iter() {
        if pending.as_deref() == Some(guild) {
            // La pregunta va en su propia línea y los botones en la siguiente: en una sola línea
            // los botones se salían por la derecha y no se podía confirmar (informe de
            // 2026-10-31, «pulsar x no lo borra»).
            ui.text_wrapped(i18n::format(
                "Remove {0} from the guilds you follow?",
                &[&label(known, guild)],
            ));
            if ui.small_button(i18n::widget("Yes, remove it")) {
                remove = Some(guild.to_owned());
                *pending = None;
            }
            ui.same_line();
            if ui.small_button(i18n::widget("Keep following")) {
                *pending = None;
            }
            ui.separator();
            continue;
        }
        let start = ui.cursor_pos();
        let width = ui.content_region_avail()[0];
        let spacing = ui.clone_style().item_spacing[0];
        let controls_width = REMOVE_WIDTH * 2.0 + spacing;
        let inline = width > controls_width + spacing + 40.0;
        let text = format!("{}###followed{guild}", label(known, guild));
        let draw_row = |size| {
            let clicked = Selectable::new(text.as_str())
                .selected(selected.as_deref() == Some(guild))
                .size(size)
                .build(ui);
            if ui.is_item_hovered() {
                ui.tooltip_text(i18n::text("Show recorded events"));
            }
            clicked
        };
        let mut row_clicked = false;
        if inline {
            ui.set_cursor_pos([start[0] + width - controls_width, start[1]]);
        } else {
            row_clicked = draw_row([0.0, 0.0]);
        }
        let map_clicked = ui.small_button(format!("i###mapfollowed{guild}"));
        if ui.is_item_hovered() {
            ui.tooltip_text(i18n::text("Show inferred route on map"));
        }
        ui.same_line();
        let unfollow = ui.small_button(format!("×###unfollow{guild}"));
        if inline {
            ui.set_cursor_pos(start);
            row_clicked = draw_row([(width - controls_width - spacing).max(40.0), 0.0]);
        }
        if let Some(action) = followed_action(guild, row_clicked, map_clicked) {
            chosen = Some(action);
        }
        if unfollow {
            *pending = Some(guild.to_owned());
        }
    }
    drop(pending);
    if let Some(guild) = remove {
        follow.remove(&guild);
        // Su nombre tampoco se queda en los ajustes: ahí solo viven los de los clanes seguidos.
        saved.remove(&guild);
    }
    chosen
}

/// Ways of following a new guild: what claimed something this session, and the search.
///
/// It is a collapsing header, closed by default: it is a tool, and the list above is the answer
/// most of the time.
pub fn add_section(
    ui: &Ui,
    follow: &mut FollowList,
    known: &BTreeMap<String, String>,
    saved: &mut BTreeMap<String, String>,
    candidates: &[Candidate],
    my_team: Option<u32>,
    session: &[(String, usize, Option<Timestamp>)],
) {
    if follow.is_full() {
        ui.text_disabled(i18n::text(
            "The list is full: stop following one to add another.",
        ));
        return;
    }
    if !nexus::imgui::CollapsingHeader::new(i18n::widget("Add guild"))
        .default_open(false)
        .build(ui)
    {
        return;
    }
    session_block(ui, follow, session, known, saved);
    ui.separator();
    search_block(ui, follow, saved, candidates, my_team);
}

/// `[TAG] Nombre` when it is known, the raw id otherwise.
fn label(names: &BTreeMap<String, String>, id: &str) -> String {
    names.get(id).cloned().unwrap_or_else(|| id.to_owned())
}

/// Guarda en los ajustes el nombre que ya se conoce de un clan al que se empieza a seguir, y
/// devuelve la entrada que hay que enseñarle al índice (`names::append_async`).
///
/// Puro a propósito: escribir en el índice cuesta leer y reescribir 675 KB, así que aquí solo se
/// decide **qué** guardar y el hilo se lanza fuera, en la UI.
/// Añade un clan a los seguidos y guarda el nombre que ya se conoce (RF-20, RF-73).
///
/// Lo usan los dos `+` de la interfaz —la lista de la sesión y la lista de clanes—, para que
/// seguir un clan no deje su nombre sin guardar en `settings.json` ni obligue a pedirlo otra vez.
pub fn add_followed(
    follow: &mut FollowList,
    known: &BTreeMap<String, String>,
    saved: &mut BTreeMap<String, String>,
    guild: &str,
) {
    // `add` falla si ya se sigue o si la lista está llena: en ninguno de los dos casos hay que
    // tocar los nombres.
    if !follow.add(guild) {
        return;
    }
    let learned = remember_name(known, saved, guild);
    if !learned.is_empty() {
        crate::names::append_async(learned);
    }
}

fn remember_name(
    known: &BTreeMap<String, String>,
    saved: &mut BTreeMap<String, String>,
    guild: &str,
) -> Vec<(String, String)> {
    let id = gw2lurker_core::normalize_guild_id(guild).unwrap_or_else(|| guild.to_owned());
    let Some(label) = known.get(&id).cloned() else {
        return Vec::new();
    };
    saved.insert(id.clone(), label.clone());
    vec![(id, label)]
}

/// Guilds that claimed something during this tracking cycle: one click and they are followed.
///
/// El nombre sale de `known` —los ajustes **más** la memoria de la sesión—, no solo de los
/// ajustes: estos clanes no se siguen todavía, así que en `settings.json` no están y la lista
/// enseñaba ids de 36 caracteres (informe del jugador, 2026-11-01). Al añadir uno se guarda su
/// nombre en los ajustes y se le enseña al índice, para no volver a pedirlo.
fn session_block(
    ui: &Ui,
    follow: &mut FollowList,
    session: &[(String, usize, Option<Timestamp>)],
    known: &BTreeMap<String, String>,
    saved: &mut BTreeMap<String, String>,
) {
    ui.text(i18n::text("Holding something now"));
    // The ten most recent: the list is a shortcut, not an inventory, and it was growing without
    // bound (report of 2026-10-31).
    let candidates: Vec<_> = session
        .iter()
        .filter(|(guild, ..)| !follow.contains(guild))
        .take(MAX_SESSION_ROWS)
        .collect();
    if candidates.is_empty() {
        ui.text_disabled(i18n::text("None yet"));
        return;
    }
    let mut add = None;
    for (guild, claims, last) in candidates {
        let when = last.map(crate::clock::clock).unwrap_or_default();
        let text = format!("{}  ·  {claims} · {when}", label(known, guild));
        ui.text(text);
        ui.same_line();
        if ui.small_button(format!("+###add{guild}")) {
            add = Some(guild.clone());
        }
    }
    if let Some(guild) = add {
        add_followed(follow, known, saved, &guild);
    }
}

/// Buscador de clanes: **índice local primero** —subcadena, sin red— y el API como extra.
///
/// `/v2/guild/search?name=` devuelve **un solo** clan y solo cuando el texto empieza su nombre
/// (medido el 2026-11-01: «die» → *Die*, no *Die Garde* ni las demás), así que la búsqueda de
/// verdad es la local, sobre el índice de nombres (`guild-names.json`, que genera
/// `scripts/guild-search.ps1 -BuildIndex` y llega en el ZIP del addon).
///
/// El índice **no** se lee aquí: lo lee el hilo de la búsqueda, lo filtra y lo suelta (petición del
/// jugador, 2026-11-01). Al escribir se lanza solo la parte local (instantánea); con Enter o el
/// botón se añade la del API.
fn search_block(
    ui: &Ui,
    follow: &mut FollowList,
    saved: &mut BTreeMap<String, String>,
    candidates: &[Candidate],
    my_team: Option<u32>,
) {
    // La lista de equipos vivos se pide mientras esto está en pantalla (el selector la usa).
    crate::worker::set_teams_needed(true);

    ui.text(i18n::text("Search a guild"));

    let mut text = text_slot();
    let mut go = InputText::new(ui, "###gw2lurker_search", &mut text)
        .hint(i18n::text("Part of the name"))
        .enter_returns_true(true)
        .build();
    if ui.is_item_hovered() {
        ui.tooltip_text(i18n::text(
            "Searches the guilds the addon already knows, plus one hit from the API.",
        ));
    }
    // Sin `is_item_deactivated_after_edit`: clicar una fila de resultados desactiva el campo, y eso
    // lanzaba otra búsqueda en el mismo fotograma del clic, vaciaba la lista y el clic se perdía
    // (informe del jugador, 2026-11-01: «el primer clic no añade el clan»). Al escribir ya busca
    // el debounce; aquí solo Enter y el botón.
    ui.same_line();
    go |= ui.button(i18n::widget("Search"));
    // Cuántos clanes tiene el índice: si se quedara corto, el jugador lo ve aquí y no solo en los
    // ajustes (informe de 2026-11-02: «AIS» daba un solo resultado).
    let known = crate::names::index_len();
    if known > 0 {
        ui.text_disabled(i18n::format(
            "{0} guild names ready to search",
            &[&known.to_string()],
        ));
    }

    let needle = text.trim().to_owned();
    drop(text);
    if !needle.is_empty() {
        // Al teclear basta el índice: es instantáneo y no gasta peticiones. Con Enter o el botón
        // se pide además al API, que aporta el clan que aún no está en el índice.
        let due = if go {
            note_typing(&needle);
            true
        } else {
            typing_settled(&needle)
        };
        if due {
            let region = region_of(candidates, my_team).unwrap_or(Region::Eu);
            let mode = if go {
                crate::search::Mode::Full
            } else {
                crate::search::Mode::Local
            };
            if crate::search::start(region, None, needle.clone(), mode) {
                mark_searched();
            }
        }
    }

    let mut add: Option<(String, Option<String>)> = None;
    let state = crate::search::snapshot();
    match &state {
        crate::search::State::Idle => {
            ui.text_disabled(i18n::text(
                "Type part of the name; the list updates as you type.",
            ));
        }
        crate::search::State::Searching(_) => {
            ui.text_disabled(i18n::text("Searching..."));
        }
        crate::search::State::Failed(crate::search::Failure::Api(error)) => ui.text_disabled(
            i18n::format("Search failed: {0}", &[&i18n::format_api_error(error)]),
        ),
        crate::search::State::Failed(crate::search::Failure::Internal(error)) => {
            ui.text_disabled(i18n::format("Search could not start: {0}", &[error]));
        }
        crate::search::State::Done(_) => {}
    }
    // Los resultados se dibujan en **todos** los estados que los tengan, también mientras hay una
    // búsqueda en marcha: si desaparecieran, el clic del jugador caería en el aire.
    let hits = state.hits();
    if hits.is_empty() && needle.len() >= 2 && matches!(state, crate::search::State::Done(_)) {
        let cached = crate::names::index_len();
        if cached == 0 {
            // Sin índice solo queda el API, que devuelve uno y por el principio del nombre: se
            // dice, en vez de dejar la ventana vacía (informe de 2026-10-31).
            ui.text_wrapped(i18n::text(
                "There is no index of guild names yet: only the API is searched, and it returns one guild at most. Download the index from the settings.",
            ));
        } else {
            ui.text_wrapped(i18n::format(
                "Nothing matches in the index ({0} guilds). The API returns one guild at most, and only when the text starts its name.",
                &[&cached.to_string()],
            ));
        }
    }
    for hit in hits {
        // La estrella marca lo que sigues.
        let star = if follow.contains(&hit.id) { "* " } else { "" };
        let text = match hit.team {
            Some(team) => format!(
                "{star}{}  ·  {}###hit{}",
                hit.label,
                team_label(team),
                hit.id
            ),
            None => format!("{star}{}###hit{}", hit.label, hit.id),
        };
        if Selectable::new(text).build(ui) {
            add = Some((hit.id.clone(), Some(hit.label.clone())));
        }
    }
    if let Some((guild, label)) = add {
        follow.add(&guild);
        // El nombre se guarda con el clan: a partir de aquí la ventana lo dibuja sin volver a
        // preguntar al API, y el índice de búsqueda lo aprende para la próxima vez (petición del
        // jugador, 2026-11-01).
        if let Some(label) = label {
            saved.insert(guild.clone(), label.clone());
            crate::names::append_async(vec![(guild, label)]);
        }
    }
}

/// Cuánto tiene que estar quieto el texto antes de buscar en el índice.
const LOCAL_DELAY: std::time::Duration = std::time::Duration::from_millis(300);

/// Lo que el jugador lleva escrito y si ya se buscó: sin esto, el fotograma siguiente al de una
/// búsqueda volvería a lanzarla, y otra vez cada [`LOCAL_DELAY`].
struct Typing {
    text: String,
    at: std::time::Instant,
    searched: bool,
}

static KEYSTROKE: std::sync::OnceLock<std::sync::Mutex<Typing>> = std::sync::OnceLock::new();

fn typing() -> std::sync::MutexGuard<'static, Typing> {
    KEYSTROKE
        .get_or_init(|| {
            std::sync::Mutex::new(Typing {
                text: String::new(),
                at: std::time::Instant::now(),
                searched: false,
            })
        })
        .lock()
        .unwrap_or_else(|error| error.into_inner())
}

/// Whether the text has stopped changing long enough to search it, and has not been searched yet.
///
/// Every frame that sees a new text restarts the clock: only the text that stays put reaches
/// [`LOCAL_DELAY`], so typing five letters does not launch five searches.
fn typing_settled(needle: &str) -> bool {
    let mut state = typing();
    if state.text != needle {
        state.text = needle.to_owned();
        state.at = std::time::Instant::now();
        state.searched = false;
        return false;
    }
    !state.searched && state.at.elapsed() >= LOCAL_DELAY
}

/// Marca el texto como «ya buscado» para que no se repita hasta que cambie.
fn mark_searched() {
    typing().searched = true;
}

/// Reinicia el reloj porque el jugador acaba de pedir una búsqueda con Enter o el botón.
fn note_typing(needle: &str) {
    let mut state = typing();
    state.text = needle.to_owned();
    state.at = std::time::Instant::now();
    state.searched = false;
}

/// Name of a team as the player knows it: their own translation first, then the bundled name from
/// `data/wvw-teams.json`, and the id in brackets to disambiguate.
///
/// It used to fall back to the bare id, so the drop-down was a column of numbers (report of
/// 2026-10-31).
fn team_label(team: u32) -> String {
    let config = crate::config();
    let language = i18n::effective().code();
    let name = crate::team::display_name(config, language, team);
    format!("{name} ({team})")
}

/// Region of the configured team, for the search thread.
pub fn region_of(candidates: &[Candidate], team: Option<u32>) -> Option<Region> {
    team.and_then(|team| {
        candidates
            .iter()
            .find(|candidate| candidate.team_id == team)
            .and_then(Candidate::region)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use gw2lurker_core::model::TeamColor;

    #[test]
    fn rf73_favourite_labels_select_history_and_only_the_info_button_opens_map() {
        assert_eq!(
            followed_action("GUILD", true, false),
            Some(Action::Select("GUILD".to_owned()))
        );
        assert_eq!(
            followed_action("GUILD", false, true),
            Some(Action::ShowOnMap("GUILD".to_owned()))
        );
        assert_eq!(followed_action("GUILD", false, false), None);
    }

    fn candidate(team_id: u32, match_id: &str) -> Candidate {
        Candidate {
            team_id,
            match_id: match_id.to_owned(),
            color: TeamColor::Blue,
            worlds: Vec::new(),
        }
    }

    #[test]
    fn t44_the_search_region_is_the_one_of_the_players_team() {
        // 11011 juega en un emparejamiento 1-x (NA) y 12014 en uno 2-x (EU): comprobado contra
        // `/v2/wvw/matches?ids=all` (2026-10-31). El buscador solo mira la región del jugador.
        let teams = vec![candidate(11011, "1-1"), candidate(12014, "2-2")];
        assert_eq!(region_of(&teams, Some(11011)), Some(Region::Na));
        assert_eq!(region_of(&teams, Some(12014)), Some(Region::Eu));
    }

    #[test]
    fn t44_without_a_team_there_is_no_region_and_the_ui_says_so() {
        // Sin equipo no se busca a ciegas: la ventana pide elegirlo en vez de no hacer nada
        // (bug de 2026-10-31, el botón de buscar se quedaba mudo).
        let teams = vec![candidate(11011, "1-1")];
        assert_eq!(region_of(&teams, None), None);
        assert_eq!(
            region_of(&teams, Some(99999)),
            None,
            "un equipo que ya no juega no da región"
        );
        assert_eq!(region_of(&[], Some(11011)), None);
    }

    #[test]
    fn t44_the_guilds_you_follow_are_found_whatever_the_api_answers() {
        // El caso real del 2026-10-31: en EU, `/v2/guild/search?name=dolyak` devuelve
        // **DYAK · Dolyak**, no **YaK · Dolyak Sanctuary**, que es el clan del jugador y el que
        // sigue. La búsqueda local (subcadena, `crate::names`) sí lo encuentra.
        let yak = "[YaK] Dolyak Sanctuary";
        assert!(crate::names::matches_text(yak, "6C45F3C8", "dolyak"));
        assert!(crate::names::matches_text(yak, "6C45F3C8", "YAK"));
        assert!(crate::names::matches_text(yak, "6C45F3C8", " dolyak "));
        assert!(
            crate::names::matches_text(yak, "6C45F3C8", "6c45"),
            "también por id"
        );
        assert!(
            !crate::names::matches_text(yak, "6C45F3C8", "waifu"),
            "lo que no coincide no se cuela"
        );
    }

    #[test]
    fn rf20_the_session_list_shows_names_and_not_ids() {
        // Bug del 2026-11-01: a la lista «con algo reclamado ahora» se le pasaba **solo** el mapa de
        // los ajustes, y esos clanes aún no se siguen, así que en él no están y salían ids de 36
        // caracteres. El nombre está en el mapa que se dibuja (ajustes + memoria de la sesión).
        const ID: &str = "C3484B97-EC4A-E411-AA1F-AC162DAE275E";
        let mut known = BTreeMap::new();
        known.insert(
            ID.to_owned(),
            "[PEST] Please excuse the silly tactics".to_owned(),
        );
        let mut saved: BTreeMap<String, String> = BTreeMap::new();

        assert_eq!(
            label(&known, ID),
            "[PEST] Please excuse the silly tactics",
            "con el mapa de lo que se dibuja, sale el nombre"
        );
        assert_eq!(
            label(&saved, ID),
            ID,
            "con solo los ajustes salía el id: es lo que no puede volver a pasar"
        );

        // Y al empezar a seguirlo, su nombre se queda en los ajustes y se le enseña al índice.
        let lower_id = ID.to_ascii_lowercase();
        let learned = remember_name(&known, &mut saved, &lower_id);
        assert_eq!(
            saved.get(ID).map(String::as_str),
            Some("[PEST] Please excuse the silly tactics")
        );
        assert_eq!(learned.len(), 1, "una entrada para el índice");
        assert_eq!(learned[0].0, ID);

        // De un clan del que no se sabe el nombre no se inventa nada.
        assert!(remember_name(&known, &mut saved, "OTRO").is_empty());
        assert!(!saved.contains_key("OTRO"));
    }

    #[test]
    fn t44_the_search_is_launched_once_per_text() {
        // Sin esto, el fotograma siguiente a una búsqueda volvía a lanzarla, y otra vez cada
        // 300 ms: el buscador no paraba de trabajar y la lista parpadeaba.
        let needle = "die";
        assert!(!typing_settled(needle), "el texto acaba de cambiar");
        std::thread::sleep(LOCAL_DELAY);
        assert!(typing_settled(needle), "quieto el tiempo mínimo: se busca");
        mark_searched();
        assert!(!typing_settled(needle), "ya se buscó este texto");
        assert!(
            !typing_settled("diex"),
            "un texto distinto vuelve a empezar"
        );
        note_typing(needle);
        assert!(!typing_settled(needle), "Enter reinicia el reloj");
    }
}

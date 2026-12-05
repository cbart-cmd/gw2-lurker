//! Nombres de los clanes que han reclamado algo **en esta sesión** (RF-20b).
//!
//! Viven **solo en memoria**: no se escriben en disco. Hasta la 0.26.20 se volcaban en un
//! `temp.json` que se borraba en cada arranque; ese fichero se eliminó el 2026-12-05 porque nadie
//! lo leía y la copia en memoria ya era la fuente real (petición del jugador). El `temp.json` que
//! hayan dejado las versiones anteriores se borra una vez al cargar (`remove_legacy`).
//!
//! El reparto completo de nombres de clan queda así (ADR-016):
//! - `settings.json` → **solo los clanes que sigues** (`Config::guild_names`).
//! - Memoria de la sesión → los de los clanes que han reclamado algo desde que se arrancó el juego.
//! - `guild-names.json` → el índice de búsqueda por texto, que no se tiene en memoria.
//!
//! El estado lo tocan `reset` (arranque) y `merge` (hilo del worker), nunca el render.

use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock};

/// Tope de seguridad: una sesión muy larga no debe crecer sin freno.
pub const MAX_NAMES: usize = 500;

/// Nombre del fichero que escribían las versiones ≤0.26.20; solo se usa para borrarlo.
const LEGACY_FILE: &str = "temp.json";

static SLOT: OnceLock<Mutex<BTreeMap<String, String>>> = OnceLock::new();

fn slot() -> &'static Mutex<BTreeMap<String, String>> {
    SLOT.get_or_init(|| Mutex::new(BTreeMap::new()))
}

/// Vacía la sesión: se llama al cargar el addon, así que cada vez que se entra al juego se
/// empieza de cero.
pub fn reset() {
    slot()
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .clear();
}

/// Borra el `temp.json` heredado de versiones anteriores, si existe. Es best-effort: el addon ya
/// no escribe ese fichero, así que no vuelve a aparecer.
pub fn remove_legacy() {
    let Ok(dir) = crate::config::addon_dir() else {
        return;
    };
    match remove_legacy_in(&dir) {
        Ok(true) => log::info!("nombres de la sesión: temp.json heredado borrado"),
        Ok(false) => {}
        Err(error) => log::warn!("no se pudo borrar el temp.json heredado: {error}"),
    }
}

/// [`remove_legacy`] sobre una carpeta, para probarlo sin tocar los ficheros del jugador.
fn remove_legacy_in(dir: &std::path::Path) -> std::io::Result<bool> {
    match std::fs::remove_file(dir.join(LEGACY_FILE)) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

/// Copia de lo que hay en la sesión, para publicarlo con el dashboard.
pub fn all() -> BTreeMap<String, String> {
    slot()
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .clone()
}

fn normalize_names(names: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let mut normalized = BTreeMap::new();
    for (id, label) in names {
        let id = gw2lurker_core::normalize_guild_id(id).unwrap_or_else(|| id.clone());
        normalized.entry(id).or_insert_with(|| label.clone());
    }
    normalized
}

/// Añade los nombres que faltaban, hasta el tope. Los ids repetidos conservan el primer nombre.
pub fn merge(names: &BTreeMap<String, String>) {
    let mut slot = slot().lock().unwrap_or_else(|error| error.into_inner());
    let before = slot.len();
    for (id, label) in normalize_names(names) {
        if slot.len() >= MAX_NAMES {
            break;
        }
        if id.trim().is_empty() || label.trim().is_empty() {
            continue;
        }
        slot.entry(id).or_insert(label);
    }
    if slot.len() != before && slot.len() == MAX_NAMES {
        log::info!("nombres de la sesión: tope de {MAX_NAMES} alcanzado");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rf20b_session_name_ids_are_normalized() {
        const LOWER: &str = "230c9e95-e509-4b3e-aaf2-a320db7506e5";
        const CANONICAL: &str = "230C9E95-E509-4B3E-AAF2-A320DB7506E5";

        let names = BTreeMap::from([(LOWER.to_owned(), "[TAG] Clan".to_owned())]);
        let normalized = normalize_names(&names);
        assert_eq!(
            normalized.get(CANONICAL).map(String::as_str),
            Some("[TAG] Clan")
        );
        assert_eq!(normalized.len(), 1);
    }

    #[test]
    fn rf20b_the_legacy_file_is_removed_once() {
        let dir = std::env::temp_dir().join(format!(
            "gw2lurker-legacy-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(LEGACY_FILE), b"{}").unwrap();

        assert!(remove_legacy_in(&dir).unwrap(), "el fichero existía");
        assert!(!dir.join(LEGACY_FILE).exists(), "y se borra");
        assert!(
            !remove_legacy_in(&dir).unwrap(),
            "la segunda vez no hay nada"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rf20b_the_session_is_kept_in_memory_until_the_cap() {
        reset();
        let mut first = BTreeMap::new();
        first.insert("SEGUIDO".to_owned(), "[YaK] Dolyak Sanctuary".to_owned());
        first.insert("DE_PASO".to_owned(), "[DB] Die Barbaren".to_owned());

        merge(&first);
        assert_eq!(all().len(), 2, "los nombres se quedan en memoria");
        merge(&first);
        assert_eq!(all().len(), 2, "repetirlos no los duplica");

        // Una sesión larga no puede crecer sin freno.
        let mut names = BTreeMap::new();
        for index in 0..(MAX_NAMES + 20) {
            names.insert(format!("{index:04}"), format!("[T{index}] Algo"));
        }

        merge(&names);
        assert_eq!(all().len(), MAX_NAMES, "pero no pasa del tope");

        reset();
        assert!(all().is_empty(), "reset deja la sesión vacía");
    }
}

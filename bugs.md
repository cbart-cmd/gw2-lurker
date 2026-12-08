# Bugs

Bandeja de entrada de fallos. **No se borra**: cada bug se queda con su marca. `[x]` cuando creo que
está arreglado, con la versión en la que sale el arreglo, para que el jugador pueda comprobarlo y
tacharlo del todo si quiere.

**Fichero compartido** (2026-11-01). El jugador puede borrar filas cuando quiera: si falta alguna, es
cosa suya y no se restaura. Lo que no se hace nunca es borrar lo que él añada mientras se trabaja en
otro arreglo: se relee el fichero antes de escribirlo y cada uno toca solo sus líneas.

Formato:

```
## [x] Título corto (fecha en que se reporta)
- Qué pasa, cómo se reproduce, qué se esperaba.
- **Hecho (x.y.z):** qué se cambió y dónde.
- **Pendiente:** qué falta (si falta algo).
```

Estado: `[ ]` pendiente · `[x]` arreglado según el addon (a falta de que el jugador lo confirme).

## [x] No sale el mapa: la API manda `owner: Neutral` en las ruinas (2026-12-08)
- Con 0.26.27 la pestaña Mapa dice «No map data yet» y la barra de estado «Error: no se pudo
  interpretar la respuesta de la API: unknown variant `Neutral`…».
- Causa: `/v2/wvw/matches?ids=all` manda `"owner":"Neutral"` en las ruinas de sangre y el modelo
  solo aceptaba `Red`/`Green`/`Blue`; al fallar el parseo del match no se pedían ni los mapas.
- **Hecho (0.26.28):** `MatchObjective.owner` lee `Neutral` como «sin equipo» y sigue
  rechazando lo desconocido (`crates/core/src/model.rs`; tests
  `rf30b_neutral_owner_is_read_as_no_team` y `rf30b_an_unknown_owner_still_fails`).
- **Pendiente:** confirmarlo en el juego.

## [x] Sin arcdps sale el selector con Norteamérica aunque la cuenta sea de Europa (2026-12-07)
- Entrando con «Aksho», de una cuenta europea, salió el popup «Elige tu equipo» con Región
  Norteamérica y sin equipo. Se esperaba que supiera el equipo o, al menos, la región.
- **Hecho (0.26.26):** sin arcdps no hay nombre de cuenta y, la primera vez de un personaje,
  no hay nada guardado que resolver (arcdps está apagado y `last_team`/`accounts_by_character`
  aún vacíos). Ahora el selector pregunta a cuál de las cuentas guardadas pertenece el personaje
  y lo recuerda para siempre (`team::bind_account_in`, `Roster::entries`), usando el equipo de
  esa cuenta. Además ya no preselecciona Norteamérica por ser la primera de la lista: usa la
  región de los equipos guardados si todos coinciden y no adivina si hay de varias
  (`Roster::teams`).
- **Pendiente:** confirmarlo en el juego.

## [x] Sin arcdps se vuelve a pedir equipo y sale Norteamérica (2026-12-07)
- Jugando sin arcdps, cada entrada en MvM pide elegir equipo y la región sale Norteamérica aunque
  se juegue en Europa. Se esperaba seguir con el último equipo elegido.
- **Hecho (0.26.24):** `Config::last_team` guarda el último equipo en uso y
  `Config::accounts_by_character` recuerda con qué cuenta se vio cada personaje (acotado a 100),
  así que sin arcdps se usa el equipo de **esa** cuenta y dos cuentas no se prestan equipo.
  `team::selected_in` solo hereda mientras arcdps no haya dado la cuenta (con cuenta, una nueva
  sigue preguntando), `team::settle_in`/`remember_in` lo actualizan y `forget_in` lo borra. El
  widget avisa «No se ha detectado arcdps instalado. Se elige equipo …; puedes cambiar el equipo
  en los ajustes del addon» en vez de abrir el selector.
- **Pendiente:** confirmarlo en el juego (jugando sin arcdps).

## [x] El equipo se vuelve a pedir con otro personaje de la misma cuenta (2026-12-05)
- Se elige equipo con un personaje; más tarde, con otro personaje de la misma cuenta y en otra
  partida, el selector vuelve a pedir equipo. Parece que a veces no reconoce la misma cuenta.
- **Hecho (0.26.20):** `team::resolve` lee la entrada del personaje actual como respaldo si la
  cuenta aún no tiene ninguna, y `team::settle_in` la promociona a la cuenta en cuanto arcdps la
  entrega; `forget` borra ambas claves. Solo se toca el personaje actual.
- **Reabierto (2026-12-06, 0.26.22):** vuelve a pasar con otro personaje de la misma cuenta. Se
  añade el replay de `EV_ARCDPS_SELF_JOIN` al cargar y antes de decidir, para que la cuenta llegue
  aunque el addon se haya cargado con el mapa ya empezado; si el equipo aparece con el selector
  abierto, se cierra solo. El log dirá el motivo (`NoTeam`, `Stale` o `NewMatchup`) si persiste.
- **Hecho (0.26.23):** `arc_team::replay` + `team_picker::resolved_while_open`. Pendiente de
  confirmar en el juego.

## [x] El selector de equipo muestra un solo equipo por color (2026-12-04)
- Con el selector abierto, el desplegable de equipo solo ofrece un equipo por color (los del
  emparejamiento que se está vigilando) en vez de uno por emparejamiento; el equipo del jugador
  (azul «Loma de Ettin», Europa) no aparece.
- **Hecho (0.26.17):** el sondeo de cinco segundos actualiza solo su emparejamiento y conserva la
  lista completa (`select::after_poll`, `worker::poll_once`).
- **Pendiente:** confirmarlo dentro del juego.



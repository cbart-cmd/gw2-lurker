# ADR-019 – Equipo por cuenta aunque arcdps entregue la cuenta tarde

- **Estado:** Aceptado (2026-12-05)
- **Contexto:** el equipo se guarda por nombre de cuenta (`AgentUpdate::account`, con los dos puntos
  de arcdps), pero ese evento llega **después** de cargar el mapa. Si el jugador elige equipo antes
  (o arcdps no ha arrancado todavía), el pick se guarda bajo el **nombre del personaje**. Desde
  0.26.5 `team::resolve` solo leía la clave de la cuenta cuando estaba disponible, así que esa
  entrada era invisible: al entrar con otro personaje de la misma cuenta el selector volvía a
  pedir equipo. El `settings.json` del jugador del 2026-12-05 tenía entradas por cuenta
  (`":Lord Rematador.3056": 12004`) y por personaje (`"Charrasquidos": 12004`,
  `"Guildwi Daddy"`, `"Iced Shadows"`, `"Lord Dictador"`).
- **Decisión:**
  1. `team::resolve` lee primero la cuenta; si no tiene entrada, lee la del **personaje actual**
     como respaldo. Otro personaje no lee la entrada de un personaje distinto.
  2. `team::settle_in` **promociona** la entrada del personaje actual a la cuenta en cuanto arcdps
     la conoce y retira la del personaje. Si la cuenta ya tiene entrada, descarta la del personaje
     por obsoleta. Solo toca el personaje actual: nunca otras cuentas ni otros personajes.
  3. `forget` borra las dos claves de la identidad actual (cuenta y personaje).
  4. El formato viejo `roster.by_character` (≤ 0.26.5) sigue **sin migrarse**: es un campo distinto
     y no se puede saber a qué cuenta pertenece cada personaje.
  5. **Actualizado el 2026-12-06:** si el addon se carga con el mapa ya empezado, pide el **replay**
     del último `EV_ARCDPS_SELF_JOIN` (`arc_team::replay`); si la cuenta no llegó, se vuelve a pedir
     al comprobar la entrada. Si el selector se abrió por no haber equipo y el equipo aparece
     mientras está abierto, se cierra solo (`team_picker::resolved_while_open`).
- **Alternativas descartadas:** alargar la espera de 5 s (no garantiza que el evento haya llegado);
  un equipo global cuando no hay cuenta (una segunda cuenta heredaría el de la primera); migrar
  todas las entradas de personaje a la cuenta actual (podrían ser de otras cuentas, como los
  `12007` del informe); leer solo la cuenta y no el personaje (es el fallo que se corrige).
- **Consecuencias:** un pick hecho antes de que arcdps responda se conserva y pasa a ser el de la
  cuenta; los personajes de esa cuenta dejan de recibir el selector. Las entradas huérfanas de
  personajes que no se vuelvan a jugar quedan inertes, sin atribuirse a nadie. El replay cubre el
  caso de cargarse con el mapa ya empezado y el cierre automático evita que quede en pantalla una
  pregunta que ya no aplica.

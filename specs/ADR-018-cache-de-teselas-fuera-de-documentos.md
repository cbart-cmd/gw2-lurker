# ADR-018 – Caché de teselas fuera de Documentos

- **Estado:** Aceptado (2026-12-05)
- **Contexto:** las teselas del mapa (RF-37) se guardaban junto a `settings.json` en
  `<Documentos>\Guild Wars 2\addons\gw2_lurker\tiles\`. En el PC del jugador Documentos está
  redirigido a OneDrive, así que cada escritura se sincronizaba a la nube. La caché se reescribe
  a menudo: las tres fronteras actuales se llaman **Seared Borderlands** en la API y sus teselas se
  fuerzan en cada sesión, y el resto caduca a las 24 h. El `Nexus.log` del 2026-12-05 muestra
  59 teselas guardadas en un solo lote al arrancar. Es un dato descartable (se puede borrar) y no
  se comparte con los demás addons, a diferencia de `settings.json`.
- **Decisión:** mover **solo** `tiles/*.jpg` a `<LocalAppData>\gw2_lurker\tiles\`
  (`SHGetKnownFolderPath(FOLDERID_LocalAppData)`). Los ajustes, `temp.json` y `guild-names.json`
  siguen en `<Documentos>\Guild Wars 2\addons\gw2_lurker\`. Al arrancar se mueven una vez las
  teselas de la ubicación anterior y la carpeta antigua se borra si queda vacía.
- **Alternativas descartadas:** mantener la caché en Documentos y alargar el TTL (no evita la
  sincronización, solo la espacia); excluir la carpeta en OneDrive (depende de cada instalación y
  el addon no puede garantizarlo); usar un directorio temporal (se perdería en cada reinicio y
  obligaría a descargar todo otra vez); meter las teselas en la DLL (tamaño y licencia, ya
  descartado en ADR-011).
- **Consecuencias:** la caché es local a cada usuario/equipo y no se sincroniza entre máquinas,
  que es lo deseado para un dato regenerable. Sigue siendo seguro borrarla. Las instalaciones
  existentes no vuelven a descargar las 59 teselas si la migración funciona; si un fichero no se
  puede mover, se descarga de nuevo.

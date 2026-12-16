# Dársena 09 · Registro de desarrollo

## 16 de diciembre de 2026 · Primera versión jugable

- Se partió de un paquete Cargo vacío. Linux x86_64, Rust estable, Bevy 0.15.3 con X11, Rapier 0.23.1 directo y bevy_egui 0.33.0. Las versiones exactas están en Cargo.lock. No había una ventaja que justificara sumar otro solver.
- Simulación a 120 Hz con CCD, seis iteraciones, interpolación visual y control cinemático de cápsula. Manipulación por impulsos PD, rotación con tensor de inercia, lanzamiento limitado, vuelo, noclip y cámara libre.
- Tres mapas con geometría original y 11 mecanismos prefabricados. Se corrigieron dos cristales que invadían pilares, un desnivel de 5 mm al apoyar carga y la pérdida de impulsos cortos al medir uniones solo al final del paso.
- Se verificó el arranque gráfico con la RX 550 en Vulkan y se revisó una captura del muelle con HUD a 1280 × 694. La primera ejecución reveló que egui requería bevy_picking. Se activó esa característica y se corrigió la captura de la capa egui.
- Pasan 18 pruebas de física, movimiento y escenarios. Pendientes la interacción de usuario con construcción, archivos locales, el acabado audiovisual, la evaluación manual y las mediciones bajo carga.


## 16 de diciembre · Edición y archivos

- Menú con Q o Tab, búsqueda, favoritos e historial, 29 piezas y 11 conjuntos. Las miniaturas usan las mismas mallas que el juego y un pequeño rasterizador ortográfico en memoria.
- Previsualización con detección de ocupación, alineación, pasos de cuadrícula, herramienta de uniones, selección, duplicación, inspector y 40 estados para deshacer o rehacer. Se detiene el mundo al editar para no perder el blanco del inspector.
- Documentos JSON v1 en seis ranuras con validación, sustitución atómica y respaldo del último archivo válido. Ajustes persistentes de teclado y ratón. Se revisaron capturas de las siete pestañas, tres mapas, vista previa y agarre.
- Se incorporaron pruebas de edición y persistencia. La primera revisión estricta de Clippy señaló dos cuestiones de formato/iteración que ya están corregidas.


## 16 de diciembre · Movimiento, presentación y medición

- Se añadió un manipulador animado en primera persona y sonido estéreo procedural de impactos, pasos y herramientas. La mezcla se prueba en memoria. No se ha evaluado la escucha en altavoces.
- Un ensayo de trayecto real en el muelle detectó que la proyección de velocidad contra el canto de los escalones frenaba al jugador en cada paso. Se corrigió y se verificó la subida y la bajada por escalera y rampa. Se probaron paredes, salto, control aéreo, agacharse, cámara libre y agarre de varias piezas. Alt+A y Alt+D evitan interferir al desplazarse agachado con Ctrl.
- Los cuerpos dormidos se despiertan al cambiar la gravedad. Pasan 36 pruebas y Clippy estricto. Se incorporaron dos mediciones reproducibles, `--estres` para CPU y `--rendimiento` para ventana con dos pasos por cuadro. En el primer ensayo gráfico de desarrollo con 500 cuerpos la media fue 9,83 ms y el p95 fue 17,10 ms. Queda medir el ejecutable final.


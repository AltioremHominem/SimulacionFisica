# Dársena 09 · Registro de desarrollo

## 16 de diciembre de 2026 · Primera versión jugable

- Se partió de un paquete Cargo vacío. Linux x86_64, Rust estable, Bevy 0.15.3 con X11, Rapier 0.23.1 directo y bevy_egui 0.33.0. Las versiones exactas están en Cargo.lock. No había una ventaja que justificara sumar otro solver.
- Simulación a 120 Hz con CCD, seis iteraciones, interpolación visual y control cinemático de cápsula. Manipulación por impulsos PD, rotación con tensor de inercia, lanzamiento limitado, vuelo, noclip y cámara libre.
- Tres mapas con geometría original y 11 mecanismos prefabricados. Se corrigieron dos cristales que invadían pilares, un desnivel de 5 mm al apoyar carga y la pérdida de impulsos cortos al medir uniones solo al final del paso.
- Se verificó el arranque gráfico con la RX 550 en Vulkan y se revisó una captura del muelle con HUD a 1280 × 694. La primera ejecución reveló que egui requería bevy_picking. Se activó esa característica y se corrigió la captura de la capa egui.
- Pasan 18 pruebas de física, movimiento y escenarios. Pendientes la interacción de usuario con construcción, archivos locales, el acabado audiovisual, la evaluación manual y las mediciones bajo carga.


# Newton · Registro de desarrollo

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


## 17 de diciembre de 2026 · Patio y medición de la versión optimizada

- Se verificaron dos soluciones físicas de los tres encargos. Una usa el agarre de la esfera, el transporte de tres cajas y el lanzamiento de cilindros. Otra suelta piezas añadidas al mapa. Al guardar y cargar se conserva el progreso sin repetir los eventos de finalización.
- El criterio por posición permitía puntuar flotando con gravedad cero y dejaba fuera la caja superior de una pila de tres. Ahora la diana requiere contacto con la esfera y el pedestal sigue la cadena de apoyos hasta las piezas superiores. Dos pruebas adicionales cubren ambos casos. Las barras muestran la estabilidad durante 0,8 s y los cristales rotos.
- Se añadió `--ayuda`. La captura individual se nombra según la vista y `--galeria` genera las 13 imágenes sin requerir otro argumento. Se comprobó la salida de la galería y se revisó visualmente la captura inicial del patio. Se incorporaron las instrucciones de uso en README.md y las decisiones técnicas en ARQUITECTURA.md.
- Compilaciones de desarrollo y de lanzamiento correctas con Cargo y el archivo de bloqueo. Pasaron 40 pruebas, el control de formato y Clippy con `--all-targets -- -D warnings`. En este equipo se usaron los binarios locales de rustfmt y Clippy de `target/tooling/usr/bin`.

### Rendimiento

Fedora Linux 45, Rust 1.100.0, Core i7-12700F, Radeon RX 550 con RADV, Mesa 26.3.2 y Vulkan. Ejecutable de `cargo build --release --locked`. Una ejecución de `--estres` sin ventana y otra de `--rendimiento` a 1280 × 694 con AutoNoVsync. Para cada tamaño se descartaron 60 cuadros y se midieron 360 cuadros con dos pasos físicos por cuadro. Todos los cuerpos permanecieron activos y hubo cero recuperaciones numéricas.

| Cuerpos | Paso sin ventana, media / p95 (ms) | Paso con ventana, media / p95 (ms) | Cuadro, media / p95 / p99 (ms) | FPS medios |
| ---: | ---: | ---: | ---: | ---: |
| 100 | 0,295 / 0,323 | 1,069 / 2,081 | 4,663 / 6,398 / 7,668 | 214,4 |
| 250 | 0,925 / 0,968 | 1,928 / 5,391 | 6,078 / 13,544 / 14,569 | 164,5 |
| 500 | 2,135 / 2,222 | 3,913 / 7,910 | 8,857 / 17,459 / 21,067 | 112,9 |

Con 500 cuerpos el p95 superó el presupuesto de 16,67 ms por cuadro para 60 FPS. El ensayo usa bloques y esferas con la suspensión desactivada y dos pasos fijos por cuadro. Los resultados pueden variar con escenas que incluyan articulaciones, fracturas o edición.

## 17 de diciembre de 2026 · Legibilidad y barriles explosivos

- Se separaron las etapas de entrada en `controls.rs` y se ajustó la sangría de los paneles, la macro de atajos y el resto del código Rust. Antes de añadir la mecánica se compararon los 33 archivos originales, incluidos los textos y comentarios, y pasaron las 40 pruebas previas.
- El catálogo, el muelle y la nave incluyen un barril explosivo independiente del barril normal. El inspector permite ajustar la mecha y el umbral de impacto. La guía del juego y el README explican el lanzamiento, la activación con E y la conexión mediante Señal.
- Durante una prueba en el muelle, cuatro cajas se repartieron un impacto fuerte. Ahora cada barril suma los impulsos recibidos en el mismo paso. Una prueba reproduce el golpe entre dos cajas y otra verifica que una caída suave siga siendo segura.
- Se revisaron el agarre, la cuenta atrás, la explosión, la reacción en cadena y la disipación del humo en Vulkan. Se verificó la mezcla estéreo interna a 48 kHz. La escucha en altavoces queda pendiente.
- Pasaron 51 pruebas en desarrollo y en la versión optimizada. El formato, Clippy estricto y la generación de documentación con rustdoc quedaron sin advertencias. El ensayo sin ventana de 100, 250 y 500 cuerpos terminó sin recuperaciones numéricas.

### Siguientes comprobaciones

- Perfilar los cuadros lentos con 500 cuerpos y comparar con una carga de mecanismos articulados.
- Evaluar a mano la comodidad de la cámara, el control de cargas de distinta masa y el sonido en altavoces. La verificación de esta sesión cubrió pruebas automáticas, capturas y tiempos de ejecución.

## 20 de diciembre de 2026 · Newton, fase 1

- La revisión inicial pasó las 57 pruebas de Dársena 09. El workspace ahora contiene `crates/engine_physics` y `apps/darsena09`. Se mantienen el ejecutable y la biblioteca `simulacion`, el directorio de partidas y las versiones bloqueadas de las dependencias.
- `SimulationConfig` reúne gravedad, paso temporal, iteraciones y subpasos CCD. El juego conserva 120 Hz. La prueba lunar permitió detectar que invertir el paso en `f32` y truncar daba 119 pasos. Ahora la frecuencia predeterminada define el intervalo.
- Se generaron escenas JSON v1 de los cinco mapas con la revisión anterior (`b801098`). Todas se recodificaron sin cambios de bytes y avanzaron 120 pasos sin recuperaciones. La escena de la estación queda como prueba permanente en `apps/darsena09/tests/fixtures/`.
- La caída libre sin ventana a 240 Hz desde 10 m dio 5,091576 m y −9,809951 m/s tras 1 s. La altura analítica es 5,095 m, con un error absoluto de 3,424 mm en esta ejecución. También se comprobó la conservación aproximada de energía y momento en un choque elástico, y se comparó la trayectoria lunar del juego con la del núcleo durante 120 pasos.
- Rust 1.100.1 en Fedora 45. Pasaron las 63 pruebas en desarrollo y en release, el formato, Clippy estricto y rustdoc con advertencias como errores. Se comprobó la ejecución gráfica con Vulkan mediante capturas del patio y la colonia lunar. El ensayo sin ventana con 100, 250 y 500 cuerpos activos terminó con cero recuperaciones en los tres casos.
- La fase 1 conserva el modelo de cuerpos rígidos en `f32`. Los perfiles de ejecución, la API estable, la exportación, los plugins y otros modelos físicos quedan pendientes.

# Newton

Newton es un motor de física y simulación en Rust. En esta primera fase, una biblioteca de cuerpos rígidos con Rapier3D alimenta tanto una simulación sin ventana como el juego Dársena 09 en Bevy. El workspace comparte un único `Cargo.lock`.

## Caída libre sin ventana

Con Rust estable, Cargo compatible con la edición 2024 y un enlazador, ejecuta estos comandos desde la raíz.

```sh
cargo run --locked -p engine_physics --example free_fall
cargo test --locked -p engine_physics
```

El [ejemplo](crates/engine_physics/examples/free_fall.rs) deja caer una esfera de 1 kg desde 10 m en vacío. Avanza 240 pasos de 1/240 s y compara la altura final con 5,095 m. No requiere Bevy, X11 ni una GPU. Selecciona el paquete con `-p engine_physics` para compilar únicamente el núcleo y sus dependencias.

## Dársena 09

Taller de física en primera persona para Linux. Manipula la carga del muelle, arma mecanismos y ponlos a prueba en cinco mapas. El catálogo es libre y los encargos son opcionales.

### Compilar y jugar

Necesitas Rust estable y Cargo con soporte para la edición 2024, un enlazador, X11 o XWayland y un controlador gráfico compatible con wgpu. La configuración probada usa Rust 1.100.1 y Vulkan. El sonido usa `pw-cat` o `pacat` si están instalados. La primera compilación descarga las dependencias fijadas en `Cargo.lock`.

```sh
cargo build --release --locked -p darsena09
./target/release/simulacion
```

En desarrollo usa `cargo run --locked -p darsena09 -- --retos`. Se conserva el nombre del ejecutable `simulacion`. Ejecuta el juego desde la raíz del proyecto para usar siempre las mismas partidas. Para empezar en el patio, usa `./target/release/simulacion --retos`. Consulta las demás opciones con `--ayuda`. Puedes desactivar el audio con `--silencio`.

## Primer experimento

1. En el muelle, apunta a la caja central. Haz clic derecho para atraerla, gira la rueda para alejarla y vuelve a hacer clic derecho para soltarla. El clic izquierdo la lanza.
2. Pulsa Tab, abre **Conjuntos** y elige **Carrusel**. Apunta a una zona libre del suelo. Haz clic izquierdo para colocarlo y derecho para salir de colocación.
3. Apunta al interruptor y pulsa E. Usa I para inspeccionar el mecanismo. Si quieres conservarlo, pulsa F5 para guardar la escena.
4. Para construir tu propio rotor, coloca un motor, fíjalo con F y añade una viga libre encima. En **Ensamble**, elige un eje motorizado en Y. Haz clic primero en el motor y después en la viga. Pulsa E para arrancar.

## Barriles explosivos

En el muelle, mira a la derecha de la caja central. El barril rojo con franjas ámbar y negras es explosivo. El barril de banda blanca es el modelo normal. También puedes elegir **Objetos → Barril explosivo** en el catálogo.

- **Lanzamiento.** Pulsa 1, atrae el barril con el clic derecho y lánzalo contra una superficie con el izquierdo. Un golpe fuerte lo hace estallar. Puedes soltarlo suavemente con otro clic derecho.
- **Mecha.** Apunta al barril y pulsa E para encenderlo, incluso mientras lo sujetas. Tienes 2,5 s de simulación por defecto. El indicador muestra el tiempo restante y la distancia. P detiene la cuenta atrás.
- **Reacción en cadena.** Enciende el barril del muelle y observa el segundo. La onda empuja las piezas sueltas y al jugador, rompe objetos frágiles y puede encender otros barriles. Una pared fija puede proteger lo que queda detrás.
- **Mando a distancia.** En Ensamble, selecciona Señal, haz clic en un interruptor y luego en el barril. Activa el interruptor con E. Una vez encendida, la mecha sigue su curso aunque cortes la señal.

Con **I** puedes ajustar la duración de la mecha entre 0,25 y 6 segundos y elegir la resistencia al impacto. El barril conserva esa resistencia al cambiar de material. Con resistencia cero siguen funcionando la activación manual, la señal y la reacción en cadena.

**F5** guarda el tiempo que queda de una mecha encendida. Usa **Ctrl+Z** para deshacer una activación manual o **F1** para reiniciar el muelle.

## Controles predeterminados

| Acción | Teclas o ratón |
| --- | --- |
| Caminar, correr, saltar y agacharse | WASD, Mayús, Espacio y Ctrl izquierdo |
| Vuelo con colisiones, atravesar paredes y cámara libre | V, N y C. Espacio sube y Ctrl baja |
| Teletransportarse a un destino despejado | T |
| Abrir el catálogo, mundo y guía | Mantén Q o pulsa Tab para el catálogo, Esc para Mundo y H para la guía |
| Gravedad (1) | Derecho atrae o suelta. Izquierdo lanza |
| Precisión (2) | Izquierdo sujeta o suelta. Derecho fija o libera |
| Distancia y rotación al sujetar | Rueda, R con ratón y R con rueda. Mantén Mayús al soltar R para ajustar a 15° |
| Ensamble (3) | Izquierdo elige los extremos. Derecho cancela el primero |
| Colocación (4) | Izquierdo coloca, rueda gira, flechas giran 90°, Mayús con rueda cambia el alcance y derecho sale |
| Desmontaje (5) | Izquierdo borra y derecho quita la última unión |
| Activar o encender la mecha, fijar o liberar, inspeccionar y alternar cuadrícula | E, F, I y B |
| Seleccionar, seleccionar lo conectado y borrar | G o botón central, Alt+A y Supr |
| Copiar, pegar y duplicar | Ctrl+C, Ctrl+V y Alt+D |
| Deshacer y rehacer | Ctrl+Z y Ctrl+Y |
| Pausar y avanzar un paso | P y punto |
| Diagnóstico, ocultar interfaz y pantalla completa | F4, F8 y F11 |
| Guardar y cargar escena | F5 y F9 |
| Exportar e importar conjunto | F6 y F7 |

En **Ajustes** puedes reasignar acciones, invertir los botones de las herramientas de agarre y ajustar cámara, interfaz, audio y control aéreo. Abrir el menú detiene la simulación.

## Mapas y encargos

- **F1 · Muelle libre**. Practica con cajas, rampas y mecanismos.
- **F2 · Nave de montaje**. Prueba la grúa, el portón y la estructura desmontable.
- **F3 · Patio de pruebas**. Deja una esfera en la diana ámbar, apoya al menos 55 kg en el pedestal turquesa y rompe los tres cristales rojos por impacto. Puedes usar piezas del catálogo. Para los dos primeros encargos, suelta la carga sin fijarla y deja que repose 0,8 segundos. Las barras muestran el avance.
- **F10 · Estación espacial** (`--estacion`). Empiezas en vuelo con gravedad cero. Sube con Espacio y baja con Ctrl. Lanza la carga flotante a través de las esclusas.
- **F12 · Colonia lunar** (`--luna`). La gravedad es de 1,62 m/s². Prueba un salto con Espacio o activa el vehículo con E para recorrer la rampa.

También puedes elegir el mapa desde **Esc → Mundo**. Al reiniciarlo se recupera su gravedad inicial.

En el patio, para transportar las tres cajas juntas, marca cada una con G, cambia a Precisión y sujeta la central. Cada caja pesa 21 kg. Puedes volar con V antes de agarrarlas para superar el borde del pedestal. Pulsar la tecla del mapa actual lo reinicia. Ctrl+Z permite recuperar la escena anterior.

## Archivos locales

Elige una de seis ranuras en **Archivos**. Las escenas se guardan en `partidas/escena-N.json`, los conjuntos en `partidas/conjunto-N.json` y las preferencias en `partidas/opciones-1.json`. Al sustituir un archivo válido se conserva la versión anterior con sufijo `.bak`. Puedes restaurar escenas y conjuntos desde el menú. Para compartir un conjunto, copia su JSON a una ranura libre del otro equipo y usa F7 en esa ranura.

## Verificación

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
./target/release/simulacion --estres
./target/release/simulacion --rendimiento
```

El primer ensayo de rendimiento funciona sin ventana. El segundo requiere una sesión gráfica. Para inspeccionar el patio usa `--retos --captura`, que escribe `capturas/retos.png`. La opción `--galeria` genera las 15 vistas. Las capturas sustituyen los PNG del mismo nombre.

Consulta la [arquitectura y las pruebas](ARQUITECTURA.md) y el [registro de desarrollo y mediciones](PROGRESS.md).

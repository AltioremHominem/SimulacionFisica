# Newton · Arquitectura y verificación

## Límites del workspace

| Paquete | Responsabilidad | Dependencias directas |
| --- | --- | --- |
| [engine_physics](crates/engine_physics/src/lib.rs) | Estado físico, formas, restricciones, consultas y paso de integración | Rapier3D, glam, serde |
| [darsena09](apps/darsena09/src/lib.rs) | Escenas, mapas, jugador, retos, editor, reglas y presentación | engine_physics, Bevy, bevy_input, bevy_egui, serde y serde_json |

La dependencia va del juego al motor. El ejemplo de caída libre pertenece a `engine_physics` y se ejecuta sin inicializar una aplicación. Los paquetes de renderizado, audio y edición podrán extraerse cuando exista otro consumidor. Los perfiles Game y Scientific, la estabilización de la API, los plugins y la exportación quedan para fases posteriores.

## Mundo físico

[World](crates/engine_physics/src/world.rs) contiene los conjuntos, consultas, identificadores internos y pipeline de Rapier. La interfaz usa identificadores `u64`, vectores y cuaterniones de glam compatibles con Bevy. El 0 identifica la geometría estática. Cada cuerpo editable requiere un identificador único distinto de cero. Tras insertar, retirar o reposicionar cuerpos, `refresh()` permite realizar consultas espaciales antes del siguiente paso.

`World::new(SimulationConfig)` valida el paso temporal y la gravedad. Los valores iniciales son 1/120 s, gravedad (0, −9,81, 0) m/s², seis iteraciones del solver y hasta cuatro subpasos CCD. Se puede cambiar la gravedad con `set_gravity`, que despierta los cuerpos dinámicos. Cada `step()` integra un intervalo fijo. El consumidor decide cuántos pasos ejecutar. El núcleo trabaja en SI con `f32` y conserva el comportamiento de reposo de Rapier.

La [caída libre](crates/engine_physics/examples/free_fall.rs) utiliza 240 Hz. Las [pruebas del núcleo](crates/engine_physics/tests/dynamics.rs) comparan la velocidad y la posición con la solución analítica a 120 y 240 Hz, acotan la deriva de energía mecánica y verifican el momento lineal y la energía cinética en un choque frontal elástico. Estas tolerancias corresponden a los escenarios probados.

## Adaptación de Dársena 09

Las rutas siguientes son relativas a `apps/darsena09/`, con los módulos en `src/`. [physics.rs](apps/darsena09/src/physics.rs) convierte piezas y enlaces en cuerpos y uniones físicas. Las señales, la activación de motores, el cálculo aproximado de sobrecarga, la recuperación y los topes de 75 m/s y 55 rad/s pertenecen al juego. La gravedad escalar de cada escena se aplica a lo largo de −Y. Se mantienen el esquema JSON v1 y las rutas relativas al directorio de ejecución. `tests/legacy.rs` carga una escena de la versión anterior, comprueba su recodificación y reanuda la simulación.

## De la entrada al cuadro

`main.rs` configura Bevy, egui, audio y los modos de ejecución. Cada cuadro pasa por controles, simulación, sonido, interfaz y captura. `game.rs` mantiene el estado de la sesión y acumula tiempo real para avanzar la simulación a 120 Hz. Limita cada intervalo real a 0,1 s y ejecuta hasta 24 pasos por cuadro. Una pausa larga puede descartar tiempo. La vista interpola entre estados físicos.

`Scene` contiene los datos persistentes del mapa, el jugador, las piezas, las uniones, los retos y los parámetros globales. `Simulation` añade el mundo de Rapier, la pose anterior, el agarre, las fuerzas y los eventos. Al cargar o deshacer se reconstruye la física a partir de los identificadores de la escena. Los identificadores de Rapier solo son válidos en el mundo que los creó.

### Prioridad de los controles

En `controls.rs`, la reasignación de teclas y los menús tienen prioridad sobre los atajos de edición. El cuadro que cierra un panel descarta la entrada de juego para que el clic no coloque ni lance una pieza. Después se resuelven los atajos, el movimiento, el modo de cámara y las herramientas. Mientras se mantiene Rotar con una pieza o una previsualización, el ratón controla su orientación. El salto queda pendiente hasta el siguiente paso físico, incluso si se dibujan varios cuadros entre pasos.

## Paso de simulación

1. `player.rs` mueve la cápsula y resuelve escaleras, pendientes y modos de cámara. Las unidades son metros, kilogramos, segundos y radianes. El eje Y apunta hacia arriba.
2. `mechanisms.rs` evalúa botones, sensores y temporizadores. Varias señales al mismo destino se combinan con una operación O. Aplica impulsos de propulsores, campos de atracción y alas.
3. `tools.rs` dirige el agarre mediante un controlador proporcional y derivativo con impulsos limitados. Precisión conserva las transformaciones relativas de la selección. El agarre de gravedad limita la masa a 210 kg. Un rayo corrige el destino ante paredes y Rapier resuelve los contactos.
4. `physics.rs` avanza el mundo de Newton. Sincroniza las poses, limita las velocidades y recupera el último estado válido ante un resultado no finito.
5. `simulation.rs` procesa impactos, roturas, objetos perdidos y encargos. `destruction.rs` divide piezas según sus ejes más largos, conserva la masa y limita los fragmentos según el espacio disponible. La rotura de uniones se estima a partir de los impulsos del solver.
6. `view.rs`, `geometry.rs`, `instrument.rs` e `interface/` representan la escena, el manipulador y los menús. `audio.rs` sintetiza las voces en otro hilo.

## Barriles y destrucción

`Kind::Drum` conserva el comportamiento de las escenas anteriores. `Kind::ExplosiveDrum` utiliza los campos existentes de `Body`. El campo `power` guarda la duración configurada de la mecha y `timer` guarda los segundos restantes. Cero indica reposo. Una señal sostenida no reinicia la cuenta atrás.

Un choque contra una pila puede repartir el impulso entre varias cajas. En cada paso se suman los impulsos normales que recibe cada barril explosivo y se divide el total por su masa. Si el resultado supera `strength` (8 m/s por defecto), el barril estalla en ese paso. Un valor de cero desactiva esta forma de detonación. Los contactos de pasos distintos se evalúan por separado.

Cada paso reúne los barriles que deben estallar antes de retirar cuerpos. `destruction.rs` comprueba la cobertura con un rayo hacia el centro de cada pieza. Los obstáculos fijos bloquean la onda. El impulso cae con la distancia hasta anularse a 6 m y el aumento de velocidad se limita para las piezas ligeras. Hasta 3,6 m, la onda puede acortar la mecha de otro barril. Ese retraso reparte la cadena entre pasos y evita la recursión. Son valores elegidos para el juego.

Los fragmentos participan en la simulación y respetan el límite de piezas. `view/effects.rs` representa el destello, las chispas y el humo con mallas compartidas. Los efectos transitorios se descartan al restaurar una escena. La lógica de la onda funciona también sin ventana ni salida de audio.

## Qué se mide en el patio

La diana requiere contacto directo de la esfera con la superficie ámbar. El pedestal cuenta cuerpos apoyados directamente y los que descansan sobre ellos. La búsqueda recorre contactos orientados hacia arriba desde el pedestal y suma cada masa una sola vez. Se excluyen cuerpos fijados, sujetos, demasiado rápidos o con el centro fuera de la zona marcada. Se exige estabilidad continua durante 0,8 s de simulación. Los cristales cuentan solo si se fracturan los originales por impacto.

La lectura del pedestal suma masas completas, incluso si una pieza reparte su carga entre varios apoyos. Es una aproximación de juego. También son aproximaciones la fractura, la sustentación y los límites de rotura. Los campos de atracción y el manipulador son herramientas ficticias.

## Edición y ampliación

- `construction.rs` gestiona identificadores, enlaces y subconjuntos. `editor.rs` conserva hasta 40 instantáneas para deshacer, valida la ocupación y remapea identificadores al duplicar.
- `persistence.rs` valida el tipo, la versión y los límites del documento antes de aplicarlo. JSON v1 admite hasta 12 MiB. El límite predeterminado es de 600 piezas y se puede elevar hasta 1500.
- Para añadir un conjunto, registra una variante en `kits.rs`, inclúyela en `Kit::ALL` y construye su `Assembly`. El catálogo usa esa lista para ofrecerlo. Para crear un conjunto sin recompilar, selecciónalo en el juego y expórtalo con F6.
- Para añadir un mapa, define el inicio, el escenario fijo y las piezas editables en `maps.rs`. Inclúyelo en `Map::ALL` y comprueba su estabilidad en `tests/world.rs`.

## Pruebas

| Archivo | Verificación |
| --- | --- |
| `tests/physics.rs` | Caída durante 1 s con tolerancias de 0,05 m y 0,002 m/s. Impulso dividido por masa con tolerancia de 0,0001 m/s. Comparación paso a paso con el núcleo en gravedad lunar. Equilibrio del resorte con tolerancia de 0,025 m. Fricción, rebote, uniones y limpieza |
| `tests/play.rs` | Movimiento, colisiones, escaleras, cámara y manipulación |
| `tests/editor.rs` | Operaciones de edición y archivos |
| `tests/barrels.rs` | Caídas, impactos con una o varias piezas, activación, persistencia de la mecha, propagación, cobertura, fragmentos y deshacer |
| `tests/world.rs` | Estabilidad de mapas y conjuntos, activación, conservación de masa y sobrecarga |
| `tests/trials.rs` | Dos recorridos físicos de los tres encargos, conservación del progreso, flotación y apilamiento |

Para comprobar los controles a mano, prueba el experimento del [README](README.md), sube y baja la escalera de la nave, compara el agarre de una esfera y un barril, y vuelve a cargar una escena tras mover una pieza. Comprueba el sonido de los impactos con distintos materiales. Las pruebas automáticas no evalúan la comodidad del movimiento ni la escucha.

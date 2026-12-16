# Proyecto: sandbox físico 3D en Rust

## Mandato para Astra / Codex
Desarrolla un videojuego independiente, ejecutable en Linux, centrado en la interacción física y la libertad creativa. La referencia de ambición técnica y sensación de movimiento es Project Borealis; las referencias de jugabilidad son Half-Life 2 y Garry's Mod. No copies código, mapas, personajes ni recursos propietarios. Crea una identidad propia. El resultado debe ser un juego jugable, no una demostración tecnológica ni un informe de diseño.

Tienes libertad para decidir el nombre, estética, arquitectura concreta y mecánicas adicionales. Prioriza diversión, estabilidad, profundidad mecánica y respuesta de los controles sobre fidelidad gráfica. Implementa, compila, prueba, corrige e itera; no te limites a describir lo que harías. Mantén un registro de decisiones, limitaciones y progreso para futuras sesiones.

## 1. Experiencia del jugador
- Primera persona, movimiento fluido inspirado en Source: caminar, correr, saltar, agacharse, pendientes, escaleras, aceleración y control aéreo configurable.
- Gravity Gun: atraer, sostener, rotar, soltar y lanzar objetos mediante fuerzas e impulsos; límites de fuerza y respuesta dependientes de masa e inercia. Evitar atravesar paredes y generar energía numérica descontrolada.
- Physics Gun independiente: manipulación precisa, rotación, congelación y descongelación de objetos, selección de varios cuerpos y ajuste de distancia.
- Tool Gun o herramienta equivalente con modos de construcción y edición contextual.
- Vuelo libre, noclip, modo espectador, teletransporte y cámara libre; activables desde menú o atajos. Distinguir vuelo con colisiones de noclip.
- Modo sandbox sin restricciones de recursos por defecto. Desafíos físicos opcionales, sin imponer una campaña ni progresión obligatoria.

## 2. Menú sandbox al estilo GMod
Implementar un menú de aparición y herramientas accesible manteniendo Q o mediante una tecla configurable. Debe ser rápido, navegable con ratón y teclado y funcionar dentro del juego.

### Catálogo de objetos
- Primitivas: cubos, esferas, cilindros, cápsulas, planos y rampas.
- Props: cajas, barriles, vigas, placas, muebles, ruedas, raíles y piezas industriales originales.
- Componentes: motores, ejes, engranajes, poleas, resortes, cuerdas, cadenas, pistones y propulsores ficticios.
- Entidades interactivas: botones, interruptores, temporizadores, sensores de proximidad y actuadores mecánicos.
- Vehículos y mecanismos prefabricados, maniquíes articulados si el motor lo permite.
- Categorías, búsqueda, favoritos, historial, miniaturas y previsualización de colocación. Permitir aparición repetida, ajuste de orientación y alineación a superficies.

### Herramientas y acciones
- Soldar, unir con bisagras, ejes, juntas deslizantes, rótulas, cuerdas, resortes y restricciones de distancia.
- Motorizar articulaciones, ajustar torque, velocidad, amortiguamiento, límites y fuerza de ruptura.
- Duplicar construcciones completas preservando conexiones; copiar, pegar, borrar, congelar, descongelar y deshacer/rehacer operaciones de edición.
- Cambiar material, masa, dimensiones, fricción, restitución, resistencia y color; visualizar centro de masa y fuerzas.
- Configurar botones y sensores para activar motores, puertas, propulsores u otras acciones mediante conexiones lógicas simples. No requiere simular electricidad real.
- Inspector contextual para editar objetos existentes; selección múltiple, cuadrícula, snapping y gizmos de transformación.
- Controles globales: gravedad, velocidad temporal, pausa, paso único, limpieza selectiva o total del mapa, límites de objetos y reinicio.
- Guardar y cargar escenas, construcciones y configuraciones; compartir prefabricados mediante archivos locales versionados.

## 3. Física interactiva
La mecánica clásica es el núcleo. Simular solo fenómenos que aporten interacción perceptible y jugabilidad.

- Cuerpos rígidos: masa, densidad, tensor de inercia, centro de gravedad, fuerzas, torque, impulsos y momento angular.
- Contactos: fricción estática/dinámica, restitución, detección continua para objetos rápidos y estabilidad de pilas.
- Restricciones: articulaciones, motores, resortes, amortiguadores, cadenas y cuerdas; permitir fallos por sobrecarga.
- Materiales: madera, metal, vidrio, hormigón, goma y otros con propiedades diferenciadas. Separar propiedades físicas de apariencia.
- Destrucción: piezas prefracturadas o fractura aproximada, uniones rompibles y colapso estructural basado en cargas y conexiones. Evitar depender exclusivamente de animaciones predeterminadas.
- Deformación: aproximaciones locales o cuerpos blandos cuando aporten valor y sean estables; no bloquear el prototipo por este objetivo.
- Aerodinámica simplificada: arrastre y sustentación para mecanismos y vehículos, si resulta útil.
- Gravedad global configurable y campos locales opcionales; distinguir herramientas ficticias de fenómenos reales.
- Instrumentación opcional: vectores de fuerza, velocidades, masa, energía, cargas en uniones y trayectorias.

Fuera de alcance: relatividad, química, termodinámica, simulación eléctrica real, fluidos avanzados y solvers científicos generales. No convertir el juego en un programa académico. Las aproximaciones deben documentarse y ser coherentes, no presentarse como precisión científica certificada.

## 4. Tecnología y arquitectura
Preferencia fuerte: Rust estable, Bevy y Rapier 3D. Evalúa Avian si ofrece ventajas verificables de integración o estabilidad. Usa versiones compatibles y fija dependencias mediante Cargo.lock. No construyas un motor físico desde cero sin una razón demostrable.

- ECS para entidades, componentes y sistemas; módulos separados para jugador, física, herramientas, construcción, materiales, destrucción, interfaz, persistencia y mapas.
- wgpu a través de Bevy; glam/nalgebra según necesidades; Serde para datos; egui o UI nativa de Bevy según ergonomía; Rayon solo donde aporte rendimiento medido.
- Lua mediante mlua como extensión opcional posterior, con API limitada y scripts no confiables aislados o deshabilitados por defecto.
- Paso físico fijo, interpolación visual, subpasos cuando sean necesarios, límites de solver, sleeping, filtrado de colisiones y gestión de recursos.
- Separar lógica física de presentación. Evitar dos motores resolviendo simultáneamente los mismos cuerpos. Mantener unidades SI coherentes.
- Linux como plataforma primaria; Cargo para compilación, RustRover/terminal como entorno de supervisión. Recursos originales o con licencias compatibles y atribución.
- Arquitectura preparada para nuevos props, materiales, herramientas y mapas definidos por datos; multijugador no es requisito inicial.

## 5. Diseño audiovisual y mapas
Gráficos sencillos, legibles y consistentes: geometría industrial, materiales reconocibles, iluminación funcional y efectos de contacto. Priorizar audio de impactos según material, peso aparente, feedback de herramientas y respuesta de cámara configurable. Incluir un mapa abierto de pruebas, un recinto industrial con estructuras desmontables y un recorrido corto de desafíos con múltiples soluciones. Permitir reiniciar experimentos rápidamente. No depender de assets externos propietarios.

## 6. Entregas incrementales
1. Fundamentos: aplicación ejecutable, mapa, movimiento, cuerpos rígidos, Gravity Gun y pruebas básicas.
2. Libertad sandbox: menú de aparición, catálogo, Physics Gun, vuelo/noclip, edición, borrado y undo.
3. Construcción: restricciones, motores, herramientas, duplicación, guardado y carga.
4. Profundidad: materiales, destrucción estructural, mecanismos, sensores y lógica de activación.
5. Juego: mapas, desafíos, tutorial breve, sonido, opciones, accesibilidad básica y pulido de controles.
6. Optimización y extensibilidad: profiling, pruebas de estrés, prefabricados, documentación y scripting opcional.

Cada etapa debe dejar una versión jugable. No sacrifiques el núcleo por completar todas las funciones de golpe. Si una función avanzada es inviable, entrega una alternativa funcional, documenta el motivo y conserva una ruta de ampliación.

## 7. Criterios de aceptación
- Compila y arranca en Linux con instrucciones reproducibles; no requiere servicios de pago ni API externas para jugar.
- El jugador puede aparecer objetos desde el menú, manipularlos, volar, construir un mecanismo, activarlo, destruirlo y guardar/cargar una escena sin editar código.
- Gravity Gun y Physics Gun tienen comportamientos diferenciados y controles configurables.
- Al menos tres desafíos físicos resolubles de varias maneras y un mapa sandbox libre.
- Pruebas de caída libre, impulso, colisiones, fricción, resortes, restricciones, persistencia y limpieza de entidades; comparar con soluciones analíticas cuando corresponda y declarar tolerancias.
- Pruebas de estrés reproducibles con 100, 250 y 500 cuerpos activos; objetivo aspiracional de 60 FPS en hardware de referencia documentado. Reportar tiempos de frame y paso físico, no prometer rendimiento sin mediciones.
- Sin bloqueos frecuentes, NaN, explosiones numéricas recurrentes ni pérdidas silenciosas de construcciones. Gestionar escenas extremas mediante límites configurables.
- Evaluar sensación de movimiento, peso, precisión de herramientas y facilidad de uso mediante pruebas manuales. No afirmar que el juego es divertido o que se probó visualmente si no se pudo verificar.

## 8. Forma de trabajo autónoma
Inspecciona el entorno y las herramientas disponibles. Inicializa Git si corresponde, establece una arquitectura mínima, implementa una primera versión y ejecuta cargo fmt, cargo clippy, cargo test y cargo build. Realiza pruebas de ejecución cuando el entorno lo permita. No uses permisos irrestrictos ni modifiques archivos ajenos al proyecto. Solicita aprobación cuando sea necesaria. Registra los bloqueos reales en vez de simular resultados.

Entrega código fuente, Cargo.lock, recursos, ejecutable o instrucciones de compilación, README con controles y requisitos, documentación de arquitectura, pruebas y un archivo PROGRESS.md con estado, decisiones y siguientes pasos. Usa commits incrementales cuando sea posible. Si se agota el presupuesto de la sesión, deja el repositorio compilable y el siguiente objetivo claramente definido.

La meta final es un sandbox de mecánica clásica de nueva generación: libertad de Garry's Mod, sensación física de Half-Life 2 y ambición técnica inspirada en Project Borealis, con identidad propia y gráficos secundarios frente a la interacción.

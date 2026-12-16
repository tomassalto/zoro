# Rust en Zoro

Esta guía registra conceptos presentados. El orden sigue las decisiones del proyecto y permite retomar una sesión sin releer el chat.

| Concepto | Dónde mirarlo | Decisión que explica |
| --- | --- | --- |
| Workspace y crate | [Cargo.toml](../../Cargo.toml) | Separar el núcleo del escritorio. |
| Enum y match | [State y next](../../crates/zoro-core/src/run.rs) | Representar la espera de una aprobación con su identificador. |
| Result y préstamo mutable | [Run::apply](../../crates/zoro-core/src/run.rs) | Validar antes de cambiar el historial. |
| Vec y HashSet | [Run](../../crates/zoro-core/src/run.rs) | Conservar el orden y detectar identificadores repetidos. |
| Reconstrucción de estado | [Pruebas](../../crates/zoro-core/tests/run_lifecycle.rs) | Una aprobación tardía sigue siendo inválida tras reconstruir la ejecución. |

El próximo concepto es cómo prestar un fragmento de texto con `&str` y conservar el resultado acumulado en un `String`. Más adelante, los canales y la concurrencia servirán para conectar la interfaz con los proveedores.

Ver también la [guía de trabajo](../learning.es.md).

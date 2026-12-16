# Aprender Rust mientras construimos Agent Studio

Vamos a trabajar sobre cambios reales, en sesiones que se puedan retomar durante la semana. Por ahora dejamos afuera los ejercicios y las evaluaciones.

## Primera funcionalidad propuesta

Un agente pide autorización para editar un archivo. Cancelás la tarea y después llega una aprobación que estaba pendiente. Esa aprobación tiene que quedar sin efecto.

Para entender el cambio vamos a seguir el recorrido del mensaje desde la interfaz hasta la decisión del coordinador.

- Un **enum** representa los estados posibles de la ejecución. Nos permite distinguir una cancelación solicitada de una confirmada.
- **match** obliga a contemplar los casos del tipo cuando enumeramos sus variantes sin un comodín. Las reglas de transición siguen siendo responsabilidad nuestra.
- **Ownership** permite decidir quién conserva la solicitud pendiente. Consumirla al resolverla ayuda a evitar su reutilización en memoria. Para impedir duplicados tras reiniciar también necesitamos una identidad persistente.
- Una **prueba de regresión** reproduce el orden de los eventos y verifica que el proveedor nunca recibió la orden de editar. Mirar únicamente el mensaje de la interfaz podría ocultar una ejecución indebida.

## Cómo vamos a revisar cada cambio

Antes de programar, acordamos el comportamiento esperado y el riesgo principal. Durante el desarrollo, revisamos cambios pequeños y explicamos los conceptos nuevos sobre el código concreto. Al cerrar, dejamos anotado qué verificamos, qué sigue abierto y dónde retomar.

Para tu portfolio, guardamos la evidencia que permite defender cada decisión. Una buena explicación conecta un problema observado, las alternativas consideradas y la prueba que justifica la solución.

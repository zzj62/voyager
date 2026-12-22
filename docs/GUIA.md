# Guía visual de voyager

[Descargar para Windows x64](https://github.com/zzj62/voyager/releases/latest/download/voyager-Setup-x64.exe) · [Ver las versiones](https://github.com/zzj62/voyager/releases) · [Volver al proyecto](../README.md)

Las capturas muestran la interfaz de voyager con archivos de ejemplo. Puedes seguir los pasos con tus propias imágenes, vídeos y documentos.

## 1. Instalar y abrir un archivo

Descarga **voyager-Setup-x64.exe** y cierra las ventanas de voyager antes de actualizar. El instalador crea un acceso en Inicio y permite añadir otro al escritorio. No tiene firma digital. Si prefieres usar la [versión portátil](https://github.com/zzj62/voyager/releases/latest/download/voyager.zip), extrae todos los archivos del ZIP juntos y abre **voyager.exe**.

Para probarlo con una foto, haz clic derecho en el archivo y elige **Abrir con → voyager**. También puedes arrastrarla a la ventana o pulsar **Ctrl+O**. Si quieres que los PNG o JPEG se abran siempre con voyager, ve a **Configuración → Aplicaciones → Aplicaciones predeterminadas** y selecciona voyager para cada extensión.

![Paisaje al atardecer abierto en voyager. La barra flotante muestra el nombre, las dimensiones y el zoom al 88 %.](visor.png)

Gira la rueda sobre la zona que quieres ampliar. Arrastra la imagen para desplazarte, pulsa **Ctrl+1** para verla a tamaño real y **Ctrl+0** para encajarla en la ventana. Las flechas izquierda y derecha cambian de archivo.

Para cambiar entre claro y oscuro, pulsa el **círculo bicolor** junto a los tres puntos, elige **Modo oscuro** en el menú o usa **Ctrl+D**. Voyager recuerda tu elección al abrir otras fotos o PDF. El tema cambia el fondo y los controles del visor. Los colores del archivo se conservan.

## 2. Dibujar una flecha y guardar una copia

![Modo oscuro con la herramienta Flecha elegida, el color azul activo y una flecha que señala las aves.](edicion.png)

1. Pulsa el **lápiz** de la esquina superior derecha. Se abrirá una segunda barra.
2. Pulsa el nombre de la herramienta y elige **Flecha**. En la captura está seleccionado **Azul**.
3. Arrastra desde el inicio de la línea hasta el punto que quieres señalar. Usa **Ctrl+Z** para deshacer o **Ctrl+Y** para rehacer.
4. Pulsa **Ctrl+S** y elige un nombre nuevo que termine en **.png** o **.jpg**.

El historial se conserva mientras sigues en la misma imagen o página. Guarda tus cambios antes de salir. Si el original supera los 5600 píxeles de lado, la copia editada puede tener menos resolución.

## 3. Leer dos páginas de un PDF

![Atlas de la luz abierto a doble página con el panel de cuatro miniaturas desplegado a la izquierda.](pdf.png)

Pulsa el botón junto a los tres círculos de colores para mostrar las miniaturas. En el menú **…** elige la vista de dos páginas. Para pasar directamente a otra página, selecciona su miniatura.

- **Ctrl+F** abre la búsqueda de texto. Pulsa **Intro** para avanzar a la siguiente coincidencia y **Esc** para cerrar la búsqueda.
- **Ctrl+rueda** ajusta el zoom. Arrastra el borde del panel para cambiar su anchura.
- Para reordenar un documento, arrastra una miniatura sobre otra y elige dónde guardar la copia. Revisa el resultado si el PDF contiene firmas, formularios o marcadores.

**Ctrl+S** exporta la página visible como imagen. Para conservar un documento PDF, usa las acciones de páginas del menú.

## 4. Controlar un vídeo

![Vídeo de un bosque en reproducción. La barra oscura muestra el volumen, los controles de transporte y el tiempo restante.](video.png)

Mueve el puntero sobre el vídeo para mostrar la barra. Desde la versión 0.3.2, la barra queda fija en la parte inferior. Puedes arrastrar el volumen y el progreso sin moverla. Para ocultarla durante la reproducción, deja el puntero quieto fuera de la barra.

| Zona | Qué puedes hacer |
| --- | --- |
| Altavoz y deslizador izquierdo | Ajustar el volumen o pulsar **M** para silenciar. |
| Botón central | Pausar o continuar. **Espacio** hace lo mismo. |
| Triángulos dobles | Recorrer el vídeo sin audio a 2×, 5×, 10×, 30× o 60×. Pulsa el botón central para volver a velocidad normal. |
| Botones de la derecha | Cambiar al archivo anterior o siguiente de la carpeta. El último botón alterna pantalla completa, igual que **F11**. |
| Línea inferior | Arrastrar el cursor a otro instante. A la izquierda aparece el tiempo transcurrido y a la derecha el restante. |

Usa **←** y **→** para saltar cinco segundos. Con **Ctrl+←** y **Ctrl+→** cambias de vídeo. Si un archivo no se reproduce, comprueba los códecs disponibles en Windows. Dos vídeos con la misma extensión pueden usar códecs distintos.

### Recordar el volumen

Ajusta el volumen con la rueda, las flechas ↑ y ↓ o el deslizador junto al altavoz. Al pulsar el tirador blanco, se amplía y deja ver la pista a través del cristal. Al soltarlo recupera su tamaño. La barra de progreso funciona igual.

![El deslizador de volumen de voyager ampliado durante el arrastre](volumen.png)

El volumen y el silencio se guardan por separado para tu usuario de Windows. Si silencias un vídeo con **M** y cierras la aplicación, el siguiente vídeo empezará silenciado. Vuelve a pulsar **M** para recuperar el nivel que habías elegido.

Los tiradores de volumen y progreso rebotan al pulsarlos y soltarlos. La posición que eliges se mantiene durante la animación. Por defecto, Voyager respeta la opción de animaciones de Windows. Para cambiar solo este efecto, guarda `on` u `off` en `%LOCALAPPDATA%\VoyagerVistaPrevia\slider-motion.txt` y abre el vídeo de nuevo. Si quitas ese archivo, Voyager volverá a seguir la preferencia del sistema.

## Desinstalar

Cierra voyager y búscalo en **Configuración → Aplicaciones**. Elige **Desinstalar**. La edición portátil se puede retirar quitando la carpeta extraída.

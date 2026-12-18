# voyager 0.2 · Mediciones del 18 de diciembre de 2026

Windows 10 IoT Enterprise LTSC x64. Estas cifras corresponden a la compilación anterior a la ampliación de las extensiones registradas. El ejecutable 0.2.0 con la integración de Windows pesaba 724 480 bytes. Compilación distribuida con perfil full, LTO completo y una unidad de generación de código. Ejecutable de 722 432 bytes. La DLL de PDFium y el proceso de códecs añaden 7 835 648 y 1 354 240 bytes respectivamente.

## Apertura en caliente

Serie de seis lanzamientos independientes por archivo. Mediana de los últimos cinco. Sin proceso residente. El cronómetro empieza antes de crear el proceso y se detiene en el evento del visor mediante QueryPerformanceCounter, con la misma base que perf_counter de Python para Windows. La versión anterior medía cuándo el lanzador detectaba una línea del registro. El cambio evita sumar el retraso del sondeo. No deben atribuirse las diferencias con la versión anterior solo a optimizaciones del visor.

| Muestra sintética | Primer contenido | Rango de las cinco aperturas | Objetivo inferior a 50 ms |
|---|---:|---:|---|
| PNG con transparencia de 1200 × 900 | 35,17 ms | 31,93–35,98 ms | Sí |
| Primera página del PDF de 2000 páginas | 35,80 ms | 34,38–37,12 ms | Sí |
| JPEG de 12 MP | 83,81 ms | 83,09–89,04 ms | No |

No se reinició Windows ni se purgaron las cachés. El objetivo en frío de 150 ms queda sin validar. Show corresponde al retorno de ShowWindow. La ventana con transparencia puede no ser visible hasta la primera composición. Content es el fin de la primera entrega de píxeles útiles a Windows. Toolbar es la primera entrega que incluye controles. En archivos pequeños los controles pueden aparecer en el dibujo inmediatamente posterior. Quality es el último nivel base, limitado a 5600 píxeles por lado en imágenes y 1600 en PDF. No mide la carga de mosaicos al ampliar. El marcador no acredita el instante físico de presentación del monitor. −1 significa que el evento no se produjo.

## Comparación de motores

Datos de PDFium y perfiles de compilación y motor de Windows. Una ejecución por tamaño y motor en el mismo binario full. Estos PDF de prueba contienen texto sencillo. Un documento complejo puede tardar mucho más. Las cargas del proceso auxiliar y de las cachés del sistema varían entre series.

| Páginas | PDFium | Windows.Data.Pdf |
|---:|---:|---:|
| 1 | 73,97 ms | 323,07 ms |
| 100 | 40,27 ms | 333,63 ms |
| 500 | 36,46 ms | 334,00 ms |
| 2000 | 37,72 ms | 382,03 ms |

## Comparación de compilación y dibujo

Mediana del primer contenido en el PNG, últimas cinco de seis aperturas por combinación. La selección automática pide a Direct2D un destino HWND. No se verificó el adaptador elegido. La ruta software compone en una ventana por capas. Se eligió esta última por su tiempo de apertura y su suavizado de esquinas.

| Perfil | Bytes | Direct2D automático | Direct2D software |
|---|---:|---:|---:|
| Release | 745472 | 224,07 ms | 32,55 ms |
| LTO completo | 722432 | 215,01 ms | 32,01 ms |

La diferencia de tiempo entre compilaciones software es pequeña frente a la variabilidad observada. ThinLTO solo se midió en la versión anterior. Los datos históricos quedan en initial.csv, full.csv y baseline.csv.

## Otras muestras

Una observación por archivo. El generador usa ruido en los JPEG y en el BMP de más de 100 MB. Las entradas de la carpeta de 10 000 imágenes son copias y enlaces duros del mismo PNG. El listado se ejecuta después del primer dibujo.

| Caso | Primer contenido | Último nivel base |
|---|---:|---:|
| JPEG 4K | 65,24 ms | 131,41 ms |
| JPEG 8K | 196,53 ms | 492,39 ms |
| JPEG 12 MP | 84,21 ms | 178,63 ms |
| JPEG 24 MP | 157,36 ms | 407,11 ms |
| JPEG 48 MP | 274,52 ms | 694,91 ms |
| BMP de más de 100 MB | 86,98 ms | 250,06 ms |
| GIF, primer cuadro | 72,95 ms | 73,25 ms |
| PNG en carpeta de 10 000 | 34,67 ms | 34,97 ms |

En reposo sin documento se midieron 11,7 MiB privados, 25,9 MiB de working set y CPU del 0,0 % durante 1,5 s. Son datos del proceso principal. Para el JPEG de 48 MP se observaron 216,9 MiB privados en el momento del último nivel base, sin medir el pico.

## Interacción

60 entradas por caso enviadas a intervalos solicitados de 45 ms. Las flechas alternan dos rutas con los mismos datos, después de esperar la precarga. Input se mide desde recibir la tecla hasta terminar el siguiente dibujo, sin tiempo previo en cola. Zoom mide la primera respuesta de la transición. Frame mide la fase de dibujo. Datos brutos en microsegundos.

| Prueba | p50 ms | p95 ms | p99 ms |
|---|---:|---:|---:|
| Flechas | 2,459 | 2,907 | 3,079 |
| Dibujo durante navegación | 2,100 | 2,566 | 2,672 |
| Zoom por teclado | 2,889 | 3,492 | 3,610 |
| Dibujo durante zoom | 2,543 | 3,131 | 3,628 |

La prueba acotada de navegación queda por debajo de 16 ms. No se instrumentaron los aciertos individuales de caché, la VRAM, los FPS presentados, la fluidez de desplazamiento continuo ni los visores de terceros. No se infieren FPS a partir de tiempos de CPU.

## Verificación

Se ejecutaron 14 pruebas incluidas las de integración. Cubren la máscara de las esquinas, zoom, historial, recorte, transparencia, expulsión de caché, lectura y exportación con Unicode, archivo dañado, códecs, GIF, documentos protegidos y marcadores, búsqueda, texto por región, exportación y reapertura de páginas PDF, mosaico extremo del JPEG de 48 MP y el recorrido de la interfaz. Este último usa una compilación de pruebas, envía mensajes a su propia ventana, busca la página 1998 y guarda la superficie compuesta en ambos temas. Las instrucciones para reproducirlas están en README.md.


## Actualización 0.2.1

Pasaron las 17 pruebas de la versión con historial sin tope de pasos. Se verificaron 1000 pasos de ida y vuelta, un historial mixto de 42 cambios de 4 MiB y el manejo de errores de lectura. Las mediciones de apertura anteriores corresponden a 0.2.0.
